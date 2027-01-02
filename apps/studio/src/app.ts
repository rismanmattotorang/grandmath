/** Studio as a small app: what `src-tauri` offers beyond a browser. */
import { type Scene, loadScene } from "@grandmath/stage";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { z } from "zod";

/** The address when the desktop app serves Studio with a scene (`GM-WEB-2`). */
const SERVED = "scene";

/** The scene that Studio was started with. */
export async function startScene(): Promise<Scene | undefined> {
  if (isTauri()) {
    const text = z.string().nullable().parse(await invoke("named_scene"));
    return text === null ? undefined : loadScene(text);
  }
  if (window.location.hash.slice(1) !== SERVED) return undefined;
  const reply = await fetch("./scene.json");
  if (!reply.ok) throw new Error("There is none.");
  return loadScene(await reply.text());
}

/** Saves a scene where the learner says, or as a download in a browser. Says whether it was saved. */
export async function saveScene(name: string, text: string): Promise<boolean> {
  if (isTauri()) return z.boolean().parse(await invoke("save_scene", { name, text }));
  const address = URL.createObjectURL(new Blob([text], { type: "application/json" }));
  const link = document.createElement("a");
  link.href = address;
  link.download = `${name}.scene.json`;
  link.click();
  setTimeout(() => URL.revokeObjectURL(address), 10_000);
  return true;
}

/** Errors from the app's commands are plain text. */
export function reason(error: unknown): string {
  if (typeof error === "string") return error;
  return error instanceof Error ? error.message : "";
}
