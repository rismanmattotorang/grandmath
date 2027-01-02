// Draws one tick of a scene. Everything here depends on the scene, the tick and the colours.
import { lazy, memo, type ReactNode, Suspense, useEffect, useMemo, useRef, useState } from "react";
import { ChartView } from "./ChartView.tsx";
import { formulaFontsReady, formulaHtml, measureFormula } from "./formula.ts";
import { DEFAULT_TEXT_SIZE, frameAt, type Placed, prepare, texOf } from "./frame.ts";
import { distance, type Point, scaleOf, towards } from "./geometry.ts";
import { DARK, letter, LIGHT, type Palette, PaletteContext, shape, usePalette } from "./palette.ts";
import type { Graph, Scene } from "./scene.ts";
import { linesOf, pieces } from "./words.ts";

// Three.js is large, and few scenes have a surface.
const SurfaceView = lazy(() => import("./SurfaceView.tsx"));

const TEXT_LINE = 1.25;
const CODE_LINE = 1.5;
const TINT = 0.18;
/** Canvas units are thousandths of a CSS pixel before the picture is fitted to its place. */
const unit = (milli: number) => milli / 1000;

export interface SceneViewProps {
  scene: Scene;
  tick: number;
  dark?: boolean;
  onSelect?: (node: string) => void;
}

export function SceneView({ scene, tick, dark = false, onSelect }: SceneViewProps) {
  const drawing = useMemo(() => prepare(scene), [scene]);
  const [, setFonts] = useState(false);
  useEffect(() => {
    let here = true;
    void formulaFontsReady().then(() => here && setFonts(true), () => undefined);
    return () => {
      here = false;
    };
  }, []);
  const box = useRef<HTMLDivElement>(null);
  const fit = useFit(box, unit(scene.canvas.w), unit(scene.canvas.h));
  const layers = layered(frameAt(drawing, tick, measureFormula));
  return (
    <PaletteContext value={dark ? DARK : LIGHT}>
      <div ref={box} className="gm-view">
        <div
          className="gm-canvas"
          role="img"
          aria-label={descriptionOf(scene)}
          style={{ width: unit(scene.canvas.w), height: unit(scene.canvas.h), transform: `translate(${fit.x}px, ${fit.y}px) scale(${fit.scale})` }}
          onClick={(event) => {
            const node = event.target instanceof Element ? event.target.closest("[data-node]")?.getAttribute("data-node") : undefined;
            if (node) onSelect?.(node);
          }}
        >
          {layers.map((layer) =>
            Array.isArray(layer) ? (
              <svg key={layer[0]?.node.id} className="gm-layer" viewBox={`0 0 ${unit(scene.canvas.w)} ${unit(scene.canvas.h)}`}>
                {layer.map((placed) => (
                  <Shape key={placed.node.id} placed={placed} />
                ))}
              </svg>
            ) : (
              <Block key={layer.node.id} placed={layer} />
            ),
          )}
        </div>
      </div>
    </PaletteContext>
  );
}

const SHAPES = new Set(["rect", "circle", "path", "arrow", "graph"]);

/** Shapes that follow one another share one picture. HTML parts stand between them. */
function layered(frame: readonly Placed[]): (Placed[] | Placed)[] {
  const layers: (Placed[] | Placed)[] = [];
  for (const placed of frame) {
    if (placed.node.kind === "group") continue;
    const last = layers.at(-1);
    if (!SHAPES.has(placed.node.kind)) layers.push(placed);
    else if (Array.isArray(last)) last.push(placed);
    else layers.push([placed]);
  }
  return layers;
}

function descriptionOf(scene: Scene): string {
  const parts = scene.nodes.flatMap((node) => node.alt ?? []);
  return [scene.title, ...parts].join(". ");
}

function useFit(box: React.RefObject<HTMLDivElement | null>, width: number, height: number) {
  const [room, setRoom] = useState({ width, height });
  useEffect(() => {
    const element = box.current;
    if (!element) return undefined;
    const observer = new ResizeObserver(([entry]) => entry && setRoom(entry.contentRect));
    observer.observe(element);
    return () => observer.disconnect();
  }, [box]);
  const scale = Math.max(0, Math.min(room.width / width, room.height / height));
  return { scale, x: (room.width - width * scale) / 2, y: (room.height - height * scale) / 2 };
}

