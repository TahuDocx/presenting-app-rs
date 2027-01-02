"""Build the package of this system: Windows installer, macOS .dmg, or Linux .deb and .AppImage.

  python packaging/package.py               release build, then the package in target/packages/
  python packaging/package.py --no-build    package the release build that is there
  python packaging/package.py --ffmpeg DIR  only put the FFmpeg of the package into DIR (for the tests)

Needs Rust and the tools of the system: NSIS (Windows), Xcode command line tools (macOS), dpkg-deb (Linux).
FFmpeg is downloaded once, in a fixed version, and checked against its SHA-256.
"""
import argparse
import hashlib
import json
import os
import platform
import shutil
import stat
import subprocess
import sys
import tarfile
import tomllib
import urllib.request
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
WORK = ROOT / "target" / "packaging"
OUT = ROOT / "target" / "packages"
ICONS = ROOT / "resources" / "icons" / "app"
PROGRAM = "presenting-app"
NAME = "Presenting App RS"
BUNDLE_ID = "org.presentingapp.rs"
SUMMARY = "Offline church presentation studio"
SOURCE = "https://github.com/TahuDocx/presenting-app-rs"

MAC = "https://ffmpeg.martin-riedl.de/download/macos"
# (address, SHA-256) of the FFmpeg archives per system
FFMPEG = {
  "windows": [
    ("https://github.com/GyanD/codexffmpeg/releases/download/8.1.2/ffmpeg-8.1.2-essentials_build.zip",
     "db580001caa24ac104c8cb856cd113a87b0a443f7bdf47d8c12b1d740584a2ec"),
  ],
  "linux": [
    ("https://github.com/BtbN/FFmpeg-Builds/releases/download/autobuild-2026-11-30-12-45/"
     "ffmpeg-n8.1.3-1018-g945159fc5b-linux64-gpl-8.1.tar.xz",
     "3bd3f0fbc19de29dc1ab395ca8539cd4f202d6a95be6a7ff7a8e2ddb966f92da"),
  ],
  "macos-x86_64": [
    (f"{MAC}/amd64/1783018342_8.1.2/ffmpeg.zip", "a52ef43883f44c219766d4b3bdde4e635b35465d0b704c01c3a0566b59775df9"),
    (f"{MAC}/amd64/1783018342_8.1.2/ffprobe.zip", "5408ca588c8c72b0dde3afe676d0a7acf25ef97e55ae6eba5c7bede1cda42695"),
  ],
  "macos-aarch64": [
    (f"{MAC}/arm64/1783011502_8.1.2/ffmpeg.zip", "ef1aa60006c7b77ce170c1608c08d8e4ba1c30c5746f2ac986ded932d0ac2c3c"),
    (f"{MAC}/arm64/1783011502_8.1.2/ffprobe.zip", "c39787f4af7a3932502d2d48db6f6feaaa836b48a73ef78c32cc3285df61dfaf"),
  ],
}
APPIMAGETOOL = (
  "https://github.com/AppImage/appimagetool/releases/download/1.9.1/appimagetool-x86_64.AppImage",
  "ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0",
)
APPIMAGE_RUNTIME = (  # the start of every AppImage; the tool would download the newest one
  "https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64",
  "2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d",
)


def run(*command, **options):
  """Run a program and stop the script when it fails."""
  print(">", *command, flush=True)
  return subprocess.run([str(part) for part in command], check=True, **options)


def fresh(folder):
  """An empty folder under `target/packaging`."""
  assert WORK in folder.parents
  if folder.exists():
    shutil.rmtree(folder)
  folder.mkdir(parents=True)
  return folder


def version():
  """The version of the workspace."""
  return tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))["workspace"]["package"]["version"]


def fetch(address, sha256):
  """The downloaded file, from the cache when its checksum is right."""
  cached = WORK / "cache" / f"{sha256[:12]}-{address.rsplit('/', 1)[1]}"
  if not cached.exists():
    print("download", address, flush=True)
    cached.parent.mkdir(parents=True, exist_ok=True)
    partial = cached.with_suffix(".part")
    request = urllib.request.Request(address, headers={"User-Agent": "package-script"})
    with urllib.request.urlopen(request, timeout=60) as answer, open(partial, "wb") as file:
      shutil.copyfileobj(answer, file)
    partial.replace(cached)
  found = hashlib.sha256(cached.read_bytes()).hexdigest()
  if found != sha256:
    cached.unlink()
    sys.exit(f"wrong checksum for {address}: {found}")
  return cached


def make_executable(path):
  path.chmod(path.stat().st_mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)


