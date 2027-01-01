// A surface in space with react-three-fiber. The picture depends on the scene, the tick and
// the side from which the learner looks, which is not part of the scene.
import { Canvas } from "@react-three/fiber";
import { type PointerEvent, useEffect, useMemo, useRef, useState } from "react";
import { BufferAttribute, BufferGeometry, Color, DoubleSide } from "three";
import { shape, usePalette } from "./palette.ts";
import type { Role, Surface } from "./scene.ts";

/** How far above the floor the eye is. */
const ELEVATION = Math.PI / 6;

export interface SurfaceViewProps {
  surface: Surface;
  /** The side of the square floor below a grid. */
  floor: number;
  width: number;
  height: number;
  /** In degrees, around the vertical axis. */
  turn: number;
  /** A surface grows out of its floor: the share of its height. */
  draw: number;
  role: Role;
}

export default function SurfaceView({ surface, floor, width, height, turn, draw, role }: SurfaceViewProps) {
  const palette = usePalette();
  const { geometry, lines, scale, middle } = useMemo(() => shapeOf(surface, floor, width, height), [surface, floor, width, height]);
  useEffect(
    () => () => {
      geometry.dispose();
      lines.dispose();
    },
    [geometry, lines],
  );
  const [look, setLook] = useState(0);
  const from = useRef<{ x: number; look: number }>(undefined);
  if (width <= 0 || height <= 0) return null;
  const far = Math.max(width, height) * 4;
  const colour = new Color(shape(palette, role));
  const drag = {
    onPointerDown: (event: PointerEvent<HTMLDivElement>) => {
      event.currentTarget.setPointerCapture(event.pointerId);
      from.current = { x: event.clientX, look };
    },
    onPointerMove: (event: PointerEvent<HTMLDivElement>) => {
      if (from.current) setLook(from.current.look + (event.clientX - from.current.x) / 2);
    },
    onPointerUp: () => {
      from.current = undefined;
    },
  };
  return (
    <div className="gm-surface" style={{ width, height }} title="Drag to turn" {...drag}>
      <Canvas
        orthographic
        flat
        frameloop="demand"
        // The canvas is fitted to its place with a transform, which must not change the camera.
        resize={{ offsetSize: true }}
        camera={{ position: [0, far * Math.sin(ELEVATION), far * Math.cos(ELEVATION)], zoom: 1, near: 0, far: far * 2 }}
        gl={{ antialias: true, alpha: true }}
      >
        <ambientLight intensity={1.2} />
        <directionalLight position={[-1, 2, 1.5]} intensity={2.2} />
        {/* Scenes have z up, and three.js has y up. */}
        <group rotation={[0, ((turn + look) * Math.PI) / 180, 0]} scale={scale}>
          <group rotation={[-Math.PI / 2, 0, 0]} scale={[1, 1, Math.max(draw, 0.0001)]} position={[0, -middle * draw, 0]}>
            <mesh geometry={geometry}>
              <meshStandardMaterial color={colour} side={DoubleSide} flatShading={surface.mesh !== undefined} polygonOffset polygonOffsetFactor={1} polygonOffsetUnits={1} />
            </mesh>
            <lineSegments geometry={lines}>
              <lineBasicMaterial color={palette.shapes.ink} transparent opacity={0.35} />
            </lineSegments>
          </group>
        </group>
      </Canvas>
    </div>
  );
}

/** The triangles, the lines on them, and a scale at which every side fits into the box. */
function shapeOf(surface: Surface, floor: number, width: number, height: number) {
  const { points, triangles, edges } = surface.grid ? fromGrid(surface.grid, floor) : fromMesh(surface);
  const geometry = new BufferGeometry();
  geometry.setAttribute("position", new BufferAttribute(new Float32Array(points.flat()), 3));
  geometry.setIndex(triangles);
  geometry.computeVertexNormals();
  const lines = new BufferGeometry();
  lines.setAttribute("position", geometry.getAttribute("position"));
  lines.setIndex(edges);
  let [radius, low, high] = [1e-6, Infinity, -Infinity];
  for (const [x, y, z] of points) {
    radius = Math.max(radius, Math.hypot(x, y));
    low = Math.min(low, z);
    high = Math.max(high, z);
  }
  if (points.length === 0) [low, high] = [0, 0];
  const tall = 2 * radius * Math.sin(ELEVATION) + (high - low) * Math.cos(ELEVATION);
  return { geometry, lines, middle: (low + high) / 2, scale: Math.min(width / (2 * radius), height / tall) };
}

type Corner = [x: number, y: number, z: number];

function fromGrid(rows: readonly (readonly number[])[], floor: number) {
  const width = rows[0]?.length ?? 0;
  const place = (index: number, count: number) => (index / (count - 1) - 0.5) * floor;
  const points = rows.flatMap((row, y) => row.map((z, x): Corner => [place(x, width), -place(y, rows.length), z / 1000]));
  const [triangles, edges]: [number[], number[]] = [[], []];
  // Lines on every cell of a fine grid would hide the surface.
  const every = Math.max(1, Math.round(Math.max(width, rows.length) / 24));
  for (let y = 0; y < rows.length; y += 1) {
    for (let x = 0; x < width; x += 1) {
      const at = y * width + x;
      const [right, down] = [x + 1 < width, y + 1 < rows.length];
      if (right && down) triangles.push(at, at + width, at + 1, at + 1, at + width, at + width + 1);
      if (right && (y % every === 0 || !down)) edges.push(at, at + 1);
      if (down && (x % every === 0 || !right)) edges.push(at, at + width);
    }
  }
  return { points, triangles, edges };
}

function fromMesh(surface: Surface) {
  const points = (surface.mesh?.vertices ?? []).map(([x, y, z]): Corner => [x / 1000, y / 1000, z / 1000]);
  const triangles = surface.mesh?.triangles ?? [];
  const edges = triangles.flatMap(([a, b, c]) => [a, b, b, c, c, a]);
  return { points, triangles: triangles.flat(), edges };
}
