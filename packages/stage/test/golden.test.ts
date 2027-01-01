// The evaluator prints the same bytes as `spec/check_scene.py` (`GM-SCENE-1`).
import { readdirSync, readFileSync } from "node:fs";
import { describe, expect, test } from "vitest";
import { evaluationLine } from "../src/evaluate.ts";
import { loadScene } from "../src/scene.ts";

const examples = new URL("../../../spec/examples/", import.meta.url);
const read = (name: string) => readFileSync(new URL(name, examples), "utf8");

describe("golden files", () => {
  const names = readdirSync(examples).filter((name) => name.endsWith(".golden.txt"));
  test("there are some", () => expect(names.length).toBeGreaterThan(3));
  test.each(names)("%s", (name) => {
    const scene = loadScene(read(name.replace(".golden.txt", ".scene.json")));
    const [head, ...lines] = read(name).trimEnd().split("\n");
    expect(`ok: ${scene.id} nodes=${scene.nodes.length} tracks=${scene.tracks.length} steps=${scene.steps.length}`).toBe(head);
    for (const line of lines) expect(evaluationLine(scene, Number(/^\{"t":(\d+)/.exec(line)?.[1]))).toBe(line);
  });
});

test.each(readdirSync(new URL("refused/", examples)))("refuses %s", (name) => {
  expect(() => loadScene(read(`refused/${name}`))).toThrow();
});

test("names the place of a fault, and refuses a later version as such", () => {
  const scene = JSON.parse(read("euclid-gcd.scene.json")) as { nodes: { parent?: string }[]; version: number };
  scene.nodes[0]!.parent = "nobody";
  expect(() => loadScene(JSON.stringify(scene))).toThrow("nodes[0].parent: there is no node nobody");
  scene.version = 2;
  expect(() => loadScene(JSON.stringify(scene))).toThrow("version 1");
});
