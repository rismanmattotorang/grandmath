/-! Accelerators: when offloading pays, and when splitting work changes nothing. -/
namespace GrandMath.Compute

/-- Theorem 14: with per-item cost `a` on the processor, `g < a` on a device and fixed
transfer cost `b`, offloading `n` items wins exactly when `b < (a - g) * n`. -/
theorem offload_iff (a g b n : Nat) (h : g < a) : b + g * n < a * n ↔ b < (a - g) * n := by
  have hle : g * n ≤ a * n := Nat.mul_le_mul_right n (Nat.le_of_lt h)
  rw [Nat.sub_mul]
  omega

/-- The cheapest backend, with the processor as the default when no device is present. -/
def pick {B : Type} (cost : B → Nat) (cpu : B) : List B → B
  | [] => cpu
  | b :: bs => let r := pick cost cpu bs; if cost b < cost r then b else r

/-- Theorem 15: dispatch always returns a backend, and no available one is cheaper. -/
theorem pick_optimal {B : Type} (cost : B → Nat) (cpu : B) (bs : List B) :
    (pick cost cpu bs = cpu ∨ pick cost cpu bs ∈ bs) ∧ cost (pick cost cpu bs) ≤ cost cpu ∧
    ∀ b ∈ bs, cost (pick cost cpu bs) ≤ cost b := by
  induction bs with
  | nil => simp [pick]
  | cons b bs ih =>
    obtain ⟨h1, h2, h3⟩ := ih
    simp only [pick]
    split
    · rename_i hlt
      refine ⟨.inr (by simp), by omega, ?_⟩
      intro x hx
      rcases List.mem_cons.mp hx with rfl | hx
      · exact Nat.le_refl _
      · have := h3 x hx; omega
    · rename_i hge
      refine ⟨h1.imp id (List.mem_cons_of_mem _), h2, ?_⟩
      intro x hx
      rcases List.mem_cons.mp hx with rfl | hx
      · omega
      · exact h3 x hx

/-- Theorem 16: for an associative operation with a unit, reducing chunks separately and
then combining them equals the serial reduction. Floating-point addition is not
associative, so results that must be identical use integers or fixed chunking. -/
theorem chunked_reduce {A : Type} (op : A → A → A) (e : A)
    (assoc : ∀ x y z, op (op x y) z = op x (op y z)) (unit : ∀ x, op e x = x)
    (chunks : List (List A)) :
    (chunks.map fun c => c.foldr op e).foldr op e = chunks.flatten.foldr op e := by
  have app : ∀ xs ys : List A, (xs ++ ys).foldr op e = op (xs.foldr op e) (ys.foldr op e) := by
    intro xs ys
    induction xs with
    | nil => simp [unit]
    | cons x xs ih => simp [ih, assoc]
  induction chunks with
  | nil => rfl
  | cons c cs ih => simp only [List.map_cons, List.foldr_cons, List.flatten_cons, app, ih]

end GrandMath.Compute
