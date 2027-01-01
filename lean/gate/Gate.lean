/-
GrandMath proof gate (`SPECS.md`, section 8.2). Compares two compiled versions of one
module: the original, in which a goal is still `sorry`, and the candidate. It trusts
nothing the candidate's compilation said:

* it loads both versions as data, without running any code of theirs,
* it sends every declaration of the candidate through Lean's kernel again,
* it compares statements as kernel terms and finds the axioms itself.

usage: lean --run Gate.lean <original folder> <candidate folder> <Module>
Prints one JSON object. Exit code 0 means that it ran, not that the proof was accepted.
-/
import Lean
import Lean.Replay
open Lean

namespace Gate

def allowedAxioms : List Name := [``propext, ``Quot.sound, ``Classical.choice]

structure Loaded where
  imports : Array Import
  constants : Std.HashMap Name ConstantInfo

/-- Reads one module of a folder and the modules it imports. -/
unsafe def load (base : SearchPath) (folder : String) (module : Name) : IO (Environment × Loaded) := do
  searchPathRef.set (⟨folder⟩ :: base)
  let env ← importModules #[{ module, importAll := true }] {} (loadExts := false)
  let some index := env.header.moduleNames.idxOf? module
    | throw <| IO.userError s!"module {module} was not loaded"
  let data := env.header.moduleData[index]!
  let constants := data.constNames.foldl (init := {}) fun found name =>
    match env.find? name with
    | some info => found.insert name info
    | none => found
  return (env, { imports := data.imports, constants })

def used (info : ConstantInfo) : Array Name :=
  info.type.getUsedConstants ++
    ((info.value? (allowOpaque := true)).map (·.getUsedConstants)).getD #[] ++
    match info with
    | .inductInfo i => i.ctors.toArray
    | .ctorInfo c => #[c.induct]
    | .recInfo r => r.all.toArray
    | _ => #[]

/-- The axioms that a constant rests on. Results for constants are shared between calls. -/
partial def axiomsOf (find : Name → Option ConstantInfo) (root : Name) : Array Name := Id.run do
  let mut seen : NameSet := {}
  let mut todo := #[root]
  let mut axioms := #[]
  while h : todo.size > 0 do
    let name := todo[todo.size - 1]
    todo := todo.pop
    if seen.contains name then continue
    seen := seen.insert name
    match find name with
    | some info =>
      if info matches .axiomInfo _ then axioms := axioms.push name
      todo := todo ++ used info
    | none => pure ()
  return axioms

/-- Whether two constants say the same. `withValue` also asks for the same body. -/
def same (a b : ConstantInfo) (withValue : Bool) : Bool :=
  a.levelParams == b.levelParams && a.type == b.type && a.isTheorem == b.isTheorem &&
  (!withValue || (a.value? (allowOpaque := true)) == (b.value? (allowOpaque := true)))

def problem (code : String) (name : Name) (detail : String := "") : Json :=
  Json.mkObj [("code", code), ("name", name.toString), ("detail", detail)]

def pretty (env : Environment) (e : Expr) : IO String := do
  try
    let (f, _) ← (Meta.ppExpr e).run' |>.toIO { fileName := "", fileMap := default } { env }
    pure f.pretty
  catch _ => pure (toString e)

unsafe def check (original candidate : String) (module : Name) : IO Json := do
  let base ← searchPathRef.get
  let (envA, a) ← load base original module
  let (_, b) ← load base candidate module
  let mut problems : Array Json := #[]
  unless a.imports.map (·.module) == b.imports.map (·.module) do
    problems := problems.push (problem "imports-changed" module)

  -- The kernel reads every declaration of the candidate again, on top of the original's
  -- imports. A compiled file that was tampered with fails here.
  searchPathRef.set base
  let fresh ← importModules a.imports {} (loadExts := false)
  let replayed? ← try
      let env ← fresh.toKernelEnv.replay b.constants
      pure (some env)
    catch error =>
      problems := problems.push (problem "kernel-rejected" module (toString error))
      pure none
  let some replayed := replayed? | return result #[] problems

  let findA (n : Name) := a.constants[n]? <|> envA.find? n
  let findB (n : Name) := replayed.find? n
  let unfinishedA (n : Name) := (axiomsOf findA n).contains ``sorryAx

  -- Everything the original already stated must still say the same.
  let mut targets : Array Json := #[]
  let mut checked : NameSet := {}
  for (name, info) in a.constants.toArray do
    if name.isInternalDetail then continue
    let some now := findB name
      | unless info.isUnsafe || info.isPartial do problems := problems.push (problem "missing" name)
        continue
    unless same info now false do
      problems := problems.push (problem "statement-changed" name)
      continue
    -- What the statement is built from must be unchanged too, body included.
    let mut todo := info.type.getUsedConstants
    if !info.isTheorem && !unfinishedA name then
      unless same info now true do problems := problems.push (problem "definition-changed" name)
      todo := todo ++ used info
    while h : todo.size > 0 do
      let part := todo[todo.size - 1]
      todo := todo.pop
      if checked.contains part then continue
      checked := checked.insert part
      let some before := a.constants[part]? | continue
      if before.isTheorem || unfinishedA part then continue
      match findB part with
      | some after =>
        unless same before after true do problems := problems.push (problem "definition-changed" part)
      | none => unless before.isUnsafe || before.isPartial do problems := problems.push (problem "missing" part)
      todo := todo ++ used before
    if unfinishedA name then
      let axioms := axiomsOf findB name
      unless axioms.contains ``sorryAx do
        for extra in axioms do
          unless allowedAxioms.contains extra do
            problems := problems.push (problem "forbidden-axiom" name extra.toString)
        targets := targets.push <| Json.mkObj [
          ("name", name.toString), ("statement", ← pretty envA info.type),
          ("axioms", Json.arr (axioms.map (Json.str ·.toString)))]
  for (name, info) in b.constants.toArray do
    if info matches .axiomInfo _ then
      if !a.constants.contains name then problems := problems.push (problem "new-axiom" name)
  problems := problems.foldl (init := #[]) fun kept p => if kept.contains p then kept else kept.push p
  if targets.isEmpty then problems := problems.push (problem "still-unfinished" module)
  return result targets problems
where
  result (targets problems : Array Json) : Json := Json.mkObj [
    ("accepted", problems.isEmpty && !targets.isEmpty),
    ("finished", Json.arr targets), ("problems", Json.arr problems),
    ("toolchain", Lean.versionString)]

end Gate

unsafe def main (args : List String) : IO UInt32 := do
  let [original, candidate, module] := args
    | IO.eprintln "usage: Gate.lean <original folder> <candidate folder> <Module>"; return 2
  initSearchPath (← findSysroot)
  IO.println (← Gate.check original candidate module.toName).compress
  return 0
