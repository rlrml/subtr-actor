import type { LabeledCounts } from "./generated/LabeledCounts.ts";
import type { LabeledFloatSums } from "./generated/LabeledFloatSums.ts";
import type { StatLabel } from "./generated/StatLabel.ts";

export function f32(value: number): number {
  return Math.fround(value);
}

export function addF32(left: number, right: number): number {
  return f32(f32(left) + f32(right));
}

export function subF32(left: number, right: number): number {
  return f32(f32(left) - f32(right));
}

export function mulF32(left: number, right: number): number {
  return f32(f32(left) * f32(right));
}

export function remoteIdKey(playerId: unknown): string {
  if (!playerId || typeof playerId !== "object") {
    return String(playerId);
  }
  const [kind, value] = Object.entries(playerId as Record<string, unknown>)[0] ?? [
    "Unknown",
    "unknown",
  ];
  return `${kind}:${typeof value === "string" ? value : JSON.stringify(value)}`;
}

/** Deterministic code-unit (ASCII lexicographic) comparator matching Rust's `str::cmp`. */
export function compareAscii(left: string, right: string): number {
  return left < right ? -1 : left > right ? 1 : 0;
}

export function compareStatLabel(left: StatLabel, right: StatLabel): number {
  return compareAscii(left.key, right.key) || compareAscii(left.value, right.value);
}

export function compareStatLabels(left: readonly StatLabel[], right: readonly StatLabel[]): number {
  const length = Math.min(left.length, right.length);
  for (let index = 0; index < length; index += 1) {
    const diff = compareStatLabel(left[index]!, right[index]!);
    if (diff !== 0) {
      return diff;
    }
  }
  return left.length - right.length;
}

export function sortStatLabels(labels: readonly StatLabel[]): StatLabel[] {
  return labels.map((label) => ({ ...label })).sort(compareStatLabel);
}

export function statLabelsEqual(left: readonly StatLabel[], right: readonly StatLabel[]): boolean {
  return (
    left.length === right.length &&
    left.every(
      (label, index) => label.key === right[index]?.key && label.value === right[index]?.value,
    )
  );
}

export function incrementLabeledCounts(
  counts: LabeledCounts,
  rawLabels: readonly StatLabel[],
): void {
  const labels = sortStatLabels(rawLabels);
  const existing = counts.entries.find((entry) => statLabelsEqual(entry.labels, labels));
  if (existing) {
    existing.count += 1;
  } else {
    counts.entries.push({ labels, count: 1 });
    counts.entries.sort((left, right) => compareStatLabels(left.labels, right.labels));
  }
}

export function cloneLabeledCounts(counts: LabeledCounts): LabeledCounts {
  return {
    entries: counts.entries.map((entry) => ({
      labels: entry.labels.map((label) => ({ ...label })),
      count: entry.count,
    })),
  };
}

export function addLabeledFloatSum(
  sums: LabeledFloatSums,
  rawLabels: readonly StatLabel[],
  value: number,
): void {
  const labels = sortStatLabels(rawLabels);
  const existing = sums.entries.find((entry) => statLabelsEqual(entry.labels, labels));
  if (existing) {
    existing.value = addF32(existing.value, value);
  } else {
    sums.entries.push({ labels, value: f32(value) });
    sums.entries.sort((left, right) => compareStatLabels(left.labels, right.labels));
  }
}

export function cloneLabeledFloatSums(sums: LabeledFloatSums): LabeledFloatSums {
  return {
    entries: sums.entries.map((entry) => ({
      labels: entry.labels.map((label) => ({ ...label })),
      value: entry.value,
    })),
  };
}
