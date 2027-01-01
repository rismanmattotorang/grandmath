#!/usr/bin/env python3
"""wgpu-hal hands objects of the crate `windows` to gpu-allocator, so both must use the same version.
Cargo may choose two, and then only the build on Windows fails, after half an hour. This looks in a second."""
import pathlib, re, sys, tomllib

packages = tomllib.loads((pathlib.Path(__file__).parent / "Cargo.lock").read_text())["package"]
used = {name: {item for package in packages if package["name"] == name for item in package["dependencies"] if re.fullmatch(r"windows( .*)?", item)} for name in ("wgpu-hal", "gpu-allocator")}
if used["wgpu-hal"] != used["gpu-allocator"]:
    sys.exit(f"{used}: in Cargo.lock, give gpu-allocator the version that wgpu-hal uses.")
print("ok: one version of `windows` for the graphics card")
