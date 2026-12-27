import { describe, expect, it, vi } from "vitest";

import {
  buildChapterEmbedUrl,
  formatTimestampMmSs,
  submitFeedbackSchema,
} from "@/domain/support";
import { MemoryOfflineStore } from "@/repository/offline-db";
import { SyncEngine, type SyncTransport } from "@/service/sync-engine";

describe("Offline Buffer, SyncEngine & Support validation", () => {
  it("queues offline mutations, auto-flushes on reconnect, and merges incremental pull deltas", async () => {
    const store = new MemoryOfflineStore();
    const pushMock = vi.fn<SyncTransport["push"]>().mockResolvedValue({
      latest_seq: 10,
      applied_op_ids: ["op-1"],
      merged_entities: [
        {
          entity_type: "task",
          entity_id: "task-1",
          sync_seq: 10,
          deleted: false,
          payload: {
            id: "task-1",
            title: "Soạn báo cáo ngoại tuyến",
            is_completed: false,
          },
        },
      ],
    });
    const pullMock = vi.fn<SyncTransport["pull"]>().mockResolvedValue({
      latest_seq: 12,
      changes: [
        {
          entity_type: "task",
          entity_id: "task-2",
          sync_seq: 12,
          deleted: false,
          payload: {
            id: "task-2",
            title: "Việc tạo từ điện thoại",
            is_completed: true,
          },
        },
      ],
    });

    const engine = new SyncEngine(store, { push: pushMock, pull: pullMock });

    // 1. Offline enqueue stores mutation safely in queue + local entity mirror
    const pending = await engine.enqueueMutation({
      op_id: "op-1",
      entity_type: "task",
      entity_id: "task-1",
      action: "upsert",
      changed_fields: { title: "Soạn báo cáo ngoại tuyến" },
      client_updated_at: "2026-12-27T10:00:00Z",
    });
    expect(pending).toBe(1);
    const localMirror = await store.getEntity("task", "task-1");
    expect(localMirror?.payload.title).toBe("Soạn báo cáo ngoại tuyến");

    // 2. Reconnect flush pushes op-1, clears queue, and pulls remote delta task-2
    const report = await engine.flushAndPull();
    expect(pushMock).toHaveBeenCalledTimes(1);
    expect(pullMock).toHaveBeenCalledWith(0);
    expect(report).toEqual({
      pushedCount: 1,
      pulledCount: 1,
      latestSeq: 12,
    });
    expect(await engine.getPendingCount()).toBe(0);
    expect(await store.getLastSyncSeq()).toBe(12);

    const pulledEntity = await store.getEntity("task", "task-2");
    expect(pulledEntity?.payload.title).toBe("Việc tạo từ điện thoại");
  });

  it("validates Feedback/Bug Report form and builds chapter jump URLs", () => {
    const emptySubject = submitFeedbackSchema.safeParse({
      category: "bug",
      subject: "   ",
      message: "Chi tiết lỗi",
    });
    expect(emptySubject.success).toBe(false);

    const tooLongMessage = submitFeedbackSchema.safeParse({
      category: "feedback",
      subject: "Góp ý",
      message: "a".repeat(4001),
    });
    expect(tooLongMessage.success).toBe(false);

    const valid = submitFeedbackSchema.safeParse({
      category: "feedback",
      subject: "  Thêm chế độ in sổ tay  ",
      message: "  Rất hữu ích cho cuối tháng! ",
    });
    expect(valid.success).toBe(true);
    if (valid.success) {
      expect(valid.data.subject).toBe("Thêm chế độ in sổ tay");
    }

    expect(formatTimestampMmSs(330)).toBe("05:30");
    expect(
      buildChapterEmbedUrl("https://www.youtube.com/embed/abc", 330, true)
    ).toBe("https://www.youtube.com/embed/abc?start=330&autoplay=1&rel=0");
  });
});
