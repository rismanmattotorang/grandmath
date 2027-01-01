# Measured inputs (1 January 2027)

| Repository | Commit |
|---|---|
| zed-industries/zed 1.36.0 | a83ce67129ca2ba66addf5f5707cd2aa775f9f5b |
| zed-industries/gpui 0.3.0 | 17109f07a5a7f75b484de73404341b40497c957a (Zed pins ae352876) |
| constantterm/gln | 9924a353b78b2920c20fdf585ae0e302d6206451 |
| openai/math | a2bbc6fd79ca59f967fa6599169d1e688ca75185 |
| leanprover-community/riemann-hypothesis | cd181234705059a5719c24808d66945e79a23cab (`lean_index.py` on `src`) |
| AeneasVerif/aeneas | f06cd91e15348b9f52dd41a932ba96f5c3cfbb95 |
| AeneasVerif/charon | ac765a197d9a88336cc8ffb5d79782616d236996 (Aeneas pins bea3fcc2) |

# Measured on the code of phase 0

| File | Command |
|---|---|
| `evaluate_track.csv` | `cargo bench -p gm_scene --bench evaluate` |
| `evaluator_agreement.txt` | `python3 spec/differential.py target/debug/grandmath-cli 100` |
| `desktop_build.txt` | `cargo build` in `desktop/`, as the file says |
| `frame_time.csv` | `cargo bench -p gm_native --bench frame` in `desktop/` |
