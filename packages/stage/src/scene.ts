// The scene format, version 1 (`SPECS.md`, section 5). It refuses what `gm_scene` and
// `spec/check_scene.py` refuse (`GM-SCENE-3`).
import { z } from "zod";

const LOWEST = -(2 ** 31);
const HIGHEST = 2 ** 31 - 1;
export const LIMITS = { bytes: 16 * 1024 * 1024, nodes: 20_000, tracks: 50_000 };

const int = z.number().int().min(LOWEST).max(HIGHEST);
const positive = int.min(1);
const notNegative = int.min(0);
const perMille = int.min(0).max(1000);
const line = z.number().int().min(1).max(2 ** 32 - 1);
const id = z.string().regex(/^[a-z0-9][a-z0-9._-]{0,127}$/);
const point = z.tuple([int, int]);

export const ROLES = ["ink", "paper", "accent", "rust", "teal", "muted", "none"] as const;
const role = z.enum(ROLES);
export type Role = z.infer<typeof role>;

const axis = z
  .strictObject({
    label: z.string().optional(),
    min: int,
    max: int,
    ticks: z.array(z.strictObject({ at: int, text: z.string() })).default([]),
  })
  .superRefine((axis, context) => {
    if (axis.min >= axis.max) refuse(context, ["max"], "must be larger than min");
    axis.ticks.forEach((tick, index) => {
      if (!within(axis, tick.at)) refuse(context, ["ticks", index, "at"], "is outside the axis");
    });
  });

const code = z.strictObject({
  highlight: z
    .array(z.tuple([line, line]).refine(([first, last]) => first <= last, "the last line is before the first"))
    .default([]),
});

const graph = z
  .strictObject({
    vertices: z.array(
      z.strictObject({ id: z.string(), label: z.string(), role: role.optional(), x: int, y: int, w: notNegative, h: notNegative }),
    ),
    edges: z.array(z.strictObject({ from: z.string(), to: z.string(), points: z.array(point).min(2), role: role.optional() })),
  })
  .superRefine((graph, context) => {
    const names = new Set<string>();
    graph.vertices.forEach((vertex, index) => {
      if (names.has(vertex.id)) refuse(context, ["vertices", index, "id"], "is used twice");
      names.add(vertex.id);
    });
    graph.edges.forEach((edge, index) => {
      for (const end of ["from", "to"] as const) {
        if (!names.has(edge[end])) refuse(context, ["edges", index, end], `there is no vertex ${edge[end]}`);
      }
    });
  });

const matrix = z
  .strictObject({ rows: z.array(z.array(z.string()).min(1)).min(1) })
  .superRefine((matrix, context) => sameLength(matrix.rows, ["rows"], context));

const chart = z
  .strictObject({
    type: z.enum(["line", "bar", "scatter", "heatmap"]),
    x: axis,
    y: axis,
    series: z.array(z.strictObject({ name: z.string(), role, points: z.array(z.array(int)) })),
  })
  .superRefine((chart, context) => {
    const length = chart.type === "heatmap" ? 3 : 2;
    const ordered = chart.type === "line" || chart.type === "bar";
    chart.series.forEach((series, place) => {
      let before = -Infinity;
      series.points.forEach((values, index) => {
        const [x = NaN, y = NaN] = values;
        if (values.length !== length || !within(chart.x, x) || !within(chart.y, y)) {
          refuse(context, ["series", place, "points", index], `needs ${length} numbers, inside both axes`);
          return;
        }
        if (ordered && x <= before) refuse(context, ["series", place, "points", index], "must be to the right of the one before");
        before = x;
      });
    });
  });

const place = z.number().int().min(0).max(2 ** 32 - 1);
const surface = z
  .strictObject({
    mesh: z
      .strictObject({ vertices: z.array(z.tuple([int, int, int])), triangles: z.array(z.tuple([place, place, place])) })
      .superRefine((mesh, context) => {
        mesh.triangles.forEach((corners, index) => {
          if (Math.max(...corners) >= mesh.vertices.length) refuse(context, ["triangles", index], "names a vertex that is not there");
        });
      })
      .optional(),
    grid: z
      .array(z.array(int).min(2))
      .min(2)
      .superRefine((rows, context) => sameLength(rows, [], context))
      .optional(),
  })
  .refine((surface) => (surface.mesh === undefined) !== (surface.grid === undefined), "needs a mesh or a grid, and not both");

