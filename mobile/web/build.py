"""Make the browser demo: python build.py [--art-only | --page-only] [--dev]

Needs Python 3.11, cargo with the target wasm32-unknown-unknown, `wasm-bindgen` of the version in Cargo.lock, and
`wasm-opt` (Binaryen); README.md names the versions. What comes out is `site/play`, plain files for any static host."""
import gzip, os, re, shutil, struct, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

here = Path(__file__).resolve().parent
root = here.parents[1]
out = root / "site/play"
target = Path(os.environ.get("CARGO_TARGET_DIR", here / "target"))
attic = root / "packs/plus-creatures-attic/client"
run = lambda *words, **more: subprocess.run([str(w) for w in words], check=True, **more)
# The clips of the attic's creatures that the demo plays.
CLIPS = dict(bunny="stand run com_stand bump recoil_01 death spawn", jar="drift")
SOUNDS = "eep poof".split()


def packed(path, data):
    """The same bytes give the same file."""
    path.write_bytes(gzip.compress(data, 9, mtime=0))
    print(f"{path.name}: {len(data):,} bytes, {path.stat().st_size:,} packed")


def art():
    tool = target / "debug/fr-models"
    if not tool.exists():
        run("cargo", "build", "--manifest-path", root / "tools/fr-models/Cargo.toml", "--target-dir", target)
    files = {}
    with tempfile.TemporaryDirectory() as made:
        made = Path(made)
        with ThreadPoolExecutor() as pool:
            list(pool.map(lambda source: run(sys.executable, "-B", source, made, stdout=subprocess.DEVNULL), sorted((here / "art").glob("*.py"))))
        for recipe in sorted((here / "art").glob("*.model.json")):
            shutil.copy(recipe, made)
            (made / "client").mkdir(exist_ok=True)
            run(tool, "build", made / recipe.name, made / "client", stdout=subprocess.DEVNULL)
        for path in [*(made / "client").iterdir(), *made.glob("*.png"), *made.glob("*.wav")]:
            files[path.name] = path.read_bytes()
    for name, clips in CLIPS.items():
        for file in [f"{name}.{kind}" for kind in ("adr", "dma", "dme", "dsk")] + [f"{name}_{clip}.gr2" for clip in clips.split()]:
            files[f"plus_creatures_attic_{file}"] = (attic / f"plus_creatures_attic_{file}").read_bytes()
    for name in ("bunny.png", "jar.png", "jar_amber.png", *(f"{sound}.wav" for sound in SOUNDS)):
        files[f"plus_creatures_attic_{name}"] = (attic / f"plus_creatures_attic_{name}").read_bytes()
    pack = b"".join(struct.pack("<I", len(part)) + part for name, data in sorted(files.items()) for part in (name.encode(), data))
    packed(out / "files/demo.pack.gz", pack)


def stage():
    """This crate as the root of a folder with links to the rest. Cargo names a crate after its whole path unless it
    lies below the root, and the names decide the order in the program: so, every checkout gives the same bytes."""
    made = target / "demo-src"
    made.mkdir(parents=True, exist_ok=True)
    for name in ("mobile", "prototype", "savesync"):
        link = made / name
        if link.is_symlink():
            link.unlink()
        link.symlink_to(root / name)
    text = (here / "Cargo.toml").read_text(encoding="utf-8")
    for old, new in (("[workspace]", '[workspace]\nexclude = ["mobile", "prototype", "savesync"]'), ("[lib]", '[lib]\npath = "mobile/web/src/lib.rs"'), ('"../../', '"'), ('"../', '"mobile/')):
        assert old in text, old
        text = text.replace(old, new)
    (made / "Cargo.toml").write_text(text, encoding="utf-8")
    shutil.copy(here / "Cargo.lock", made)
    return made


def code():
    profile = [] if "--dev" in sys.argv else ["--release"]
    # No folder of the machine that builds may be in what it builds.
    home = [f"--remap-path-prefix={path}={name}" for path, name in ((Path.home(), "home"), (os.environ.get("CARGO_HOME", Path.home() / ".cargo"), "cargo"), (os.environ.get("RUSTUP_HOME", Path.home() / ".rustup"), "rust"), (target / "demo-src", "src"), (target, "target"), (root, "src"))]
    run("cargo", "build", "--lib", "--locked", "--target", "wasm32-unknown-unknown", *profile, cwd=stage(), env={**os.environ, "CARGO_TARGET_DIR": str(target), "RUSTFLAGS": " ".join(home)})
    wasm = target / "wasm32-unknown-unknown" / ("release" if profile else "debug") / "fr_web.wasm"
    with tempfile.TemporaryDirectory() as made:
        made = Path(made)
        run("wasm-bindgen", wasm, "--target", "web", "--no-typescript", "--out-dir", made, "--out-name", "demo_wasm")
        small = made / "demo_wasm_bg.wasm"
        if profile:
            # What browsers of 2023 know, and nothing newer.
            known = "bulk-memory bulk-memory-opt mutable-globals nontrapping-float-to-int sign-ext reference-types multivalue".split()
            run("wasm-opt", "-Os", "--mvp-features", *(f"--enable-{one}" for one in known), "--strip-debug", "--strip-producers", small, "-o", small)
        packed(out / "files/demo.wasm.gz", small.read_bytes())
        shutil.copy(made / "demo_wasm.js", out / "files")
    run(sys.executable, "-B", here / "licences.py", out / "THIRD-PARTY.txt")


def source():
    """The commit that all this is made from: the last one that changed anything but what is made."""
    git = lambda *words: run("git", *words, cwd=root, capture_output=True, text=True).stdout.strip()
    made = ("--", ".", ":!site/play")
    if git("status", "--porcelain", *made):
        print("NOT FOR THE WEBSITE: SOURCE.md names a commit, but some files here are changed since.")
    return git("log", "-1", "--format=%H", *made)


def page():
    for name in ("index.html", "main.js", "demo.css"):
        shutil.copy(here / "page" / name, out)
    text = (here / "page/SOURCE.md").read_text(encoding="utf-8")
    (out / "SOURCE.md").write_text(text.replace("COMMIT", source()), encoding="utf-8")
    weight = sum(path.stat().st_size for path in (out / "files").glob("*.gz"))
    text = (here / "page/demo.js").read_text(encoding="utf-8")
    (out / "demo.js").write_text(re.sub(r"const WEIGHT = \d+;", f"const WEIGHT = {weight};", text), encoding="utf-8")
    print(f"download before the first step: {sum(path.stat().st_size for path in out.rglob('*') if path.is_file() and path.suffix not in ('.txt', '.md')):,} bytes")


if "--dev" not in sys.argv and not shutil.which("wasm-opt"):
    sys.exit("wasm-opt is missing (Binaryen, see README.md). Without it the program would be another one.")
(out / "files").mkdir(parents=True, exist_ok=True)
if "--page-only" not in sys.argv:
    art()
    if "--art-only" not in sys.argv:
        code()
page()
