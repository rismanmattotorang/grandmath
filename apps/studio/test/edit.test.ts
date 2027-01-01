import { readFileSync } from "node:fs";
import { loadScene, type Scene } from "@grandmath/stage";
import { expect, test } from "vitest";
import * as edit from "../src/edit.ts";

const euclid = loadScene(readFileSync(new URL("../../../spec/examples/euclid-gcd.scene.json", import.meta.url), "utf8"));
const valid = (scene: Scene) => expect(edit.checked(scene)).toHaveProperty("scene");

test("an edited scene claims nothing (section 8.3)", () => {
  const claimed: Scene = { ...euclid, source: { ...euclid.source, status: "kernel-checked", declaration: "Nat.gcd", axioms: [] } };
  expect(edit.byHand(claimed).source).toMatchObject({ origin: "hand", status: "illustration", declaration: "Nat.gcd" });
  expect(edit.byHand(claimed).source.axioms).toBeUndefined();
});

test("a scene is made from nothing", () => {
  const rect = edit.addNode(edit.EMPTY, "rect");
  const circle = edit.addNode(rect.scene, "circle");
  const text = edit.addNode(circle.scene, "text");
  const arrow = edit.connect(text.scene, rect.id, circle.id);
  expect(arrow?.id).toBe("arrow-1");
  const scene = arrow?.scene ?? edit.EMPTY;
  valid(scene);
  expect(edit.connect(scene, rect.id, circle.id), "the same arrow twice").toBeUndefined();
  expect(edit.connect(scene, rect.id, text.id), "text has no edge").toBeUndefined();
  const less = edit.removeNode(scene, rect.id);
  expect(less.nodes.map((node) => node.id)).toEqual(["circle-1", "text-1"]);
  valid(less);
});

test("a value is changed for good, or at a moment once it moves", () => {
  const { scene, id } = edit.addNode(edit.EMPTY, "rect");
  const wide = edit.setValue(scene, id, "w", 0, 200_000.4);
  expect(edit.valueOf(wide, id, "w", 3000)).toBe(200_000);
  const start = edit.addKey(wide, id, "w", 0, 200_000);
  const moving = edit.setValue(start, id, "w", 2000, 400_000);
  expect([0, 1000, 2000, 5000].map((tick) => edit.valueOf(moving, id, "w", tick))).toEqual([200_000, 300_000, 400_000, 400_000]);
  valid(moving);
  const one = edit.removeKey(moving, id, "w", 0);
  const none = edit.removeKey(one, id, "w", 2000);
  expect(none.tracks).toEqual([]);
  expect(edit.valueOf(none, id, "w", 0)).toBe(400_000);
});

test("a node follows the pointer inside a turned and scaled parent", () => {
  const nodes: Scene["nodes"] = [
    { id: "group", kind: "group", x: 100_000, y: 100_000, rotate: 90_000, scale: 2000 },
    { id: "child", kind: "rect", parent: "group", x: 0, y: 0, w: 1000, h: 1000 },
  ];
  const moved = edit.moveNode({ ...edit.EMPTY, nodes }, "child", 0, [0, 20_000]);
  // Down on the canvas is to the right for a parent that is turned by a quarter.
  expect([edit.valueOf(moved, "child", "x", 0), edit.valueOf(moved, "child", "y", 0)]).toEqual([10_000, 0]);
});

test("steps and the end stay in order", () => {
  const more = edit.addStep(edit.EMPTY, 3000);
  expect(more?.steps.map((step) => step.t)).toEqual([0, 3000]);
  expect(edit.addStep(edit.EMPTY, 20)).toBeUndefined();
  const named = edit.changeStep(more ?? edit.EMPTY, 1, { title: "Next", say: "" });
  expect(named.steps[1]).toEqual({ t: 3000, title: "Next" });
  const short = edit.setDuration(euclid, 2500);
  valid(short);
  expect(short.steps.every((step) => step.t < 2500)).toBe(true);
  expect(edit.removeStep(edit.EMPTY, 0)).toBe(edit.EMPTY);
});

test("what breaks the format is refused with a reason", () => {
  const nameless = edit.changeStep(euclid, 0, { title: "" });
  expect(edit.checked(nameless)).toEqual({ problem: "A title cannot be empty." });
  const { scene, id } = edit.addNode(edit.EMPTY, "rect");
  const thin = edit.checked(edit.setValue(scene, id, "w", 0, -1));
  expect("problem" in thin && thin.problem).toMatch(/not possible: nodes\[0\]\.w/);
});

test("undo and redo go back and forth", () => {
  const start: edit.History = { now: edit.EMPTY, before: [], after: [] };
  const once = edit.change(start, edit.addNode(edit.EMPTY, "rect").scene);
  expect(edit.undo(once).now).toBe(edit.EMPTY);
  expect(edit.redo(edit.undo(once)).now).toBe(once.now);
  expect(edit.undo(start)).toBe(start);
});
