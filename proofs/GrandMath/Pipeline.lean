/-! Repository sync, the proof gate, and the Rust-to-Lean route. -/
namespace GrandMath.Pipeline

/-- Steps of one sync. Readers only follow `current`. -/
inductive Step | fetch | verify | swap | prune

structure Store (R : Type) where
  current : R
  staged : Option R
  verified : Bool

def Step.exec {R : Type} (new : R) (good : Bool) : Step → Store R → Store R
  | .fetch, s => { s with staged := some new, verified := false }
  | .verify, s => { s with verified := s.staged.isSome && good }
  | .swap, s => match s.staged, s.verified with
    | some r, true => { s with current := r }
    | _, _ => s
  | .prune, s => { s with staged := none, verified := false }

def protocol : List Step := [.fetch, .verify, .swap, .prune]

def runSteps {R : Type} (new : R) (good : Bool) (ss : List Step) (s : Store R) : Store R :=
  ss.foldl (fun s x => x.exec new good s) s

/-- Theorem 11a: after a crash at any point readers see the old revision or the new one. -/
theorem sync_atomic {R : Type} (new : R) (good : Bool) (n : Nat) (s : Store R) :
    (runSteps new good (protocol.take n) s).current = s.current ∨
    (runSteps new good (protocol.take n) s).current = new := by
  match n with
  | 0 => exact .inl rfl
  | 1 => exact .inl rfl
  | 2 => exact .inl rfl
  | 3 => cases good <;> simp [protocol, runSteps, Step.exec]
  | n + 4 => cases good <;> simp [protocol, runSteps, Step.exec]

/-- Theorem 11b: a second sync to the same revision changes nothing, and a revision that
fails verification is never published. -/
theorem sync_idempotent {R : Type} (new : R) (good : Bool) (s : Store R) :
    runSteps new good protocol (runSteps new good protocol s) = runSteps new good protocol s := by
  cases good <;> simp [protocol, runSteps, Step.exec]

theorem sync_rejects {R : Type} (new : R) (s : Store R) :
    (runSteps new false protocol s).current = s.current := by
  simp [protocol, runSteps, Step.exec]

/-- A candidate proof from any source: the statement it proves and the axioms it uses. -/
structure Candidate (Stmt Ax : Type) where
  stmt : Stmt
  axioms : List Ax
  kernelOk : Bool

def gate {Stmt Ax : Type} [DecidableEq Stmt] [DecidableEq Ax] (goal : Stmt) (allowed : List Ax)
    (c : Candidate Stmt Ax) : Bool :=
  c.kernelOk && decide (c.stmt = goal) && c.axioms.all (· ∈ allowed)

def search {Stmt Ax : Type} [DecidableEq Stmt] [DecidableEq Ax] (goal : Stmt) (allowed : List Ax)
    (model : Nat → Candidate Stmt Ax) : Nat → Option (Candidate Stmt Ax)
  | 0 => none
  | k + 1 => if gate goal allowed (model k) then some (model k) else search goal allowed model k

/-- Theorem 12: if the kernel only accepts valid proofs over the allowed axioms, then
whatever the model returns, an accepted candidate proves the goal itself. -/
theorem gate_sound {Stmt Ax : Type} [DecidableEq Stmt] [DecidableEq Ax] (Valid : Stmt → Prop)
    (goal : Stmt) (allowed : List Ax)
    (kernel : ∀ c : Candidate Stmt Ax, c.kernelOk = true → (∀ a ∈ c.axioms, a ∈ allowed) → Valid c.stmt)
    (model : Nat → Candidate Stmt Ax) (k : Nat) (c : Candidate Stmt Ax)
    (h : search goal allowed model k = some c) : c.stmt = goal ∧ Valid goal := by
  induction k with
  | zero => simp [search] at h
  | succ k ih =>
    rw [search] at h
    split at h
    · rename_i g
      cases h
      simp only [gate, Bool.and_eq_true, decide_eq_true_eq, List.all_eq_true] at g
      exact ⟨g.1.2, g.1.2 ▸ kernel _ g.1.1 g.2⟩
    · exact ih h

/-- Theorem 13: a specification proved about the translated Lean function holds for the
Rust function, provided the translation agrees with it on the precondition. -/
theorem spec_transfer {X Y : Type} (rust model : X → Option Y) (pre : X → Prop) (post : X → Y → Prop)
    (faithful : ∀ x, pre x → rust x = model x)
    (spec : ∀ x, pre x → ∃ y, model x = some y ∧ post x y) :
    ∀ x, pre x → ∃ y, rust x = some y ∧ post x y := fun x h => by
  rw [faithful x h]; exact spec x h

end GrandMath.Pipeline
