"use client";

import React, { useRef, useState } from "react";
import { RotateCw } from "lucide-react";

import type { TreeRenderMode, TreeSpecies } from "@/domain/forest";
import type { ForestStage } from "@/repository/api-client";

export interface TreeArtworkProps {
  stage: ForestStage;
  species: TreeSpecies;
  renderMode: TreeRenderMode;
  isWatering: boolean;
  growthPulseKey: number;
}

/**
 * Rich 2D Botanical SVG supporting all 5 tree species x 5 growth stages.
 */
function Tree2DSvg({
  stage,
  species,
  compact = false,
}: {
  stage: ForestStage;
  species: TreeSpecies;
  compact?: boolean;
}) {
  const isConifer = species.id === "bamboo_pine";
  const isSakura = species.id === "sakura";
  const strokeInk = "rgba(35, 30, 26, 0.25)";

  return (
    <svg
      viewBox="0 0 220 180"
      className={compact ? "h-12 w-12" : "h-44 w-52"}
      role="img"
      aria-label={`${species.name} — giai đoạn ${stage}`}
    >
      {/* Ground shadow & terraced soil mound */}
      <ellipse cx="110" cy="156" rx="76" ry="12" fill="rgba(0,0,0,0.08)" />
      <path
        d="M38 154 Q110 132 182 154 Q110 165 38 154 Z"
        fill="#a17449"
        fillOpacity="0.28"
        stroke={species.trunkDarkColor}
        strokeOpacity="0.45"
        strokeWidth="2"
      />
      <path
        d="M58 152 Q110 140 162 152"
        fill="none"
        stroke={species.foliagePrimary}
        strokeOpacity="0.45"
        strokeWidth="3"
        strokeLinecap="round"
      />

      {stage === "seed" && (
        <g className="dn-tree-sway">
          <ellipse
            cx="110"
            cy="141"
            rx="13"
            ry="10"
            fill={species.trunkColor}
            stroke={species.trunkDarkColor}
            strokeWidth="2"
          />
          <path
            d="M104 139 Q110 134 116 140"
            fill="none"
            stroke="#fff"
            strokeOpacity="0.45"
            strokeWidth="2"
            strokeLinecap="round"
          />
          <path
            d="M110 132 Q112 120 121 116"
            fill="none"
            stroke={species.foliagePrimary}
            strokeWidth="3"
            strokeLinecap="round"
          />
          <ellipse
            cx="123"
            cy="115"
            rx="6"
            ry="3.5"
            transform="rotate(-22 123 115)"
            fill={species.foliageSecondary}
          />
        </g>
      )}

      {stage === "sprout" && (
        <g className="dn-tree-sway">
          <path
            d="M110 146 Q107 116 111 94"
            fill="none"
            stroke={species.trunkColor}
            strokeWidth="5"
            strokeLinecap="round"
          />
          <path
            d="M109 109 C82 104 76 80 99 87 C108 90 110 100 109 109 Z"
            fill={species.foliagePrimary}
            stroke={strokeInk}
            strokeWidth="1.5"
          />
          <path
            d="M111 101 C138 92 144 68 120 76 C112 80 110 92 111 101 Z"
            fill={species.foliageSecondary}
            stroke={strokeInk}
            strokeWidth="1.5"
          />
          <circle cx="111" cy="84" r="5" fill={species.blossomColor} />
        </g>
      )}

      {stage === "bloom" && (
        <g className="dn-tree-sway">
          <path
            d="M110 147 L110 88"
            stroke={species.trunkColor}
            strokeWidth="8"
            strokeLinecap="round"
          />
          <path
            d="M110 112 L90 96 M110 104 L131 90"
            stroke={species.trunkDarkColor}
            strokeWidth="4"
            strokeLinecap="round"
          />
          {isConifer ? (
            <>
              <polygon
                points="110,42 70,98 150,98"
                fill={species.foliagePrimary}
                stroke={strokeInk}
                strokeWidth="1.5"
              />
              <polygon
                points="110,28 80,76 140,76"
                fill={species.foliageSecondary}
                stroke={strokeInk}
                strokeWidth="1.5"
              />
            </>
          ) : (
            <>
              <circle cx="88" cy="84" r="24" fill={species.foliagePrimary} />
              <circle cx="132" cy="84" r="24" fill={species.foliagePrimary} />
              <circle cx="110" cy="64" r="28" fill={species.foliageSecondary} />
            </>
          )}
          {/* Blossoms */}
          {[
            [92, 74],
            [116, 56],
            [130, 82],
            [104, 88],
            [125, 68],
          ].map(([cx, cy], idx) => (
            <g key={idx}>
              <circle cx={cx} cy={cy} r="5.5" fill={species.blossomColor} />
              <circle cx={cx} cy={cy} r="2" fill={species.fruitColor} fillOpacity="0.6" />
            </g>
          ))}
          {isSakura && (
            <g className="dn-petal-drift">
              <ellipse cx="66" cy="112" rx="4" ry="2.2" transform="rotate(25 66 112)" fill="#f8bbd0" />
              <ellipse cx="154" cy="108" rx="4" ry="2.2" transform="rotate(-30 154 108)" fill="#f48fb1" />
              <ellipse cx="144" cy="134" rx="3.5" ry="2" transform="rotate(15 144 134)" fill="#fce4ec" />
            </g>
          )}
        </g>
      )}

      {stage === "fruit" && (
        <g className="dn-tree-sway">
          <path
            d="M110 148 L110 82"
            stroke={species.trunkColor}
            strokeWidth="11"
            strokeLinecap="round"
          />
          <path
            d="M110 112 L84 94 M110 105 L136 88"
            stroke={species.trunkDarkColor}
            strokeWidth="4.5"
            strokeLinecap="round"
          />
          {isConifer ? (
            <>
              <polygon points="110,48 60,114 160,114" fill={species.foliagePrimary} />
              <polygon points="110,30 70,88 150,88" fill={species.foliageSecondary} />
              <polygon points="110,16 82,62 138,62" fill={species.foliagePrimary} />
            </>
          ) : (
            <>
              <circle cx="80" cy="84" r="30" fill={species.foliagePrimary} />
              <circle cx="140" cy="84" r="30" fill={species.foliagePrimary} />
              <circle cx="110" cy="56" r="34" fill={species.foliageSecondary} />
              <circle cx="110" cy="88" r="28" fill={species.foliagePrimary} />
            </>
          )}
          {/* Ripe fruits / radiant blossoms */}
          {[
            [82, 82],
            [114, 52],
            [138, 80],
            [98, 96],
            [126, 94],
            [100, 68],
          ].map(([cx, cy], idx) => (
            <g key={idx}>
              <circle cx={cx} cy={cy} r="6.5" fill={species.fruitColor} />
              <circle cx={(cx ?? 0) - 2} cy={(cy ?? 0) - 2} r="1.8" fill="#ffffff" fillOpacity="0.65" />
            </g>
          ))}
        </g>
      )}

      {stage === "forest" && (
        <g className="dn-tree-sway">
          {/* Warm sun behind grove */}
          <circle cx="176" cy="36" r="14" fill="#fbbf24" fillOpacity="0.45" />
          <circle cx="176" cy="36" r="9" fill="#f59e0b" fillOpacity="0.65" />

          {/* Left companion tree */}
          <path d="M58 148 L58 104" stroke={species.trunkDarkColor} strokeWidth="6" strokeLinecap="round" />
          {isConifer ? (
            <polygon points="58,64 34,112 82,112" fill={species.foliagePrimary} />
          ) : (
            <circle cx="58" cy="92" r="22" fill={species.foliagePrimary} />
          )}
          <circle cx="52" cy="90" r="4" fill={species.fruitColor} />

          {/* Right companion tree */}
          <path d="M162 148 L162 106" stroke={species.trunkDarkColor} strokeWidth="6" strokeLinecap="round" />
          {isConifer ? (
            <polygon points="162,68 138,114 186,114" fill={species.foliagePrimary} />
          ) : (
            <circle cx="162" cy="94" r="21" fill={species.foliagePrimary} />
          )}
          <circle cx="168" cy="92" r="4" fill={species.fruitColor} />

          {/* Center grand hero tree */}
          <path d="M110 150 L110 78" stroke={species.trunkColor} strokeWidth="12" strokeLinecap="round" />
          {isConifer ? (
            <>
              <polygon points="110,44 64,110 156,110" fill={species.foliagePrimary} />
              <polygon points="110,24 74,82 146,82" fill={species.foliageSecondary} />
              <polygon points="110,12 86,54 134,54" fill={species.foliagePrimary} />
            </>
          ) : (
            <>
              <circle cx="82" cy="78" r="28" fill={species.foliagePrimary} />
              <circle cx="138" cy="78" r="28" fill={species.foliagePrimary} />
              <circle cx="110" cy="48" r="34" fill={species.foliageSecondary} />
              <circle cx="110" cy="82" r="28" fill={species.foliagePrimary} />
            </>
          )}

          {[
            [92, 68],
            [114, 44],
            [132, 74],
            [104, 88],
            [122, 64],
          ].map(([cx, cy], idx) => (
            <circle key={idx} cx={cx} cy={cy} r="5.5" fill={species.fruitColor} />
          ))}
        </g>
      )}
    </svg>
  );
}

