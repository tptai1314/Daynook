"use client";

import React, {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";

import {
  apiClient,
  type SyncOperationPayload,
  type SyncPullResponse,
  type SyncPushResponse,
} from "@/repository/api-client";
import {
  createDefaultOfflineStore,
  type OfflineStorageAdapter,
} from "@/repository/offline-db";

export type SyncStatus = "online" | "offline" | "syncing" | "error";

export interface SyncTransport {
  push: (ops: SyncOperationPayload[]) => Promise<SyncPushResponse>;
  pull: (sinceSeq: number) => Promise<SyncPullResponse>;
}

export interface SyncCycleReport {
  pushedCount: number;
  pulledCount: number;
  latestSeq: number;
}

/**
 * Pure multi-device & offline sync coordinator:
 * - Buffers mutations into IndexedDB `sync_queue` while offline.
 * - Flushes queued operations idempotently on reconnect via `/sync/push`.
 * - Pulls incremental deltas from `/sync/pull` and merges them into `entity_cache`.
 */
export class SyncEngine {
  private readonly store: OfflineStorageAdapter;
  private readonly transport: SyncTransport;

  constructor(store: OfflineStorageAdapter, transport: SyncTransport) {
    this.store = store;
    this.transport = transport;
  }

  async enqueueMutation(op: SyncOperationPayload): Promise<number> {
    await this.store.enqueueOp({
      ...op,
      created_at: new Date().toISOString(),
    });
    const queued = await this.store.listQueuedOps();
    return queued.length;
  }

  async getPendingCount(): Promise<number> {
    const queued = await this.store.listQueuedOps();
    return queued.length;
  }

  async flushAndPull(): Promise<SyncCycleReport> {
    let pushedCount = 0;
    const queued = await this.store.listQueuedOps();

    if (queued.length > 0) {
      const payload: SyncOperationPayload[] = queued.map((q) => ({
        op_id: q.op_id,
        entity_type: q.entity_type,
        entity_id: q.entity_id,
        action: q.action,
        changed_fields: q.changed_fields,
        client_updated_at: q.client_updated_at,
      }));

      const pushRes = await this.transport.push(payload);
      await this.store.removeOpsByIds(pushRes.applied_op_ids);
      if (pushRes.merged_entities.length > 0) {
        await this.store.upsertEntities(pushRes.merged_entities);
      }
      pushedCount = pushRes.applied_op_ids.length;
    }

    const sinceSeq = await this.store.getLastSyncSeq();
    const pullRes = await this.transport.pull(sinceSeq);
    if (pullRes.changes.length > 0) {
      await this.store.upsertEntities(pullRes.changes);
    }
    if (pullRes.latest_seq > sinceSeq) {
      await this.store.setLastSyncSeq(pullRes.latest_seq);
    }

    return {
      pushedCount,
      pulledCount: pullRes.changes.length,
      latestSeq: Math.max(sinceSeq, pullRes.latest_seq),
    };
  }
}

export interface SyncContextValue {
  status: SyncStatus;
  isOnline: boolean;
  pendingCount: number;
  lastSyncedAt: string | null;
  enqueueOfflineOp: (op: SyncOperationPayload) => Promise<void>;
  syncNow: () => Promise<void>;
}

const SyncContext = createContext<SyncContextValue | null>(null);

export function SyncProvider({ children }: { children: React.ReactNode }) {
  const [isOnline, setIsOnline] = useState<boolean>(() =>
    typeof navigator !== "undefined" ? navigator.onLine : true
  );
  const [status, setStatus] = useState<SyncStatus>(() =>
    typeof navigator !== "undefined" && !navigator.onLine ? "offline" : "online"
  );
  const [pendingCount, setPendingCount] = useState(0);
  const [lastSyncedAt, setLastSyncedAt] = useState<string | null>(null);

  const engineRef = useRef<SyncEngine | null>(null);
  if (!engineRef.current) {
    engineRef.current = new SyncEngine(createDefaultOfflineStore(), {
      push: (ops) => apiClient.sync.push(ops),
      pull: (seq) => apiClient.sync.pull(seq),
    });
  }

  const syncingLockRef = useRef(false);

  const syncNow = useCallback(async () => {
    if (typeof navigator !== "undefined" && !navigator.onLine) {
      setIsOnline(false);
      setStatus("offline");
      return;
    }
    if (syncingLockRef.current || !engineRef.current) return;

    syncingLockRef.current = true;
    setStatus("syncing");
    try {
      await engineRef.current.flushAndPull();
      const remaining = await engineRef.current.getPendingCount();
      setPendingCount(remaining);
      setLastSyncedAt(new Date().toISOString());
      setStatus("online");
    } catch {
      const remaining = await engineRef.current.getPendingCount().catch(() => 0);
      setPendingCount(remaining);
      setStatus(typeof navigator !== "undefined" && !navigator.onLine ? "offline" : "error");
    } finally {
      syncingLockRef.current = false;
    }
  }, []);

  const enqueueOfflineOp = useCallback(
    async (op: SyncOperationPayload) => {
      if (!engineRef.current) return;
      const count = await engineRef.current.enqueueMutation(op);
      setPendingCount(count);
      if (typeof navigator === "undefined" || navigator.onLine) {
        await syncNow();
      } else {
        setStatus("offline");
      }
    },
    [syncNow]
  );

  // Listen to browser online/offline transitions and auto-flush within < 1s on reconnect
  useEffect(() => {
    if (typeof window === "undefined") return;

    const refreshPending = async () => {
      if (!engineRef.current) return;
      const count = await engineRef.current.getPendingCount().catch(() => 0);
      setPendingCount(count);
    };
    void refreshPending();

    const handleOnline = () => {
      setIsOnline(true);
      void syncNow();
    };
    const handleOffline = () => {
      setIsOnline(false);
      setStatus("offline");
    };

    window.addEventListener("online", handleOnline);
    window.addEventListener("offline", handleOffline);

    // Periodic background pull every 45s for multi-device convergence
    const intervalId = setInterval(() => {
      if (navigator.onLine) {
        void syncNow();
      }
    }, 45_000);

    return () => {
      window.removeEventListener("online", handleOnline);
      window.removeEventListener("offline", handleOffline);
      clearInterval(intervalId);
    };
  }, [syncNow]);

  const value = useMemo<SyncContextValue>(
    () => ({
      status,
      isOnline,
      pendingCount,
      lastSyncedAt,
      enqueueOfflineOp,
      syncNow,
    }),
    [status, isOnline, pendingCount, lastSyncedAt, enqueueOfflineOp, syncNow]
  );

  return React.createElement(SyncContext.Provider, { value }, children);
}

export function useSyncEngine(): SyncContextValue {
  const ctx = useContext(SyncContext);
  if (!ctx) {
    throw new Error("useSyncEngine must be used inside SyncProvider");
  }
  return ctx;
}