def unpack_ffmpeg(system, folder):
  """Copy ffmpeg, ffprobe and their licence out of the archives, by file name only."""
  end = ".exe" if system == "windows" else ""
  wanted = {f"ffmpeg{end}": f"ffmpeg{end}", f"ffprobe{end}": f"ffprobe{end}",
            "LICENSE": "FFMPEG-LICENSE.txt", "LICENSE.txt": "FFMPEG-LICENSE.txt"}
  folder.mkdir(parents=True, exist_ok=True)
  for address, sha256 in FFMPEG[system]:
    archive = fetch(address, sha256)
    if archive.suffix == ".zip":
      with zipfile.ZipFile(archive) as opened:
        for entry in opened.infolist():
          target = wanted.get(entry.filename.rsplit("/", 1)[-1])
          if target and not entry.is_dir():
            with opened.open(entry) as source, open(folder / target, "wb") as copy:
              shutil.copyfileobj(source, copy)
    else:
      with tarfile.open(archive) as opened:
        for entry in opened:
          target = wanted.get(entry.name.rsplit("/", 1)[-1])
          if target and entry.isfile():
            with opened.extractfile(entry) as source, open(folder / target, "wb") as copy:
              shutil.copyfileobj(source, copy)
  for tool in (f"ffmpeg{end}", f"ffprobe{end}"):
    make_executable(folder / tool)


def crate_licences():
  """Name, version and licence texts of every crate in the program; equal texts once."""
  answer = subprocess.run(["cargo", "metadata", "--format-version", "1", "--locked"], cwd=ROOT, check=True,
                          capture_output=True)
  crates = [c for c in json.loads(answer.stdout)["packages"] if c["source"]]
  lines, texts = [], {}
  for crate in sorted(crates, key=lambda c: (c["name"], c["version"])):
    title = f"{crate['name']} {crate['version']}"
    lines.append(f"{title}: {crate['license'] or 'see its licence file'}  {crate['repository'] or ''}".rstrip())
    for file in sorted(Path(crate["manifest_path"]).parent.iterdir()):
      if file.is_file() and file.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE")):
        text = "\n".join(file.read_text(encoding="utf-8", errors="replace").split("\r\n")).strip()
        texts.setdefault(text, []).append(title)
  parts = ["Rust crates that this program can contain, on any system:", "", *lines]
  for text, users in texts.items():
    parts += ["", "=" * 80, ", ".join(users), "=" * 80, "", text]
  return "\n".join(parts) + "\n"


def write_licences(folder, ffmpeg_licence):
  """Everything the licences ask to hand over with the program."""
  folder.mkdir(parents=True)
  shutil.copy(ROOT / "LICENSE.md", folder / "LICENSE.md")
  if ffmpeg_licence.exists():
    shutil.move(ffmpeg_licence, folder / ffmpeg_licence.name)
  shutil.copy(ROOT / "resources" / "icons" / "tabler" / "LICENSE", folder / "tabler-icons-LICENSE.txt")
  for font in sorted((ROOT / "resources" / "fonts").glob("*/OFL.txt")):
    shutil.copy(font, folder / f"font-{font.parent.name}-OFL.txt")
  (folder / "crates.txt").write_text(crate_licences(), encoding="utf-8", newline="\n")
  (folder / "README.txt").write_text(
    f"{NAME} is free software under the GNU General Public License, version 3 (LICENSE.md).\n"
    f"Source: {SOURCE}\n\n"
    "ffmpeg and ffprobe are separate programs of the FFmpeg project under the GNU General Public License,\n"
    "version 3 (the same text as in LICENSE.md). Source: https://ffmpeg.org/download.html; the builds come from:\n"
    + "".join(f"  {address}\n" for archives in FFMPEG.values() for address, _ in archives),
    encoding="utf-8", newline="\n")


def copy_resources(folder):
  """The files the program reads at run time: Bibles and the phone page."""
  for name in ("bibles", "remote"):
    shutil.copytree(ROOT / "resources" / name, folder / name)


def build(target=None):
  """Release build; returns the program. The paths of this PC stay out of it."""
  end = ".exe" if os.name == "nt" else ""
  command = ["cargo", "build", "--release", "--locked", "-p", PROGRAM]
  if target:
    command += ["--target", target]
  env = dict(os.environ)
  flags = env.get("RUSTFLAGS", "").split()
  cargo_home = Path(env.get("CARGO_HOME", Path.home() / ".cargo"))
  env["CARGO_ENCODED_RUSTFLAGS"] = "\x1f".join(
    [*flags, f"--remap-path-prefix={cargo_home}=cargo", f"--remap-path-prefix={ROOT}=."])
  run(*command, cwd=ROOT, env=env)
  return ROOT / "target" / (target or "") / "release" / f"{PROGRAM}{end}"


