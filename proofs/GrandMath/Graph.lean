/-! Dependency graphs: minimal closure, acyclic layering and incremental rebuilds. -/
namespace GrandMath.Graph

variable {α : Type}

/-- `Reach E a b`: `b` is reachable from `a` along zero or more edges. -/
inductive Reach (E : α → α → Prop) : α → α → Prop
  | refl (a) : Reach E a a
  | step {a b c} : E a b → Reach E b c → Reach E a c

theorem Reach.trans {E : α → α → Prop} {a b c : α} (h : Reach E a b) (k : Reach E b c) :
    Reach E a c := by
  induction h with
  | refl => exact k
  | step e _ ih => exact .step e (ih k)

/-- Crates that a set of root crates pulls in. -/
def Closure (E : α → α → Prop) (R : α → Prop) (x : α) : Prop := ∃ r, R r ∧ Reach E r x

def Closed (E : α → α → Prop) (S : α → Prop) : Prop := ∀ a b, S a → E a b → S b

/-- Theorem 1: the closure contains the roots, is closed, and lies inside every closed
set that contains the roots. It is therefore the unique minimal build set. -/
theorem closure_least (E : α → α → Prop) (R : α → Prop) :
    (∀ r, R r → Closure E R r) ∧ Closed E (Closure E R) ∧
    ∀ S : α → Prop, (∀ r, R r → S r) → Closed E S → ∀ x, Closure E R x → S x := by
  refine ⟨fun r h => ⟨r, h, .refl r⟩, ?_, ?_⟩
  · rintro a b ⟨r, hr, h⟩ e
    exact ⟨r, hr, h.trans (.step e (.refl b))⟩
  · rintro S hR hS x ⟨r, hr, h⟩
    have key : ∀ a b, Reach E a b → S a → S b := by
      intro a b h
      induction h with
      | refl => exact id
      | step e _ ih => exact fun ha => ih (hS _ _ ha e)
    exact key r x h (hR r hr)

/-- Theorem 2: if every edge strictly lowers a rank, no node reaches itself through an
edge. The Lean kernel admits a declaration only after its dependencies, so such a rank
exists and layered drawing terminates. Compiled files do not record that order, so the
index recomputes it. -/
theorem ranked_acyclic (E : α → α → Prop) (rank : α → Nat)
    (h : ∀ a b, E a b → rank b < rank a) (a b : α) (e : E a b) : ¬ Reach E b a := by
  have mono : ∀ x y, Reach E x y → rank y ≤ rank x := by
    intro x y r
    induction r with
    | refl => exact Nat.le_refl _
    | step e _ ih => exact Nat.le_trans ih (Nat.le_of_lt (h _ _ e))
  intro r
  exact absurd (h a b e) (Nat.not_lt.mpr (mono b a r))

section Build
variable {C V : Type}

/-- The artifact of module `v`, computed from its content and its dependencies' artifacts. -/
def artifact (deps : Nat → List Nat) (topo : ∀ v, ∀ u ∈ deps v, u < v)
    (rule : Nat → C → List V → V) (content : Nat → C) (v : Nat) : V :=
  rule v (content v) ((deps v).attach.map fun ⟨u, _⟩ => artifact deps topo rule content u)
termination_by v
decreasing_by exact topo v u (by assumption)

/-- Theorem 3: if no module reachable from `v` changed, the cached artifact of `v` is
still right. Only the reverse closure of the changed modules needs work. -/
theorem incremental_sound (deps : Nat → List Nat) (topo : ∀ v, ∀ u ∈ deps v, u < v)
    (rule : Nat → C → List V → V) (c c' : Nat → C) (v : Nat)
    (same : ∀ u, Reach (fun a b => b ∈ deps a) v u → c u = c' u) :
    artifact deps topo rule c v = artifact deps topo rule c' v := by
  induction v using Nat.strongRecOn with
  | ind v ih =>
    rw [artifact, artifact, same v (.refl v)]
    congr 1
    apply List.map_congr_left
    rintro ⟨u, hu⟩ _
    exact ih u (topo v u hu) fun w hw => same w (.step hu hw)
end Build

end GrandMath.Graph
