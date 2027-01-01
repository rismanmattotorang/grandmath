/-
GrandMath trace, tier E. Evaluates a recursive function on sample arguments with Lean's own
definitional unfolding and prints every recursive call as one JSON object, in the order in
which the calls start. No value is made up: a call that cannot be evaluated is an error.

usage: lake env lean --run Trace.lean <Module> <function> <argument> ...
-/
import Lean
open Lean Meta

structure Call where
  parent : Option Nat
  arguments : Array String
  value : String := ""

structure Trace where
  calls : Array Call := #[]

/-- A picture with more calls than this cannot be read. -/
def mostCalls : Nat := 200

/-- Stands for the function in its own body. Lean knows nothing about it, so its calls stay
visible, also those of functions such as `Nat.gcd` that Lean computes at once. -/
def traced : Name := `traced_function

abbrev TraceM := StateRefT Trace MetaM

def shown (e : Expr) : MetaM String := do
  return (← ppExpr e).pretty

/-- The value of an expression in which the function does not occur any more. -/
def finish (e : Expr) : MetaM Expr := do
  let type ← whnf (← inferType e)
  if type.isConstOf ``Nat then
    match ← (evalNat (← whnf e)).run with
    | some n => return mkNatLit n
    | none => return ← whnf e
  reduce e (skipTypes := true) (skipProofs := true)

/-- A call of `f` with enough arguments and without variables, the innermost first. -/
partial def findCall (f : Name) (arity : Nat) (e : Expr) : Option Expr :=
  match e with
  | .mdata _ b => findCall f arity b
  | .proj _ _ b => findCall f arity b
  | .app .. =>
    let inner := e.getAppArgs.findSome? (findCall f arity)
    inner <|> if e.isAppOf f && e.getAppNumArgs == arity && !e.hasLooseBVars then some e else none
  | _ => none

mutual
partial def call (f : Name) (arity : Nat) (arguments : Array Expr) (parent : Option Nat) :
    TraceM Expr := do
  let at_ := (← get).calls.size
  if at_ ≥ mostCalls then throwError "the function calls itself more than {mostCalls} times"
  -- Types, instances and proofs say nothing to a reader.
  let infos := (← getFunInfo (mkConst f (← mkFreshLevelMVars (← getConstInfo f).levelParams.length))).paramInfo
  let mut words := #[]
  for h : i in [0:arguments.size] do
    let explicit := (infos[i]?.map (·.isExplicit)).getD true
    if explicit && !(← isProof arguments[i]) then words := words.push (← shown arguments[i])
  modify fun s => { s with calls := s.calls.push { parent, arguments := words } }
  let some equation ← getUnfoldEqnFor? f (nonRec := true) | throwError "{f} has no unfolding equation"
  let info ← getConstInfo equation
  let levels ← mkFreshLevelMVars info.levelParams.length
  let type ← instantiateForall (info.type.instantiateLevelParams info.levelParams levels) arguments
  let some (_, _, body) := type.eq? | throwError "{f} has an unusual equation"
  let body := body.replace fun
    | .const name levels => if name == f then some (.const traced levels) else none
    | _ => none
  let value ← evaluate f arity body at_
  let text ← shown value
  modify fun s => { s with calls := s.calls.modify at_ ({ · with value := text }) }
  return value

partial def evaluate (f : Name) (arity : Nat) (e : Expr) (at_ : Nat) : TraceM Expr := do
  let e ← whnf (← instantiateMVars e)
  match findCall traced arity e with
  | none =>
    if e.hasAnyFVar (fun _ => true) || (e.find? (·.isConstOf traced)).isSome then
      throwError "{f} calls itself in a way that cannot be shown"
    finish e
  | some found =>
    let arguments ← found.getAppArgs.mapM fun argument => do
      if ← isProof argument then return argument else finish argument
    let value ← call f arity arguments (some at_)
    evaluate f arity (e.replace fun part => if part == found then some value else none) at_
end

def trace (f : Name) (texts : List String) : MetaM (Array Call) := do
  let application ← Elab.Term.TermElabM.run' do
    let text := texts.foldl (fun s a => s!"{s} ({a})") s!"_root_.{f}"
    let syntax_ ← ofExcept (Parser.runParserCategory (← getEnv) `term text)
    let e ← Elab.Term.elabTermAndSynthesize syntax_ none
    instantiateMVars e
  unless application.isAppOf f do throwError "{f} does not take these arguments"
  if application.hasMVar then throwError "{f} needs more arguments"
  let arguments ← application.getAppArgs.mapM fun argument => do
    if ← isProof argument <||> isType argument <||> (return (← isClass? (← inferType argument)).isSome) then
      return argument
    finish argument
  let info ← getConstInfo f
  addDecl <| .axiomDecl { name := traced, levelParams := info.levelParams, type := info.type, isUnsafe := false }
  let (_, state) ← (call f arguments.size arguments none).run {}
  return state.calls

unsafe def main (args : List String) : IO UInt32 := do
  let module :: f :: texts := args | IO.eprintln "usage: Trace.lean <Module> <function> <argument> ..."; return 2
  enableInitializersExecution
  initSearchPath (← findSysroot)
  let env ← importModules #[{ module := module.toName }] {} (loadExts := true)
  let context : Core.Context := { fileName := "", fileMap := default, maxHeartbeats := 20000000000 }
  try
    let (calls, _) ← (trace f.toName texts).run'.toIO context { env }
    for c in calls do
      IO.println (Json.mkObj [
        ("parent", (c.parent.map (fun (n : Nat) => toJson n)).getD .null),
        ("arguments", toJson c.arguments), ("value", c.value)]).compress
    return 0
  catch e =>
    IO.eprintln e.toString
    return 1
