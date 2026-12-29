import test from "node:test";
import assert from "node:assert/strict";
import { allSelection, emptySelection, isSelected, selectionTotals, toggleSelection } from "../src/features/storage/cleanup-selection.ts";

test("file and folder IDs remain independent in a mixed selection", () => {
  let files = toggleSelection(emptySelection(), 1, 25);
  let folders = toggleSelection(emptySelection(), 1, 100);
  assert.equal(isSelected(files, 1), true);
  assert.equal(isSelected(folders, 1), true);
  folders = toggleSelection(folders, 1, 100);
  assert.equal(isSelected(files, 1), true);
  assert.equal(isSelected(folders, 1), false);
  assert.equal(selectionTotals(files, 2, 30).count, 1);
});

test("mixed select-all preserves separate file and folder exclusions", () => {
  const files = toggleSelection(allSelection(), 7, 10);
  const folders = toggleSelection(allSelection(), 7, 0);
  assert.equal(selectionTotals(files, 300, 500).count, 299);
  assert.equal(selectionTotals(folders, 40, 0).count, 39);
  assert.equal(isSelected(files, 8), true);
  assert.equal(isSelected(folders, 8), true);
});
