import type { ForestStage } from "@/repository/api-client";

export type GrowthCycle = "day" | "week" | "month";
export type TreeRenderMode = "2d" | "3d";
export type TreeSpeciesId =
  | "apple"
  | "sakura"
  | "bamboo_pine"
  | "citrus"
  | "ginkgo";

export interface TreeSpecies {
  id: TreeSpeciesId;
  name: string;
  tagline: string;
  trunkColor: string;
  trunkDarkColor: string;
  foliagePrimary: string;
  foliageSecondary: string;
  blossomColor: string;
  fruitColor: string;
  swatchColor: string;
}

export const TREE_SPECIES: readonly TreeSpecies[] = [
  {
    id: "apple",
    name: "Cây Táo",
    tagline: "Tán xanh mướt, hoa trắng và táo đỏ mọng",
    trunkColor: "#7c4f2b",
    trunkDarkColor: "#58351a",
    foliagePrimary: "#2f855a",
    foliageSecondary: "#48bb78",
    blossomColor: "#fff5f5",
    fruitColor: "#e53e3e",
    swatchColor: "#e53e3e",
  },
  {
    id: "sakura",
    name: "Cây Anh Đào",
    tagline: "Hoa anh đào hồng phấn dịu mắt nở rộ",
    trunkColor: "#5d4037",
    trunkDarkColor: "#3e2723",
    foliagePrimary: "#f48fb1",
    foliageSecondary: "#f8bbd0",
    blossomColor: "#fce4ec",
    fruitColor: "#ec407a",
    swatchColor: "#f06292",
  },
  {
    id: "bamboo_pine",
    name: "Thông & Tre Xanh",
    tagline: "Dáng thông tầng bền bỉ mang tinh thần Daynook",
    trunkColor: "#6d4c41",
    trunkDarkColor: "#4e342e",
    foliagePrimary: "#2f6f4e",
    foliageSecondary: "#529471",
    blossomColor: "#d9f99d",
    fruitColor: "#a16207",
    swatchColor: "#2f6f4e",
  },
  {
    id: "citrus",
    name: "Cây Cam Nắng",
    tagline: "Trái cam vàng rực mang năng lượng tích cực",
    trunkColor: "#795548",
    trunkDarkColor: "#4e342e",
    foliagePrimary: "#388e3c",
    foliageSecondary: "#66bb6a",
    blossomColor: "#ffffff",
    fruitColor: "#fb8c00",
    swatchColor: "#fb8c00",
  },
  {
    id: "ginkgo",
    name: "Cây Bạch Quả",
    tagline: "Tán lá vàng óng ánh như khu vườn mùa thu",
    trunkColor: "#6d5843",
    trunkDarkColor: "#4b3b2c",
    foliagePrimary: "#d97706",
    foliageSecondary: "#fbbf24",
    blossomColor: "#fef3c7",
    fruitColor: "#b45309",
    swatchColor: "#eab308",
  },
] as const;

export const DEFAULT_SPECIES: TreeSpecies = TREE_SPECIES[0] as TreeSpecies;

export function getTreeSpecies(id: string): TreeSpecies {
  return TREE_SPECIES.find((s) => s.id === id) ?? DEFAULT_SPECIES;
}

export const GROWTH_CYCLES: readonly {
  id: GrowthCycle;
  label: string;
  subtitle: string;
}[] = [
  { id: "day", label: "Theo ngày", subtitle: "Mỗi ngày gieo 1 cây mới" },
  { id: "week", label: "Theo tuần", subtitle: "Tích lũy 7 ngày gần nhất" },
  { id: "month", label: "Theo tháng", subtitle: "Tích lũy 30 ngày gần nhất" },
] as const;

/**
 * Base minute thresholds for [seed, sprout, bloom, fruit, forest] per growth cycle.
 */
export const BASE_CYCLE_THRESHOLDS: Record<
  GrowthCycle,
  readonly [number, number, number, number, number]
> = {
  day: [0, 25, 60, 120, 240],
  week: [0, 90, 210, 420, 720],
  month: [0, 300, 720, 1500, 2700],
};

export const STAGE_ORDER: readonly ForestStage[] = [
  "seed",
  "sprout",
  "bloom",
  "fruit",
  "forest",
] as const;

export const STAGE_NAMES: Record<ForestStage, string> = {
  seed: "Hạt giống",
  sprout: "Nảy mầm",
  bloom: "Ra hoa",
  fruit: "Kết trái",
  forest: "Khu rừng",
};

/** Each watering reduces required growth time by 10%, capped at 30% (3 waterings per cycle). */
export const WATERING_REDUCTION_STEP_PCT = 10;
export const MAX_WATERING_COUNT = 3;
export const MAX_WATERING_REDUCTION_PCT =
  WATERING_REDUCTION_STEP_PCT * MAX_WATERING_COUNT;
