// What a host and a stage say to each other (`SPECS.md`, section 5.4). A message from the
// host is checked before anything reads it, and unknown types are ignored.
import { z } from "zod";
import type { Anchor } from "./scene.ts";

export const PARAMETER = z.strictObject({
  id: z.string(),
  label: z.string(),
  min: z.number().int(),
  max: z.number().int(),
  step: z.number().int().positive(),
  value: z.number().int(),
  /** The value in words, such as "0.80" for 800. */
  text: z.string(),
});
export type Parameter = z.infer<typeof PARAMETER>;

const fromHost = z.discriminatedUnion("type", [
  z.object({ type: z.literal("load"), scene: z.unknown(), parameters: z.array(PARAMETER).default([]), keep: z.boolean().default(false) }),
  z.object({ type: z.literal("seek"), tick: z.number().int() }),
  z.object({ type: z.literal("play"), rate: z.number().positive().default(1) }),
  z.object({ type: z.literal("pause") }),
  z.object({ type: z.literal("theme"), dark: z.boolean() }),
]);
export type FromHost = z.infer<typeof fromHost>;

export type FromStage =
  | { type: "ready"; profile: "extended" }
  | { type: "tick"; tick: number }
  | { type: "select"; node: string }
  | ({ type: "openAnchor" } & Anchor)
  | { type: "set"; parameter: string; value: number }
  | { type: "error"; message: string };

/** The message, or undefined if this stage does not know it. */
export function readHostMessage(value: unknown): FromHost | undefined {
  const read = fromHost.safeParse(value);
  if (read.success) return read.data;
  console.warn("a message from the host was ignored", read.error.issues);
  return undefined;
}
