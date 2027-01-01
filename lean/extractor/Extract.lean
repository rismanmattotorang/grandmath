/-
GrandMath extractor, tier E. Reads compiled modules and prints one JSON object per
declaration. The order of the output is not a dependency order: on `Init` 42,026 of
743,417 references point forward. Consumers must sort topologically.

usage: lake env lean --run Extract.lean <Module.Prefix> [<import> ...]
       lake env lean --run Extract.lean --axioms <Module> <name> ...
-/
import Lean
open Lean

def kindOf : ConstantInfo → String
  | .axiomInfo _ => "axiom" | .defnInfo _ => "def" | .thmInfo _ => "theorem"
  | .opaqueInfo _ => "opaque" | .quotInfo _ => "quot" | .inductInfo _ => "inductive"
  | .ctorInfo _ => "constructor" | .recInfo _ => "recursor"

def deps (c : ConstantInfo) : NameSet × NameSet :=
  let t := c.type.getUsedConstantsAsSet
  let v := (c.value? (allowOpaque := true)).map (·.getUsedConstantsAsSet) |>.getD {}
  (t, v.toList.foldl (fun s n => if t.contains n then s else s.insert n) {})

def findLine (env : Environment) (name : Name) : IO (Option Nat) := do
  let (ranges, _) ← (findDeclarationRanges? name : CoreM _).toIO { fileName := "", fileMap := default } { env }
  return ranges.map (·.range.pos.line)

def names (s : NameSet) : Json := Json.arr (s.toList.map (Json.str ·.toString)).toArray

/-- What a theorem rests on in the end. -/
def printAxioms (env : Environment) (names : List Name) : IO Unit := do
  for name in names do
    unless env.contains name do throw <| IO.userError s!"there is no declaration {name}"
    let (axioms, _) ← (collectAxioms name : CoreM _).toIO { fileName := "", fileMap := default } { env }
    IO.println (Json.mkObj [("name", name.toString),
      ("axioms", toJson (axioms.map Name.toString))]).compress

unsafe def main (args : List String) : IO Unit := do
  enableInitializersExecution
  if let "--axioms" :: module :: declarations := args then
    initSearchPath (← findSysroot)
    let env ← importModules #[{ module := module.toName }] {} (loadExts := true)
    return ← printAxioms env (declarations.map String.toName)
  let pre := (args.headD "Init").toName
  let imports := if args.length > 1 then args.tail.map String.toName else [pre]
  initSearchPath (← findSysroot)
  let env ← importModules (imports.toArray.map ({ module := · })) {} (loadExts := true)
  let out ← IO.getStdout
  for i in [0:env.header.moduleNames.size] do
    let m := env.header.moduleNames[i]!
    unless pre.isPrefixOf m do continue
    for c in env.header.moduleData[i]!.constants do
      if c.name.isInternal then continue
      let (t, v) := deps c
      let doc ← findDocString? env c.name
      let type ← try
          let (f, _) ← (Meta.ppExpr c.type).run' |>.toIO { fileName := "", fileMap := default } { env }
          pure f.pretty
        catch _ => pure (toString c.type)
      out.putStrLn <| (Json.mkObj [
        ("name", c.name.toString), ("kind", kindOf c), ("module", m.toString),
        ("type", type), ("line", ((← findLine env c.name).map toJson).getD .null), ("doc", (doc.map Json.str).getD .null),
        ("usesInType", names t), ("usesInValue", names v)]).compress
