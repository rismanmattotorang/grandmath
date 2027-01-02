// Charts with Nivo. This file is the only one that knows Nivo, so that another library can
// take its place. Nivo scales and draws the series and answers the mouse; the axes are drawn
// here, because their marks are written down in the scene and both renderers must agree.
import { Bar, type BarDatum, type BarItemProps } from "@nivo/bar";
import { useTooltip } from "@nivo/tooltip";
import { HeatMap } from "@nivo/heatmap";
import { Line } from "@nivo/line";
import { ScatterPlot } from "@nivo/scatterplot";
import { usePalette, shape, type Palette } from "./palette.ts";
import type { Axis, Chart } from "./scene.ts";

const TEXT_LINE = 1.25;

export interface ChartViewProps {
  chart: Chart;
  /** The box between the axes. Texts stand around it. */
  width: number;
  height: number;
  size: number;
  stroke: number;
  /** The share that is drawn, 0 to 1. */
  draw: number;
}

export function ChartView(props: ChartViewProps) {
  const palette = usePalette();
  const { chart, width, height, size } = props;
  if (width <= 0 || height <= 0) return null;
  const scales = scalesOf(chart, width, height);
  // Room around the box for the texts. The chart is moved back by as much.
  const margin = { left: size * 6, top: size * 3, right: size * 12, bottom: size * 4 };
  const common = { width: width + margin.left + margin.right, height: height + margin.top + margin.bottom, margin, animate: false, theme: themeOf(palette, size) };
  return (
    <div className="gm-chart" style={{ left: -margin.left, top: -margin.top }}>
      <Series {...props} common={common} palette={palette} scales={scales} />
    </div>
  );
}

interface Scales {
  x: (value: number) => number;
  y: (value: number) => number;
}

function scalesOf(chart: Chart, width: number, height: number): Scales {
  const share = (axis: Axis, value: number) => (value - axis.min) / (axis.max - axis.min);
  if (chart.type !== "heatmap") {
    return { x: (value) => share(chart.x, value) * width, y: (value) => (1 - share(chart.y, value)) * height };
  }
  // A cell has a width, so its value is in its middle.
  const [columns, rows] = [cells(chart, 0), cells(chart, 1)];
  const middle = (places: number[], value: number) => {
    const [first, last] = [places[0] ?? 0, places.at(-1) ?? 0];
    const step = (last - first) / Math.max(1, places.length - 1) || 1;
    return ((value - first) / step + 0.5) / places.length;
  };
  return { x: (value) => middle(columns, value) * width, y: (value) => (1 - middle(rows, value)) * height };
}

function cells(chart: Chart, axis: 0 | 1): number[] {
  const places = new Set(chart.series.flatMap((series) => series.points.map((point) => point[axis] ?? 0)));
  return [...places].sort((a, b) => a - b);
}

interface SeriesProps extends ChartViewProps {
  common: { width: number; height: number; margin: { left: number; top: number; right: number; bottom: number }; animate: boolean; theme: object };
  palette: Palette;
  scales: Scales;
}

