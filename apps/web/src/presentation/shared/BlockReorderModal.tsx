"use client";

import React from "react";
import {
  DndContext,
  KeyboardSensor,
  PointerSensor,
  closestCenter,
  useSensor,
  useSensors,
  type DragEndEvent,
} from "@dnd-kit/core";
import {
  SortableContext,
  arrayMove,
  sortableKeyboardCoordinates,
  useSortable,
  verticalListSortingStrategy,
} from "@dnd-kit/sortable";
import { CSS } from "@dnd-kit/utilities";
import {
  ArrowDown,
  ArrowUp,
  GripVertical,
  LayoutGrid,
  RotateCcw,
  X,
} from "lucide-react";

import {
  SCREEN_BLOCK_LABELS,
  type ScreenBlockKey,
} from "@/domain/theme";
import { useTheme } from "@/service/theme-provider";

export interface BlockReorderModalProps {
  screen: ScreenBlockKey;
  screenTitle: string;
  open: boolean;
  onClose: () => void;
}

function SortableBlockRow({
  id,
  label,
  index,
  total,
  onMove,
}: {
  id: string;
  label: string;
  index: number;
  total: number;
  onMove: (from: number, to: number) => void;
}) {
  const {
    attributes,
    listeners,
    setNodeRef,
    transform,
    transition,
    isDragging,
  } = useSortable({ id });

  const style: React.CSSProperties = {
    transform: CSS.Transform.toString(transform),
    transition,
    opacity: isDragging ? 0.75 : 1,
  };

  return (
    <div
      ref={setNodeRef}
      style={style}
      className="flex items-center justify-between gap-2 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-2.5 text-xs"
    >
      <div className="flex items-center gap-2.5">
        <button
          type="button"
          aria-label={`Kéo thả khối ${label}`}
          className="cursor-grab touch-none rounded p-1 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] active:cursor-grabbing"
          {...attributes}
          {...listeners}
        >
          <GripVertical className="h-4 w-4" />
        </button>
        <span className="font-semibold text-[var(--text-primary)]">
          {index + 1}. {label}
        </span>
      </div>

      <div className="flex items-center gap-1">
        <button
          type="button"
          aria-label={`Đưa ${label} lên trên`}
          disabled={index === 0}
          onClick={() => onMove(index, index - 1)}
          className="rounded-lg p-1 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] disabled:opacity-35"
        >
          <ArrowUp className="h-3.5 w-3.5" />
        </button>
        <button
          type="button"
          aria-label={`Đưa ${label} xuống dưới`}
          disabled={index === total - 1}
          onClick={() => onMove(index, index + 1)}
          className="rounded-lg p-1 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] disabled:opacity-35"
        >
          <ArrowDown className="h-3.5 w-3.5" />
        </button>
      </div>
    </div>
  );
}

export function BlockReorderModal({
  screen,
  screenTitle,
  open,
  onClose,
}: BlockReorderModalProps) {
  const { blockOrders, setScreenBlockOrder, resetScreenBlockOrder } = useTheme();
  const sensors = useSensors(
    useSensor(PointerSensor),
    useSensor(KeyboardSensor, {
      coordinateGetter: sortableKeyboardCoordinates,
    })
  );

  if (!open) return null;

  const currentOrder = blockOrders[screen];
  const labels = SCREEN_BLOCK_LABELS[screen];

  function handleDragEnd(event: DragEndEvent) {
    const { active, over } = event;
    if (!over || active.id === over.id) return;
    const oldIndex = currentOrder.indexOf(String(active.id));
    const newIndex = currentOrder.indexOf(String(over.id));
    if (oldIndex < 0 || newIndex < 0) return;
    setScreenBlockOrder(screen, arrayMove(currentOrder, oldIndex, newIndex));
  }

  function handleMove(from: number, to: number) {
    if (to < 0 || to >= currentOrder.length) return;
    setScreenBlockOrder(screen, arrayMove(currentOrder, from, to));
  }

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label={`Sắp xếp khối trên màn hình ${screenTitle}`}
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/55 p-4"
    >
      <div className="dn-card w-full max-w-md p-5">
        <div className="mb-3 flex items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <LayoutGrid className="h-4 w-4 text-[var(--accent-primary)]" />
            <h2 className="text-base font-bold text-[var(--text-primary)]">
              Sắp xếp khối — {screenTitle}
            </h2>
          </div>
          <button
            type="button"
            aria-label="Đóng"
            onClick={onClose}
            className="rounded-lg p-1 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <p className="mb-4 text-xs text-[var(--text-secondary)]">
          Kéo tay nắm 6 chấm hoặc nhấn mũi tên lên/xuống để đổi thứ tự các khung nội dung. Thay đổi được áp dụng tức thì và lưu vào tài khoản của bạn.
        </p>

        <DndContext
          sensors={sensors}
          collisionDetection={closestCenter}
          onDragEnd={handleDragEnd}
        >
          <SortableContext
            items={currentOrder}
            strategy={verticalListSortingStrategy}
          >
            <div className="space-y-2">
              {currentOrder.map((blockId, idx) => (
                <SortableBlockRow
                  key={blockId}
                  id={blockId}
                  label={labels[blockId] ?? blockId}
                  index={idx}
                  total={currentOrder.length}
                  onMove={handleMove}
                />
              ))}
            </div>
          </SortableContext>
        </DndContext>

        <div className="mt-5 flex items-center justify-between gap-2">
          <button
            type="button"
            onClick={() => resetScreenBlockOrder(screen)}
            className="inline-flex items-center gap-1.5 rounded-xl px-3 py-2 text-xs font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
          >
            <RotateCcw className="h-3.5 w-3.5" />
            Khôi phục mặc định
          </button>
          <button
            type="button"
            onClick={onClose}
            className="rounded-xl bg-[var(--accent-primary)] px-4 py-2 text-xs font-semibold text-white hover:opacity-90"
          >
            Xong
          </button>
        </div>
      </div>
    </div>
  );
}
