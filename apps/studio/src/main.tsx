import { loadScene, Parameters, type Scene, SceneError, Stage } from "@grandmath/stage";
import "@grandmath/stage/style.css";
import { lazy, Suspense, useEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import { createRoot } from "react-dom/client";
import { EMPTY, MOST_NODES } from "./edit.ts";
import { type Core, type Grade, loadCore, type Path, type Plan, type Topic } from "./core.ts";
import { reason, startScene } from "./app.ts";
import { SCENES } from "./scenes.ts";
import { Study } from "./Study.tsx";
import "./studio.css";

// Most learners never open it.
const Editor = lazy(() => import("./Editor.tsx").then((module) => ({ default: module.Editor })));

function useHash(): string {
  return useSyncExternalStore(
    (changed) => {
      window.addEventListener("hashchange", changed);
      return () => window.removeEventListener("hashchange", changed);
    },
    () => window.location.hash.slice(1),
  );
}

const night = window.matchMedia("(prefers-color-scheme: dark)");
function useNight(): boolean {
  return useSyncExternalStore(
    (changed) => {
      night.addEventListener("change", changed);
      return () => night.removeEventListener("change", changed);
    },
    () => night.matches,
  );
}

const RECORD = "grandmath.record";

/** The answers stay in this browser (`GM-LRN-3`). */
function useRecord(core: Core): { plan: Plan; answer: (topic: string, grade: Grade) => void } {
  const [record, setRecord] = useState(() => localStorage.getItem(RECORD) ?? "{}");
  const plan = useMemo(() => {
    try {
      return core.plan(record);
    } catch {
      // A record that cannot be read is left alone until the next answer replaces it.
      return core.plan("{}");
    }
  }, [core, record]);
  const answer = (topic: string, grade: Grade) => {
    let next: string;
    try {
      next = core.answer(record, topic, grade);
    } catch {
      next = core.answer("{}", topic, grade);
    }
    localStorage.setItem(RECORD, next);
    setRecord(next);
  };
  return { plan, answer };
}

function Lesson({ core, topic, dark, onGrade }: { core: Core; topic: Topic; dark: boolean; onGrade: (grade: Grade) => void }) {
  const [chosen, setChosen] = useState<Record<string, number>>({});
  const { scene, parameters } = useMemo(() => core.show(topic.lesson, chosen), [core, topic, chosen]);
  const titleOf = (id: string) => {
    const lesson = core.paths.flatMap((path) => path.topic).find((other) => other.id === id)?.lesson;
    return (lesson && core.lessons.get(lesson)?.title) ?? id;
  };
  return (
    <main className="topic">
      <div className="play">
        <Stage scene={scene} dark={dark}>
          <Parameters parameters={parameters} onChange={(id, value) => setChosen({ ...chosen, [id]: value })} />
        </Stage>
      </div>
      <Study topic={topic} needs={topic.needs.map((id) => ({ id, title: titleOf(id) }))} onGrade={onGrade} />
    </main>
  );
}

function Card({ core, topic, number, plan }: { core: Core; topic: Topic; number: number; plan: Plan }) {
  const card = core.lessons.get(topic.lesson);
  const learned = plan.learned.includes(topic.id);
  const next = Object.values(plan.next).includes(topic.id);
  const state = plan.due.includes(topic.id) ? "Review today" : learned ? "Learned" : next ? "Next" : undefined;
  return (
    <a href={`#${topic.id}`} data-state={learned ? "learned" : next ? "next" : undefined}>
      <small>
        {number}
        {state && <b>{state}</b>}
      </small>
      <strong>{card?.title}</strong>
      <span>{card?.summary}</span>
    </a>
  );
}

function PathShelf({ core, path, plan }: { core: Core; path: Path; plan: Plan }) {
  const done = path.topic.filter((topic) => plan.learned.includes(topic.id)).length;
  return (
    <section aria-labelledby={`path-${path.id}`}>
      <header>
        <h2 id={`path-${path.id}`}>{path.title}</h2>
        <p>{path.summary}</p>
        <progress max={path.topic.length} value={done} aria-label={`${done} of ${path.topic.length} topics learned`} />
      </header>
      <div className="shelf">
        {path.topic.map((topic, at) => (
          <Card key={topic.id} core={core} topic={topic} number={at + 1} plan={plan} />
        ))}
      </div>
    </section>
  );
}

/** What Studio starts with: a scene, or why it cannot be shown. */
interface Start {
  scene?: Scene | undefined;
  problem?: string;
}

function Studio({ core, start }: { core: Core; start: Start }) {
  const wanted = useHash();
  const system = useNight();
  const [chosen, setChosen] = useState<boolean>();
  const dark = chosen ?? system;
  const [opened, setOpened] = useState(start.scene);
  const [edited, setEdited] = useState<Scene>();
  const [problem, setProblem] = useState(start.problem);
  const picker = useRef<HTMLInputElement>(null);
  const { plan, answer } = useRecord(core);
  const topic = opened ? undefined : core.paths.flatMap((path) => path.topic).find((topic) => topic.id === wanted);
  const scene = opened ?? SCENES.find((scene) => scene.id === wanted);
  const title = topic ? core.lessons.get(topic.lesson)?.title : scene?.title;
  useEffect(() => {
    document.title = title ? `${title} · GrandMath` : "GrandMath Studio";
  }, [title]);
  useEffect(() => {
    document.documentElement.dataset.theme = dark ? "dark" : "light";
  }, [dark]);

  const open = async (file: File | undefined) => {
    if (!file) return;
    try {
      setOpened(loadScene(await file.text()));
      setEdited(undefined);
      setProblem(undefined);
    } catch (error) {
      setProblem(`${file.name} cannot be shown. ${error instanceof SceneError ? error.message : "It could not be read."}`);
    }
  };
  const edit = (scene: Scene) => {
    if (scene.nodes.length > MOST_NODES) {
      setProblem(`This scene has ${scene.nodes.length} parts. The editor takes up to ${MOST_NODES}.`);
      return;
    }
    setProblem(undefined);
    setEdited(scene);
  };
  const close = () => {
    setEdited(undefined);
    setOpened(undefined);
    window.location.hash = "";
  };

  return (
    <div className="studio">
      <header>
        {title || edited ? (
          <button type="button" onClick={close}>
            ← All lessons
          </button>
        ) : (
          <h1>GrandMath Studio</h1>
        )}
        <span />
        {scene && !edited && (
          <button type="button" onClick={() => edit(scene)}>
            Edit
          </button>
        )}
        <button type="button" onClick={() => picker.current?.click()}>
          Open a scene
        </button>
        <input ref={picker} type="file" accept=".json" hidden onChange={(event) => void open(event.target.files?.[0])} />
        <button type="button" onClick={() => setChosen(!dark)}>
          {dark ? "Light" : "Dark"}
        </button>
      </header>
      {problem && <p role="alert">{problem}</p>}
      {edited ? (
        <Suspense fallback={<p className="due">The editor is loading.</p>}>
          <Editor
            scene={edited}
            dark={dark}
            onDone={(scene) => {
              setEdited(undefined);
              setOpened(scene);
            }}
          />
        </Suspense>
      ) : topic ? (
        <Lesson key={topic.id} core={core} topic={topic} dark={dark} onGrade={(grade) => answer(topic.id, grade)} />
      ) : scene ? (
        <main className="play">
          <h1 className="unseen">{scene.title}</h1>
          <Stage key={scene.id} scene={scene} dark={dark} />
        </main>
      ) : (
        <main className="paths">
          {plan.due[0] && (
            <p className="due">
              {plan.due.length === 1 ? "One topic is" : `${plan.due.length} topics are`} ready for review. <a href={`#${plan.due[0]}`}>Start</a>
            </p>
          )}
          {core.paths.map((path) => (
            <PathShelf key={path.id} core={core} path={path} plan={plan} />
          ))}
          <section aria-labelledby="examples">
            <header>
              <h2 id="examples">Single scenes</h2>
              <p>Made from a file, and the same in the desktop app.</p>
            </header>
            <div className="shelf">
              <button type="button" onClick={() => edit(EMPTY)}>
                <strong>Make a scene</strong>
                <span>Draw shapes, words and formulas, and let them move.</span>
              </button>
              {SCENES.map((scene) => (
                <a key={scene.id} href={`#${scene.id}`}>
                  <strong>{scene.title}</strong>
                  <span>{scene.summary}</span>
                </a>
              ))}
            </div>
          </section>
        </main>
      )}
    </div>
  );
}

const element = document.getElementById("root");
if (element) {
  const root = createRoot(element);
  const start: Promise<Start> = startScene().then(
    (scene) => ({ scene }),
    (error: unknown) => ({ problem: `The scene cannot be shown. ${reason(error)}` }),
  );
  Promise.all([loadCore(), start]).then(
    ([core, start]) => root.render(<Studio core={core} start={start} />),
    (error: unknown) => root.render(<p role="alert">The lessons could not be loaded. {reason(error)}</p>),
  );
}