function Series({ chart, common, palette, scales, width, height, size, stroke, draw }: SeriesProps) {
  const axes = () => <Axes key="axes" chart={chart} scales={scales} width={width} height={height} size={size} stroke={stroke} palette={palette} />;
  const colours = chart.series.map((series) => shape(palette, series.role));
  const xScale = { type: "linear", min: chart.x.min, max: chart.x.max } as const;
  const yScale = { type: "linear", min: chart.y.min, max: chart.y.max } as const;
  const said = (name: string, x: number, y: number | string) => (
    <Note palette={palette} size={size}>
      {name}: {textAt(chart.x, x)}, {typeof y === "number" ? textAt(chart.y, y) : y}
    </Note>
  );
  switch (chart.type) {
    case "line": {
      const data = chart.series.map((series, index) => ({ id: String(index), data: series.points.map(([x = 0, y = 0]) => ({ x, y })) }));
      return (
        <Line
          {...common}
          data={data}
          xScale={xScale}
          yScale={yScale}
          colors={colours}
          useMesh
          layers={[
            axes,
            ({ series, lineGenerator }) =>
              draw > 0 &&
              series.map((line) => (
                <path
                  key={line.id}
                  d={lineGenerator(line.data.map((point) => point.position)) ?? ""}
                  fill="none"
                  stroke={colours[Number(line.id)]}
                  strokeWidth={stroke}
                  strokeLinejoin="round"
                  strokeLinecap="round"
                  pathLength={1000}
                  strokeDasharray={draw < 1 ? `${draw * 1000} 2000` : undefined}
                />
              )),
            "mesh",
          ]}
          tooltip={({ point }) => said(chart.series[Number(point.seriesId)]?.name ?? "", Number(point.data.x), Number(point.data.y))}
        />
      );
    }
    case "scatter": {
      const data = chart.series.map((series, index) => ({ id: String(index), data: series.points.map(([x = 0, y = 0]) => ({ x, y })) }));
      return (
        <ScatterPlot
          {...common}
          data={data}
          xScale={xScale}
          yScale={yScale}
          colors={({ serieId }) => colours[Number(serieId)] ?? "none"}
          nodeSize={stroke * 4 * draw}
          blendMode="normal"
          nodeComponent={({ node }) => <circle cx={node.x} cy={node.y} r={node.size / 2} fill={node.color} opacity={0.8} />}
          layers={[axes, "nodes", "mesh"]}
          tooltip={({ node }) => said(chart.series[Number(node.serieId)]?.name ?? "", Number(node.data.x), Number(node.data.y))}
        />
      );
    }
    case "bar": {
      const places = cells(chart, 0);
      const data: BarDatum[] = places.map((place) => ({
        place,
        ...Object.fromEntries(chart.series.map((series, index) => [String(index), series.points.find(([x]) => x === place)?.[1] ?? 0])),
      }));
      const gaps = places.slice(1).map((place, index) => place - (places[index] ?? 0));
      const thick = ((Math.min(chart.x.max - chart.x.min, ...gaps) / (chart.x.max - chart.x.min)) * width * 0.8) / Math.max(1, chart.series.length);
      const ground = scales.y(Math.min(Math.max(0, chart.y.min), chart.y.max));
      // Places on the axis are numbers, and Nivo only knows names in a row.
      const OneBar = ({ bar, tooltip: Tip }: BarItemProps<BarDatum>) => {
        const { showTooltipFromEvent, hideTooltip } = useTooltip();
        const index = Number(bar.data.id);
        const top = ground + (scales.y(Number(bar.data.value ?? 0)) - ground) * draw;
        const left = scales.x(Number(bar.data.indexValue)) + (index - chart.series.length / 2) * thick;
        return (
          <rect
            x={left}
            y={Math.min(top, ground)}
            width={thick}
            height={Math.abs(top - ground)}
            fill={bar.color}
            onMouseMove={(event) => showTooltipFromEvent(<Tip {...bar.data} color={bar.color} label={bar.label} value={Number(bar.data.value)} />, event)}
            onMouseLeave={hideTooltip}
          />
        );
      };
      return (
        <Bar
          {...common}
          data={data}
          keys={chart.series.map((_, index) => String(index))}
          indexBy="place"
          groupMode="grouped"
          colors={({ id }) => colours[Number(id)] ?? "none"}
          valueScale={{ type: "linear", min: chart.y.min, max: chart.y.max }}
          layers={[axes, "bars"]}
          barComponent={OneBar}
          tooltip={({ id, value, indexValue }) => said(chart.series[Number(id)]?.name ?? "", Number(indexValue), value)}
        />
      );
    }
    case "heatmap": {
      const [columns, rows] = [cells(chart, 0), cells(chart, 1).reverse()];
      const points = new Map(chart.series.flatMap((series) => series.points.map(([x = 0, y = 0, value = 0]) => [`${x} ${y}`, value] as const)));
      const values = [...points.values()];
      const [low, high] = [Math.min(...values), Math.max(...values)];
      const colour = colours[0] ?? "none";
      const data = rows.map((y) => ({ id: String(y), data: columns.map((x) => ({ x: String(x), y: points.get(`${x} ${y}`) ?? null })) }));
      const shown = columns.length * draw;
      return (
        <HeatMap
          {...common}
          data={data}
          layers={[axes, "cells"]}
          enableLabels={false}
          emptyColor="transparent"
          colors={({ value, data: cell }) => {
            if (value === null || columns.indexOf(Number(cell.x)) >= shown) return "transparent";
            return `color-mix(in srgb, ${colour} ${Math.round((100 * (value - low)) / (high - low || 1))}%, ${palette.shapes.paper})`;
          }}
          tooltip={({ cell }) => said(chart.series[0]?.name ?? "", Number(cell.data.x), `${textAt(chart.y, Number(cell.serieId))}, ${cell.value ?? ""}`)}
        />
      );
    }
  }
}

