#!/usr/bin/env python3
"""Packs a built GrandMath into GrandMath.app and a zip file, for macOS.

usage: bundle_mac.py <grandmath binary> <output folder> <name of the zip>
The app is signed "ad hoc", which Apple Silicon needs to run it at all. It is not signed by
a registered developer, so macOS asks before it opens the app for the first time.
"""
import pathlib, plistlib, shutil, subprocess, sys, tomllib

HERE = pathlib.Path(__file__).resolve().parent

def main():
    binary, folder, name = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2]), sys.argv[3]
    version = tomllib.loads((HERE / "Cargo.toml").read_text())["workspace"]["package"]["version"]
    app = folder / "GrandMath.app"
    if app.exists(): shutil.rmtree(app)
    programs, resources = app / "Contents/MacOS", app / "Contents/Resources"
    programs.mkdir(parents=True); resources.mkdir()
    shutil.copy2(binary, programs / "grandmath")
    shutil.copy(HERE.parent / "brand/app-icon/GrandMath.icns", resources)
    # The app links GPL crates, so the licence travels with it (D14).
    shutil.copy(HERE.parent / "LICENSES/GPL-3.0-or-later.txt", resources)
    shutil.copy(HERE.parent / "LICENSE", resources / "LICENSE-MIT")
    shutil.copy(HERE.parent / "LICENSING.md", resources)
    shutil.copy(HERE.parent / "brand/fonts/OFL.txt", resources)
    with open(app / "Contents/Info.plist", "wb") as file:
        plistlib.dump({
            "CFBundleName": "GrandMath", "CFBundleDisplayName": "GrandMath", "CFBundleExecutable": "grandmath",
            "CFBundleIdentifier": "id.gaussian.grandmath", "CFBundleIconFile": "GrandMath", "CFBundlePackageType": "APPL",
            "CFBundleShortVersionString": version, "CFBundleVersion": version, "CFBundleInfoDictionaryVersion": "6.0",
            "LSMinimumSystemVersion": "11.0", "LSApplicationCategoryType": "public.app-category.education",
            "NSHighResolutionCapable": True, "NSSupportsAutomaticGraphicsSwitching": True,
        }, file)
    subprocess.run(["codesign", "--force", "--sign", "-", str(app)], check=True)
    subprocess.run(["codesign", "--verify", "--strict", str(app)], check=True)
    subprocess.run(["ditto", "-c", "-k", "--keepParent", str(app), str(folder / name)], check=True)

main()
