import test from "node:test";
import assert from "node:assert/strict";

import {
  addLabeledFloatSum,
  compareAscii,
  compareStatLabels,
  incrementLabeledCounts,
  sortStatLabels,
} from "./derivationUtils.ts";

test("compareAscii matches Rust byte/ASCII lexicographic ordering", () => {
  // In ASCII: 'Z' (90) < '_' (95) < 'a' (97), whereas localeCompare orders '_' before 'Z' or 'a' differently.
  assert.ok(compareAscii("Z", "_") < 0);
  assert.ok(compareAscii("_", "a") < 0);
  assert.ok(compareAscii("a_b", "aa") < 0);
  assert.equal(compareAscii("same", "same"), 0);
});

test("sortStatLabels and labeled containers maintain deterministic ASCII entry order", () => {
  const sorted = sortStatLabels([
    { key: "possession", value: "retained" },
    { key: "action", value: "shot" },
    { key: "action", value: "aerial" },
  ]);
  assert.deepEqual(sorted, [
    { key: "action", value: "aerial" },
    { key: "action", value: "shot" },
    { key: "possession", value: "retained" },
  ]);

  const counts = { entries: [] };
  incrementLabeledCounts(counts, [
    { key: "k", value: "a_b" },
    { key: "a", value: "z" },
  ]);
  incrementLabeledCounts(counts, [
    { key: "k", value: "aa" },
    { key: "a", value: "z" },
  ]);
  incrementLabeledCounts(counts, [
    { key: "a", value: "z" },
    { key: "k", value: "a_b" },
  ]);

  assert.equal(counts.entries.length, 2);
  assert.deepEqual(counts.entries[0], {
    labels: [
      { key: "a", value: "z" },
      { key: "k", value: "a_b" },
    ],
    count: 2,
  });
  assert.deepEqual(counts.entries[1], {
    labels: [
      { key: "a", value: "z" },
      { key: "k", value: "aa" },
    ],
    count: 1,
  });
  assert.ok(compareStatLabels(counts.entries[0]!.labels, counts.entries[1]!.labels) < 0);

  const sums = { entries: [] };
  addLabeledFloatSum(sums, [{ key: "band", value: "b" }], 0.25);
  addLabeledFloatSum(sums, [{ key: "band", value: "a" }], 0.5);
  addLabeledFloatSum(sums, [{ key: "band", value: "b" }], 0.75);
  assert.deepEqual(sums.entries, [
    { labels: [{ key: "band", value: "a" }], value: 0.5 },
    { labels: [{ key: "band", value: "b" }], value: 1 },
  ]);
});
