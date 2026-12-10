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

const remoteIdKeyCache = new WeakMap<object, string>();

export function remoteIdKey(playerId: unknown): string {
  if (!playerId || typeof playerId !== "object") {
    return String(playerId);
  }
  const cached = remoteIdKeyCache.get(playerId);
  if (cached !== undefined) {
    return cached;
  }
  const record = playerId as Record<string, unknown>;
  let key = "Unknown:unknown";
  for (const kind in record) {
    if (Object.prototype.hasOwnProperty.call(record, kind)) {
      const value = record[kind];
      key = `${kind}:${typeof value === "string" ? value : JSON.stringify(value)}`;
      break;
    }
  }
  remoteIdKeyCache.set(playerId, key);
  return key;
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

function areStatLabelsSorted(labels: readonly StatLabel[]): boolean {
  for (let index = 1; index < labels.length; index += 1) {
    if (compareStatLabel(labels[index - 1]!, labels[index]!) > 0) {
      return false;
    }
  }
  return true;
}

export function sortStatLabels(labels: readonly StatLabel[]): StatLabel[] {
  const copy = new Array<StatLabel>(labels.length);
  for (let index = 0; index < labels.length; index += 1) {
    const label = labels[index]!;
    copy[index] = { key: label.key, value: label.value };
  }
  if (!areStatLabelsSorted(copy)) {
    copy.sort(compareStatLabel);
  }
  return copy;
}

export function statLabelsEqual(left: readonly StatLabel[], right: readonly StatLabel[]): boolean {
  const length = left.length;
  if (length !== right.length) {
    return false;
  }
  for (let index = 0; index < length; index += 1) {
    const leftLabel = left[index]!;
    const rightLabel = right[index]!;
    if (leftLabel.key !== rightLabel.key || leftLabel.value !== rightLabel.value) {
      return false;
    }
  }
  return true;
}

export function incrementLabeledCounts(
  counts: LabeledCounts,
  rawLabels: readonly StatLabel[],
): void {
  const labels = areStatLabelsSorted(rawLabels) ? rawLabels : sortStatLabels(rawLabels);
  const entries = counts.entries;
  for (let index = 0; index < entries.length; index += 1) {
    const existing = entries[index]!;
    if (statLabelsEqual(existing.labels, labels)) {
      existing.count += 1;
      return;
    }
  }
  entries.push({ labels: sortStatLabels(labels), count: 1 });
  entries.sort((left, right) => compareStatLabels(left.labels, right.labels));
}

export function cloneLabeledCounts(counts: LabeledCounts): LabeledCounts {
  const source = counts.entries;
  const entries = new Array(source.length);
  for (let index = 0; index < source.length; index += 1) {
    const entry = source[index]!;
    entries[index] = {
      labels: entry.labels,
      count: entry.count,
    };
  }
  return { entries };
}

export function addLabeledFloatSum(
  sums: LabeledFloatSums,
  rawLabels: readonly StatLabel[],
  value: number,
): void {
  const labels = areStatLabelsSorted(rawLabels) ? rawLabels : sortStatLabels(rawLabels);
  const entries = sums.entries;
  for (let index = 0; index < entries.length; index += 1) {
    const existing = entries[index]!;
    if (statLabelsEqual(existing.labels, labels)) {
      existing.value = addF32(existing.value, value);
      return;
    }
  }
  entries.push({ labels: sortStatLabels(labels), value: f32(value) });
  entries.sort((left, right) => compareStatLabels(left.labels, right.labels));
}

export function cloneLabeledFloatSums(sums: LabeledFloatSums): LabeledFloatSums {
  const source = sums.entries;
  const entries = new Array(source.length);
  for (let index = 0; index < source.length; index += 1) {
    const entry = source[index]!;
    entries[index] = {
      labels: entry.labels,
      value: entry.value,
    };
  }
  return { entries };
}
