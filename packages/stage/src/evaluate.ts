// Evaluation with integers. The reference is `spec/check_scene.py`; change all of them
// together (`GM-SCENE-1`). Every product here stays below 2^53, so numbers are exact.
import type { Key, Prop, Scene, SceneNode, Track } from "./scene.ts";

export function ease(kind: Key["ease"], progress: number): number {
  if (kind === "hold") return 0;
  if (kind === "linear") return progress;
  return Math.floor((progress * progress * (3000 - 2 * progress)) / 1_000_000);
}

/** The value of `keys` at `tick`. Keys are in increasing order of time. */
export function sample(keys: readonly Key[], tick: number): number {
  let low = 0;
  let high = keys.length;
  while (low < high) {
    const middle = (low + high) >> 1;
    if ((keys[middle]?.t ?? Infinity) <= tick) low = middle + 1;
    else high = middle;
  }
  const from = keys[low - 1];
  const to = keys[low];
  if (!from) return to?.v ?? 0;
  if (!to) return from.v;
  const eased = ease(from.ease, Math.floor((1000 * (tick - from.t)) / (to.t - from.t)));
  return Math.floor((from.v * (1000 - eased) + to.v * eased) / 1000);
}

/** The step that is showing at `tick`: the last one that has started. */
export function stepAt(scene: Scene, tick: number): number {
  return Math.max(0, scene.steps.findLastIndex((step) => step.t <= tick));
}

export type Values = Record<Prop, number>;
const DEFAULTS: Values = { x: 0, y: 0, w: 0, h: 0, r: 0, rotate: 0, scale: 1000, opacity: 1000, draw: 1000, strokeWidth: 2000 };

/** What a node's properties are at `tick`, before its parents have a say. */
export function valuesAt(node: SceneNode, tracks: readonly Track[], tick: number): Values {
  const values = { ...DEFAULTS };
  for (const prop of Object.keys(values) as Prop[]) values[prop] = node[prop] ?? values[prop];
  for (const track of tracks) values[track.prop] = sample(track.keys, tick);
  return values;
}

/** What `check_scene.py` and `grandmath-cli scene eval` print for one tick. */
export function evaluationLine(scene: Scene, tick: number): string {
  const values = scene.tracks.map((track) => `${JSON.stringify(`${track.node}.${track.prop}`)}:${sample(track.keys, tick)}`);
  return `{"t":${tick},"values":{${values.join(",")}}}`;
}
