#!/usr/bin/env python3
"""Runs the sum of waves of gm_compute through PJRT, the interface to TPUs and other accelerators.

usage: pjrt_experiment.py <sum, the release example of gm_compute>
Needs JAX, which compiles the kernel with XLA and hands it to whatever PJRT device the computer has:
    python3 -m venv /tmp/jax && /tmp/jax/bin/pip install jax==0.12.2
    cargo build --release -p gm_compute --example sum
    /tmp/jax/bin/python research/pjrt_experiment.py target/release/examples/sum
Asks two things: are the bits the same as on our processor backend (GM-CMP-3), and is it worth the wait?
"""
import subprocess, sys, time
import jax, jax.numpy as jnp, numpy as np

UNIT, SIZE = 1 << 15, 4096

def waves(count):
    state, rows = 1, []
    def following():
        nonlocal state
        state = (state * 1664525 + 1013904223) % 2**32
        return state
    for _ in range(count):
        rows.append(((following() >> 15) % (2 * UNIT + 1) - UNIT, following(), following(), following()))
    amplitude, phase, across, down = zip(*rows)
    return [np.array(amplitude, np.int32)] + [np.array(part, np.uint32) for part in (phase, across, down)]

# The table of crates/gm_compute/src/cosine.rs. Its test shows that it is the rounded cosine.
COSINE = np.round(UNIT * np.cos(2 * np.pi * np.arange(SIZE) / SIZE)).astype(np.int32)

def kernel(amplitude, phase, across, down, cosine, column, row):
    def one(c, r):
        angle = phase + across * c + down * r
        return jnp.sum((amplitude * cosine[angle >> 20]) >> 15, dtype=jnp.int32)
    # One place after the other, as a vector over the waves; all at once would need gigabytes.
    return jax.lax.map(lambda place: one(*place), (column, row), batch_size=256)

def main():
    device = jax.devices()[0]
    print(f"jax {jax.__version__}, PJRT platform {device.platform}, {device.client.platform_version.splitlines()[0]}")
    print("waves,columns,rows,equal,compile_s,pjrt_s,rust_s")
    for count, columns, rows in [(50, 400, 1), (1000, 1000, 1), (64, 256, 256), (2000, 512, 512)]:
        rust = subprocess.run([sys.argv[1], str(count), str(columns), str(rows)], capture_output=True, check=True)
        expected = np.frombuffer(rust.stdout, "<i4")
        row, column = np.divmod(np.arange(columns * rows, dtype=np.uint32), np.uint32(columns))
        inputs = [jax.device_put(part, device) for part in [*waves(count), COSINE, column, row]]
        started = time.perf_counter(); run = jax.jit(kernel).lower(*inputs).compile(); compiled = time.perf_counter() - started
        run(*inputs).block_until_ready()
        started = time.perf_counter(); found = np.asarray(run(*inputs)); took = time.perf_counter() - started
        print(f"{count},{columns},{rows},{np.array_equal(found, expected)},{compiled:.3f},{took:.5f},{float(rust.stderr):.5f}")

if __name__ == "__main__": main()
