import { expect, it } from "vitest";

import { treeRows } from "./tree";

it("zeigt Ordner vor Dateien und lässt zugeklappte Inhalte weg", () => {
  const files = ["b.chip", "teile/oder.chip", "teile/tief/x.chip", "a10.chip", "a2.chip"];
  const folders = ["teile", "teile/tief", "leer"];
  expect(treeRows(files, folders, []).map((row) => row.path)).toEqual([
    "leer",
    "teile",
    "teile/tief",
    "teile/tief/x.chip",
    "teile/oder.chip",
    "a2.chip",
    "a10.chip",
    "b.chip",
  ]);
  expect(treeRows(files, folders, ["teile"]).map((row) => row.depth)).toEqual([0, 0, 0, 0, 0]);
});
