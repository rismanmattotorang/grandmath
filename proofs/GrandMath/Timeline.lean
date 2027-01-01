/-! Timelines: seeking equals playing, composition is associative, easing stays in range. -/
namespace GrandMath.Timeline

/-- A state change at an integer tick. -/
structure Event (S : Type) where
  tick : Nat
  apply : S → S

def run {S : Type} (s : S) (es : List (Event S)) : S := es.foldl (fun s e => e.apply s) s

/-- The state at tick `t`, computed from the start. -/
def seek {S : Type} (s0 : S) (es : List (Event S)) (t : Nat) : S :=
  run s0 (es.filter fun e => e.tick ≤ t)

theorem filter_split {S : Type} (es : List (Event S)) (t u : Nat) (htu : t ≤ u)
    (sorted : es.Pairwise fun a b => a.tick ≤ b.tick) :
    es.filter (fun e => e.tick ≤ u) =
      es.filter (fun e => e.tick ≤ t) ++ es.filter (fun e => t < e.tick ∧ e.tick ≤ u) := by
  induction es with
  | nil => rfl
  | cons e es ih =>
    rw [List.pairwise_cons] at sorted
    have ih := ih sorted.2
    by_cases h : e.tick ≤ t
    · have h1 : e.tick ≤ u := Nat.le_trans h htu
      have h2 : ¬ t < e.tick := Nat.not_lt.mpr h
      simp [h, h1, h2, ih]
    · have empty : es.filter (fun e => decide (e.tick ≤ t)) = [] := by
        rw [List.filter_eq_nil_iff]
        intro x hx
        have := sorted.1 x hx
        simp; omega
      have h2 : t < e.tick := Nat.lt_of_not_le h
      rw [empty] at ih
      simp only [List.nil_append] at ih
      simp [List.filter_cons, h, h2, empty, ih]

/-- Theorem 8: playing on from tick `t` to tick `u` gives the state that seeking to `u`
gives. Scrubbing, pausing and resuming cannot drift. -/
theorem play_eq_seek {S : Type} (s0 : S) (es : List (Event S)) (t u : Nat) (htu : t ≤ u)
    (sorted : es.Pairwise fun a b => a.tick ≤ b.tick) :
    run (seek s0 es t) (es.filter fun e => t < e.tick ∧ e.tick ≤ u) = seek s0 es u := by
  rw [seek, seek, filter_split es t u htu sorted, run, run, run, List.foldl_append]

/-- A clip: a duration and the events it contains, relative to its own start. -/
structure Clip (S : Type) where
  dur : Nat
  events : List (Event S)

def shift {S : Type} (d : Nat) (es : List (Event S)) : List (Event S) :=
  es.map fun e => { e with tick := d + e.tick }

def Clip.seq {S : Type} (a b : Clip S) : Clip S :=
  ⟨a.dur + b.dur, a.events ++ shift a.dur b.events⟩

/-- Theorem 9: playing clips one after another is associative with the empty clip as
unit, so nested sequences can be flattened. -/
theorem seq_assoc {S : Type} (a b c : Clip S) : (a.seq b).seq c = a.seq (b.seq c) := by
  simp [Clip.seq, shift, Nat.add_assoc, Function.comp_def]

theorem seq_unit {S : Type} (a : Clip S) :
    a.seq ⟨0, []⟩ = a ∧ Clip.seq ⟨0, []⟩ a = a := by
  simp [Clip.seq, shift]

/-- Theorem 10: linear interpolation with integer weights, scaled by `d`, stays between
its endpoints, so tweened positions stay inside the laid-out bounding box. -/
theorem lerp_bounds (a b : Int) (k d : Nat) (hk : k ≤ d) (hab : a ≤ b) :
    a * d ≤ a * (d - k : Nat) + b * k ∧ a * (d - k : Nat) + b * k ≤ b * d := by
  obtain ⟨m, rfl⟩ := Nat.exists_eq_add_of_le hk
  have hk0 : (0 : Int) ≤ k := Int.natCast_nonneg k
  have hm0 : (0 : Int) ≤ m := Int.natCast_nonneg m
  have h1 := Int.mul_le_mul_of_nonneg_right hab hk0
  have h2 := Int.mul_le_mul_of_nonneg_right hab hm0
  have e : ((k + m - k : Nat) : Int) = m := by omega
  rw [e, Int.natCast_add, Int.mul_add, Int.mul_add]
  omega

end GrandMath.Timeline