function matrixOf({ place }: Placed): string {
  return `matrix(${place.a} ${place.b} ${place.c} ${place.d} ${unit(place.e)} ${unit(place.f)})`;
}

const pointsOf = (points: readonly Point[]) => points.map(([x, y]) => `${unit(x)},${unit(y)}`).join(" ");

const Shape = memo(function Shape({ placed }: { placed: Placed }) {
  const palette = usePalette();
  const { node, values, opacity } = placed;
  const width = unit(values.strokeWidth);
  const ground = { fill: shape(palette, node.fill), stroke: "none" };
  // The ground is whole from the start; `draw` is the share of the outline.
  const outline = values.draw === 0 || width === 0 ? undefined : {
    fill: "none",
    stroke: shape(palette, node.stroke),
    strokeWidth: width,
    strokeLinejoin: "round" as const,
    strokeLinecap: "round" as const,
    ...(values.draw < 1000 ? { pathLength: 1000, strokeDasharray: `${values.draw} 2000` } : {}),
  };
  const both = (element: (style: object) => ReactNode) => (
    <g data-node={node.id} transform={matrixOf(placed)} opacity={opacity}>
      {element(ground)}
      {outline && element(outline)}
    </g>
  );
  switch (node.kind) {
    case "rect":
      return both((style) => <rect key={"strokeWidth" in style ? 1 : 0} width={unit(values.w)} height={unit(values.h)} {...style} />);
    case "circle":
      return both((style) => <circle key={"strokeWidth" in style ? 1 : 0} r={unit(values.r)} {...style} />);
    case "path": {
      const Line = node.closed ? "polygon" : "polyline";
      const points = pointsOf(node.points ?? []);
      return both((style) => <Line key={"strokeWidth" in style ? 1 : 0} points={points} {...style} />);
    }
    case "arrow":
      return <Arrow placed={placed} palette={palette} />;
    case "graph":
      return (
        <g data-node={node.id} transform={matrixOf(placed)} opacity={opacity}>
          <GraphView graph={node.data} size={unit(node.size ?? DEFAULT_TEXT_SIZE)} width={width} draw={values.draw} palette={palette} />
        </g>
      );
    default:
      return null;
  }
});

function Arrow({ placed, palette }: { placed: Placed; palette: Palette }) {
  const { node, values, opacity, place, ends } = placed;
  if (!ends) return null;
  const [start, end] = ends;
  const length = (distance(start, end) * values.draw) / 1000;
  if (length <= 0) return null;
  const width = values.strokeWidth * scaleOf(place);
  const tip = towards(start, end, values.draw / 1000);
  const head = Math.min(Math.max(width * 5, 12_000), length);
  const base = towards(tip, start, head / length);
  const [x, y] = [(tip[0] - base[0]) * 0.4, (tip[1] - base[1]) * 0.4];
  const colour = shape(palette, node.stroke ?? "ink");
  return (
    <g data-node={node.id} opacity={opacity}>
      <polyline points={pointsOf([start, base])} fill="none" stroke={colour} strokeWidth={unit(width)} strokeLinecap="round" />
      <polygon points={pointsOf([tip, [base[0] - y, base[1] + x], [base[0] + y, base[1] - x]])} fill={colour} />
    </g>
  );
}

function GraphView({ graph, size, width, draw, palette }: { graph: Graph; size: number; width: number; draw: number; palette: Palette }) {
  return (
    <>
      {draw > 0 &&
        graph.edges.map((edge, index) => (
          <polyline
            key={index}
            points={pointsOf(edge.points)}
            fill="none"
            stroke={shape(palette, edge.role ?? "muted")}
            strokeWidth={width}
            strokeLinejoin="round"
            strokeLinecap="round"
            pathLength={1000}
            strokeDasharray={draw < 1000 ? `${draw} 2000` : undefined}
          />
        ))}
      {graph.vertices.map((vertex) => {
        const tinted = vertex.role !== undefined && vertex.role !== "paper" && vertex.role !== "none";
        const box = { x: unit(vertex.x), y: unit(vertex.y), width: unit(vertex.w), height: unit(vertex.h), rx: Math.min(6, unit(vertex.h) / 2) };
        return (
          <g key={vertex.id}>
            {/* The paper below the tint hides edges that pass behind the box. */}
            <rect {...box} fill={palette.shapes.paper} stroke={shape(palette, tinted ? vertex.role : "muted")} strokeWidth={width} />
            {tinted && <rect {...box} fill={shape(palette, vertex.role)} opacity={TINT} />}
            <text x={box.x + box.width / 2} y={box.y + box.height / 2} fontSize={size} fill={palette.letters.ink} textAnchor="middle" dominantBaseline="central">
              {vertex.label}
            </text>
          </g>
        );
      })}
    </>
  );
}