def built(target=None):
  end = ".exe" if os.name == "nt" else ""
  return ROOT / "target" / (target or "") / "release" / f"{PROGRAM}{end}"


# ---- Windows ----

def find_nsis():
  """makensis from PATH, the usual folders, or the cache of electron-builder."""
  found = shutil.which("makensis")
  places = [Path(os.environ[name]) / "NSIS" / "Bin" / "makensis.exe"
            for name in ("ProgramFiles(x86)", "ProgramFiles") if name in os.environ]
  cache = Path(os.environ.get("LOCALAPPDATA", ".")) / "electron-builder" / "Cache" / "nsis"
  places += sorted(cache.glob("nsis-3*/Bin/makensis.exe"), reverse=True)
  path = Path(found) if found else next((p for p in places if p.exists()), None)
  if not path:
    sys.exit("NSIS (makensis) not found: https://nsis.sourceforge.io")
  return path


def copy_visual_c_runtime(folder):
  """The Visual C++ files that the program needs and that Windows does not bring along."""
  where = Path(os.environ["ProgramFiles(x86)"]) / "Microsoft Visual Studio" / "Installer" / "vswhere.exe"
  answer = subprocess.run(
    [str(where), "-latest", "-products", "*", "-find", r"VC\Redist\MSVC\*\x64\Microsoft.VC*.CRT"],
    check=True, capture_output=True, text=True)
  folders = sorted(line for line in answer.stdout.splitlines() if line)
  if not folders:
    sys.exit("Visual C++ runtime files not found")
  for name in ("msvcp140.dll", "vcruntime140.dll", "vcruntime140_1.dll"):
    shutil.copy(Path(folders[-1]) / name, folder / name)


def write_file_lists(stage, path):
  """NSIS macros that write exactly these files, and delete exactly these files."""
  files = sorted(p.relative_to(stage) for p in stage.rglob("*") if p.is_file())
  folders = sorted((p.relative_to(stage) for p in stage.rglob("*") if p.is_dir()), key=lambda p: len(p.parts))
  lines, current = ["!macro INSTALL_FILES"], None
  for file in sorted(files, key=lambda p: (str(p.parent), p.name)):
    if file.parent != current:
      current = file.parent
      lines.append('  SetOutPath "$INSTDIR' + ("" if str(current) == "." else f"\\{current}") + '"')
    lines.append(f'  File "{stage / file}"')
  lines += ["!macroend", "", "!macro DELETE_FILES"]
  lines += [f'  Delete "$INSTDIR\\{file}"' for file in files]
  lines += [f'  RMDir "$INSTDIR\\{folder}"' for folder in reversed(folders)]
  lines += ["!macroend", ""]
  path.write_text("\n".join(lines), encoding="utf-8-sig")


def package_windows(is_building):
  program = build() if is_building else built()
  stage = fresh(WORK / "windows")
  shutil.copy(program, stage)
  unpack_ffmpeg("windows", stage)
  copy_visual_c_runtime(stage)
  copy_resources(stage / "resources")
  write_licences(stage / "licenses", stage / "FFMPEG-LICENSE.txt")
  lists = WORK / "files.nsh"
  write_file_lists(stage, lists)
  size_kb = sum(p.stat().st_size for p in stage.rglob("*") if p.is_file()) // 1024
  target = OUT / f"{PROGRAM}-rs-{version()}-windows-x64-setup.exe"
  run(find_nsis(), "/V2", "/INPUTCHARSET", "UTF8", f"/DVERSION={version()}", f"/DSIZE_KB={size_kb}",
      f"/DFILE_LISTS={lists}", f"/DICON={ICONS / 'icon.ico'}", f"/DOUT_FILE={target}",
      ROOT / "packaging" / "windows" / "installer.nsi")
  return [target]


# ---- macOS ----

