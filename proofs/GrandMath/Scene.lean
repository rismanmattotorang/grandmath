/-! Scene documents: the codec loses nothing and level of detail hides nothing silently. -/
namespace GrandMath.Scene

/-- The abstract shape of a scene document. -/
inductive Doc
  | num (n : Int)
  | str (s : String)
  | arr (xs : List Doc)

inductive Tok
  | num (n : Int)
  | str (s : String)
  | arr (len : Nat)
  deriving DecidableEq

mutual
def enc : Doc → List Tok
  | .num n => [.num n]
  | .str s => [.str s]
  | .arr xs => .arr xs.length :: encs xs
def encs : List Doc → List Tok
  | [] => []
  | x :: xs => enc x ++ encs xs
end

mutual
def size : Doc → Nat
  | .num _ => 1
  | .str _ => 1
  | .arr xs => 1 + sizes xs
def sizes : List Doc → Nat
  | [] => 1
  | x :: xs => 1 + size x + sizes xs
end

mutual
def dec : Nat → List Tok → Option (Doc × List Tok)
  | 0, _ => none
  | _ + 1, .num n :: r => some (.num n, r)
  | _ + 1, .str s :: r => some (.str s, r)
  | f + 1, .arr k :: r => (decs f k r).map fun (xs, r) => (.arr xs, r)
  | _ + 1, [] => none
def decs : Nat → Nat → List Tok → Option (List Doc × List Tok)
  | 0, _, _ => none
  | _ + 1, 0, r => some ([], r)
  | f + 1, k + 1, r =>
    match dec f r with
    | none => none
    | some (x, r) => (decs f k r).map fun (xs, r) => (x :: xs, r)
end

mutual
theorem dec_enc (d : Doc) (f : Nat) (r : List Tok) (h : size d ≤ f) :
    dec f (enc d ++ r) = some (d, r) := by
  cases d with
  | num n => cases f <;> simp_all [size, enc, dec]
  | str s => cases f <;> simp_all [size, enc, dec]
  | arr xs =>
    cases f with
    | zero => simp [size] at h
    | succ f =>
      have := decs_encs xs f r (by simp [size] at h; omega)
      simp [enc, dec, this]
theorem decs_encs (xs : List Doc) (f : Nat) (r : List Tok) (h : sizes xs ≤ f) :
    decs f xs.length (encs xs ++ r) = some (xs, r) := by
  cases xs with
  | nil => cases f <;> simp_all [sizes, encs, decs]
  | cons x xs =>
    cases f with
    | zero => simp [sizes] at h
    | succ f =>
      simp only [sizes] at h
      have h1 := dec_enc x f (encs xs ++ r) (by omega)
      have h2 := decs_encs xs f r (by omega)
      simp [encs, decs, List.append_assoc, h1, h2]
end

/-- Theorem 6: decoding inverts encoding. -/
theorem round_trip (d : Doc) : dec (size d) (enc d) = some (d, []) := by
  simpa using dec_enc d (size d) [] (Nat.le_refl _)

/-- Corollary: two scenes with the same encoding are equal, so a content hash of the
encoding identifies the scene up to hash collisions. -/
theorem enc_injective {a b : Doc} (h : enc a = enc b) : a = b := by
  have ha := dec_enc a (size a + size b) [] (by omega)
  have hb := dec_enc b (size a + size b) [] (by omega)
  rw [h, hb] at ha
  simpa using ha.symm

/-- A cluster tree over declarations. -/
inductive Tree (α : Type)
  | leaf (a : α)
  | node (children : List (Tree α))

mutual
def leaves {α : Type} : Tree α → List α
  | .leaf a => [a]
  | .node cs => leavesF cs
def leavesF {α : Type} : List (Tree α) → List α
  | [] => []
  | t :: ts => leaves t ++ leavesF ts
end

theorem leavesF_append {α : Type} (a b : List (Tree α)) :
    leavesF (a ++ b) = leavesF a ++ leavesF b := by
  induction a with
  | nil => simp [leavesF]
  | cons t ts ih => simp [leavesF, ih, List.append_assoc]

/-- Open one cluster of the visible front, only if the result fits the budget. -/
def openCluster {α : Type} (budget : Nat) (pre cs post : List (Tree α)) : List (Tree α) :=
  if (pre ++ cs ++ post).length ≤ budget then pre ++ cs ++ post else pre ++ [.node cs] ++ post

/-- Theorem 7: opening a cluster keeps the front within budget and keeps every
declaration represented exactly once, in order. -/
theorem lod_invariant {α : Type} (budget : Nat) (pre cs post : List (Tree α))
    (h : (pre ++ [Tree.node cs] ++ post).length ≤ budget) :
    (openCluster budget pre cs post).length ≤ budget ∧
    leavesF (openCluster budget pre cs post) = leavesF (pre ++ [Tree.node cs] ++ post) := by
  unfold openCluster
  split
  · rename_i fits
    exact ⟨fits, by simp [leavesF_append, leavesF, leaves]⟩
  · exact ⟨h, rfl⟩

end GrandMath.Scene