const fields = {
  id,
  parent: id.optional(),
  x: int.optional(),
  y: int.optional(),
  w: notNegative.optional(),
  h: notNegative.optional(),
  r: notNegative.optional(),
  rotate: int.optional(),
  scale: int.optional(),
  opacity: perMille.optional(),
  draw: perMille.optional(),
  fill: role.optional(),
  stroke: role.optional(),
  strokeWidth: notNegative.optional(),
  points: z.array(point).min(2).optional(),
  closed: z.boolean().optional(),
  from: id.optional(),
  to: id.optional(),
  text: z.string().optional(),
  lang: z.string().optional(),
  size: positive.optional(),
  alt: z.string().optional(),
};
const plain = <K extends string>(kind: K) => z.strictObject({ ...fields, kind: z.literal(kind), data: z.unknown().optional() });

const node = z.discriminatedUnion("kind", [
  plain("group"),
  plain("rect"),
  plain("circle"),
  plain("path"),
  plain("text"),
  plain("math"),
  plain("arrow"),
  z.strictObject({ ...fields, kind: z.literal("code"), data: code.optional() }),
  z.strictObject({ ...fields, kind: z.literal("graph"), data: graph }),
  z.strictObject({ ...fields, kind: z.literal("matrix"), data: matrix }),
  z.strictObject({ ...fields, kind: z.literal("chart"), data: chart }),
  z.strictObject({ ...fields, kind: z.literal("surface3d"), data: surface }),
]);

export const PROPS = ["x", "y", "w", "h", "r", "rotate", "scale", "opacity", "draw", "strokeWidth"] as const;
const prop = z.enum(PROPS);
export type Prop = z.infer<typeof prop>;

const key = z.strictObject({ t: notNegative, v: int, ease: z.enum(["hold", "linear", "smooth"]).default("smooth") });
const track = z
  .strictObject({ node: id, prop, keys: z.array(key).min(1) })
  .superRefine((track, context) => {
    track.keys.forEach((key, index) => {
      if (!inRange(track.prop, key.v)) refuse(context, ["keys", index, "v"], "is out of range");
      const before = track.keys[index - 1];
      if (before && before.t >= key.t) refuse(context, ["keys", index, "t"], "must be later than the key before");
    });
  });

const step = z.strictObject({
  t: notNegative,
  title: z.string().min(1),
  say: z.string().optional(),
  ask: z.string().optional(),
  anchor: z
    .strictObject({ path: z.string(), line: line.optional(), declaration: z.string().optional() })
    .optional(),
});

const header = z.looseObject({ format: z.literal("grandmath.scene"), version: z.literal(1) });

const scene = z
  .strictObject({
    format: z.literal("grandmath.scene"),
    version: z.literal(1),
    id,
    title: z.string().min(1),
    summary: z.string().optional(),
    profile: z.enum(["core", "extended"]).default("core"),
    canvas: z.strictObject({ w: positive, h: positive }),
    duration: positive,
    source: z.strictObject({
      origin: z.enum(["lean", "rust", "ai", "hand"]),
      status: z.enum(["illustration", "claimed", "kernel-checked", "comparator-checked"]),
      repo: z.string().optional(),
      rev: z.string().regex(/^[0-9a-f]{40}$/).optional(),
      module: z.string().optional(),
      declaration: z.string().optional(),
      toolchain: z.string().optional(),
      axioms: z.array(z.string()).optional(),
      contentHash: z.string().regex(/^blake3:[0-9a-f]{64}$/).optional(),
    }),
    nodes: z.array(node).max(LIMITS.nodes),
    tracks: z.array(track).max(LIMITS.tracks),
    steps: z.array(step).min(1),
  })
  .superRefine((scene, context) => {
    const parents = new Map<string, string | undefined>();
    scene.nodes.forEach((node, index) => {
      if (parents.has(node.id)) refuse(context, ["nodes", index, "id"], "is used twice");
      parents.set(node.id, node.parent);
    });
    // Nodes that are known to reach the top, so that long chains are walked once.
    const sound = new Set<string>();
    scene.nodes.forEach((node, index) => {
      for (const end of ["parent", "from", "to"] as const) {
        const name = node[end];
        if (name !== undefined && !parents.has(name)) refuse(context, ["nodes", index, end], `there is no node ${name}`);
      }
      const walked = new Set<string>();
      let at: string | undefined = node.id;
      while (at !== undefined && !sound.has(at)) {
        if (walked.has(at)) {
          refuse(context, ["nodes", index, "parent"], "is its own ancestor");
          return;
        }
        walked.add(at);
        at = parents.get(at);
      }
      for (const name of walked) sound.add(name);
    });
    const animated = new Set<string>();
    scene.tracks.forEach((track, index) => {
      const name = `${track.node}.${track.prop}`;
      if (!parents.has(track.node)) refuse(context, ["tracks", index, "node"], `there is no node ${track.node}`);
      if (animated.has(name)) refuse(context, ["tracks", index], `${name} has two tracks`);
      animated.add(name);
      if ((track.keys.at(-1)?.t ?? 0) > scene.duration) refuse(context, ["tracks", index, "keys"], "go past the end");
    });
    scene.steps.forEach((step, index) => {
      const before = scene.steps[index - 1];
      if (before ? before.t >= step.t : step.t !== 0) refuse(context, ["steps", index, "t"], "steps start at 0 and increase");
      if (step.t > scene.duration) refuse(context, ["steps", index, "t"], "is after the end");
    });
    if (scene.source.status !== "illustration" && scene.source.declaration === undefined) {
      refuse(context, ["source", "declaration"], "a checked or claimed status needs a declaration");
    }
  });

