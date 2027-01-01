import { readFileSync } from "node:fs";
import { expect, test } from "vitest";
import { frameAt, prepare } from "../src/frame.ts";
import { endOfStep, stepBack, stepForward, waitsOf } from "../src/playhead.ts";
import { readHostMessage } from "../src/messages.ts";
import { loadScene, readScene } from "../src/scene.ts";
import { pieces } from "../src/words.ts";

const none = () => ({ width: 0, height: 0 });
const euclid = loadScene(readFileSync(new URL("../../../spec/examples/euclid-gcd.scene.json", import.meta.url), "utf8"));
const made = (nodes: object[], tracks: object[] = []) =>
  prepare(
    readScene({
      format: "grandmath.scene", version: 1, id: "test", title: "Test", canvas: { w: 1000, h: 1000 }, duration: 100,
      source: { origin: "hand", status: "illustration" }, nodes, tracks, steps: [{ t: 0, title: "Start" }],
    }),
  );

test("a child moves and fades with a parent that comes later", () => {
  const drawing = made(
    [
      { id: "child", kind: "rect", parent: "group", x: 10, w: 5, h: 5, opacity: 500, fill: "teal" },
      { id: "group", kind: "group", scale: 2000 },
    ],
    [
      { node: "group", prop: "x", keys: [{ t: 0, v: 0, ease: "linear" }, { t: 100, v: 100 }] },
      { node: "group", prop: "opacity", keys: [{ t: 0, v: 500 }] },
    ],
  );
  const [child] = frameAt(drawing, 50, none);
  expect(child).toMatchObject({ opacity: 0.25, place: { a: 2, d: 2, e: 70, f: 0 } });
});

test("an arrow joins the edges of two shapes", () => {
  const drawing = made([
    { id: "a", kind: "circle", r: 10000 },
    { id: "b", kind: "circle", x: 100000, r: 10000 },
    { id: "to", kind: "arrow", from: "a", to: "b" },
  ]);
  const ends = frameAt(drawing, 0, none).at(-1)?.ends;
  expect(ends?.[0][0]).toBeCloseTo(10_000, 0);
  expect(ends?.[1][0]).toBeCloseTo(90_000, 0);
});

test("euclid appears piece by piece, and going back shows the same frame", () => {
  const drawing = prepare(euclid);
  const first = frameAt(drawing, 7450, none);
  frameAt(drawing, 11_000, none);
  expect(frameAt(drawing, 7450, none)).toEqual(first);
  expect(frameAt(drawing, 11_000, none)).toHaveLength(7);
});

test("playback waits at questions and steps by chapters", () => {
  expect(waitsOf(euclid)).toEqual([1999]);
  expect(endOfStep(euclid, 2500)).toBe(4999);
  expect([stepBack(euclid, 2100), stepBack(euclid, 3000), stepForward(euclid, 9600)]).toEqual([0, 2000, 11_000]);
});

test("colours Lean as the native stage does", () => {
  const found = pieces("/- a /- b -/\n c -/ theorem add' (n : Nat) -- why", "lean").flat();
  expect(found.filter(({ text }) => text.trim()).map(({ text, role }) => [text.trim(), role])).toEqual([
    ["/- a /- b -/", "muted"], ["c -/", "muted"], ["theorem", "rust"], ["add' (n :", "ink"], ["Nat", "teal"], [")", "ink"], ["-- why", "muted"],
  ]);
  expect(pieces(String.raw`let a = "fn \" // b"; x`, "rust").flat()[2]).toEqual({ text: String.raw`"fn \" // b"`, role: "teal" });
});

test("a message of an unknown type is ignored", () => {
  expect(readHostMessage({ type: "run", code: "alert(1)" })).toBeUndefined();
  expect(readHostMessage({ type: "seek", tick: 5 })).toEqual({ type: "seek", tick: 5 });
});