/**
 * Interactive 3D Isometric Diorama powered by pure CSS 3D transforms (zero WebGL overhead).
 * Users can drag left/right to inspect the volumetric 3D tree and soil block from any angle!
 */
function Tree3DDiorama({
  stage,
  species,
}: {
  stage: ForestStage;
  species: TreeSpecies;
}) {
  const [yaw, setYaw] = useState(-32);
  const dragStartRef = useRef<{ x: number; yaw: number } | null>(null);

  const trunkHeight =
    stage === "seed"
      ? 0
      : stage === "sprout"
        ? 30
        : stage === "bloom"
          ? 52
          : stage === "fruit"
            ? 64
            : 72;

  const canopySize =
    stage === "seed"
      ? 0
      : stage === "sprout"
        ? 30
        : stage === "bloom"
          ? 64
          : stage === "fruit"
            ? 80
            : 92;

  return (
    <div className="relative flex flex-col items-center">
      <div
        onPointerDown={(e) => {
          dragStartRef.current = { x: e.clientX, yaw };
          (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
        }}
        onPointerMove={(e) => {
          if (!dragStartRef.current) return;
          const dx = e.clientX - dragStartRef.current.x;
          setYaw(dragStartRef.current.yaw + dx * 0.65);
        }}
        onPointerUp={() => {
          dragStartRef.current = null;
        }}
        title="Kéo trái / phải để xoay mô hình cây 3D"
        className="relative flex h-44 w-52 cursor-grab items-center justify-center select-none active:cursor-grabbing"
        style={{ perspective: "680px" }}
      >
        {/* 3D Rotatable Scene */}
        <div
          className="relative h-28 w-28 transition-transform duration-100"
          style={{
            transformStyle: "preserve-3d",
            transform: `translateY(28px) rotateX(58deg) rotateZ(${yaw}deg)`,
          }}
        >
          {/* Floating Ground Shadow */}
          <div
            className="absolute inset-0 rounded-2xl bg-black/20 blur-md"
            style={{ transform: "translateZ(-22px) scale(1.08)" }}
          />

          {/* Isometric Soil Plinth (Top grass + Front/Side 3D earth walls) */}
          <div
            className="absolute inset-0 rounded-xl border border-black/10"
            style={{
              background: `linear-gradient(135deg, ${species.foliageSecondary}55, ${species.foliagePrimary}77)`,
              transform: "translateZ(0px)",
            }}
          />
          <div
            className="absolute inset-x-0 bottom-0 h-5 origin-bottom rounded-b-md"
            style={{
              backgroundColor: species.trunkColor,
              transform: "rotateX(-90deg)",
            }}
          />
          <div
            className="absolute inset-y-0 right-0 w-5 origin-right rounded-r-md"
            style={{
              backgroundColor: species.trunkDarkColor,
              transform: "rotateY(90deg)",
            }}
          />
          <div
            className="absolute inset-x-0 top-0 h-5 origin-top rounded-t-md"
            style={{
              backgroundColor: species.trunkDarkColor,
              transform: "rotateX(90deg)",
            }}
          />
          <div
            className="absolute inset-y-0 left-0 w-5 origin-left rounded-l-md"
            style={{
              backgroundColor: species.trunkColor,
              transform: "rotateY(-90deg)",
            }}
          />

          {/* Seed Stage 3D Pebble */}
          {stage === "seed" && (
            <div
              className="absolute top-1/2 left-1/2 h-7 w-7 -translate-x-1/2 -translate-y-1/2 rounded-full shadow-md"
              style={{
                background: `radial-gradient(circle at 30% 30%, #d4a373, ${species.trunkDarkColor})`,
                transform: "translateZ(8px)",
              }}
            />
          )}

          {/* Volumetric 3D Extruded Trunk (crossed vertical planes) */}
          {trunkHeight > 0 && (
            <>
              <div
                className="absolute top-1/2 left-1/2 origin-bottom rounded-t-full"
                style={{
                  width: stage === "sprout" ? "8px" : "14px",
                  height: `${trunkHeight}px`,
                  backgroundColor: species.trunkColor,
                  transform: `translate(-50%, -100%) rotateX(-90deg)`,
                }}
              />
              <div
                className="absolute top-1/2 left-1/2 origin-bottom rounded-t-full"
                style={{
                  width: stage === "sprout" ? "8px" : "14px",
                  height: `${trunkHeight}px`,
                  backgroundColor: species.trunkDarkColor,
                  transform: `translate(-50%, -100%) rotateZ(90deg) rotateX(-90deg)`,
                }}
              />
            </>
          )}

          {/* Stacked Volumetric 3D Foliage Layers (offset along Z-axis) */}
          {canopySize > 0 && (
            <>
              {[0, 1, 2].map((layerIdx) => {
                const scale = 1 - layerIdx * 0.2;
                const zOffset = trunkHeight - 8 + layerIdx * 16;
                const size = Math.round(canopySize * scale);
                return (
                  <div
                    key={layerIdx}
                    className="absolute top-1/2 left-1/2 -translate-x-1/2 -translate-y-1/2 rounded-full shadow-md"
                    style={{
                      width: `${size}px`,
                      height: `${size}px`,
                      background:
                        layerIdx % 2 === 0
                          ? `radial-gradient(circle at 32% 32%, ${species.foliageSecondary}, ${species.foliagePrimary})`
                          : `radial-gradient(circle at 35% 35%, ${species.foliagePrimary}, ${species.foliageSecondary})`,
                      transform: `translateZ(${zOffset}px)`,
                      border: "1px solid rgba(255,255,255,0.22)",
                    }}
                  />
                );
              })}
            </>
          )}

          {/* 3D Floating Blossoms / Fruits */}
          {(stage === "bloom" || stage === "fruit" || stage === "forest") && (
            <>
              {[
                { x: -18, y: -12, z: trunkHeight + 12 },
                { x: 18, y: -10, z: trunkHeight + 16 },
                { x: 0, y: 18, z: trunkHeight + 10 },
                { x: -12, y: 12, z: trunkHeight + 24 },
                { x: 12, y: 8, z: trunkHeight + 26 },
              ].map((dot, idx) => (
                <div
                  key={idx}
                  className="absolute top-1/2 left-1/2 h-3.5 w-3.5 rounded-full shadow-xs"
                  style={{
                    backgroundColor:
                      stage === "bloom"
                        ? species.blossomColor
                        : species.fruitColor,
                    transform: `translate3d(${dot.x}px, ${dot.y}px, ${dot.z}px)`,
                  }}
                />
              ))}
            </>
          )}

          {/* Forest Stage: Two Side Mini Trees on the 3D Island */}
          {stage === "forest" && (
            <>
              {[
                { x: -34, y: 24 },
                { x: 32, y: -26 },
              ].map((pos, idx) => (
                <div
                  key={idx}
                  className="absolute top-1/2 left-1/2 h-9 w-9 -translate-x-1/2 -translate-y-1/2 rounded-full shadow-md"
                  style={{
                    background: `radial-gradient(circle at 30% 30%, ${species.foliageSecondary}, ${species.foliagePrimary})`,
                    transform: `translate3d(${pos.x}px, ${pos.y}px, 24px)`,
                  }}
                />
              ))}
            </>
          )}
        </div>
      </div>

      <button
        type="button"
        onClick={() => setYaw((prev) => prev + 45)}
        className="mt-0.5 inline-flex items-center gap-1 rounded-full bg-[var(--bg-surface)] px-2.5 py-0.5 text-[10px] font-semibold text-[var(--text-secondary)] shadow-xs hover:text-[var(--accent-primary)]"
      >
        <RotateCw className="h-3 w-3" />
        Kéo hoặc nhấn để xoay 3D
      </button>
    </div>
  );
}

export function TreeArtwork({
  stage,
  species,
  renderMode,
  isWatering,
  growthPulseKey,
}: TreeArtworkProps) {
  return (
    <div className="relative flex items-center justify-center">
      {/* Growth pop animation wrapper */}
      <div
        key={growthPulseKey}
        className={growthPulseKey > 0 ? "dn-tree-grow-pop" : undefined}
      >
        {renderMode === "3d" ? (
          <Tree3DDiorama stage={stage} species={species} />
        ) : (
          <Tree2DSvg stage={stage} species={species} />
        )}
      </div>

      {/* Animated Watering Droplets & Soil Ripple Overlay */}
      {isWatering && (
        <div
          aria-hidden="true"
          className="pointer-events-none absolute inset-0 overflow-hidden"
        >
          {[22, 38, 52, 66, 78].map((leftPct, idx) => (
            <span
              key={leftPct}
              className="dn-water-drop absolute top-1 h-4 w-2.5 rounded-full bg-sky-400/90 shadow-xs"
              style={{
                left: `${leftPct}%`,
                animationDelay: `${idx * 110}ms`,
              }}
            />
          ))}
          <span className="dn-water-ripple absolute bottom-4 left-1/2 h-8 w-28 -translate-x-1/2 rounded-full border-2 border-sky-400/75" />
          <span className="absolute top-2 right-2 rounded-full bg-sky-500 px-2.5 py-0.5 text-[11px] font-bold text-white shadow-sm">
            💧 -10% thời gian lớn!
          </span>
        </div>
      )}
    </div>
  );
}

export function MiniTreeBadge({
  stage,
  species,
  hasActivity,
}: {
  stage: ForestStage;
  species: TreeSpecies;
  hasActivity: boolean;
}) {
  if (!hasActivity) {
    return (
      <div className="flex h-12 w-12 items-center justify-center">
        <div className="h-2.5 w-8 rounded-full bg-[var(--border-subtle)]/70" />
      </div>
    );
  }
  return <Tree2DSvg stage={stage} species={species} compact />;
}
