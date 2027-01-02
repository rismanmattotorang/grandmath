// The same function as `at` in cpu.rs; change both together.
struct Wave { amplitude: i32, phase: u32, across: u32, down: u32 }
struct Grid { columns: u32, samples: u32, waves: u32, unused: u32 }

@group(0) @binding(0) var<storage, read> waves: array<Wave>;
@group(0) @binding(1) var<storage, read> cosine: array<i32>;
@group(0) @binding(2) var<uniform> grid: Grid;
@group(0) @binding(3) var<storage, read_write> sums: array<i32>;

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
  let place = id.x;
  if (place >= grid.samples) { return; }
  let column = place % grid.columns;
  let row = place / grid.columns;
  var sum = 0;
  for (var i = 0u; i < grid.waves; i++) {
    let wave = waves[i];
    let angle = wave.phase + wave.across * column + wave.down * row;
    sum += (wave.amplitude * cosine[angle >> 20u]) >> 15u;
  }
  sums[place] = sum;
}
