// The scene editor: the picture of one moment, with handles on every part of it.
import { type Prop, type Role, ROLES, type Scene, type SceneNode, SceneView, stepAt } from "@grandmath/stage";
import {
  Background,
  ConnectionMode,
  ControlButton,
  Controls,
  Handle,
  type Node,
  type NodeChangeset,
  type NodeProps,
  Position,
  ReactFlow,
  type ReactFlowInstance,
  ViewportPortal,
} from "@xyflow/react";
import "@xyflow/react/dist/style.css";
import { type KeyboardEvent, type ReactNode, useCallback, useId, useLayoutEffect, useRef, useState } from "react";
import { reason, saveScene } from "./app.ts";
import * as edit from "./edit.ts";

interface Box {
  x: number;
  y: number;
  w: number;
  h: number;
}
type PartNode = Node<{ label: string; joins: boolean }, "part">;

function Part({ data, selected }: NodeProps<PartNode>) {
  return (
    <div className={selected ? "part chosen" : "part"}>
      {data.joins && <Handle type="source" position={Position.Right} title="Pull an arrow to another shape" />}
    </div>
  );
}
const PARTS = { part: Part };

const same = (a: Box | undefined, b: Box) => a !== undefined && (["x", "y", "w", "h"] as const).every((side) => Math.abs(a[side] - b[side]) < 0.5);

/** Where each part of the picture is, in the units of the canvas divided by 1000. */
function useBoxes(scene: Scene, tick: number) {
  const picture = useRef<HTMLDivElement>(null);
  const [boxes, setBoxes] = useState<ReadonlyMap<string, Box>>(new Map());
  const measure = useCallback(() => {
    const canvas = picture.current?.querySelector(".gm-canvas");
    if (!canvas) return;
    const around = canvas.getBoundingClientRect();
    // The editor may have made the picture larger or smaller.
    const zoom = around.width / (canvas instanceof HTMLElement ? canvas.offsetWidth : around.width) || 1;
    const found = new Map<string, Box>();
    for (const element of canvas.querySelectorAll("[data-node]")) {
      const id = element.getAttribute("data-node");
      const at = element.getBoundingClientRect();
      if (id && !found.has(id)) {
        found.set(id, { x: (at.left - around.left) / zoom, y: (at.top - around.top) / zoom, w: at.width / zoom, h: at.height / zoom });
      }
    }
    setBoxes((known) => (known.size === found.size && [...found].every(([id, box]) => same(known.get(id), box)) ? known : found));
  }, []);
  useLayoutEffect(measure, [measure, scene, tick]);
  // Formulas and letters get their size when their fonts are there.
  useLayoutEffect(() => {
    const late = setTimeout(measure, 400);
    void document.fonts?.ready.then(measure);
    return () => clearTimeout(late);
  }, [measure, scene]);
  return { picture, boxes, measure };
}

