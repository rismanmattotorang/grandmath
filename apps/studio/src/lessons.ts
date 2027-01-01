import { loadScene, type Scene } from "@grandmath/stage";

const files = import.meta.glob<string>(
  ["../../../spec/examples/*.scene.json", "!../../../spec/examples/every-*", "../../../lessons/scenes/*.scene.json"],
  { query: "?raw", import: "default", eager: true },
);

/** The lessons that ship with GrandMath, easiest first. */
export const LESSONS: Scene[] = Object.values(files)
  .map(loadScene)
  .sort((a, b) => a.duration - b.duration);