def package_macos(is_building):
  """One app for Intel and Apple processors, signed only for this PC (ad hoc), in a .dmg."""
  bundle = fresh(WORK / "macos") / f"{NAME}.app"
  programs, resources = bundle / "Contents" / "MacOS", bundle / "Contents" / "Resources"
  programs.mkdir(parents=True)
  resources.mkdir()
  halves = []
  for arch in ("x86_64", "aarch64"):
    half = fresh(WORK / f"macos-{arch}")
    target = f"{arch}-apple-darwin"
    shutil.copy(build(target) if is_building else built(target), half / PROGRAM)
    unpack_ffmpeg(f"macos-{arch}", half)
    halves.append(half)
  for name in (PROGRAM, "ffmpeg", "ffprobe"):
    run("lipo", "-create", *(half / name for half in halves), "-output", programs / name)
    make_executable(programs / name)
  copy_resources(resources / "resources")
  write_licences(resources / "licenses", halves[0] / "FFMPEG-LICENSE.txt")
  shutil.copy(ICONS / "icon.icns", resources / "icon.icns")
  plist = (ROOT / "packaging" / "macos" / "Info.plist").read_text(encoding="utf-8")
  (bundle / "Contents" / "Info.plist").write_text(plist.replace("@VERSION@", version()), encoding="utf-8")
  for name in ("ffmpeg", "ffprobe", PROGRAM):
    run("codesign", "--force", "--sign", "-", programs / name)
  run("codesign", "--force", "--sign", "-", bundle)
  os.symlink("/Applications", bundle.parent / "Applications")
  target = OUT / f"{PROGRAM}-rs-{version()}-macos-universal.dmg"
  target.unlink(missing_ok=True)
  run("hdiutil", "create", "-volname", NAME, "-srcfolder", bundle.parent, "-format", "UDZO", target)
  return [target]


# ---- Linux ----

def package_linux(is_building):
  program = build() if is_building else built()
  root = fresh(WORK / "linux" / "deb")
  home = root / "usr" / "lib" / f"{PROGRAM}-rs"
  home.mkdir(parents=True)
  shutil.copy(program, home / PROGRAM)
  make_executable(home / PROGRAM)
  unpack_ffmpeg("linux", home)
  copy_resources(home / "resources")
  write_licences(home / "licenses", home / "FFMPEG-LICENSE.txt")
  (root / "usr" / "bin").mkdir()
  os.symlink(f"../lib/{PROGRAM}-rs/{PROGRAM}", root / "usr" / "bin" / f"{PROGRAM}-rs")
  desktop = root / "usr" / "share" / "applications" / f"{PROGRAM}-rs.desktop"
  icon = root / "usr" / "share" / "icons" / "hicolor" / "256x256" / "apps" / f"{PROGRAM}-rs.png"
  for file, source in ((desktop, ROOT / "packaging" / "linux" / desktop.name), (icon, ICONS / "icon-256.png")):
    file.parent.mkdir(parents=True)
    shutil.copy(source, file)

  app_dir = WORK / "linux" / f"{PROGRAM}.AppDir"
  if app_dir.exists():
    shutil.rmtree(app_dir)
  shutil.copytree(root, app_dir, symlinks=True)
  os.symlink(f"usr/lib/{PROGRAM}-rs/{PROGRAM}", app_dir / "AppRun")
  shutil.copy(desktop, app_dir)
  shutil.copy(icon, app_dir)
  image = OUT / f"{PROGRAM}-rs-{version()}-linux-x86_64.AppImage"
  tool = fetch(*APPIMAGETOOL)
  make_executable(tool)
  run(tool, "--appimage-extract-and-run", "--runtime-file", fetch(*APPIMAGE_RUNTIME), app_dir, image,
      env={**os.environ, "ARCH": "x86_64"})

  size_kb = sum(p.lstat().st_size for p in root.rglob("*") if p.is_file()) // 1024
  control = (ROOT / "packaging" / "linux" / "control").read_text(encoding="utf-8")
  (root / "DEBIAN").mkdir()
  (root / "DEBIAN" / "control").write_text(
    control.replace("@VERSION@", version()).replace("@SIZE_KB@", str(size_kb)), encoding="utf-8")
  package = OUT / f"{PROGRAM}-rs_{version()}_amd64.deb"
  run("dpkg-deb", "--build", "--root-owner-group", root, package)
  return [package, image]


def main():
  parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
  parser.add_argument("--no-build", action="store_true", help="use the release build that is there")
  parser.add_argument("--ffmpeg", metavar="DIR", type=Path, help="only unpack FFmpeg into this folder")
  options = parser.parse_args()
  if options.ffmpeg:
    machine = {"arm64": "aarch64"}.get(platform.machine(), platform.machine())
    systems = {"Windows": "windows", "Darwin": f"macos-{machine}", "Linux": "linux"}
    unpack_ffmpeg(systems[platform.system()], options.ffmpeg)
    return
  OUT.mkdir(parents=True, exist_ok=True)
  makers = {"Windows": package_windows, "Darwin": package_macos, "Linux": package_linux}
  for file in makers[platform.system()](not options.no_build):
    print(f"{file}  {file.stat().st_size / 1e6:.1f} MB  sha256 {hashlib.sha256(file.read_bytes()).hexdigest()}")


if __name__ == "__main__":
  main()
