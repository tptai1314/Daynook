"use client";

import React from "react";
import { Apple, Flower2, Sprout, TreePine, Trees } from "lucide-react";

import {
  FOREST_STAGES,
  formatFocusMinutesLabel,
  getForestStageInfo,
  getNextStageProgressPct,
} from "@/domain/focus";
import type { ForestStage } from "@/repository/api-client";
import { useTheme } from "@/service/theme-provider";

export interface ForestDisplayProps {
  todayTotalMinutes: number;
  stage: ForestStage;
}

function HandDrawnStageSvg({ stage }: { stage: ForestStage }) {
  return (
    <svg
      viewBox="0 0 180 140"
      className="h-32 w-40"
      role="img"
      aria-label={`Minh họa cây giai đoạn ${stage}`}
    >
      {/* Paper soil mound */}
      <path
        d="M25 120 Q90 104 155 120"
        fill="none"
        stroke="var(--text-secondary)"
        strokeWidth="2.5"
        strokeLinecap="round"
      />
      <path
        d="M42 126 Q90 116 138 126"
        fill="none"
        stroke="var(--border-subtle)"
        strokeWidth="1.8"
        strokeLinecap="round"
        strokeDasharray="4 4"
      />

      {stage === "seed" && (
        <g>
          <path
            d="M84 109 C82 96 98 92 99 107 C99 115 86 116 84 109 Z"
            fill="var(--accent-soft)"
            stroke="var(--accent-primary)"
            strokeWidth="2.5"
          />
          <path
            d="M91 96 Q94 87 98 84"
            fill="none"
            stroke="var(--accent-primary)"
            strokeWidth="2"
            strokeLinecap="round"
          />
        </g>
      )}

      {stage === "sprout" && (
        <g>
          <path
            d="M90 113 Q88 86 91 68"
            fill="none"
            stroke="var(--accent-primary)"
            strokeWidth="3"
            strokeLinecap="round"
          />
          <path
            d="M90 80 C70 76 66 56 84 62 C91 65 92 73 90 80 Z"
            fill="var(--accent-soft)"
            stroke="var(--accent-primary)"
            strokeWidth="2.4"
          />
          <path
            d="M91 74 C110 66 116 48 97 54 C91 57 90 67 91 74 Z"
            fill="var(--accent-primary)"
            fillOpacity="0.28"
            stroke="var(--accent-primary)"
            strokeWidth="2.4"
          />
        </g>
      )}

      {stage === "bloom" && (
        <g>
          <path
            d="M90 113 Q87 76 90 48"
            fill="none"
            stroke="var(--accent-primary)"
            strokeWidth="3.2"
            strokeLinecap="round"
          />
          <path
            d="M89 88 C68 85 65 68 83 74"
            fill="var(--accent-soft)"
            stroke="var(--accent-primary)"
            strokeWidth="2.3"
          />
          <path
            d="M90 82 C111 78 114 61 95 68"
            fill="var(--accent-soft)"
            stroke="var(--accent-primary)"
            strokeWidth="2.3"
          />
          <circle cx="90" cy="40" r="7" fill="var(--warning)" />
          <circle cx="78" cy="44" r="7" fill="var(--accent-soft)" stroke="var(--accent-primary)" strokeWidth="2" />
          <circle cx="102" cy="44" r="7" fill="var(--accent-soft)" stroke="var(--accent-primary)" strokeWidth="2" />
          <circle cx="83" cy="31" r="7" fill="var(--accent-soft)" stroke="var(--accent-primary)" strokeWidth="2" />
          <circle cx="97" cy="31" r="7" fill="var(--accent-soft)" stroke="var(--accent-primary)" strokeWidth="2" />
        </g>
      )}

      {stage === "fruit" && (
        <g>
          <path
            d="M90 113 L90 66"
            stroke="var(--text-primary)"
            strokeWidth="5"
            strokeLinecap="round"
          />
          <path
            d="M54 70 C44 46 66 24 90 26 C114 24 136 46 126 70 C118 84 62 84 54 70 Z"
            fill="var(--accent-soft)"
            stroke="var(--accent-primary)"
            strokeWidth="2.8"
          />
          <circle cx="72" cy="54" r="6" fill="var(--danger)" />
          <circle cx="104" cy="48" r="6" fill="var(--danger)" />
          <circle cx="92" cy="66" r="6" fill="var(--warning)" />
        </g>
      )}

      {stage === "forest" && (
        <g>
          {/* Left tree */}
          <path d="M52 114 L52 76" stroke="var(--text-primary)" strokeWidth="3.5" strokeLinecap="round" />
          <path
            d="M34 80 L52 44 L70 80 Z"
            fill="var(--accent-soft)"
            stroke="var(--accent-primary)"
            strokeWidth="2.4"
            strokeLinejoin="round"
          />
          {/* Center tall tree */}
          <path d="M90 113 L90 64" stroke="var(--text-primary)" strokeWidth="4.5" strokeLinecap="round" />
          <path
            d="M66 72 L90 22 L114 72 Z"
            fill="var(--accent-primary)"
            fillOpacity="0.25"
            stroke="var(--accent-primary)"
            strokeWidth="2.6"
            strokeLinejoin="round"
          />
          {/* Right tree */}
          <path d="M128 114 L128 78" stroke="var(--text-primary)" strokeWidth="3.5" strokeLinecap="round" />
          <path
            d="M110 82 L128 48 L146 82 Z"
            fill="var(--accent-soft)"
            stroke="var(--accent-primary)"
            strokeWidth="2.4"
            strokeLinejoin="round"
          />
          <circle cx="144" cy="28" r="8" fill="var(--warning)" fillOpacity="0.6" />
        </g>
      )}
    </svg>
  );
}