export type Scene = z.infer<typeof scene>;
export type SceneNode = Scene["nodes"][number];
export type Track = Scene["tracks"][number];
export type Key = Track["keys"][number];
export type Step = Scene["steps"][number];
export type Anchor = NonNullable<Step["anchor"]>;
export type Chart = z.infer<typeof chart>;
export type Axis = Chart["x"];
export type Graph = z.infer<typeof graph>;
export type Surface = z.infer<typeof surface>;
export type Status = Scene["source"]["status"];

/** The words that the learner sees for each status (`SPECS.md`, section 8.3). */
export const STATUS: Record<Status, string> = {
  illustration: "Picture",
  claimed: "Claimed by the repository",
  "kernel-checked": "Checked here",
  "comparator-checked": "Checked against the statement",
};

/** A scene that is refused, with the path of each fault. */
export class SceneError extends Error {
  readonly faults: readonly string[];
  constructor(faults: readonly string[]) {
    super(faults.slice(0, 5).join("\n"));
    this.name = "SceneError";
    this.faults = faults;
  }
}

/** Reads and checks a scene. */
export function loadScene(text: string): Scene {
  if (new Blob([text]).size > LIMITS.bytes) throw new SceneError([`the scene is larger than ${LIMITS.bytes} bytes`]);
  let value: unknown;
  try {
    value = JSON.parse(text);
  } catch (error) {
    throw new SceneError([`not JSON: ${error instanceof Error ? error.message : "unreadable"}`]);
  }
  return readScene(value);
}

/** Checks a scene that is already an object. */
export function readScene(value: unknown): Scene {
  // The version comes first, or a later version would be refused for a new field.
  if (!header.safeParse(value).success) throw new SceneError(["this is not a GrandMath scene of version 1"]);
  const read = scene.safeParse(value);
  if (!read.success) throw new SceneError(read.error.issues.map((issue) => `${pathOf(issue.path)}: ${issue.message}`));
  return read.data;
}

export function inRange(prop: Prop, value: number): boolean {
  if (prop === "opacity" || prop === "draw") return value >= 0 && value <= 1000;
  return value >= 0 || !(prop === "w" || prop === "h" || prop === "r" || prop === "strokeWidth");
}

function within(axis: { min: number; max: number }, value: number): boolean {
  return value >= axis.min && value <= axis.max;
}

function refuse(context: z.RefinementCtx, path: (string | number)[], message: string): void {
  context.addIssue({ code: "custom", path, message });
}

function sameLength(rows: readonly (readonly unknown[])[], path: (string | number)[], context: z.RefinementCtx): void {
  rows.forEach((row, index) => {
    if (row.length !== rows[0]?.length) refuse(context, [...path, index], "is not as long as the first row");
  });
}

function pathOf(path: readonly PropertyKey[]): string {
  return path.reduce<string>(
    (text, part) => (typeof part === "number" ? `${text}[${part}]` : text ? `${text}.${String(part)}` : String(part)),
    "",
  );
}