export function Editor({ scene: first, dark, onDone }: { scene: Scene; dark: boolean; onDone: (scene: Scene) => void }) {
  const [history, setHistory] = useState<edit.History>(() => ({ now: edit.byHand(first), before: [], after: [] }));
  const [tick, setTick] = useState(0);
  const [chosen, setChosen] = useState<string>();
  const [told, setTold] = useState<string>();
  // While something is dragged, the picture follows, and the history gets one entry at the end.
  const [dragged, setDragged] = useState<Scene>();
  const drag = useRef<{ scene: Scene; x: number; y: number } | undefined>(undefined);
  const scene = dragged ?? history.now;
  const flow = useRef<ReactFlowInstance<PartNode>>(undefined);
  const showAll = () => {
    const [w, h] = [scene.canvas.w / 1000, scene.canvas.h / 1000];
    void flow.current?.fitBounds({ x: -0.04 * w, y: -0.04 * h, width: 1.08 * w, height: 1.08 * h });
  };
  const { picture, boxes, measure } = useBoxes(scene, tick);
  const node = scene.nodes.find((node) => node.id === chosen);

  const apply = (next: Scene | undefined): boolean => {
    if (!next) return false;
    const result = edit.checked(next);
    if ("problem" in result) {
      setTold(result.problem);
      return false;
    }
    setTold(undefined);
    setHistory(edit.change(history, result.scene));
    return true;
  };
  const add = (kind: edit.NewKind) => {
    const made = edit.addNode(history.now, kind);
    if (apply(made.scene)) setChosen(made.id);
  };
  const remove = (id: string) => {
    if (apply(edit.removeNode(history.now, id))) setChosen(undefined);
  };
  const back = () => setHistory(edit.undo(history));
  const forth = () => setHistory(edit.redo(history));
  const save = () => {
    saveScene(history.now.id, `${JSON.stringify(history.now, null, 1)}\n`).then(
      (saved) => setTold(saved ? "Saved." : undefined),
      (error: unknown) => setTold(`It could not be saved. ${reason(error)}`),
    );
  };

  const parts: PartNode[] = scene.nodes.flatMap((node) => {
    const box = boxes.get(node.id);
    if (!box || node.kind === "arrow") return [];
    return [
      {
        id: node.id,
        type: "part" as const,
        position: { x: box.x, y: box.y },
        // A thin line still needs something to take hold of.
        width: Math.max(box.w, 12),
        height: Math.max(box.h, 12),
        data: { label: node.id, joins: edit.canTouch(node) },
        ariaLabel: nameOf(node),
        selected: node.id === chosen,
        deletable: false,
      },
    ];
  });

  const onNodesChange = (changes: NodeChangeset<PartNode>) => {
    for (const change of changes.toArray()) {
      if (change.type === "select" && change.selected) setChosen(change.id);
      // The arrow keys move a part without dragging it.
      if (change.type === "position" && change.position && !drag.current) {
        const box = boxes.get(change.id);
        const by = [(change.position.x - (box?.x ?? 0)) * 1000, (change.position.y - (box?.y ?? 0)) * 1000] as const;
        if (box && (by[0] !== 0 || by[1] !== 0)) apply(edit.moveNode(history.now, change.id, tick, by));
      }
    }
  };

  const onKeyDown = (event: KeyboardEvent) => {
    const typing = event.target instanceof HTMLInputElement || event.target instanceof HTMLTextAreaElement || event.target instanceof HTMLSelectElement;
    const command = event.ctrlKey || event.metaKey;
    const letter = event.key.toLowerCase();
    if (command && letter === "s") save();
    else if (typing) return;
    else if (command && letter === "z") (event.shiftKey ? forth : back)();
    else if (command && letter === "y") forth();
    else if ((event.key === "Delete" || event.key === "Backspace") && chosen) remove(chosen);
    else return;
    event.preventDefault();
  };

  return (
    <main className="editor" onKeyDown={onKeyDown}>
      <h1 className="unseen">Edit {scene.title}</h1>
      <div className="tools" role="toolbar" aria-label="Edit">
        <span>Add</span>
        <button type="button" onClick={() => add("rect")}>Rectangle</button>
        <button type="button" onClick={() => add("circle")}>Circle</button>
        <button type="button" onClick={() => add("text")}>Text</button>
        <button type="button" onClick={() => add("math")}>Formula</button>
        <i />
        <button type="button" disabled={history.before.length === 0} onClick={back}>Undo</button>
        <button type="button" disabled={history.after.length === 0} onClick={forth}>Redo</button>
        <i />
        <button type="button" onClick={save}>Save</button>
        <button type="button" className="main" onClick={() => onDone(history.now)}>Play it</button>
      </div>
      <p className="told" role="status">{told}</p>
      <div className="desk">
        <ReactFlow<PartNode>
          nodes={parts}
          edges={[]}
          nodeTypes={PARTS}
          className={dark ? "dark" : "light"}
          connectionMode={ConnectionMode.Loose}
          onInit={(started) => {
            flow.current = started;
            showAll();
            measure();
          }}
          minZoom={0.1}
          deleteKeyCode={null}
          multiSelectionKeyCode={null}
          selectionKeyCode={null}
          onNodesChange={onNodesChange}
          onPaneClick={() => setChosen(undefined)}
          onNodeDragStart={(_, part) => {
            // The part has moved already when this is told, so its place comes from the picture.
            const { x, y } = boxes.get(part.id) ?? part.position;
            drag.current = { scene: history.now, x, y };
            setChosen(part.id);
          }}
          onNodeDrag={(_, part) => {
            const start = drag.current;
            if (start) setDragged(edit.moveNode(start.scene, part.id, tick, [(part.position.x - start.x) * 1000, (part.position.y - start.y) * 1000]));
          }}
          onNodeDragStop={() => {
            drag.current = undefined;
            apply(dragged);
            setDragged(undefined);
          }}
          onConnectEnd={(event, { fromNode }) => {
            // Anywhere on the other shape is good enough.
            const at = "changedTouches" in event ? event.changedTouches[0] : event;
            const under = at ? document.elementsFromPoint(at.clientX, at.clientY) : [];
            const target = under.map((element) => element.closest(".react-flow__node")?.getAttribute("data-id")).find((id) => id && id !== fromNode?.id);
            const made = fromNode && target ? edit.connect(history.now, fromNode.id, target) : undefined;
            if (made && apply(made.scene)) setChosen(made.id);
          }}
        >
          <Background gap={50} />
          <Controls showInteractive={false} showFitView={false}>
            <ControlButton onClick={showAll} title="Show all of it" aria-label="Show all of it">
              <svg viewBox="0 0 16 16" aria-hidden>
                <path d="M1 6V1h5M10 1h5v5M15 10v5h-5M6 15H1v-5" fill="none" stroke="currentColor" strokeWidth="2" />
              </svg>
            </ControlButton>
          </Controls>
          <ViewportPortal>
            <div ref={picture} className="paper" style={{ width: scene.canvas.w / 1000, height: scene.canvas.h / 1000 }}>
              <SceneView scene={scene} tick={tick} dark={dark} />
            </div>
          </ViewportPortal>
        </ReactFlow>
      </div>
      <aside>
        <Parts scene={scene} chosen={chosen} onChoose={setChosen} />
        {node ? (
          <Properties scene={scene} node={node} tick={tick} onChange={apply} onRemove={() => remove(node.id)} />
        ) : (
          <p className="quiet">Choose a part in the picture or in the list to change it. Pull at the dot on its side to draw an arrow.</p>
        )}
        <Steps scene={scene} tick={tick} onSeek={setTick} onChange={apply} />
      </aside>
      <Time scene={scene} tick={tick} chosen={chosen} onSeek={setTick} />
    </main>
  );
}

