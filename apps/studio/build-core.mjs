// Builds crates/gm_wasm for the browser into src/wasm/.
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../..", import.meta.url));
const run = (program, ...rest) => execFileSync(program, rest, { cwd: root, stdio: ["ignore", "inherit", "inherit"] });

run("cargo", "build", "--locked", "--quiet", "--release", "-p", "gm_wasm", "--target", "wasm32-unknown-unknown");
try {
  run("wasm-bindgen", "--target", "web", "--out-dir", "apps/studio/src/wasm", "target/wasm32-unknown-unknown/release/gm_wasm.wasm");
} catch (error) {
  if (error.code !== "ENOENT") throw error;
  console.error("wasm-bindgen is missing. Install it with: cargo install --locked wasm-bindgen-cli --version 0.2.132");
  process.exit(1);
}
