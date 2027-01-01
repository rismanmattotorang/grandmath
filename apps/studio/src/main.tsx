import { loadScene, type Scene, SceneError, Stage } from "@grandmath/stage";
import "@grandmath/stage/style.css";
import { useEffect, useRef, useState, useSyncExternalStore } from "react";
import { createRoot } from "react-dom/client";
import { LESSONS } from "./lessons.ts";
import "./studio.css";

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

function Studio() {
  const wanted = useHash();
  const system = useNight();
  const [chosen, setChosen] = useState<boolean>();
  const dark = chosen ?? system;
  const [opened, setOpened] = useState<Scene>();
  const [problem, setProblem] = useState<string>();
  const picker = useRef<HTMLInputElement>(null);
  const scene = opened ?? LESSONS.find((lesson) => lesson.id === wanted);
  useEffect(() => {
    document.title = scene ? `${scene.title} · GrandMath` : "GrandMath Studio";
    document.documentElement.dataset.theme = dark ? "dark" : "light";
  }, [scene, dark]);

  const open = async (file: File | undefined) => {
    if (!file) return;
    try {
      setOpened(loadScene(await file.text()));
      setProblem(undefined);
    } catch (error) {
      setProblem(`${file.name} cannot be shown. ${error instanceof SceneError ? error.message : "It could not be read."}`);
    }
  };
  const close = () => {
    setOpened(undefined);
    window.location.hash = "";
  };

  return (
    <div className="studio">
      <header>
        {scene ? (
          <button type="button" onClick={close}>
            ← All lessons
          </button>
        ) : (
          <h1>GrandMath Studio</h1>
        )}
        <span />
        <button type="button" onClick={() => picker.current?.click()}>
          Open a scene
        </button>
        <input ref={picker} type="file" accept=".json" hidden onChange={(event) => void open(event.target.files?.[0])} />
        <button type="button" onClick={() => setChosen(!dark)}>
          {dark ? "Light" : "Dark"}
        </button>
      </header>
      {problem && <p role="alert">{problem}</p>}
      {scene ? (
        <main className="play">
          <Stage key={scene.id} scene={scene} dark={dark} />
        </main>
      ) : (
        <main className="shelf">
          {LESSONS.map((lesson) => (
            <a key={lesson.id} href={`#${lesson.id}`}>
              <strong>{lesson.title}</strong>
              <span>{lesson.summary}</span>
              <small>
                {lesson.steps.length} steps, {Math.floor(lesson.duration / 1000)} s
              </small>
            </a>
          ))}
        </main>
      )}
    </div>
  );
}

const root = document.getElementById("root");
if (root) createRoot(root).render(<Studio />);