const KIND: Record<SceneNode["kind"], string> = {
  group: "Group",
  rect: "Rectangle",
  circle: "Circle",
  path: "Line",
  text: "Text",
  math: "Formula",
  arrow: "Arrow",
  code: "Code",
  graph: "Graph",
  matrix: "Matrix",
  chart: "Chart",
  surface3d: "Surface",
};

function nameOf(node: SceneNode): string {
  const words = node.text?.split("\n")[0]?.slice(0, 40);
  const ends = node.kind === "arrow" ? `${node.from} to ${node.to}` : undefined;
  return `${KIND[node.kind]}: ${words || ends || node.id}`;
}

/** A control with its name. */
function Line({ title, tall = false, children }: { title: string; tall?: boolean; children: (id: string) => ReactNode }) {
  const id = useId();
  return (
    <div className={tall ? "line tall" : "line"}>
      <label htmlFor={id}>{title}</label>
      {children(id)}
    </div>
  );
}

function Parts({ scene, chosen, onChoose }: { scene: Scene; chosen: string | undefined; onChoose: (id: string | undefined) => void }) {
  return (
    <Line title="Part">
      {(id) => (
      <select id={id} value={chosen ?? ""} onChange={(event) => onChoose(event.target.value || undefined)}>
        <option value="">None</option>
        {scene.nodes.map((node) => (
          <option key={node.id} value={node.id}>
            {nameOf(node)}
          </option>
        ))}
      </select>
      )}
    </Line>
  );
}

/** Lengths are shown in thousands of the scene's units, which are the pixels of its canvas. */
const MEASURES: { prop: Prop; title: string; per: number; kinds?: readonly string[] }[] = [
  { prop: "x", title: "From the left", per: 1000 },
  { prop: "y", title: "From the top", per: 1000 },
  { prop: "w", title: "Width", per: 1000, kinds: ["rect", "code", "chart", "surface3d"] },
  { prop: "h", title: "Height", per: 1000, kinds: ["rect", "chart", "surface3d"] },
  { prop: "r", title: "Radius", per: 1000, kinds: ["circle"] },
  { prop: "rotate", title: "Turn, degrees", per: 1000 },
  { prop: "scale", title: "Size, per cent", per: 10 },
  { prop: "opacity", title: "Visible, per cent", per: 10 },
  { prop: "draw", title: "Drawn, per cent", per: 10 },
  { prop: "strokeWidth", title: "Line width", per: 1000, kinds: ["rect", "circle", "path", "arrow"] },
];
const COLOURS: Record<Role, string> = { ink: "Ink", paper: "Paper", accent: "Marigold", rust: "Rust", teal: "Teal", muted: "Grey", none: "None" };

