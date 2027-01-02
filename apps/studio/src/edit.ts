// What the scene editor can do to a scene. Each function returns a new scene and is without
// a display, so that tests can run it. The result goes through the same check as a file.
import { frameAt, prepare, type Prop, type Role, type Scene, type SceneNode, sample, SceneError, readScene, type Step, valuesAt } from "@grandmath/stage";

/** More nodes are not laid out by hand, and would make the editor slow. */
export const MOST_NODES = 400;
/** A new key or step lies at least this far from the next. */
const APART = 50;

/** An edited scene is the work of a person. It no longer shows what a repository claims or
 * what Lean has checked (`SPECS.md`, section 8.3). */
export function byHand(scene: Scene): Scene {
  const { axioms: _axioms, contentHash: _hash, ...source } = scene.source;
  return { ...scene, source: { ...source, origin: "hand", status: "illustration" } };
}

/** The scene if it is valid, and otherwise why it is not. */
export function checked(scene: Scene): { scene: Scene } | { problem: string } {
  // The one fault that is easy to make here gets words of its own.
  if (!scene.title.trim() || scene.steps.some((step) => !step.title.trim())) return { problem: "A title cannot be empty." };
  try {
    return { scene: readScene(scene) };
  } catch (error) {
    if (error instanceof SceneError) return { problem: `This is not possible: ${error.message}` };
    throw error;
  }
}

export function valueOf(scene: Scene, id: string, prop: Prop, tick: number): number {
  const node = scene.nodes.find((node) => node.id === id);
  return node ? valuesAt(node, scene.tracks.filter((track) => track.node === id), tick)[prop] : 0;
}

export function keysOf(scene: Scene, id: string, prop: Prop) {
  return scene.tracks.find((track) => track.node === id && track.prop === prop)?.keys;
}

/** Changes a property. One that moves gets the value at this moment, and keeps its others. */
export function setValue(scene: Scene, id: string, prop: Prop, tick: number, value: number): Scene {
  const whole = Math.round(value);
  if (!keysOf(scene, id, prop)) return changeNode(scene, id, { [prop]: whole });
  return addKey(scene, id, prop, tick, whole);
}

/** Lets a property have its own value at this moment. */
export function addKey(scene: Scene, id: string, prop: Prop, tick: number, value: number): Scene {
  const key = { t: tick, v: Math.round(value), ease: "smooth" as const };
  const keys = keysOf(scene, id, prop);
  if (!keys) return { ...scene, tracks: [...scene.tracks, { node: id, prop, keys: [key] }] };
  const before = keys.find((known) => known.t === tick);
  const next = [...keys.filter((known) => known.t !== tick), { ...key, ease: before?.ease ?? key.ease }].sort((a, b) => a.t - b.t);
  return { ...scene, tracks: scene.tracks.map((track) => (track.keys === keys ? { ...track, keys: next } : track)) };
}

/** Takes the key at this moment away. The last one leaves its value to the node. */
export function removeKey(scene: Scene, id: string, prop: Prop, tick: number): Scene {
  const keys = keysOf(scene, id, prop);
  const found = keys?.find((key) => key.t === tick);
  if (!keys || !found) return scene;
  if (keys.length > 1) {
    return { ...scene, tracks: scene.tracks.map((track) => (track.keys === keys ? { ...track, keys: keys.filter((key) => key !== found) } : track)) };
  }
  return changeNode({ ...scene, tracks: scene.tracks.filter((track) => track.keys !== keys) }, id, { [prop]: found.v });
}

/** Moves a node by a distance on the canvas, whatever its parents do to it. */
export function moveNode(scene: Scene, id: string, tick: number, [dx, dy]: readonly [number, number]): Scene {
  const parent = scene.nodes.find((node) => node.id === id)?.parent;
  let [x, y] = [dx, dy];
  if (parent !== undefined) {
    const frame = frameAt(prepare(scene), tick, () => ({ width: 1, height: 1 }));
    const place = frame.find((placed) => placed.node.id === parent)?.place;
    const area = place ? place.a * place.d - place.b * place.c : 0;
    // A parent that is not visible or has no size gives no place to move in.
    if (!place || Math.abs(area) < 1e-9) return scene;
    [x, y] = [(place.d * dx - place.c * dy) / area, (place.a * dy - place.b * dx) / area];
  }
  const moved = setValue(scene, id, "x", tick, valueOf(scene, id, "x", tick) + x);
  return setValue(moved, id, "y", tick, valueOf(scene, id, "y", tick) + y);
}

export type NodeChange = Partial<Pick<SceneNode, Prop | "text" | "size" | "alt">> & { fill?: Role; stroke?: Role };

export function changeNode(scene: Scene, id: string, change: NodeChange): Scene {
  return { ...scene, nodes: scene.nodes.map((node) => (node.id === id ? ({ ...node, ...change } as SceneNode) : node)) };
}

export type NewKind = "rect" | "circle" | "text" | "math";
const NEW: Record<NewKind, Omit<Extract<SceneNode, { kind: NewKind }>, "id" | "x" | "y" | "kind">> = {
  rect: { w: 160_000, h: 100_000, fill: "teal", stroke: "ink", strokeWidth: 2000 },
  circle: { r: 50_000, fill: "accent", stroke: "ink", strokeWidth: 2000 },
  text: { text: "Words", size: 28_000, fill: "ink" },
  math: { text: "a^2 + b^2", size: 32_000, fill: "ink" },
};

