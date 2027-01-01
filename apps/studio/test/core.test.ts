import { readFileSync } from "node:fs";
import { expect, test } from "vitest";
import { loadCore, today } from "../src/core.ts";

const core = await loadCore(readFileSync(new URL("../src/wasm/gm_wasm_bg.wasm", import.meta.url)));

test("every topic of every path has a picture that the stage accepts", () => {
  expect(core.paths.map((path) => path.id)).toEqual(["reciprocity", "colours", "riemann"]);
  for (const topic of core.paths.flatMap((path) => path.topic)) {
    const { scene, parameters } = core.show(topic.lesson, {});
    expect(scene.steps.length, topic.id).toBeGreaterThan(1);
    for (const parameter of parameters) {
      const moved = core.show(topic.lesson, { [parameter.id]: parameter.max });
      // The place in the lesson stays the same while a slider moves.
      expect(moved.scene.duration).toBe(scene.duration);
      expect(moved.parameters.find((other) => other.id === parameter.id)?.value).toBe(parameter.max);
    }
  }
});

test("numbers that a lesson does not allow are refused", () => {
  expect(() => core.show("euclid-squares", { a: 1_000 })).toThrow(/must be from/);
  expect(() => core.show("nothing", {})).toThrow(/no lesson/);
});

test("an answer opens the next topic", () => {
  expect(core.plan("{}").next["reciprocity"]).toBe("gcd");
  const plan = core.plan(core.answer("{}", "gcd", "good"));
  expect(plan).toMatchObject({ due: [], learned: ["gcd"] });
  expect(plan.next["reciprocity"]).toBe("clock");
});

test("days change at the learner's midnight", () => {
  expect(today(new Date(2027, 0, 2, 0, 1)) - today(new Date(2027, 0, 1, 23, 59))).toBe(1);
});
