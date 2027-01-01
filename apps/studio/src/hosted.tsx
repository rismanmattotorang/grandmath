// The stage inside the IDE. It shows what the host sends and reports back what the learner
// does (`GM-WEB-1`). It loads nothing by itself.
import { type FromStage, type Parameter, Parameters, type Player, readHostMessage, readScene, type Scene, Stage } from "@grandmath/stage";
import "@grandmath/stage/style.css";
import { useCallback, useEffect, useRef, useState } from "react";
import { flushSync } from "react-dom";
import { createRoot } from "react-dom/client";
import "./studio.css";

declare global {
  interface Window {
    /** Given by the webview. */
    ipc?: { postMessage: (message: string) => void };
    /** Called by the host with each message. */
    grandmath?: { receive: (message: unknown) => void };
  }
}

const say = (message: FromStage) => window.ipc?.postMessage(JSON.stringify(message));

function Hosted() {
  const [scene, setScene] = useState<Scene>();
  const [parameters, setParameters] = useState<Parameter[]>([]);
  const [dark, setDark] = useState(false);
  const player = useRef<Player>(undefined);
  useEffect(() => {
    window.grandmath = {
      receive: (value) => {
        const message = readHostMessage(value);
        switch (message?.type) {
          case "load":
            try {
              const next = readScene(message.scene);
              // The host may say "play" at once, so the stage must be there when this ends.
              flushSync(() => {
                setScene(next);
                setParameters(message.parameters);
              });
            } catch (error) {
              say({ type: "error", message: error instanceof Error ? error.message : "the scene cannot be shown" });
            }
            break;
          case "seek":
            player.current?.seek(message.tick);
            break;
          case "play":
            player.current?.play(message.rate);
            break;
          case "pause":
            player.current?.pause();
            break;
          case "theme":
            setDark(message.dark);
            document.documentElement.dataset.theme = message.dark ? "dark" : "light";
            break;
          case undefined:
            break;
        }
      },
    };
    say({ type: "ready", profile: "extended" });
  }, []);
  const onPlayer = useCallback((now: Player) => {
    player.current = now;
  }, []);
  const onTick = useCallback((tick: number) => say({ type: "tick", tick }), []);
  if (!scene) return null;
  return (
    <Stage
      key={scene.id}
      scene={scene}
      dark={dark}
      onPlayer={onPlayer}
      onTick={onTick}
      onSelect={(node) => say({ type: "select", node })}
      onAnchor={(anchor) => say({ type: "openAnchor", ...anchor })}
    >
      <Parameters parameters={parameters} onChange={(parameter, value) => say({ type: "set", parameter, value })} />
    </Stage>
  );
}

const root = document.getElementById("root");
if (root) createRoot(root).render(<Hosted />);
