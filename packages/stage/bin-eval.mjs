#!/usr/bin/env node
// The same output as `grandmath-cli scene check` and `scene eval`, from the React stage's own
// code, for `spec/differential.py`. Node 22 reads TypeScript without a build.
import { readFileSync } from "node:fs";
import { evaluationLine } from "./src/evaluate.ts";
import { loadScene } from "./src/scene.ts";

const [, , , command, file = "", ...ticks] = process.argv;
const scene = loadScene(readFileSync(file, "utf8"));
if (command === "check") console.log(`ok: ${scene.id} nodes=${scene.nodes.length} tracks=${scene.tracks.length} steps=${scene.steps.length}`);
else for (const tick of ticks) console.log(evaluationLine(scene, Number(tick)));
