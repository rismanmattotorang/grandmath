import { loadScene, type Scene } from "@grandmath/stage";

const files = import.meta.glob<string>(["../../../spec/examples/*.scene.json", "!../../../spec/examples/every-*"], {
  query: "?raw",
  import: "default",
  eager: true,
});

/** Scenes that ship as files, shortest first. */
export const SCENES: Scene[] = Object.values(files)
  .map(loadScene)
  .sort((a, b) => a.duration - b.duration);