function Properties({ scene, node, tick, onChange, onRemove }: { scene: Scene; node: SceneNode; tick: number; onChange: (scene: Scene) => boolean; onRemove: () => void }) {
  const place = scene.nodes.indexOf(node);
  const arrow = node.kind === "arrow";
  const { text, size } = node;
  return (
    <section aria-label={nameOf(node)}>
      <h2>{nameOf(node)}</h2>
      {text !== undefined && (
        <Line tall title={node.kind === "math" ? "Formula in TeX" : "Words"}>
          {(id) => (
          <Field id={id} value={text} lines={node.kind === "code" ? 6 : 2} onCommit={(text) => onChange(edit.changeNode(scene, node.id, { text }))} />
          )}
        </Line>
      )}
      {size !== undefined && (
        <Line title="Letter size">
          {(id) => (
          <NumberField id={id} value={size / 1000} onCommit={(size) => onChange(edit.changeNode(scene, node.id, { size: Math.round(size * 1000) }))} />
          )}
        </Line>
      )}
      {MEASURES.filter(({ prop, kinds }) => (arrow ? ["opacity", "draw", "strokeWidth"].includes(prop) : !kinds || kinds.includes(node.kind))).map(({ prop, title, per }) => {
        const value = edit.valueOf(scene, node.id, prop, tick);
        const keys = edit.keysOf(scene, node.id, prop);
        const here = keys?.some((key) => key.t === tick) ?? false;
        return (
          <div className="line" key={prop}>
            <label htmlFor={`value-${prop}`}>{title}</label>
            <NumberField id={`value-${prop}`} value={value / per} onCommit={(next) => onChange(edit.setValue(scene, node.id, prop, tick, next * per))} />
            <button
              type="button"
              className="key"
              data-state={here ? "here" : keys ? "moves" : undefined}
              aria-pressed={here}
              aria-label={`${title}: ${here ? "forget the value at this moment" : "keep this value at this moment"}`}
              title={here ? "Forget the value at this moment" : "Keep this value at this moment. Then go to another moment and change it."}
              onClick={() => onChange(here ? edit.removeKey(scene, node.id, prop, tick) : edit.addKey(scene, node.id, prop, tick, value))}
            >
              ◆
            </button>
          </div>
        );
      })}
      {(["fill", "stroke"] as const).map((prop) =>
        (arrow && prop === "fill") || (prop === "stroke" && ["text", "math", "code"].includes(node.kind)) ? null : (
          <Line key={prop} title={prop === "fill" ? "Colour" : "Line colour"}>
            {(id) => (
            <select id={id} value={node[prop] ?? "none"} onChange={(event) => {
              const role = ROLES.find((role) => role === event.target.value);
              if (role) onChange(edit.changeNode(scene, node.id, { [prop]: role }));
            }}>
              {ROLES.map((role) => (
                <option key={role} value={role}>{COLOURS[role]}</option>
              ))}
            </select>
            )}
          </Line>
        ),
      )}
      <Line tall title="Description, for people who listen">
        {(id) => (
        <Field id={id} value={node.alt ?? ""} lines={2} onCommit={(alt) => onChange(edit.changeNode(scene, node.id, { alt }))} />
        )}
      </Line>
      <div className="row">
        <button type="button" disabled={place === scene.nodes.length - 1} onClick={() => onChange(edit.reorder(scene, node.id, 1))}>Forward</button>
        <button type="button" disabled={place === 0} onClick={() => onChange(edit.reorder(scene, node.id, -1))}>Backward</button>
        <button type="button" onClick={onRemove}>Delete</button>
      </div>
    </section>
  );
}

