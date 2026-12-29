"use client";

import React, { useEffect, useRef, useState } from "react";
import { Box, Droplets, Layers, Sparkles, TreePine } from "lucide-react";

import { formatFocusMinutesLabel } from "@/domain/focus";
import {
  computeAvailableWaterDrops,
  evaluateForestGrowth,
  GROWTH_CYCLES,
  MAX_WATERING_COUNT,
  STAGE_NAMES,
  STAGE_ORDER,
  TREE_SPECIES,
  type GrowthCycle,
  type TreeRenderMode,
  type TreeSpecies,
  type TreeSpeciesId,
} from "@/domain/forest";
import { TreeArtwork } from "@/presentation/focus/TreeArtwork";

export interface ForestDisplayProps {
  cycle: GrowthCycle;
  onChangeCycle: (cycle: GrowthCycle) => void;
  cycleMinutes: number;
  species: TreeSpecies;
  onChangeSpecies: (speciesId: TreeSpeciesId) => void;
  renderMode: TreeRenderMode;
  onChangeRenderMode: (mode: TreeRenderMode) => void;
  wateringCount: number;
  onWaterTree: () => void;
}

export function ForestDisplay({
  cycle,
  onChangeCycle,
  cycleMinutes,
  species,
  onChangeSpecies,
  renderMode,
  onChangeRenderMode,
  wateringCount,
  onWaterTree,
}: ForestDisplayProps) {
  const [isWatering, setIsWatering] = useState(false);
  const [growthPulseKey, setGrowthPulseKey] = useState(0);
  const waterTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  const growth = evaluateForestGrowth(cycleMinutes, cycle, wateringCount);
  const availableDrops = computeAvailableWaterDrops(cycleMinutes, wateringCount);
  const canWater =
    availableDrops > 0 && wateringCount < MAX_WATERING_COUNT && !isWatering;

  // Trigger a gentle growth pop whenever stage climbs up
  const prevStageIdxRef = useRef(growth.stageIndex);
  useEffect(() => {
    if (growth.stageIndex > prevStageIdxRef.current) {
      setGrowthPulseKey((k) => k + 1);
    }
    prevStageIdxRef.current = growth.stageIndex;
  }, [growth.stageIndex]);

  useEffect(() => {
    return () => {
      if (waterTimerRef.current) {
        clearTimeout(waterTimerRef.current);
      }
    };
  }, []);

  function handleWaterClick() {
    if (!canWater) return;
    setIsWatering(true);
    setGrowthPulseKey((k) => k + 1);
    onWaterTree();
    if (waterTimerRef.current) {
      clearTimeout(waterTimerRef.current);
    }
    waterTimerRef.current = setTimeout(() => {
      setIsWatering(false);
    }, 1050);
  }

  return (
    <div className="dn-card flex flex-col justify-between gap-4 p-5">
      {/* Top Row: Cycle Switcher (Day / Week / Month) & 2D / 3D Toggle */}
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div
          role="tablist"
          aria-label="Chu kỳ nuôi cây"
          className="inline-flex rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-muted)] p-0.5 text-[11px]"
        >
          {GROWTH_CYCLES.map((opt) => (
            <button
              key={opt.id}
              type="button"
              role="tab"
              aria-selected={cycle === opt.id}
              onClick={() => onChangeCycle(opt.id)}
              className={`rounded-lg px-2.5 py-1 font-semibold transition ${
                cycle === opt.id
                  ? "bg-[var(--bg-surface)] text-[var(--accent-primary)] shadow-xs"
                  : "text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
              }`}
            >
              {opt.label}
            </button>
          ))}
        </div>

        <div
          role="group"
          aria-label="Chế độ hiển thị cây 2D hoặc 3D"
          className="inline-flex rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-muted)] p-0.5 text-[11px]"
        >
          <button
            type="button"
            onClick={() => onChangeRenderMode("2d")}
            className={`inline-flex items-center gap-1 rounded-lg px-2 py-1 font-semibold transition ${
              renderMode === "2d"
                ? "bg-[var(--bg-surface)] text-[var(--accent-primary)] shadow-xs"
                : "text-[var(--text-secondary)]"
            }`}
          >
            <Layers className="h-3 w-3" />
            2D
          </button>
          <button
            type="button"
            onClick={() => onChangeRenderMode("3d")}
            className={`inline-flex items-center gap-1 rounded-lg px-2 py-1 font-semibold transition ${
              renderMode === "3d"
                ? "bg-[var(--bg-surface)] text-[var(--accent-primary)] shadow-xs"
                : "text-[var(--text-secondary)]"
            }`}
          >
            <Box className="h-3 w-3" />
            3D
          </button>
        </div>
      </div>

      {/* Stage Heading + Minutes Badge */}
      <div className="flex items-start justify-between gap-2">
        <div>
          <p className="text-[11px] font-semibold text-[var(--text-secondary)] uppercase">
            {species.name} ·{" "}
            {GROWTH_CYCLES.find((c) => c.id === cycle)?.label}
          </p>
          <h2 className="mt-0.5 text-lg font-bold text-[var(--text-primary)]">
            {growth.stageName}
          </h2>
        </div>
        <span className="rounded-full bg-[var(--accent-soft)] px-3 py-1 text-xs font-bold text-[var(--accent-primary)] tabular-nums">
          {formatFocusMinutesLabel(cycleMinutes)}
        </span>
      </div>

      {/* Interactive 2D / 3D Tree Stage with Watering Effect */}
      <div className="relative flex flex-col items-center justify-center rounded-2xl bg-[var(--bg-muted)]/55 px-3 py-4">
        <TreeArtwork
          stage={growth.stage}
          species={species}
          renderMode={renderMode}
          isWatering={isWatering}
          growthPulseKey={growthPulseKey}
        />

        {/* Watering Action Bar */}
        <div className="mt-3 flex flex-wrap items-center justify-center gap-2">
          <button
            type="button"
            disabled={!canWater}
            onClick={handleWaterClick}
            className="inline-flex items-center gap-1.5 rounded-xl bg-sky-500 px-3.5 py-1.5 text-xs font-semibold text-white shadow-xs transition hover:bg-sky-600 disabled:cursor-not-allowed disabled:opacity-45"
          >
            <Droplets className="h-3.5 w-3.5" />
            {wateringCount >= MAX_WATERING_COUNT
              ? "Đã tưới tối đa (-30%)"
              : `Tưới nước (${availableDrops} giọt)`}
          </button>

          {growth.reductionPct > 0 && (
            <span className="inline-flex items-center gap-1 rounded-full bg-sky-50 px-2.5 py-1 text-[11px] font-semibold text-sky-700">
              <Sparkles className="h-3 w-3" />
              Giảm {growth.reductionPct}% thời gian lớn
            </span>
          )}
        </div>
      </div>

      {/* Species Picker (5 Models: Apple, Sakura, Bamboo Pine, Citrus, Ginkgo) */}
      <div className="space-y-1.5">
        <p className="text-[11px] font-semibold text-[var(--text-secondary)]">
          Chọn mẫu cây yêu thích:
        </p>
        <div className="flex flex-wrap gap-1.5">
          {TREE_SPECIES.map((sp) => {
            const active = sp.id === species.id;
            return (
              <button
                key={sp.id}
                type="button"
                title={sp.tagline}
                onClick={() => onChangeSpecies(sp.id)}
                className={`inline-flex items-center gap-1.5 rounded-full border px-2.5 py-1 text-[11px] font-semibold transition ${
                  active
                    ? "border-[var(--accent-primary)] bg-[var(--accent-soft)] text-[var(--accent-primary)]"
                    : "border-[var(--border-subtle)] bg-[var(--bg-surface)] text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
                }`}
              >
                <span
                  className="h-2.5 w-2.5 rounded-full"
                  style={{ backgroundColor: sp.swatchColor }}
                />
                {sp.name}
              </button>
            );
          })}
        </div>
      </div>

      {/* Progress Bar & Effective Shortened 5-Stage Milestones */}
      <div className="space-y-2">
        <div className="flex items-center justify-between text-xs">
          <span className="font-medium text-[var(--text-secondary)]">
            {growth.nextStageName
              ? `Tiến tới ${growth.nextStageName}`
              : "Đã đạt giai đoạn tối đa!"}
          </span>
          <span className="font-bold text-[var(--accent-primary)] tabular-nums">
            {growth.remainingMinutes !== null
              ? `Còn ${formatFocusMinutesLabel(growth.remainingMinutes)}`
              : "100%"}
          </span>
        </div>
        <div className="h-2 w-full overflow-hidden rounded-full bg-[var(--bg-muted)]">
          <div
            className="h-full rounded-full bg-[var(--accent-primary)] transition-all duration-500"
            style={{ width: `${growth.progressPct}%` }}
          />
        </div>

        <div className="grid grid-cols-5 gap-1 pt-1 text-center">
          {STAGE_ORDER.map((st, idx) => {
            const reached = idx <= growth.stageIndex;
            const thresholdMins = growth.effectiveThresholds[idx] ?? 0;
            return (
              <div
                key={st}
                className={`rounded-lg px-1 py-1.5 text-[10px] ${
                  idx === growth.stageIndex
                    ? "bg-[var(--accent-soft)] font-bold text-[var(--accent-primary)]"
                    : reached
                      ? "bg-[var(--bg-muted)] font-medium text-[var(--text-primary)]"
                      : "text-[var(--text-secondary)] opacity-65"
                }`}
              >
                <div className="flex justify-center">
                  <TreePine className="mb-0.5 h-3 w-3" />
                </div>
                <div className="truncate">{STAGE_NAMES[st]}</div>
                <div className="text-[9px] tabular-nums opacity-80">
                  {idx === 0 ? "0p" : `≥${thresholdMins}p`}
                </div>
              </div>
            );
          })}
        </div>
      </div>
    </div>
  );
}
