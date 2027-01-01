// Points and transforms, in milli-units of the canvas. The same rules as `gm_native`.

export type Point = readonly [x: number, y: number];

/** Maps `(x, y)` to `(a x + c y + e, b x + d y + f)`. */
export interface Affine {
  a: number;
  b: number;
  c: number;
  d: number;
  e: number;
  f: number;
}

export const IDENTITY: Affine = { a: 1, b: 0, c: 0, d: 1, e: 0, f: 0 };

/** Scales, then turns clockwise on the screen, then moves. */
export function placed(x: number, y: number, degrees: number, scale: number): Affine {
  const angle = (degrees * Math.PI) / 180;
  const [sine, cosine] = [Math.sin(angle) * scale, Math.cos(angle) * scale];
  return { a: cosine, b: sine, c: -sine, d: cosine, e: x, f: y };
}

export function apply(by: Affine, [x, y]: Point): Point {
  return [by.a * x + by.c * y + by.e, by.b * x + by.d * y + by.f];
}

/** The transform that applies `inner` first and then `outer`. */
export function compose(outer: Affine, inner: Affine): Affine {
  const [e, f] = apply(outer, [inner.e, inner.f]);
  return {
    a: outer.a * inner.a + outer.c * inner.b,
    b: outer.b * inner.a + outer.d * inner.b,
    c: outer.a * inner.c + outer.c * inner.d,
    d: outer.b * inner.c + outer.d * inner.d,
    e,
    f,
  };
}

export function scaleOf(by: Affine): number {
  return Math.hypot(by.a, by.b);
}

export function towards([ax, ay]: Point, [bx, by]: Point, share: number): Point {
  return [ax + (bx - ax) * share, ay + (by - ay) * share];
}

export function distance([ax, ay]: Point, [bx, by]: Point): number {
  return Math.hypot(bx - ax, by - ay);
}

export function rectangle(w: number, h: number): Point[] {
  return [[0, 0], [w, 0], [w, h], [0, h], [0, 0]];
}

export function circle(r: number, sides = 128): Point[] {
  return Array.from({ length: sides + 1 }, (_, side) => {
    const angle = (2 * Math.PI * side) / sides;
    return [r * Math.cos(angle), r * Math.sin(angle)];
  });
}

/**
 * Where the line from `from` to `to` leaves the closed polygon around `from`. Without a
 * crossing the line starts at `from`.
 */
export function leave(polygon: readonly Point[], from: Point, to: Point): Point {
  const [dx, dy] = [to[0] - from[0], to[1] - from[1]];
  let farthest = 0;
  for (let side = 1; side < polygon.length; side += 1) {
    const [a, b] = [polygon[side - 1], polygon[side]];
    if (!a || !b) continue;
    const [sx, sy] = [b[0] - a[0], b[1] - a[1]];
    const cross = dx * sy - dy * sx;
    if (Math.abs(cross) < 1e-7) continue;
    const [ox, oy] = [a[0] - from[0], a[1] - from[1]];
    const along = (ox * sy - oy * sx) / cross;
    const across = (ox * dy - oy * dx) / cross;
    if (along >= 0 && along <= 1 && across >= 0 && across <= 1) farthest = Math.max(farthest, along);
  }
  return towards(from, to, farthest);
}
