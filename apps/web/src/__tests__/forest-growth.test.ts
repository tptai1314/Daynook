import { describe, expect, it } from "vitest";

import {
  computeAvailableWaterDrops,
  computeWateringReductionPct,
  evaluateForestGrowth,
  getCycleStorageKey,
  getTreeSpecies,
  TREE_SPECIES,
} from "@/domain/forest";

describe("Forest growth cycles, watering boost, and tree species", () => {
  it("provides 5 distinct tree species including Apple and Sakura", () => {
    expect(TREE_SPECIES).toHaveLength(5);
    expect(getTreeSpecies("apple").name).toBe("Cây Táo");
    expect(getTreeSpecies("sakura").name).toBe("Cây Anh Đào");
    expect(getTreeSpecies("unknown").id).toBe("apple");
  });

  it("reduces growth time thresholds by 10% per watering up to 30% cap", () => {
    expect(computeWateringReductionPct(0)).toBe(0);
    expect(computeWateringReductionPct(1)).toBe(10);
    expect(computeWateringReductionPct(2)).toBe(20);
    expect(computeWateringReductionPct(3)).toBe(30);
    expect(computeWateringReductionPct(9)).toBe(30);

    // Day cycle with 20 minutes: Seed without watering (needs 25m), Sprout after 2 waterings (-20% => 20m)!
    const dry = evaluateForestGrowth(20, "day", 0);
    expect(dry.stage).toBe("seed");
    expect(dry.remainingMinutes).toBe(5);

    const wateredTwice = evaluateForestGrowth(20, "day", 2);
    expect(wateredTwice.reductionPct).toBe(20);
    expect(wateredTwice.effectiveThresholds[1]).toBe(20);
    expect(wateredTwice.stage).toBe("sprout");
  });

  it("evaluates day, week, and month growth cycles accurately", () => {
    const weekMid = evaluateForestGrowth(420, "week", 0);
    expect(weekMid.stage).toBe("fruit");
    expect(weekMid.nextStageName).toBe("Khu rừng");

    const monthBloom = evaluateForestGrowth(750, "month", 0);
    expect(monthBloom.stage).toBe("bloom");

    // 3 starter drops + 1 drop per 25 focused minutes
    expect(computeAvailableWaterDrops(0, 0)).toBe(3);
    expect(computeAvailableWaterDrops(50, 2)).toBe(3);
    expect(computeAvailableWaterDrops(0, 5)).toBe(0);

    expect(getCycleStorageKey("day", "2026-12-28")).toBe("day:2026-12-28");
    expect(getCycleStorageKey("week", "2026-12-28")).toBe("week:2026-12-28");
    expect(getCycleStorageKey("month", "2026-12-28")).toBe("month:2026-12");
  });
});