/** A value in the words of its axis, if it has a mark there. */
function textAt(axis: Axis, value: number): string {
  return axis.ticks.find((tick) => tick.at === value)?.text ?? String(value);
}

function Axes({ chart, scales, width, height, size, stroke, palette }: { chart: Chart; scales: Scales; width: number; height: number; size: number; stroke: number; palette: Palette }) {
  const thin = Math.min(stroke, 2);
  const text = (x: number, y: number, content: string, anchor: "start" | "middle" | "end", key: string, role: "ink" | "muted" = "muted") => (
    <text key={key} x={x} y={y} fontSize={size} fill={palette.letters[role]} textAnchor={anchor} dominantBaseline="central">
      {content}
    </text>
  );
  return (
    <g>
      {chart.y.ticks.map((tick, index) => (
        <g key={index}>
          {chart.type !== "heatmap" && (
            <line x1={0} x2={width} y1={scales.y(tick.at)} y2={scales.y(tick.at)} stroke={palette.shapes.muted} strokeWidth={thin} opacity={0.3} />
          )}
          {text(-size / 2, scales.y(tick.at), tick.text, "end", "text")}
        </g>
      ))}
      {chart.x.ticks.map((tick, index) => text(scales.x(tick.at), height + size, tick.text, "middle", `x${index}`))}
      <line x1={0} x2={width} y1={height} y2={height} stroke={palette.shapes.muted} strokeWidth={thin} />
      {chart.x.label && text(width / 2, height + size * 2.4, chart.x.label, "middle", "xlabel", "ink")}
      {chart.y.label && text(0, -size * 1.2, chart.y.label, "start", "ylabel", "ink")}
      {chart.series.length > 1 &&
        namesOf(chart, scales, size).map(({ at, name, role }, index) => (
          <g key={`name${index}`}>
            <circle cx={width + size * 0.75} cy={at} r={size / 4} fill={shape(palette, role)} />
            {text(width + size * 1.3, at, name, "start", "text", "ink")}
          </g>
        ))}
    </g>
  );
}

/** Each series is named beside its last point, or in rows at the right for bars and dots. */
function namesOf(chart: Chart, scales: Scales, size: number) {
  let free = -Infinity;
  return chart.series
    .map((series, index) => ({
      ...series,
      wish: chart.type === "line" ? scales.y(series.points.at(-1)?.[1] ?? 0) : index * size * TEXT_LINE + size / 2,
    }))
    .sort((a, b) => a.wish - b.wish)
    .map((series) => {
      const at = Math.max(series.wish, free);
      free = at + size * TEXT_LINE;
      return { at, name: series.name, role: series.role };
    });
}

function Note({ palette, size, children }: { palette: Palette; size: number; children: React.ReactNode }) {
  return (
    <div className="gm-note" style={{ background: palette.shapes.paper, color: palette.letters.ink, borderColor: palette.shapes.muted, fontSize: size }}>
      {children}
    </div>
  );
}

function themeOf(palette: Palette, size: number) {
  return { text: { fontSize: size, fill: palette.letters.ink, fontFamily: "inherit" } };
}
