import { expect, test } from "vitest";
import { proseParts } from "../src/formula.ts";

test("formulas stand between two dollars", () => {
  expect(proseParts("If $a$ and $b$.")).toEqual([{ words: "If " }, { tex: "a" }, { words: " and " }, { tex: "b" }, { words: "." }]);
  expect(proseParts("It costs $5.")).toEqual([{ words: "It costs $5." }]);
  expect(proseParts("Empty $$ here")).toEqual([{ words: "Empty $$ here" }]);
});
