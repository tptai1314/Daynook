import Dexie, { type Table } from "dexie";

import type { SyncEntityChange, SyncOperationPayload } from "@/repository/api-client";

export interface QueuedSyncOperation extends SyncOperationPayload {
  seq?: number;
  created_at: string;
}

export interface CachedEntityRecord {
  key: string; // `${entity_type}:${entity_id}`
  entity_type: string;
  entity_id: string;
  sync_seq: number;
  deleted: boolean;
  payload: Record<string, unknown>;
  updated_at: string;
}

export interface SyncMetaRecord {
  key: string;
  value: string;
}

/**
 * Storage contract implemented by both Dexie IndexedDB (browser) and MemoryOfflineStore (unit tests).
 */
export interface OfflineStorageAdapter {
  enqueueOp(op: QueuedSyncOperation): Promise<void>;
  listQueuedOps(): Promise<QueuedSyncOperation[]>;
  removeOpsByIds(opIds: string[]): Promise<void>;
  upsertEntities(changes: SyncEntityChange[]): Promise<void>;
  getEntity(entityType: string, entityId: string): Promise<CachedEntityRecord | null>;
  listEntitiesByType(entityType: string): Promise<CachedEntityRecord[]>;
  getLastSyncSeq(): Promise<number>;
  setLastSyncSeq(seq: number): Promise<void>;
}

class DaynookDexieDb extends Dexie {
  sync_queue!: Table<QueuedSyncOperation, number>;
  entity_cache!: Table<CachedEntityRecord, string>;
  sync_meta!: Table<SyncMetaRecord, string>;

  constructor() {
    super("DaynookOfflineDb");
    this.version(1).stores({
      sync_queue: "++seq, op_id, entity_type, entity_id, created_at",
      entity_cache: "key, entity_type, entity_id, sync_seq, updated_at",
      sync_meta: "key",
    });
  }
}

export class DexieOfflineStore implements OfflineStorageAdapter {
  private readonly db: DaynookDexieDb;

  constructor() {
    this.db = new DaynookDexieDb();
  }

  async enqueueOp(op: QueuedSyncOperation): Promise<void> {
    await this.db.sync_queue.add(op);
    // Mirror the optimistic change locally so offline UI reads stay up to date
    const key = `${op.entity_type}:${op.entity_id}`;
    const existing = await this.db.entity_cache.get(key);
    const mergedPayload = {
      ...(existing?.payload ?? {}),
      ...op.changed_fields,
    };
    await this.db.entity_cache.put({
      key,
      entity_type: op.entity_type,
      entity_id: op.entity_id,
      sync_seq: existing?.sync_seq ?? 0,
      deleted: op.action === "delete",
      payload: mergedPayload,
      updated_at: op.client_updated_at,
    });
  }

  async listQueuedOps(): Promise<QueuedSyncOperation[]> {
    return this.db.sync_queue.orderBy("seq").toArray();
  }

  async removeOpsByIds(opIds: string[]): Promise<void> {
    if (opIds.length === 0) return;
    const idSet = new Set(opIds);
    const matches = await this.db.sync_queue
      .filter((row) => idSet.has(row.op_id))
      .primaryKeys();
    await this.db.sync_queue.bulkDelete(matches);
  }

  async upsertEntities(changes: SyncEntityChange[]): Promise<void> {
    if (changes.length === 0) return;
    const now = new Date().toISOString();
    const records: CachedEntityRecord[] = changes.map((c) => ({
      key: `${c.entity_type}:${c.entity_id}`,
      entity_type: c.entity_type,
      entity_id: c.entity_id,
      sync_seq: c.sync_seq,
      deleted: c.deleted,
      payload: c.payload,
      updated_at: now,
    }));
    await this.db.entity_cache.bulkPut(records);
  }

  async getEntity(
    entityType: string,
    entityId: string
  ): Promise<CachedEntityRecord | null> {
    const rec = await this.db.entity_cache.get(`${entityType}:${entityId}`);
    return rec ?? null;
  }

  async listEntitiesByType(entityType: string): Promise<CachedEntityRecord[]> {
    return this.db.entity_cache
      .where("entity_type")
      .equals(entityType)
      .filter((r) => !r.deleted)
      .toArray();
  }

  async getLastSyncSeq(): Promise<number> {
    const rec = await this.db.sync_meta.get("last_sync_seq");
    const parsed = rec ? Number(rec.value) : 0;
    return Number.isFinite(parsed) && parsed >= 0 ? parsed : 0;
  }

  async setLastSyncSeq(seq: number): Promise<void> {
    await this.db.sync_meta.put({ key: "last_sync_seq", value: String(seq) });
  }
}

/**
 * Pure in-memory OfflineStorageAdapter used in Node/jsdom tests or environments without IndexedDB.
 */
export class MemoryOfflineStore implements OfflineStorageAdapter {
  private seqCounter = 0;
  private queue: QueuedSyncOperation[] = [];
  private entities = new Map<string, CachedEntityRecord>();
  private lastSyncSeq = 0;

  async enqueueOp(op: QueuedSyncOperation): Promise<void> {
    this.seqCounter += 1;
    this.queue.push({ ...op, seq: this.seqCounter });
    const key = `${op.entity_type}:${op.entity_id}`;
    const existing = this.entities.get(key);
    this.entities.set(key, {
      key,
      entity_type: op.entity_type,
      entity_id: op.entity_id,
      sync_seq: existing?.sync_seq ?? 0,
      deleted: op.action === "delete",
      payload: { ...(existing?.payload ?? {}), ...op.changed_fields },
      updated_at: op.client_updated_at,
    });
  }

  async listQueuedOps(): Promise<QueuedSyncOperation[]> {
    return [...this.queue];
  }

  async removeOpsByIds(opIds: string[]): Promise<void> {
    const idSet = new Set(opIds);
    this.queue = this.queue.filter((op) => !idSet.has(op.op_id));
  }

  async upsertEntities(changes: SyncEntityChange[]): Promise<void> {
    const now = new Date().toISOString();
    for (const c of changes) {
      const key = `${c.entity_type}:${c.entity_id}`;
      const existing = this.entities.get(key);
      // Merge incoming server fields with existing cache to preserve any un-pushed local keys
      this.entities.set(key, {
        key,
        entity_type: c.entity_type,
        entity_id: c.entity_id,
        sync_seq: c.sync_seq,
        deleted: c.deleted,
        payload: { ...(existing?.payload ?? {}), ...c.payload },
        updated_at: now,
      });
    }
  }

  async getEntity(
    entityType: string,
    entityId: string
  ): Promise<CachedEntityRecord | null> {
    return this.entities.get(`${entityType}:${entityId}`) ?? null;
  }

  async listEntitiesByType(entityType: string): Promise<CachedEntityRecord[]> {
    return Array.from(this.entities.values()).filter(
      (r) => r.entity_type === entityType && !r.deleted
    );
  }

  async getLastSyncSeq(): Promise<number> {
    return this.lastSyncSeq;
  }

  async setLastSyncSeq(seq: number): Promise<void> {
    this.lastSyncSeq = seq;
  }
}

export function createDefaultOfflineStore(): OfflineStorageAdapter {
  if (typeof window !== "undefined" && typeof window.indexedDB !== "undefined") {
    return new DexieOfflineStore();
  }
  return new MemoryOfflineStore();
}