export const FREE_STARTER_DROPS_PER_CYCLE = 3;

export function computeWateringReductionPct(wateringCount: number): number {
  const safe = Math.max(0, Math.min(MAX_WATERING_COUNT, Math.floor(wateringCount)));
  return safe * WATERING_REDUCTION_STEP_PCT;
}

export function computeAvailableWaterDrops(
  cycleMinutes: number,
  usedCount: number
): number {
  const earned = Math.floor(Math.max(0, cycleMinutes) / 25);
  const total = FREE_STARTER_DROPS_PER_CYCLE + earned;
  return Math.max(0, total - Math.max(0, Math.floor(usedCount)));
}

export function getEffectiveThresholds(
  cycle: GrowthCycle,
  wateringCount: number
): [number, number, number, number, number] {
  const base = BASE_CYCLE_THRESHOLDS[cycle];
  const reductionPct = computeWateringReductionPct(wateringCount);
  const factor = (100 - reductionPct) / 100;
  return [
    0,
    Math.max(1, Math.ceil(base[1] * factor)),
    Math.max(2, Math.ceil(base[2] * factor)),
    Math.max(3, Math.ceil(base[3] * factor)),
    Math.max(4, Math.ceil(base[4] * factor)),
  ];
}

export interface EvaluatedForestGrowth {
  cycle: GrowthCycle;
  rawMinutes: number;
  stage: ForestStage;
  stageIndex: number;
  stageName: string;
  wateringCount: number;
  reductionPct: number;
  effectiveThresholds: [number, number, number, number, number];
  nextStageName: string | null;
  nextThresholdMinutes: number | null;
  remainingMinutes: number | null;
  progressPct: number;
}

export function evaluateForestGrowth(
  rawMinutes: number,
  cycle: GrowthCycle,
  wateringCount: number
): EvaluatedForestGrowth {
  const safeMinutes = Math.max(0, Math.floor(rawMinutes));
  const safeWaterings = Math.max(
    0,
    Math.min(MAX_WATERING_COUNT, Math.floor(wateringCount))
  );
  const thresholds = getEffectiveThresholds(cycle, safeWaterings);
  const reductionPct = computeWateringReductionPct(safeWaterings);

  let stageIndex = 0;
  for (let i = thresholds.length - 1; i >= 0; i -= 1) {
    if (safeMinutes >= (thresholds[i] ?? 0)) {
      stageIndex = i;
      break;
    }
  }

  const stage = STAGE_ORDER[stageIndex] ?? "seed";
  const stageName = STAGE_NAMES[stage];
  const nextStage =
    stageIndex + 1 < STAGE_ORDER.length ? STAGE_ORDER[stageIndex + 1] : null;
  const nextThresholdMinutes =
    stageIndex + 1 < thresholds.length ? (thresholds[stageIndex + 1] ?? null) : null;
  const currentMin = thresholds[stageIndex] ?? 0;

  if (!nextStage || nextThresholdMinutes === null) {
    return {
      cycle,
      rawMinutes: safeMinutes,
      stage,
      stageIndex,
      stageName,
      wateringCount: safeWaterings,
      reductionPct,
      effectiveThresholds: thresholds,
      nextStageName: null,
      nextThresholdMinutes: null,
      remainingMinutes: null,
      progressPct: 100,
    };
  }

  const span = Math.max(1, nextThresholdMinutes - currentMin);
  const progressed = Math.max(0, safeMinutes - currentMin);
  const progressPct = Math.min(100, Math.round((progressed / span) * 100));
  const remainingMinutes = Math.max(0, nextThresholdMinutes - safeMinutes);

  return {
    cycle,
    rawMinutes: safeMinutes,
    stage,
    stageIndex,
    stageName,
    wateringCount: safeWaterings,
    reductionPct,
    effectiveThresholds: thresholds,
    nextStageName: STAGE_NAMES[nextStage],
    nextThresholdMinutes,
    remainingMinutes,
    progressPct,
  };
}

export function getCycleStorageKey(cycle: GrowthCycle, todayIso: string): string {
  if (cycle === "day") {
    return `day:${todayIso}`;
  }
  if (cycle === "month") {
    return `month:${todayIso.slice(0, 7)}`;
  }
  // ISO week bucket starting Monday
  const [y, m, d] = todayIso.split("-").map(Number);
  const dt = new Date(Date.UTC(y ?? 2026, (m ?? 1) - 1, d ?? 1));
  const jsDay = dt.getUTCDay();
  const diffToMon = jsDay === 0 ? -6 : 1 - jsDay;
  dt.setUTCDate(dt.getUTCDate() + diffToMon);
  const monIso = `${dt.getUTCFullYear()}-${String(dt.getUTCMonth() + 1).padStart(2, "0")}-${String(dt.getUTCDate()).padStart(2, "0")}`;
  return `week:${monIso}`;
}
