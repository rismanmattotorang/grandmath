// Where playback is. The clock decides which tick is shown and nothing else: the picture at
// a tick does not depend on how the learner got there (`GM-SCENE-2`).
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { stepAt } from "./evaluate.ts";
import type { Scene } from "./scene.ts";

/** Ticks just before a step that follows a question. Playback waits there (`GM-STAGE-1`). */
export function waitsOf(scene: Scene): number[] {
  return scene.steps.flatMap((step, index) => {
    const next = scene.steps[index + 1];
    return step.ask !== undefined && next ? [next.t - 1] : [];
  });
}

/** The last tick of the step that shows at `tick`, where its animation has finished. */
export function endOfStep(scene: Scene, tick: number): number {
  const next = scene.steps[stepAt(scene, tick) + 1];
  return next ? next.t - 1 : scene.duration;
}

/** The start of this step, or of the one before when already near its start. */
export function stepBack(scene: Scene, tick: number): number {
  const step = stepAt(scene, tick);
  const start = scene.steps[step]?.t ?? 0;
  return tick - start > 500 ? start : (scene.steps[step - 1]?.t ?? 0);
}

export function stepForward(scene: Scene, tick: number): number {
  return scene.steps[stepAt(scene, tick) + 1]?.t ?? scene.duration;
}

export interface Player {
  tick: number;
  playing: boolean;
  /** Playback has stopped so that the learner can answer a question. */
  waiting: boolean;
  toggle: () => void;
  play: (rate?: number) => void;
  pause: () => void;
  seek: (tick: number) => void;
  forward: () => void;
  back: () => void;
}

/** With `still` a step shows its finished picture at once (`GM-A11Y-2`). */
export function usePlayer(scene: Scene, still: boolean): Player {
  const [tick, setTick] = useState(0);
  const [run, setRun] = useState<{ from: number; until: number; rate: number }>();
  const now = useRef(0);
  now.current = tick;
  const waits = useMemo(() => waitsOf(scene), [scene]);

  useEffect(() => {
    if (!run) return undefined;
    let [since, frame]: [number | undefined, number] = [undefined, 0];
    const advance = (time: number) => {
      since ??= time;
      const reached = run.from + Math.floor((time - since) * run.rate);
      if (reached >= run.until) {
        setTick(run.until);
        setRun(undefined);
      } else {
        setTick(reached);
        frame = requestAnimationFrame(advance);
      }
    };
    frame = requestAnimationFrame(advance);
    return () => cancelAnimationFrame(frame);
  }, [run]);

  const seek = useCallback(
    (wanted: number) => {
      const inside = Math.min(Math.max(0, Math.round(wanted)), scene.duration);
      setRun(undefined);
      setTick(still ? endOfStep(scene, inside) : inside);
    },
    [scene, still],
  );
  const play = useCallback(
    (rate = 1) => {
      const from = now.current >= scene.duration ? 0 : now.current;
      if (still) seek(now.current >= scene.duration ? 0 : stepForward(scene, now.current));
      else setRun({ from, until: waits.find((wait) => wait > from) ?? scene.duration, rate });
    },
    [scene, still, seek, waits],
  );
  const pause = useCallback(() => setRun(undefined), []);
  return {
    tick: Math.min(tick, scene.duration),
    playing: run !== undefined,
    waiting: run === undefined && waits.includes(tick),
    play,
    pause,
    seek,
    toggle: () => (run ? pause() : play()),
    forward: () => seek(stepForward(scene, now.current)),
    back: () => seek(stepBack(scene, now.current)),
  };
}