function freeName(scene: Scene, start: string): string {
  const taken = new Set(scene.nodes.map((node) => node.id));
  let number = 1;
  while (taken.has(`${start}-${number}`)) number += 1;
  return `${start}-${number}`;
}

/** Adds a node in the middle of the canvas, and says its name. */
export function addNode(scene: Scene, kind: NewKind): { scene: Scene; id: string } {
  const id = freeName(scene, kind);
  const shift = (scene.nodes.length % 8) * 12_000;
  const at = { x: Math.floor(scene.canvas.w / 2) - 80_000 + shift, y: Math.floor(scene.canvas.h / 2) - 50_000 + shift };
  return { scene: { ...scene, nodes: [...scene.nodes, { id, kind, ...at, ...NEW[kind] } as SceneNode] }, id };
}

const TOUCHED = new Set(["rect", "circle", "path", "math", "matrix"]);

/** An arrow ends at the edge of what it touches, so some kinds cannot have one. */
export function canTouch(node: SceneNode | undefined): boolean {
  return node !== undefined && TOUCHED.has(node.kind);
}

export function connect(scene: Scene, from: string, to: string): { scene: Scene; id: string } | undefined {
  const ends = [from, to].map((end) => scene.nodes.find((node) => node.id === end));
  const known = scene.nodes.some((node) => node.kind === "arrow" && node.from === from && node.to === to);
  if (from === to || known || !ends.every(canTouch)) return undefined;
  const id = freeName(scene, "arrow");
  const arrow: SceneNode = { id, kind: "arrow", from, to, stroke: "ink", strokeWidth: 2000 };
  return { scene: { ...scene, nodes: [...scene.nodes, arrow] }, id };
}

/** Removes a node, and with it what it holds, its arrows and its motion. */
export function removeNode(scene: Scene, id: string): Scene {
  const gone = new Set([id]);
  for (let before = 0; before !== gone.size; ) {
    before = gone.size;
    for (const node of scene.nodes) {
      if ([node.parent, node.from, node.to].some((other) => other !== undefined && gone.has(other))) gone.add(node.id);
    }
  }
  return { ...scene, nodes: scene.nodes.filter((node) => !gone.has(node.id)), tracks: scene.tracks.filter((track) => !gone.has(track.node)) };
}

/** Later nodes are drawn over earlier ones. */
export function reorder(scene: Scene, id: string, by: 1 | -1): Scene {
  const at = scene.nodes.findIndex((node) => node.id === id);
  const node = scene.nodes[at];
  const other = scene.nodes[at + by];
  if (!node || !other) return scene;
  const nodes = [...scene.nodes];
  nodes[at] = other;
  nodes[at + by] = node;
  return { ...scene, nodes };
}

export function changeStep(scene: Scene, at: number, change: { title?: string; say?: string; ask?: string }): Scene {
  const steps = scene.steps.map((step, index) => {
    if (index !== at) return step;
    const next: Step = { ...step, ...change };
    if (next.say === "") delete next.say;
    if (next.ask === "") delete next.ask;
    return next;
  });
  return { ...scene, steps };
}

/** Starts a step at this moment, unless one starts close to it. */
export function addStep(scene: Scene, tick: number): Scene | undefined {
  if (tick > scene.duration - APART || scene.steps.some((step) => Math.abs(step.t - tick) < APART)) return undefined;
  const steps = [...scene.steps, { t: tick, title: "New step" }].sort((a, b) => a.t - b.t);
  return { ...scene, steps };
}

/** The first step stays, because a scene starts with one. */
export function removeStep(scene: Scene, at: number): Scene {
  return at === 0 ? scene : { ...scene, steps: scene.steps.filter((_, index) => index !== at) };
}

/** Makes the scene longer or shorter. What lies after the new end is cut off there. */
export function setDuration(scene: Scene, duration: number): Scene {
  const end = Math.max(APART, Math.round(duration));
  const tracks = scene.tracks.map((track) => {
    if ((track.keys.at(-1)?.t ?? 0) <= end) return track;
    const kept = track.keys.filter((key) => key.t < end);
    return { ...track, keys: [...kept, { t: end, v: sample(track.keys, end), ease: "smooth" as const }] };
  });
  return { ...scene, duration: end, tracks, steps: scene.steps.filter((step) => step.t < end) };
}

export const EMPTY: Scene = {
  format: "grandmath.scene",
  version: 1,
  id: "my-scene",
  title: "My scene",
  profile: "core",
  canvas: { w: 1_200_000, h: 700_000 },
  duration: 6000,
  source: { origin: "hand", status: "illustration" },
  nodes: [],
  tracks: [],
  steps: [{ t: 0, title: "First step" }],
};

/** The scene now, what undo brings back, and what redo brings back. */
export interface History {
  now: Scene;
  before: readonly Scene[];
  after: readonly Scene[];
}

const REMEMBERED = 200;

export function change(history: History, next: Scene): History {
  if (next === history.now) return history;
  return { now: next, before: [...history.before, history.now].slice(-REMEMBERED), after: [] };
}

export function undo(history: History): History {
  const now = history.before.at(-1);
  return now ? { now, before: history.before.slice(0, -1), after: [history.now, ...history.after] } : history;
}

export function redo(history: History): History {
  const [now, ...after] = history.after;
  return now ? { now, before: [...history.before, history.now], after } : history;
}
