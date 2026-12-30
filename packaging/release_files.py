"""Which files a release holds, and the step of the release workflow that puts them in the draft.

    python packaging/release_files.py ARTIFACTS ASSETS NOTES

Copies the files from the folder with the workflow's artifacts to ASSETS and writes the first notes.
A missing file stops the release: players on each kind of computer update from the same one. So does a button of the
website for a file that no release holds. Standard library only.
"""
import hashlib
import re
import shutil
import sys
from pathlib import Path

# {file: the artifact it comes from}
REQUIRED = {
    "osfr-launcher.exe": "launcher-windows",
    "osfr-launcher-windows-arm64.exe": "launcher-windows-arm64",
    "osfr-launcher-macos-arm64": "launcher-macos-arm64",
    "osfr-launcher-macos-x64": "launcher-macos-x64",
    "osfr-launcher-linux-x64": "launcher-linux-x64",
    "osfr-launcher-linux-arm64": "launcher-linux-arm64",
    "osfr-gateway.exe": "server-windows",
    "osfr-login.exe": "server-windows",
    "osfr-account.exe": "server-windows",
    "free-realms-server-windows-x86_64.zip": "server-windows",
    "FreeRealmsRevival-Setup-x64.exe": "package-windows",
    "FreeRealmsRevival-x64.msi": "package-windows",
    "FreeRealmsRevival-x86_64.AppImage": "package-linux",
    "FreeRealmsRevival-aarch64.AppImage": "package-linux",
    "AppImage-runtime-source.tar.gz": "package-linux",  # libfuse's licence asks for it beside the AppImages
    "free-realms-revival_amd64.deb": "package-linux",
    "free-realms-revival_arm64.deb": "package-linux",
    "free-realms-server-linux-x86_64.tar.gz": "package-linux",
    "FreeRealmsRevival.dmg": "package-macos",
    "free-realms-server-linux-aarch64.tar.gz": "package-server-linux-aarch64",
    "free-realms-server-windows-arm64.zip": "package-server-windows-arm64",
    "free-realms-server-macos-universal.zip": "package-server-macos",
    "THIRD-PARTY-LICENSES.txt": "licenses",  # for the programs that are downloaded without a package
}

SIGNED_LATER = ("SHA256SUMS.txt", "SHA256SUMS.txt.sig")  # sign_release.py adds them
SITE = Path(__file__).resolve().parent.parent / "site"
NEWEST = "https://github.com/FreeRealmsRevival/free-realms-revival/releases/latest/download/"

NOTES = """Free Realms Revival is an unofficial fan project. It is not made or endorsed by Daybreak Game Company.

## New
- Write what changed here before publishing. The first line shows on the launcher's Play page.

## Licences
The project is under AGPL-3.0-or-later. `THIRD-PARTY-LICENSES.txt` below holds the licences of the libraries inside the programs.
Every package has its own copy; if you pass on a single program, such as an `osfr-launcher` file, pass this file on with it.
`AppImage-runtime-source.tar.gz` is the source of the small program in front of the two AppImages, with libfuse (LGPL-2.1). Players do not need it.
"""


def collect(artifacts, assets):
    """Copy the files to `assets`. Name every missing one before stopping."""
    found = {name: [path for path in Path(artifacts, artifact).rglob(name) if path.is_file()]
             for name, artifact in REQUIRED.items()}
    wrong = [f"::error::artifact {REQUIRED[name]} holds {len(paths)} files named {name}, not one"
             for name, paths in found.items() if len(paths) != 1]
    if wrong:
        raise SystemExit("\n".join(wrong))
    Path(assets).mkdir(parents=True, exist_ok=True)
    for name, paths in found.items():
        shutil.copyfile(paths[0], Path(assets, name))


def check_website(site=SITE):
    """The website's buttons lead straight to files of the newest release. Name every one that a release would break."""
    held, wrong, seen = {*REQUIRED, *SIGNED_LATER}, [], 0
    for page in sorted(Path(site).glob("*.html")):
        for tag in re.findall(r"<a\b[^>]*>", page.read_text(encoding="utf-8")):
            name, address = (re.search(rf'\b{key}="([^"]*)"', tag) for key in ("data-asset", "href"))
            if not name and not (address and "/releases/latest/download/" in address[1]):
                continue
            seen += 1
            if not name or name[1] not in held:
                wrong.append(f"::error::{page.name} offers {name[1] if name else address[1]}, which no release holds")
            elif not address or address[1] != NEWEST + name[1]:
                wrong.append(f"::error::{page.name}: the button for {name[1]} leads to {address[1] if address else 'nothing'}")
    # The home page's button gets its file from the script.
    script = Path(site, "assets/download.js").read_text(encoding="utf-8")
    names = re.findall(r'"([\w.-]+\.(?:exe|msi|AppImage|deb|dmg|zip|gz))"', script)
    wrong += [f"::error::download.js offers {name}, which no release holds" for name in names if name not in held]
    if not seen or not names:
        wrong.append("::error::the website's download buttons were not found, so nobody checked them")
    if wrong:
        raise SystemExit("\n".join(wrong))


def main(artifacts, assets, notes_file):
    check_website()
    collect(artifacts, assets)
    for path in sorted(Path(assets).iterdir()):
        print(f"{hashlib.sha256(path.read_bytes()).hexdigest()}  {path.name}")
    Path(notes_file).write_text(NOTES, encoding="utf-8")


if __name__ == "__main__":
    if len(sys.argv) != 4:
        raise SystemExit(__doc__)
    main(*sys.argv[1:])
