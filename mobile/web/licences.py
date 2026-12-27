"""Write what the demo's program is made of, with the licence texts: python licences.py FILE

Reads what cargo has fetched for Cargo.lock, for the browser only. The helpers and the missing texts are those of
packaging/licenses.py. Fails when a library has no text, or a licence that is not in KNOWN."""
import json, re, subprocess, sys
from pathlib import Path

here = Path(__file__).resolve().parent
sys.path.insert(0, str(here.parents[1] / "packaging"))
sys.dont_write_bytecode = True
import licenses

# In the order in which we choose where a library leaves the choice.
KNOWN = "MIT Apache-2.0 BSD-3-Clause BSD-2-Clause Zlib 0BSD ISC Unicode-3.0 MPL-2.0 Unlicense CC0-1.0 BSL-1.0".split()


def chosen(terms):
    """The licences that we use a library under, from its `MIT OR (Apache-2.0 AND ISC)` or old `MIT/Apache-2.0`."""
    ways = [re.findall(r"[A-Za-z0-9][\w.-]*", way) for way in re.split(r"\s+OR\s+|/", re.sub(r"\s+WITH\s+\S+", "", terms))]
    ways = [[word for word in way if word != "AND"] for way in ways]
    ways = [way for way in ways if way and all(word in KNOWN for word in way)]
    if not ways:
        licenses.fail(f"not known to be free enough: {terms}")
    return min(ways, key=lambda way: (len(way), max(KNOWN.index(word) for word in way)))


def main(out):
    cargo = lambda *words: subprocess.run(["cargo", *words, "--locked"], cwd=here, check=True, capture_output=True, text=True).stdout
    target = "wasm32-unknown-unknown"
    # What is linked in; what only runs while building (a macro too) is not.
    tree = cargo("tree", "--target", target, "-e", "normal,no-proc-macro", "--prefix", "none", "--format", "{p}")
    used = {tuple(line.split()[:2]) for line in tree.splitlines() if line.strip()}
    crates = [c for c in json.loads(cargo("metadata", "--format-version", "1", "--filter-platform", target))["packages"] if (c["name"], "v" + c["version"]) in used]
    texts, listed = {}, []
    for crate in sorted(crates, key=lambda c: (c["name"], c["version"])):
        if licenses.ours(crate):
            continue
        name, terms = f"{crate['name']} {crate['version']}", chosen(crate["license"] or "")
        listed.append(f"{name}: {' AND '.join(terms)}. {licenses.source(crate)}")
        own = licenses.shipped(crate, "licen", "copying", "unlicense")
        for term in terms:
            word = {"Apache-2.0": "apache", "Unlicense": "unlicense", "Unicode-3.0": "unicode"}.get(term, term.split("-")[0].lower())
            named = [licenses.read(path) for path in own if word in path.name.lower()]
            for text in named or [licenses.read(path) for path in own] or licenses.missing_text(crate, term):
                texts.setdefault(" ".join(text.split()), (text.strip("\n"), set()))[1].add(name)
        for path in licenses.shipped(crate, "notice", "copyright"):
            text = licenses.read(path)
            texts.setdefault(" ".join(text.split()), (text.strip("\n"), set()))[1].add(name)
    parts = ["The browser demo of Free Realms Revival contains the Rust libraries below and code ported from other projects, each under its own licence; the texts follow the list.\n"
             "Ported: the reader of animations (mobile/assets/src/gr2) from nwn2mdk by Arbos (https://github.com/Arbos/nwn2mdk), Apache-2.0, rewritten in Rust and changed;\n"
             "its decompressor (gr2/oodle1.rs) from the granny decoder of berenm's xoreos-tools, Boost Software License 1.0. Their terms are at the end.\n"
             "Our own code and art: AGPL-3.0-or-later. Source and build recipe: SOURCE.md.\n"
             "Written by mobile/web/licences.py. Do not edit.\n", "\n".join(listed) + "\n"]
    for text, users in sorted(texts.values(), key=lambda entry: (sorted(entry[1]), entry[0])):
        parts.append(f"{licenses.LINE}\n{', '.join(sorted(users))}\n{licenses.LINE}\n\n{text}\n")
    parts.append(f"{licenses.LINE}\n{licenses.read(licenses.HERE / 'rust-std.txt')}")
    # What is in our own crates from others. These files are for the whole project, so they name more than the demo holds.
    for title, path in (("Ported code: mobile/THIRD-PARTY.txt of the repository (Ruffle and Noto Sans are not in the demo)", "mobile/THIRD-PARTY.txt"), ("The project's NOTICE", "NOTICE"), ("Apache License 2.0, for nwn2mdk", "LICENSE-Apache-2.0.txt")):
        parts.append(f"{licenses.LINE}\n{title}\n{licenses.LINE}\n\n{licenses.read(licenses.ROOT / path)}")
    Path(out).write_text("\n".join(parts), encoding="utf-8", newline="\n")
    print(f"{Path(out).name}: {len(listed)} libraries")


if __name__ == "__main__":
    main(sys.argv[1])