function BasicStageIcon({ stage }: { stage: ForestStage }) {
  const cls = "h-14 w-14 text-[var(--accent-primary)]";
  switch (stage) {
    case "seed":
      return <Sprout className="h-12 w-12 text-[var(--text-secondary)]" />;
    case "sprout":
      return <Sprout className={cls} />;
    case "bloom":
      return <Flower2 className={cls} />;
    case "fruit":
      return <Apple className={cls} />;
    case "forest":
      return <Trees className={cls} />;
  }
}

export function ForestDisplay({
  todayTotalMinutes,
  stage,
}: ForestDisplayProps) {
  const { aestheticMode } = useTheme();
  const stageInfo = getForestStageInfo(stage);
  const progress = getNextStageProgressPct(todayTotalMinutes);
  const currentIdx = FOREST_STAGES.findIndex((s) => s.stage === stage);

  return (
    <div className="dn-card flex flex-col justify-between p-5">
      <div className="flex items-start justify-between gap-2">
        <div>
          <p className="text-xs font-semibold text-[var(--text-secondary)] uppercase">
            Khu rừng hôm nay
          </p>
          <h2 className="mt-0.5 text-lg font-bold text-[var(--text-primary)]">
            {stageInfo.name}
          </h2>
        </div>
        <span className="rounded-full bg-[var(--accent-soft)] px-3 py-1 text-xs font-bold text-[var(--accent-primary)] tabular-nums">
          {formatFocusMinutesLabel(todayTotalMinutes)}
        </span>
      </div>

      {/* Botanical Illustration */}
      <div className="my-4 flex flex-col items-center justify-center rounded-2xl bg-[var(--bg-muted)]/55 py-5">
        {aestheticMode === "hand-drawn" ? (
          <HandDrawnStageSvg stage={stage} />
        ) : (
          <div className="flex h-24 w-24 items-center justify-center rounded-full bg-[var(--accent-soft)]">
            <BasicStageIcon stage={stage} />
          </div>
        )}
        <p className="mt-2 max-w-xs text-center text-xs text-[var(--text-secondary)]">
          {stageInfo.caption}
        </p>
      </div>

      {/* Progress bar toward next stage */}
      <div className="space-y-2">
        <div className="flex items-center justify-between text-xs">
          <span className="font-medium text-[var(--text-secondary)]">
            {progress.nextStageName
              ? `Tiến tới ${progress.nextStageName}`
              : "Đã đạt giai đoạn cao nhất"}
          </span>
          <span className="font-bold text-[var(--accent-primary)] tabular-nums">
            {progress.remainingToNext !== null
              ? `Còn ${progress.remainingToNext} phút`
              : "100%"}
          </span>
        </div>
        <div className="h-2 w-full overflow-hidden rounded-full bg-[var(--bg-muted)]">
          <div
            className="h-full rounded-full bg-[var(--accent-primary)] transition-all duration-300"
            style={{ width: `${progress.pct}%` }}
          />
        </div>

        {/* 5-Stage Milestones */}
        <div className="grid grid-cols-5 gap-1 pt-2 text-center">
          {FOREST_STAGES.map((item, idx) => {
            const reached = idx <= currentIdx;
            return (
              <div
                key={item.stage}
                className={`rounded-lg px-1 py-1.5 text-[10px] ${
                  idx === currentIdx
                    ? "bg-[var(--accent-soft)] font-bold text-[var(--accent-primary)]"
                    : reached
                      ? "bg-[var(--bg-muted)] font-medium text-[var(--text-primary)]"
                      : "text-[var(--text-secondary)] opacity-65"
                }`}
              >
                <div className="flex justify-center">
                  <TreePine className="mb-0.5 h-3 w-3" />
                </div>
                <div className="truncate">{item.name}</div>
                <div className="text-[9px] opacity-80">{item.rangeLabel}</div>
              </div>
            );
          })}
        </div>
      </div>
    </div>
  );
}
