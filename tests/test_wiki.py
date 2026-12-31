"""The player wiki of the website: python -m unittest tests/test_wiki.py

It builds every page from the content in this commit, as pages.yml does, and reads them all."""

import html.parser
import importlib.util
import json
import os
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("wiki", ROOT / "scripts" / "wiki.py")
wiki = importlib.util.module_from_spec(spec)
spec.loader.exec_module(wiki)

VOID = {"meta", "link", "img", "input", "br"}


class Page(html.parser.HTMLParser):
    def __init__(self, text):
        super().__init__()
        self.links, self.ids, self.words, self.tags, self.open, self.bad = [], [], [], [], [], []
        self.feed(text)
        self.text = " ".join(self.words)

    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        self.tags.append((tag, attrs))
        if tag not in VOID:
            self.open.append(tag)
        if "id" in attrs:
            self.ids.append(attrs["id"])
        self.links += [attrs[name] for name in ("href", "src") if name in attrs]
        self.words += [attrs[name] for name in ("alt", "title", "aria-label", "placeholder", "content") if attrs.get(name)]

    def handle_endtag(self, tag):
        if not self.open or self.open.pop() != tag:
            self.bad.append(tag)

    def handle_data(self, data):
        if data.strip():
            self.words.append(data.strip())


class WikiTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.names = {int(key): text for key, text in wiki.read(wiki.SOURCE / "names.json").items()}
        cls.wiki = wiki.Wiki(cls.names).build()
        cls.folder = tempfile.TemporaryDirectory()
        cls.out = Path(cls.folder.name) / "wiki"
        wiki.write(cls.wiki, cls.out)
        cls.files = {path.relative_to(cls.out).as_posix(): path for path in cls.out.rglob("*") if path.is_file()}
        cls.pages = {name: Page(path.read_text(encoding="utf-8")) for name, path in cls.files.items() if name.endswith(".html")}

    @classmethod
    def tearDownClass(cls):
        cls.folder.cleanup()

    def test_same_input_gives_the_same_pages(self):
        again = Path(self.folder.name) / "again"
        subprocess.run([sys.executable, str(ROOT / "scripts/wiki.py"), "--out", str(again)], check=True, capture_output=True,
                       env={**os.environ, "PYTHONHASHSEED": "7", "PYTHONUTF8": "1"})
        self.assertEqual({path.relative_to(again).as_posix() for path in again.rglob("*") if path.is_file()}, set(self.files))
        for name, path in self.files.items():
            self.assertEqual(path.read_bytes(), (again / name).read_bytes(), name)

    def test_every_link_and_anchor_leads_somewhere(self):
        site = {path.relative_to(ROOT / "site").as_posix() for path in (ROOT / "site").rglob("*") if path.is_file()}
        targets = [(name, link) for name, page in self.pages.items() for link in page.links]
        targets += [("index.html", row[2]) for row in json.loads(self.files["search.json"].read_text(encoding="utf-8"))]
        ids, wrong = {name: set(page.ids) for name, page in self.pages.items()}, set()
        for name, link in targets:
            if link.startswith("https://github.com/FreeRealmsRevival/"):
                continue
            path, _, anchor = link.partition("#")
            place = os.path.normpath(os.path.join("wiki", os.path.dirname(name), path)).replace("\\", "/") if path else f"wiki/{name}"
            if place.startswith("wiki/"):
                target = place[5:]
                if target not in self.files or anchor and anchor not in ids[target]:
                    wrong.add((name, link))
            elif place not in site or place.startswith(".."):
                wrong.add((name, link))
        self.assertEqual(sorted(wrong)[:20], [])

    def test_everything_that_is_on_has_its_page(self):
        content = ROOT / "prototype/osfr-tools/data/content"
        quests = [row for path in (content / "quests").glob("*.json") for row in wiki.read(path)["records"] if row.get("enabled", True)]
        packs = [line.split("#")[0].strip() for line in (ROOT / "packs/finished.txt").read_text(encoding="utf-8").splitlines()]
        packs = [pack for pack in packs if pack]
        for pack in packs:
            quests += [row for path in (ROOT / "packs" / pack / "server/quests").glob("*.json") for row in wiki.read(path)["records"] if row.get("enabled", True)]
        entrances = wiki.read(content / "entrances.json")["entrances"]
        for pack in packs:
            path = ROOT / "packs" / pack / "server/entrances.json"
            entrances += wiki.read(path)["entrances"] if path.exists() else []
        wanted = [("quest", row["id"]) for row in quests] + [("pack", pack) for pack in packs]
        wanted += [("job", row["profile_id"]) for row in wiki.read(content / "jobs.json")["records"]]
        wanted += [("ride", row["id"]) for row in wiki.read(content / "mounts.json")["mounts"]]
        wanted += [("house", row["property_id"]) for row in wiki.read(content / "houses.json")["lots"] if row["enabled"]]
        wanted += [("item", row["item_id"]) for row in wiki.read(content / "pets.json")["items"]]
        for kind, key in wanted:
            self.assertIn((kind, key), self.wiki.refs)
            path = self.wiki.path(kind, key)
            self.assertIn(path, self.pages, (kind, key))
            self.assertIn(self.wiki.refs[kind, key][1], self.pages[path].text)
        for row in entrances:
            self.assertIn(row["encounter_id"], self.wiki.battle_of, row["title"])
            self.assertIn(self.wiki.path("battle", self.wiki.battle_of[row["encounter_id"]]), self.pages)

    def test_no_name_is_missing(self):
        self.assertEqual(self.wiki.warnings, [], "a new name needs: python scripts/wiki.py --out <folder> --locale <table>")
        wrong = re.compile(r"<STRING|\bNone\b|\bnull\b|\bundefined\b|\bNaN\b|[{}]|&\w+;|a townsperson|a surprise|\bQuest \d{5,}")
        for name, page in self.pages.items():
            self.assertIsNone(wrong.search(page.text), (name, wrong.search(page.text)))
            self.assertFalse({"True", "False"} & set(page.words), name)

    def test_nothing_from_behind_the_scenes_is_on_a_page(self):
        wrong = re.compile(r"\blab/|[A-Za-z]:\\|/Users/|/home/|Global\.Text|\.(?:json|rs|py|adr|dds|gfx|swf|txt)\b|sha256|fandom|fanbyte|_string_id|\b(?:npc|model|item|quest)_id|"
                           r"\bFRX-|\bT\d{3}\b|\bLxzxrus|Sanctuary@|\breconstructed\b|legacy_|0x[0-9a-f]{4}|\bcq\.py|TODO|FIXME", re.I)
        for name, page in self.pages.items():
            self.assertIsNone(wrong.search(page.text), (name, wrong.search(page.text)))

    def test_the_table_holds_names_only(self):
        """No dialogue and no description of the client may get into the repository or onto a page."""
        for key, text in self.names.items():
            self.assertLessEqual(len(text), wiki.LONGEST_NAME, key)
            self.assertNotRegex(text, r"\n|[{}<>]", key)
        self.assertEqual(set(self.names), set(self.wiki.name.used), "names.json holds a name that no page uses")
        prose, titles = set(), {row[0] for row in self.wiki.item_rows.values()}  # some answers in a talk are the name of an item

        def look(value):
            if isinstance(value, dict):
                for key, each in value.items():
                    if isinstance(each, int) and not isinstance(each, bool):
                        if re.search(r"name|title", key):
                            titles.add(each)
                        elif re.search(r"description|text_string|text_id|intro|greeting|dialog|say|body|response|tooltip|message", key):
                            prose.add(each)
                    look(each)
            elif isinstance(value, list):
                for each in value:
                    look(each)
        for path in (ROOT / "prototype/osfr-tools/data/content").rglob("*.json"):
            look(wiki.read(path))
        self.assertEqual({key: self.names[key] for key in (prose - titles) & set(self.names)}, {})

    def test_every_page_is_whole_and_safe(self):
        for name, page in self.pages.items():
            with self.subTest(name):
                self.assertEqual((page.bad, page.open), ([], []))
                self.assertEqual(len(page.ids), len(set(page.ids)), name)
                self.assertEqual(sum(tag == "h1" for tag, _ in page.tags), 1)
                self.assertIn("Unofficial fan project.", page.text)
                self.assertIn("not affiliated with Daybreak Game Company or Sony", page.text)
                policy = next(attrs["content"] for tag, attrs in page.tags if attrs.get("http-equiv") == "Content-Security-Policy")
                self.assertTrue(policy.startswith("default-src 'none';"))
                self.assertNotIn("unsafe", policy)
                for tag, attrs in page.tags:
                    self.assertFalse(tag == "style" or "style" in attrs or any(key.startswith("on") for key in attrs), tag)
                    self.assertFalse(tag == "script" and not attrs.get("src"))
                    self.assertFalse(tag in ("img", "script", "link") and str(attrs.get("src") or attrs.get("href")).startswith("http"))
                    self.assertFalse(tag == "img" and "alt" not in attrs)

    def test_it_stays_small(self):
        self.assertLess(len(self.files), 8000)
        self.assertLess(sum(path.stat().st_size for path in self.files.values()), 60_000_000)
        self.assertLess(self.files["search.json"].stat().st_size, 1_500_000)

    def test_every_page_of_the_site_has_the_tab(self):
        tabs = [path for path in (ROOT / "site").glob("*.html") if 'class="tabs"' in path.read_text(encoding="utf-8")]
        self.assertGreater(len(tabs), 7)
        for path in tabs:
            self.assertIn('<li><a href="wiki/">Wiki</a></li>', path.read_text(encoding="utf-8"), path.name)

    def test_money_and_treasure_war_follow_the_data(self):
        cache = self.wiki.data.cache
        kept = dict(cache)
        try:
            cache["sc_rewards.json"] = {"schema_version": 1, "enabled": True, "kart_race": 77, "treasure_war_match": 4, "new_rule": {"a": [1]}}
            table = self.wiki.money_table()
            self.assertIn("<td data-label=\"Station Cash\">77</td>", table)
            self.assertIn("Treasure war match", table)
            for is_open in (False, True):
                cache["treasure_war.json"] = dict(kept["treasure_war.json"], open=is_open)
                self.wiki.minigame_pages()
                self.assertEqual("You can&#x27;t play this game yet" not in self.wiki.pages["minigames/treasure-war.html"].replace("can't", "can&#x27;t"), is_open)
        finally:
            cache.clear()
            cache.update(kept)

    def test_a_pack_goes_over_the_content_as_the_guide_says(self):
        old = {"rows": [{"id": 1, "a": 1}, {"id": 2}], "list": [1], "gone": 1}
        new = {"rows": [{"id": 1, "a": 2}, {"id": 2, "$delete": True}, {"id": 3}], "list": {"$append": [2]}, "gone": None}
        self.assertEqual(wiki.merge(old, new, "p"), {"rows": [{"id": 1, "a": 2}, {"id": 3, "_pack": "p"}], "list": [1, 2]})


if __name__ == "__main__":
    unittest.main()
