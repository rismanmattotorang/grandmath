// The stage: a scene with its timeline, steps and questions, by mouse and by keyboard.
import { AnimatePresence, motion, useReducedMotion } from "motion/react";
import { type KeyboardEvent, type ReactNode, useEffect, useId, useRef, useState } from "react";
import { stepAt } from "./evaluate.ts";
import { type Player, usePlayer } from "./playhead.ts";
import { type Anchor, type Scene, STATUS } from "./scene.ts";
import { Prose } from "./Prose.tsx";
import { SceneView } from "./SceneView.tsx";

export interface StageProps {
  scene: Scene;
  dark?: boolean;
  /** Opens the source of a step. Without it the place is only named. */
  onAnchor?: (anchor: Anchor) => void;
  onSelect?: (node: string) => void;
  onTick?: (tick: number) => void;
  /** For a host that steers the stage. */
  onPlayer?: (player: Player) => void;
  /** What the learner can change, below the picture. */
  children?: ReactNode;
}

export function Stage({ scene, dark = false, onAnchor, onSelect, onTick, onPlayer, children }: StageProps) {
  const still = useReducedMotion() ?? false;
  const player = usePlayer(scene, still);
  const { tick, playing, waiting } = player;
  useEffect(() => onTick?.(tick), [onTick, tick]);
  useEffect(() => onPlayer?.(player));
  const number = stepAt(scene, tick);
  const step = scene.steps[number];
  const [transcript, setTranscript] = useState(false);
  const transcriptId = useId();
  const atStart = tick === 0 && !playing;

  const onKeyDown = (event: KeyboardEvent) => {
    // Space and Enter on a button belong to the button.
    const onControl = event.target instanceof Element && event.target.closest("button, input, a, select, textarea") !== null;
    if (event.key === " " && !onControl) player.toggle();
    else if (event.key === "ArrowRight" && !isRange(event.target)) player.forward();
    else if (event.key === "ArrowLeft" && !isRange(event.target)) player.back();
    else if (event.key === "Enter" && !onControl && step?.anchor && onAnchor) onAnchor(step.anchor);
    else return;
    event.preventDefault();
  };

  return (
    <section className={`gm-stage ${dark ? "gm-dark" : "gm-light"}`} aria-label={scene.title} tabIndex={0} onKeyDown={onKeyDown}>
      <div className="gm-picture">
        <SceneView scene={scene} tick={tick} dark={dark} onSelect={onSelect} />
        <AnimatePresence>
          {atStart && (
            <motion.button type="button" className="gm-cover" onClick={player.toggle} exit={{ opacity: 0 }} transition={{ duration: still ? 0 : 0.2 }}>
              <span className="gm-cover-play" aria-hidden>
                <PlayIcon />
              </span>
              <span className="gm-cover-title">{scene.title}</span>
              {scene.summary && <span className="gm-cover-summary">{scene.summary}</span>}
              <span className="gm-small">Space plays and pauses. The arrow keys move one step.</span>
            </motion.button>
          )}
        </AnimatePresence>
      </div>
      <div className="gm-controls">
        <button type="button" aria-label="Step back" onClick={player.back}>
          <ArrowIcon back />
        </button>
        <button type="button" aria-label={playing ? "Pause" : "Play"} onClick={player.toggle}>
          {playing ? <PauseIcon /> : <PlayIcon />}
        </button>
        <button type="button" aria-label="Step forward" onClick={player.forward}>
          <ArrowIcon />
        </button>
        <Timeline scene={scene} player={player} />
        <span className="gm-small gm-clock">
          {clock(tick)} / {clock(scene.duration)}
        </span>
      </div>
      {children}
      {step && (
        <div className="gm-explanation" aria-live={playing ? "off" : "polite"}>
          <p className="gm-small">
            Step {number + 1} of {scene.steps.length}
          </p>
          <h2>{step.title}</h2>
          {step.say && <p><Prose text={step.say} /></p>}
          {step.ask && (
            <div className="gm-question">
              <p><Prose text={step.ask} /></p>
              {waiting && (
                <button type="button" className="gm-button" onClick={player.toggle}>
                  Show me
                </button>
              )}
            </div>
          )}
          {step.anchor && onAnchor && (
            <button type="button" className="gm-button" onClick={() => step.anchor && onAnchor(step.anchor)}>
              Open {step.anchor.declaration ?? step.anchor.path}
            </button>
          )}
          {step.anchor && !onAnchor && <p className="gm-small">Source: {step.anchor.declaration ?? step.anchor.path}</p>}
        </div>
      )}
      <footer className="gm-footer">
        <span className="gm-small">{STATUS[scene.source.status]}</span>
        <button type="button" className="gm-link" aria-expanded={transcript} aria-controls={transcriptId} onClick={() => setTranscript(!transcript)}>
          {transcript ? "Hide transcript" : "Transcript"}
        </button>
      </footer>
      {transcript && (
        <ol id={transcriptId} className="gm-transcript">
          {scene.steps.map((step) => (
            <li key={step.t}>
              <button type="button" className="gm-link" onClick={() => player.seek(step.t)}>
                {step.title}
              </button>
              {step.say && <p><Prose text={step.say} /></p>}
              {step.ask && <p>Question: <Prose text={step.ask} /></p>}
            </li>
          ))}
        </ol>
      )}
    </section>
  );
}

function Timeline({ scene, player }: { scene: Scene; player: Player }) {
  const bar = useRef<HTMLInputElement>(null);
  const share = (tick: number) => `${(100 * tick) / scene.duration}%`;
  return (
    <div className="gm-timeline">
      <div className="gm-rail">
        <div className="gm-done" style={{ width: share(player.tick) }} />
        {scene.steps.map((step) => (
          <span key={step.t} style={{ left: share(step.t) }} />
        ))}
      </div>
      <input
        ref={bar}
        type="range"
        aria-label="Time"
        aria-valuetext={`${clock(player.tick)}, ${scene.steps[stepAt(scene, player.tick)]?.title ?? ""}`}
        min={0}
        max={scene.duration}
        value={player.tick}
        onChange={(event) => player.seek(Number(event.target.value))}
      />
    </div>
  );
}

function isRange(target: EventTarget): boolean {
  return target instanceof HTMLInputElement;
}

export function clock(tick: number): string {
  const seconds = Math.floor(tick / 1000);
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}.${Math.floor((tick % 1000) / 100)}`;
}

const PlayIcon = () => (
  <svg viewBox="0 0 16 16" aria-hidden>
    <path d="M4 2.5v11l9-5.5z" fill="currentColor" />
  </svg>
);
const PauseIcon = () => (
  <svg viewBox="0 0 16 16" aria-hidden>
    <path d="M4 3h3v10H4zM9 3h3v10H9z" fill="currentColor" />
  </svg>
);
const ArrowIcon = ({ back = false }: { back?: boolean }) => (
  <svg viewBox="0 0 16 16" aria-hidden>
    <path d={back ? "M10 3L5 8l5 5" : "M6 3l5 5-5 5"} fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" />
  </svg>
);
