#!/usr/bin/env python3
"""Packs a built GrandMath for the system that this runs on.

usage: package.py <grandmath binary> <output folder> <name, such as GrandMath-linux-x86_64>

macOS:   <name>.zip with GrandMath.app
Linux:   <name>.tar.gz, which runs from any folder, and <name>.deb
Windows: <name>.zip, and <name>-setup.exe if Inno Setup is there

The file `grandmath-package` in a package says which download it came from. Only a GrandMath
with that file updates itself (GM-UPD-2), so the .deb has none.
The macOS app is signed "ad hoc", which Apple Silicon needs to run it at all. Nothing is signed
by a registered developer, so macOS and Windows ask before they open it for the first time.
"""
import os, pathlib, plistlib, shutil, subprocess, sys, tarfile, tomllib

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent
LABEL, IDENTIFIER = "grandmath-package", "id.gaussian.grandmath"
VERSION = tomllib.loads((HERE / "Cargo.toml").read_text(encoding="utf-8"))["workspace"]["package"]["version"]

def fresh(folder):
    if folder.exists(): shutil.rmtree(folder)
    folder.mkdir(parents=True)
    return folder

def papers(folder):
    """The app links GPL crates, so the licence travels with it (D14)."""
    folder.mkdir(parents=True, exist_ok=True)
    shutil.copy(ROOT / "LICENSES/GPL-3.0-or-later.txt", folder)
    shutil.copy(ROOT / "LICENSE", folder / "LICENSE-MIT")
    shutil.copy(ROOT / "LICENSING.md", folder)
    shutil.copy(ROOT / "brand/fonts/OFL.txt", folder)

def macos(binary, out, name):
    app = fresh(out / "GrandMath.app")
    programs, resources = app / "Contents/MacOS", app / "Contents/Resources"
    programs.mkdir(parents=True)
    shutil.copy2(binary, programs / "grandmath")
    papers(resources)
    shutil.copy(ROOT / "brand/app-icon/GrandMath.icns", resources)
    (resources / LABEL).write_text(f"{name}.zip\n")
    with open(app / "Contents/Info.plist", "wb") as file:
        plistlib.dump({
            "CFBundleName": "GrandMath", "CFBundleDisplayName": "GrandMath", "CFBundleExecutable": "grandmath",
            "CFBundleIdentifier": IDENTIFIER, "CFBundleIconFile": "GrandMath", "CFBundlePackageType": "APPL",
            "CFBundleShortVersionString": VERSION, "CFBundleVersion": VERSION, "CFBundleInfoDictionaryVersion": "6.0",
            "LSMinimumSystemVersion": "11.0", "LSApplicationCategoryType": "public.app-category.education",
            "NSHighResolutionCapable": True, "NSSupportsAutomaticGraphicsSwitching": True,
        }, file)
    subprocess.run(["codesign", "--force", "--sign", "-", str(app)], check=True)
    subprocess.run(["codesign", "--verify", "--strict", str(app)], check=True)
    subprocess.run(["ditto", "-c", "-k", "--keepParent", str(app), str(out / f"{name}.zip")], check=True)

def linux_files(binary, folder, documents):
    """The folders of a Linux program, for the archive and for the .deb."""
    (folder / "bin").mkdir(parents=True)
    shutil.copy2(binary, folder / "bin/grandmath")
    # Names of functions make the program twice as large and help only in a debugger.
    subprocess.run(["strip", "--strip-debug", str(folder / "bin/grandmath")], check=True)
    for source, below in {
        HERE / f"packages/{IDENTIFIER}.desktop": "share/applications",
        ROOT / "brand/app-icon/grandmath.svg": "share/icons/hicolor/scalable/apps",
    }.items():
        (folder / below).mkdir(parents=True)
        shutil.copy(source, folder / below / f"{IDENTIFIER}{source.suffix}")
    papers(folder / documents)

def libraries(binary):
    """The Debian packages with the libraries that the program loads at start."""
    listed = subprocess.run(["ldd", str(binary)], check=True, capture_output=True, text=True).stdout
    paths = [line.split("=>")[1].split()[0] for line in listed.splitlines() if "=> /" in line]
    found = set()
    for path in paths:
        # Packages know a file by its place before or after /lib moved below /usr.
        for known in {path, path.removeprefix("/usr"), "/usr" + path, os.path.realpath(path)}:
            asked = subprocess.run(["dpkg-query", "--search", known], capture_output=True, text=True)
            if asked.returncode == 0:
                found.add(asked.stdout.split(":")[0]); break
        else: sys.exit(f"no Debian package has {path}")
    # GPUI loads Vulkan while it runs, and a web page opens through xdg-utils.
    oldest = os.confstr("CS_GNU_LIBC_VERSION").split()[1]
    return sorted(found - {"libc6"} | {f"libc6 (>= {oldest})", "libvulkan1", "xdg-utils"})

def linux(binary, out, name):
    folder = fresh(out / "GrandMath")
    linux_files(binary, folder, "share/doc/grandmath")
    (folder / LABEL).write_text(f"{name}.tar.gz\n")
    with tarfile.open(out / f"{name}.tar.gz", "w:gz") as archive: archive.add(folder, "GrandMath")
    package = fresh(out / "deb")
    linux_files(binary, package / "usr", "share/doc/grandmath")
    control = package / "DEBIAN"; control.mkdir()
    size = sum(file.stat().st_size for file in package.rglob("*") if file.is_file()) // 1024
    system = subprocess.run(["dpkg", "--print-architecture"], check=True, capture_output=True, text=True).stdout.strip()
    (control / "control").write_text(
        f"Package: grandmath\nVersion: {VERSION}\nArchitecture: {system}\nSection: math\nPriority: optional\n"
        f"Installed-Size: {size}\nDepends: {', '.join(libraries(binary))}\nRecommends: git, mesa-vulkan-drivers\n"
        "Maintainer: rismanmattotorang <rismanmattotorang@users.noreply.github.com>\nHomepage: https://github.com/rismanmattotorang/grandmath\n"
        "Description: Turns Lean and Rust code into animations\n"
        " An editor for relearning mathematics. It shows a proof or a program as a picture\n"
        " that moves, next to its code.\n")
    subprocess.run(["dpkg-deb", "--build", "--root-owner-group", str(package), str(out / f"{name}.deb")], check=True)
    shutil.rmtree(package)

def windows(binary, out, name):
    folder = fresh(out / "GrandMath")
    shutil.copy2(binary, folder / "grandmath.exe")
    papers(folder)
    (folder / LABEL).write_text(f"{name}.zip\n")
    shutil.make_archive(str(out / name), "zip", out, "GrandMath")
    compiler = pathlib.Path(os.environ.get("ProgramFiles(x86)", "")) / "Inno Setup 6/ISCC.exe"
    if not compiler.is_file(): return print("Inno Setup 6 is not installed, so there is no installer")
    given = {"Version": VERSION, "Files": folder, "Icon": ROOT / "brand/app-icon/GrandMath.ico", "Out": out, "Name": f"{name}-setup"}
    subprocess.run([str(compiler), *(f"/D{key}={value}" for key, value in given.items()), str(HERE / "packages/windows.iss")], check=True)

def main():
    binary, out, name = pathlib.Path(sys.argv[1]).resolve(), pathlib.Path(sys.argv[2]).resolve(), sys.argv[3]
    out.mkdir(parents=True, exist_ok=True)
    {"darwin": macos, "linux": linux, "win32": windows}[sys.platform](binary, out, name)
    for file in sorted(out.glob(f"{name}*")): print(f"{file.name}: {file.stat().st_size / 1e6:.0f} MB")

main()
