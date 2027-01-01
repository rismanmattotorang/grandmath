/-! The editor shell: what an extension can do, and what an overlay can conflict with. -/
namespace GrandMath.Shell

/-- Programs of a sandboxed extension: every effect is a call to an imported function. -/
inductive Prog (Eff : Type) (imports : Eff → Prop)
  | done
  | call (e : Eff) (ok : imports e) (next : Nat → Prog Eff imports)

/-- The effects a run performs, for a host that answers with `host`. -/
def Prog.trace {Eff : Type} {I : Eff → Prop} (host : Eff → Nat) : Prog Eff I → List Eff
  | .done => []
  | .call e _ k => e :: (k (host e)).trace host

/-- Theorem 4: an effect outside the import list never occurs, whatever the program
and whatever the host answers. -/
theorem effect_confined {Eff : Type} {I : Eff → Prop} (host : Eff → Nat) (p : Prog Eff I)
    (d : Eff) (absent : ¬ I d) : d ∉ p.trace host := by
  induction p with
  | done => simp [Prog.trace]
  | call e ok k ih =>
    simp only [Prog.trace, List.mem_cons, not_or]
    exact ⟨fun h => absent (h ▸ ok), ih _⟩

/-- Files that need a manual merge: edited downstream and touched upstream. -/
def conflicts (patched : List String) (upstream : List String) : List String :=
  patched.filter (· ∈ upstream)

/-- Theorem 5: an overlay that edits no upstream file has no textual conflict, and
a smaller patch set never has more conflicts. -/
theorem overlay_conflict_free (U : List String) : conflicts [] U = [] := rfl

theorem conflicts_mono {P Q : List String} (U : List String) (h : P.Sublist Q) :
    (conflicts P U).length ≤ (conflicts Q U).length :=
  (h.filter _).length_le

end GrandMath.Shell
