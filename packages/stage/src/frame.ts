// What a scene looks like at a tick: a pure function of `(scene, tick)` (`GM-SCENE-2`).
import { valuesAt, type Values } from "./evaluate.ts";
import { type Affine, apply, circle, compose, IDENTITY, leave, placed, type Point, rectangle } from "./geometry.ts";
import type { Scene, SceneNode, Track } from "./scene.ts";

/** The size of a formula in units of its font size. It depends on fonts and not on time. */
export type Measure = (tex: string) => { width: number; height: number };

export interface Placed {
  node: SceneNode;
  values: Values;
  place: Affine;
  /** With the opacity of every parent, 0 to 1. */
  opacity: number;
  /** The two ends of an arrow, in canvas units. */
  ends?: readonly [Point, Point];
}

/** A scene with everything prepared that does not depend on time. */
export interface Drawing {
  scene: Scene;
  tracks: readonly (readonly Track[])[];
  parents: readonly (number | undefined)[];
  parentsFirst: readonly number[];
  places: ReadonlyMap<string, number>;
}

export function prepare(scene: Scene): Drawing {
  const places = new Map(scene.nodes.map((node, index) => [node.id, index]));
  const tracks: Track[][] = scene.nodes.map(() => []);
  for (const track of scene.tracks) tracks[places.get(track.node) ?? -1]?.push(track);
  const parents = scene.nodes.map((node) => (node.parent === undefined ? undefined : places.get(node.parent)));
  const children: number[][] = scene.nodes.map(() => []);
  const parentsFirst: number[] = [];
  parents.forEach((parent, index) => (parent === undefined ? parentsFirst : (children[parent] ?? [])).push(index));
  // Validation has ruled out cycles, so every node is reached.
  for (let next = 0; next < parentsFirst.length; next += 1) {
    for (const child of children[parentsFirst[next] ?? -1] ?? []) parentsFirst.push(child);
  }
  return { scene, tracks, parents, parentsFirst, places };
}

export function frameAt(drawing: Drawing, tick: number, measure: Measure): Placed[] {
  const { nodes } = drawing.scene;
  const values = nodes.map((node, index) => valuesAt(node, drawing.tracks[index] ?? [], tick));
  const world: { place: Affine; opacity: number }[] = nodes.map(() => ({ place: IDENTITY, opacity: 1 }));
  for (const index of drawing.parentsFirst) {
    const own = values[index];
    if (!own) continue;
    const parent = drawing.parents[index];
    const outer = (parent === undefined ? undefined : world[parent]) ?? { place: IDENTITY, opacity: 1 };
    // A surface turns in space and not on the page.
    const turn = nodes[index]?.kind === "surface3d" ? 0 : own.rotate / 1000;
    world[index] = {
      place: compose(outer.place, placed(own.x, own.y, turn, own.scale / 1000)),
      opacity: (outer.opacity * own.opacity) / 1000,
    };
  }

  const end = (near: string | undefined, far: string | undefined): Point | undefined => {
    const [a, b] = [near, far].map((name) => {
      const at = drawing.places.get(name ?? "") ?? -1;
      const [node, own, outer] = [nodes[at], values[at], world[at]];
      return node && own && outer ? { ...shape(node, own, measure), place: outer.place } : undefined;
    });
    if (!a || !b) return undefined;
    return leave(a.edge.map((point) => apply(a.place, point)), apply(a.place, a.centre), apply(b.place, b.centre));
  };

  return nodes.flatMap((node, index) => {
    const [own, outer] = [values[index], world[index]];
    if (!own || !outer || outer.opacity <= 0) return [];
    const shown: Placed = { node, values: own, ...outer };
    if (node.kind !== "arrow") return [shown];
    const [from, to] = [end(node.from, node.to), end(node.to, node.from)];
    return from && to ? [{ ...shown, ends: [from, to] as const }] : [];
  });
}

/** The closed edge and the middle of a shape that an arrow can touch. */
function shape(node: SceneNode, own: Values, measure: Measure): { edge: Point[]; centre: Point } {
  switch (node.kind) {
    case "rect":
      return { edge: rectangle(own.w, own.h), centre: [own.w / 2, own.h / 2] };
    case "circle":
      return { edge: circle(own.r), centre: [0, 0] };
    case "path": {
      const [first] = node.points ?? [];
      return { edge: [...(node.points ?? []), ...(node.closed && first ? [first] : [])], centre: [0, 0] };
    }
    case "math":
    case "matrix": {
      const size = node.size ?? DEFAULT_TEXT_SIZE;
      const { width, height } = measure(texOf(node));
      return { edge: rectangle(width * size, height * size), centre: [(width * size) / 2, (height * size) / 2] };
    }
    default:
      return { edge: [], centre: [0, 0] };
  }
}

export const DEFAULT_TEXT_SIZE = 24_000;

/** The TeX of a formula or a matrix, the same as in `gm_scene`. */
export function texOf(node: SceneNode): string {
  if (node.kind !== "matrix") return node.text ?? "";
  const rows = node.data.rows.map((row) => row.map((entry) => `{${entry}}`).join("&"));
  return `\\begin{bmatrix}${rows.join("\\\\")}\\end{bmatrix}`;
}