function Steps({ scene, tick, onSeek, onChange }: { scene: Scene; tick: number; onSeek: (tick: number) => void; onChange: (scene: Scene | undefined) => boolean }) {
  const at = stepAt(scene, tick);
  const step = scene.steps[at];
  const more = edit.addStep(scene, tick);
  return (
    <section aria-label="Steps">
      <h2>Step {at + 1} of {scene.steps.length}</h2>
      {step && (
        <>
          <Line tall title="Title">
            {(id) => (
            <Field id={id} key={`title-${step.t}`} value={step.title} lines={1} onCommit={(title) => onChange(edit.changeStep(scene, at, { title }))} />
            )}
          </Line>
          <Line tall title="Words">
            {(id) => (
            <Field id={id} key={`say-${step.t}`} value={step.say ?? ""} lines={3} onCommit={(say) => onChange(edit.changeStep(scene, at, { say }))} />
            )}
          </Line>
          <Line tall title="Question before it goes on">
            {(id) => (
            <Field id={id} key={`ask-${step.t}`} value={step.ask ?? ""} lines={2} onCommit={(ask) => onChange(edit.changeStep(scene, at, { ask }))} />
            )}
          </Line>
        </>
      )}
      <div className="row">
        <button type="button" disabled={at === 0} onClick={() => onSeek(scene.steps[at - 1]?.t ?? 0)}>Before</button>
        <button type="button" disabled={at === scene.steps.length - 1} onClick={() => onSeek(scene.steps[at + 1]?.t ?? tick)}>Next</button>
        <button type="button" disabled={!more} title="Go to a moment without a step first" onClick={() => onChange(more)}>New step here</button>
        <button type="button" disabled={at === 0} onClick={() => onChange(edit.removeStep(scene, at))}>Delete</button>
      </div>
      <h2>Scene</h2>
      <Line tall title="Title">
        {(id) => (
        <Field id={id} value={scene.title} lines={1} onCommit={(title) => onChange({ ...scene, title })} />
        )}
      </Line>
      <Line title="Length, seconds">
        {(id) => (
        <NumberField id={id} value={scene.duration / 1000} onCommit={(seconds) => onChange(edit.setDuration(scene, seconds * 1000))} />
        )}
      </Line>
    </section>
  );
}

function Time({ scene, tick, chosen, onSeek }: { scene: Scene; tick: number; chosen: string | undefined; onSeek: (tick: number) => void }) {
  const share = (t: number) => `${(100 * t) / scene.duration}%`;
  const keys = new Set(scene.tracks.filter((track) => track.node === chosen).flatMap((track) => track.keys.map((key) => key.t)));
  return (
    <div className="time">
      <span>{(tick / 1000).toFixed(1)} s</span>
      <div className="gm-timeline">
        <div className="gm-rail">
          <div className="gm-done" style={{ width: share(tick) }} />
          {scene.steps.map((step) => (
            <span key={step.t} style={{ left: share(step.t) }} />
          ))}
          {[...keys].map((t) => (
            <b key={t} style={{ left: share(t) }} aria-hidden />
          ))}
        </div>
        <input type="range" aria-label="Moment" aria-valuetext={`${(tick / 1000).toFixed(1)} seconds`} min={0} max={scene.duration} step={100} value={tick} onChange={(event) => onSeek(Number(event.target.value))} />
      </div>
    </div>
  );
}

/** Words that count when the learner leaves the field, so that undo takes back a sentence and not a letter. */
function Field({ value, lines, onCommit, id }: { value: string; lines: number; onCommit: (value: string) => boolean; id: string }) {
  const [draft, setDraft] = useState<string>();
  const end = () => {
    if (draft !== undefined && draft !== value) onCommit(draft);
    setDraft(undefined);
  };
  return <textarea id={id} rows={lines} value={draft ?? value} onChange={(event) => setDraft(event.target.value)} onBlur={end} />;
}

function NumberField({ value, onCommit, id }: { value: number; onCommit: (value: number) => boolean; id?: string }) {
  const [draft, setDraft] = useState<string>();
  const end = () => {
    const next = Number(draft);
    if (draft !== undefined && draft.trim() !== "" && Number.isFinite(next) && next !== value) onCommit(next);
    setDraft(undefined);
  };
  return (
    <input
      id={id}
      type="number"
      step="any"
      value={draft ?? Math.round(value * 1000) / 1000}
      onChange={(event) => setDraft(event.target.value)}
      onBlur={end}
      onKeyDown={(event) => {
        if (event.key === "Enter") end();
      }}
    />
  );
}