const Block = memo(function Block({ placed }: { placed: Placed }) {
  const palette = usePalette();
  const { node, values, place, opacity } = placed;
  const upright = node.kind === "text" || node.kind === "code" || node.kind === "chart" || node.kind === "surface3d";
  const size = unit(node.size ?? DEFAULT_TEXT_SIZE);
  // Text does not turn.
  const transform = upright
    ? `translate(${unit(place.e)}px, ${unit(place.f)}px) scale(${scaleOf(place)})`
    : `matrix(${place.a}, ${place.b}, ${place.c}, ${place.d}, ${unit(place.e)}, ${unit(place.f)})`;
  const around = (className: string, content: ReactNode, colour?: string) => (
    <div data-node={node.id} className={`gm-block ${className}`} style={{ transform, opacity, fontSize: size, color: colour }}>
      {content}
    </div>
  );
  switch (node.kind) {
    case "text":
      return around("gm-text", node.text, letter(palette, node.fill));
    case "math":
    case "matrix":
      return around("gm-math", <Formula tex={texOf(node)} />, letter(palette, node.fill));
    case "code":
      return around(
        "gm-code",
        <Code text={node.text ?? ""} lang={node.lang ?? ""} highlight={node.data?.highlight ?? []} width={unit(values.w)} size={size} draw={values.draw} />,
      );
    case "chart":
      return around("", <ChartView chart={node.data} width={unit(values.w)} height={unit(values.h)} size={size} stroke={unit(values.strokeWidth)} draw={values.draw / 1000} />);
    case "surface3d":
      return around(
        "",
        <Suspense fallback={null}>
          <SurfaceView surface={node.data} floor={unit(node.w ?? 0)} width={unit(values.w)} height={unit(values.h)} turn={values.rotate / 1000} draw={values.draw / 1000} role={node.fill ?? "teal"} />
        </Suspense>,
      );
    default:
      return null;
  }
});

const Formula = memo(function Formula({ tex }: { tex: string }) {
  const made = useMemo(() => formulaHtml(tex), [tex]);
  // KaTeX escapes the text that it is given, and trust is off.
  return "html" in made ? <span dangerouslySetInnerHTML={{ __html: made.html }} /> : <span className="gm-fault">This formula has a mistake: {made.fault}</span>;
});

function Code({ text, lang, highlight, width, size, draw }: { text: string; lang: string; highlight: readonly (readonly [number, number])[]; width: number; size: number; draw: number }) {
  const palette = usePalette();
  const lines = useMemo(() => pieces(text, lang), [text, lang]);
  const count = useMemo(() => linesOf(text).reduce((sum, line) => sum + [...line].length, 0), [text]);
  let left = Math.round((count * draw) / 1000);
  return (
    <>
      {highlight.map(([first, last], index) => (
        <div
          key={index}
          className="gm-mark"
          style={{
            left: -size / 2,
            top: (first - 1) * size * CODE_LINE,
            width: width + size,
            height: Math.max(0, Math.min(last, lines.length) + 1 - first) * size * CODE_LINE,
            borderRadius: size / 4,
            background: palette.shapes.accent,
            opacity: (TINT * draw) / 1000,
          }}
        />
      ))}
      {lines.map((line, row) => (
        <div key={row} className="gm-line">
          {line.map((piece, index) => {
            const letters = [...piece.text];
            const shown = letters.slice(0, Math.max(0, left)).join("");
            left -= letters.length;
            return (
              <span key={index} style={{ color: letter(palette, piece.role) }}>
                {shown}
              </span>
            );
          })}
        </div>
      ))}
    </>
  );
}

export { CODE_LINE, TEXT_LINE };
