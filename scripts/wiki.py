#!/usr/bin/env python3
"""Build the player wiki for the website from the server's own data.

    python scripts/wiki.py --out _site/wiki
    python scripts/wiki.py --out build/wiki --locale <id-to-text.json>   # refresh site/wiki/names.json

Only the standard library, and the same input always gives the same pages. The pages say what the
data says, in our own short words: the client's dialogue and descriptions are never read. Names that
the data holds only as text numbers come from site/wiki/names.json, a table of short names.
A pack's files are merged as docs/Modding.md describes, and what they add is marked as new.
"""
import argparse
import html
import json
import re
import shutil
import sys
from collections import Counter, defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))
from quest_text_backfill import jenkins_lookup2  # noqa: E402

CONTENT = ROOT / "prototype/osfr-tools/data/content"
RELEASE = ROOT / "prototype/osfr-tools/data/release"
PACKS = ROOT / "packs"
SOURCE = ROOT / "site/wiki"
SITE_URL = "https://freerealmsrevival.github.io/free-realms-revival/"
REPO_URL = "https://github.com/FreeRealmsRevival/free-realms-revival/"
LONGEST_NAME = 80  # a longer text is a description, and those stay in the client
ROWS_PER_PAGE = 300
ROW_KEYS = ("id", "guid", "key", "item_id", "npc_guid", "npc", "npc_id", "profile_id", "entry_id", "zone_id", "name")
MONTHS = "January February March April May June July August September October November December".split()


def read(path):
    with open(path, encoding="utf-8") as file:
        return json.load(file)


# ---------------------------------------------------------------- names

def clean(text):
    """A client string as a plain name: '{n}Fish{pl="Fish"}' is 'Fish'."""
    text = html.unescape(html.unescape(re.sub(r"\{[^{}]*\}", "", text)))
    return re.sub(r"\s+", " ", re.sub(r"<[^<>]*>", " ", text)).strip()


class Names:
    """Text numbers to names: the packs' texts, our own additions, then the committed table."""

    def __init__(self, table, additions, packs):
        self.table, self.additions, self.packs = table, additions, packs
        self.used, self.missing = {}, set()

    def __call__(self, number, fallback=None):
        if not number:
            return fallback
        text = self.packs.get(number) or self.additions.get(jenkins_lookup2(f"Global.Text.{number}"))
        ours = bool(text)
        name = clean(text or self.table.get(number, ""))
        if name and len(name) <= LONGEST_NAME:
            if not ours:
                self.used[number] = name
            return name
        if fallback is None:
            self.missing.add(number)
        return fallback


# ---------------------------------------------------------------- data

def tag(value, pack):
    """Mark what a pack adds: the row itself, or every row of a list."""
    for row in value if isinstance(value, list) else [value]:
        if isinstance(row, dict):
            row["_pack"] = pack
    return value


def row_key(rows):
    if rows and all(isinstance(row, dict) for row in rows):
        for key in ROW_KEYS:
            if all(key in row for row in rows) and len({json.dumps(row[key]) for row in rows}) == len(rows):
                return key
    return None


def merge(old, new, pack):
    """Put a pack's file over ours (docs/Modding.md) and mark the rows it adds."""
    if isinstance(old, list) and isinstance(new, dict):
        if "$replace" in new:
            return tag(new["$replace"], pack)
        return old + tag(new.get("$append", []), pack)
    if isinstance(old, list) and isinstance(new, list):
        key = row_key(old)
        if key is None or not all(isinstance(row, dict) and key in row for row in new):
            return tag(new, pack)
        places = {json.dumps(row[key]): index for index, row in enumerate(old)}
        gone = set()
        for row in new:
            index = places.get(json.dumps(row[key]))
            if row.get("$delete"):
                gone.add(index)
            elif index is None:
                old.append(tag(row, pack))
            else:
                old[index] = merge(old[index], row, pack)
        return [row for index, row in enumerate(old) if index not in gone]
    if isinstance(old, dict) and isinstance(new, dict):
        for key, value in new.items():
            if value is None:
                old.pop(key, None)
            else:
                old[key] = merge(old[key], value, pack) if key in old else tag(value, pack)
        return old
    return new


class Data:
    """Every content file the wiki reads, with all the packs on top."""

    def __init__(self):
        ids = [line.split("#")[0].strip() for line in (PACKS / "finished.txt").read_text(encoding="utf-8").splitlines()]
        self.packs = {name: read(PACKS / name / "mod.json") for name in sorted(filter(None, ids))}
        self.texts, self.over, self.cache = {}, defaultdict(list), {}
        for pack in self.packs:
            for path in sorted((PACKS / pack / "text").glob("en_us.json")):
                self.texts.update({int(key): text for key, text in read(path).items() if key.isdigit()})
            server = PACKS / pack / "server"
            for path in sorted(server.rglob("*.json")):
                self.over[path.relative_to(server).as_posix()].append((pack, path))

    def file(self, name):
        if name not in self.cache:
            path = CONTENT / name
            value = read(path) if path.exists() else {}
            for pack, over in self.over.get(name, []):
                extra = read(over)
                if path.exists():
                    value = merge(value, extra, pack)
                else:
                    for rows in extra.values():
                        if isinstance(rows, list):
                            tag(rows, pack)
                    value = merge(value, extra, pack) if value else tag(extra, pack)
            self.cache[name] = value
        return self.cache[name]

    def folder(self, name):
        names = {f"{name}/{path.name}" for path in (CONTENT / name).glob("*.json")}
        names |= {key for key in self.over if key.startswith(name + "/")}
        return [self.file(key) for key in sorted(names)]

    def records(self, folder):
        return [row for file in self.folder(folder) for row in file.get("records", [])]


# ---------------------------------------------------------------- html

def h(text):
    return html.escape(str(text), quote=True)


def slugify(name):
    name = name.replace("'", "").replace("’", "").lower()
    return re.sub(r"[^a-z0-9]+", "-", name).strip("-")[:60].strip("-") or "x"


def number(value):
    return f"{value:,}"


def plural(count, one, many=None):
    return f"{number(count)} {one if count == 1 else many or one + 's'}"


def and_list(parts, word="and"):
    parts = list(parts)
    if len(parts) < 2:
        return "".join(parts)
    return ", ".join(parts[:-1]) + f" {word} " + parts[-1]


def bullets(rows, cls=""):
    rows = [row for row in rows if row]
    return (f'<ul class="{cls}">' if cls else "<ul>") + "".join(f"<li>{row}</li>" for row in rows) + "</ul>" if rows else ""


def few(rows, limit=12, cls=""):
    """A list whose tail is folded away, so that a page stays readable."""
    rows = [row for row in rows if row]
    if len(rows) <= limit + 3:
        return bullets(rows, cls)
    return bullets(rows[:limit], cls) + f"<details><summary>Show {len(rows) - limit} more</summary>{bullets(rows[limit:], cls)}</details>"


def panel(title, body, colour="", anchor=""):
    if not body:
        return ""
    return (f'<section class="panel{" " + colour if colour else ""}"' + (f' id="{anchor}"' if anchor else "") + f"><h2>{title}</h2>{body}</section>")


def facts(rows):
    rows = [(key, value) for key, value in rows if value]
    return '<dl class="facts">' + "".join(f"<div><dt>{key}</dt><dd>{value}</dd></div>" for key, value in rows) + "</dl>" if rows else ""


def table(heads, rows, anchors=None):
    """A table that becomes a list of cards on a phone (wiki.css reads data-label)."""
    rows = list(rows)
    if not rows:
        return ""
    keep = [place for place in range(len(heads)) if any(row[place] for row in rows)]
    out = ['<div class="scroll"><table class="list"><thead><tr>', *(f'<th scope="col">{heads[place]}</th>' for place in keep), "</tr></thead><tbody>"]
    for index, row in enumerate(rows):
        out.append(f'<tr id="{anchors[index]}">' if anchors and anchors[index] else "<tr>")
        for place in keep:
            cell = str(row[place] or "")
            if place == 0:
                out.append(f'<th scope="row">{cell}</th>')
            elif cell:
                out.append(f'<td data-label="{h(re.sub("<[^>]+>", "", heads[place]))}">{cell}</td>')
            else:
                out.append('<td class="none"></td>')
        out.append("</tr>")
    return "".join(out) + "</tbody></table></div>"


GUESS = '<abbr class="guess" title="Our best guess. The original rule is lost.">(R)</abbr>'


def stars(count):
    count = max(0, min(5, int(count or 0)))
    return f'<span class="stars"><span aria-hidden="true">{"★" * count}{"☆" * (5 - count)}</span> {count} of 5</span>' if count else ""


def inline(text):
    """Bold, code and links of the small Markdown our own files use."""
    text = h(text)
    text = re.sub(r"\*\*(.+?)\*\*", r"<strong>\1</strong>", text)
    text = re.sub(r"`([^`]+)`", r"<code>\1</code>", text)

    def link(match):
        label, target = match.groups()
        if target.startswith("wiki:"):
            target = "@/" + target[5:]
        elif target.startswith("site:"):
            target = "^/" + target[5:]
        elif target.startswith("#"):
            target = REPO_URL + "blob/main/ROADMAP.md" + target
        elif not target.startswith("https://"):
            target = REPO_URL + "blob/main/" + target
        return f'<a href="{target}">{label}</a>'
    return re.sub(r"\[([^\]]+)\]\(([^)\s]+)\)", link, text)


def markdown(text):
    """Paragraphs, lists, tables and ### headings of our own files as html."""
    out = []
    for block in re.split(r"\n\s*\n", text.strip()):
        lines = [line.rstrip() for line in block.splitlines() if line.strip()]
        if lines and lines[0].startswith("### "):
            out.append(f"<h3>{inline(lines.pop(0)[4:])}</h3>")
        if not lines:
            continue
        if lines[0].startswith("|"):
            cells = [[cell.strip() for cell in line.strip("|").split("|")] for line in lines]
            out.append(table([inline(cell) for cell in cells[0]], [[inline(cell) for cell in row] for row in cells[2:]]))
        elif re.match(r"- |\d+\. ", lines[0]):
            kind, rows = "ul" if lines[0].startswith("- ") else "ol", []
            for line in lines:
                if re.match(r"- |\d+\. ", line):
                    rows.append(re.sub(r"^(- |\d+\. )", "", line))
                else:
                    rows[-1] += " " + line.strip()
            out.append(f"<{kind}>" + "".join(f"<li>{inline(row)}</li>" for row in rows) + f"</{kind}>")
        else:
            out.append(f"<p>{inline(' '.join(lines))}</p>")
    return "".join(out)


def sections(text, level="##"):
    """The '## Heading' parts of a Markdown file as (heading, text); what stands before them has no heading."""
    parts = re.split(rf"(?m)^{level} (.+)$", text)
    return [("", parts[0])] + list(zip(parts[1::2], parts[2::2]))


# ---------------------------------------------------------------- the wiki

# A part of the wiki: its name, a face from the site's own drawings, a colour and what it is about.
PARTS = {
    "guides": ("Guides", "duck", "green", "Your first hour, earning money, choosing a job and more."),
    "quests": ("Quests", "adventurer", "orange", "Every quest: who gives it, what to do and what you get."),
    "battles": ("Battles and dungeons", "warrior", "pink", "Levels, goals, foes and prizes."),
    "jobs": ("Jobs", "blacksmith", "", "All the jobs, how to learn them and what they can do."),
    "areas": ("Areas", "umbrella", "teal", "Places, travel points and what to do there."),
    "people": ("People and shops", "postman", "purple", "Who gives quests, teaches jobs or sells things."),
    "items": ("Items", "chef", "orange", "Clothes, weapons, food and furniture, and where to get them."),
    "pets": ("Pets", "sock", "green", "Every pet and how to get it."),
    "rides": ("Rides", "kart", "pink", "Every ride, how fast it is and where to get it."),
    "houses": ("Houses", "clock", "teal", "House lots and how to get one."),
    "recipes": ("Recipes", "biscuit", "", "What cooks, smiths and miners can make."),
    "gathering": ("Fishing, mining and farming", "fisherman", "teal", "What you can catch, dig up, pick and grow."),
    "collections": ("Collections", "button", "purple", "Sets of things to find, and where they are."),
    "achievements": ("Achievements and titles", "wizard", "orange", "What to do for each trophy, and the titles you can wear."),
    "minigames": ("Minigames", "soccer_star", "green", "Races, derbies, soccer, chess, cards and more."),
    "events": ("Events", "jar", "pink", "What happens when in the year."),
    "new": ("New in the Revival", "biscuit", "purple", "Packs, quests and features that we added."),
}
# The zones and the map shapes call these places by two names.
AREA_NAMES = {"Blackspore Swamp": "Blackspore", "Wilds": "The Wilds"}
# Small categories that players look for in one place
ITEM_GROUPS = {"Clothing": "Other clothing", "Miscellaneous": "Backpacks and shoulders", "Collections": "Collection finds", "Extras": "Other things", "Tickets": "Other things", "Pet Pals": "Other things",
               "Junk": "Other things", "Soil": "Seed", "Steering": "Kart and derby parts", "Traction": "Kart and derby parts"}
ITEM_GROUPS |= dict.fromkeys(("Hair Styles", "Facial Hair Styles", "Face Paints", "Hair Colors", "Eye Colors", "Wing Patterns"), "Hair and face")
ITEM_GROUPS |= dict.fromkeys(("Chassis", "Mod A", "Mod B", "Turbo", "Engine", "Decals"), "Kart and derby parts")
ITEM_GROUPS |= dict.fromkeys(("Walls and Roofs", "Roofs", "Floors", "Blocks"), "Building Blocks")
NOT_A_NAME = re.compile(r"wiki|merchant stub|unnamed|unknown", re.I)


def drawn(person):
    """Whether the server puts this person in the world (RegionalNpc::drawn in src/world.rs)."""
    placement, body = person.get("placement"), (person.get("model_id") or 0) > 0
    if placement == "legacy_data":
        return True
    if placement == "instance":
        return False
    if placement == "video_index":
        return person.get("placement_confidence") in ("high", "medium") and body
    return body and (person.get("name_string_id") or 0) > 0


def walk(value):
    """Every row inside a nested value."""
    if isinstance(value, dict):
        yield value
    for each in value.values() if isinstance(value, dict) else value if isinstance(value, list) else []:
        yield from walk(each)


def every_step(quest):
    for step in quest["objectives"]:
        yield step
        yield from step.get("alternatives", [])


class Wiki:
    def __init__(self, names):
        self.data = Data()
        added = read(RELEASE / "locale-additions.json")
        added = {row["hash"]: row["text"] for row in (added if isinstance(added, list) else added["rows"])}
        self.name = Names(names, added, self.data.texts)
        self.pages, self.search, self.refs, self.warnings = {}, [], {}, []
        self.roadmap = (ROOT / "ROADMAP.md").read_text(encoding="utf-8")
        self.status = [[cell.strip() for cell in line.strip().strip("|").split("|")] for line in self.roadmap.splitlines()
                       if line.startswith("|") and line.count("|") == 4 and not re.match(r"\|(---| What )", line)]
        self.load()
        self.load_games()
        self.register()
        # An item's sources link other items, so the second pass knows every address.
        for _ in range(2):
            self.find_sources()
            self.place_items()

    # ---- pages

    def page(self, path, title, body, part="", trail=(), side="", lead="", face="", about="", kind="", words=""):
        """Keep one page. In a link, '@/' is the wiki's folder and '^/' the website's."""
        crumbs = [("Wiki", "@/index.html")] if path != "index.html" else []
        if part and path != f"{part}/index.html":
            crumbs.append((PARTS[part][0], f"@/{part}/index.html"))
        crumbs += trail
        steps = "".join(f'<li><a href="{url}">{h(label)}</a></li>' for label, url in crumbs)
        nav = f'<nav class="crumbs" aria-label="You are here"><ol>{steps}<li aria-current="page">{h(title)}</li></ol></nav>' if steps else ""
        lead = f'<section class="panel intro">{nav}{lead}</section>' if nav or lead else ""
        inner = (f'<div class="sheet two"><div class="main">{lead}{body}</div><aside class="side" aria-label="At a glance">{side}</aside></div>'
                 if side else f'<div class="sheet">{lead}{body}</div>')
        about = about or f"{title} in the player wiki of Free Realms Revival."
        self.pages[path] = self.shell(path, title, inner, face or (PARTS[part][1] if part else "adventurer"), about)
        self.search.append([title, kind or (PARTS[part][0] if part else "Wiki"), path, words])

    def shell(self, path, title, inner, face, about):
        up = "../" if "/" in path else ""
        full = f"{h(title)} | Free Realms Revival wiki (unofficial fan project)"
        here = "page" if path == "index.html" else "true"
        tabs = "".join(f'<li><a href="^/{name}.html"{extra}>{label}</a></li>' if name != "wiki" else f'<li><a href="@/index.html" aria-current="{here}">Wiki</a></li>'
                       for name, label, extra in (("index", "Home", ""), ("download", "Download", ' class="get"'), ("servers", "Servers", ""), ("host", "Host", ""),
                                                  ("mods", "Mods", ""), ("wiki", "Wiki", ""), ("safety", "Stay safe", ""), ("help", "Help", "")))
        parts = "".join(f'<li><a href="@/{part}/index.html">{h(row[0])}</a></li>' for part, row in PARTS.items())
        text = f"""<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'self'; script-src 'self'; connect-src 'self'; img-src 'self'; font-src 'self'; base-uri 'none'; form-action 'none'">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="referrer" content="no-referrer">
<title>{full}</title>
<meta name="description" content="{h(about)}">
<meta name="theme-color" content="#1583e0">
<meta property="og:type" content="website">
<meta property="og:site_name" content="Free Realms Revival">
<meta property="og:title" content="{full}">
<meta property="og:description" content="{h(about)}">
<meta property="og:url" content="{SITE_URL}wiki/{'' if path == 'index.html' else path}">
<meta property="og:image" content="{SITE_URL}assets/img/social.png">
<meta name="twitter:card" content="summary_large_image">
<link rel="icon" href="^/assets/img/favicon.svg" type="image/svg+xml">
<link rel="icon" href="^/assets/img/favicon.png" type="image/png" sizes="48x48">
<link rel="preload" href="^/assets/fonts/LilitaOne-Regular.woff2" as="font" type="font/woff2" crossorigin>
<link rel="stylesheet" href="^/assets/site.css">
<link rel="stylesheet" href="@/wiki.css">
<script src="@/wiki.js" defer></script>
</head>
<body>
<div class="sky" aria-hidden="true"></div>
<a class="skip" href="#main">Skip to main content</a>
<header class="wrap bar">
<a class="brand" href="^/index.html"><img src="^/assets/img/wordmark.svg" alt="Free Realms Revival" width="901" height="300"></a>
<p class="unofficial"><strong>Unofficial fan project.</strong> Not affiliated with Daybreak Game Company or Sony.</p>
<nav class="tabs" aria-label="Main"><ul>{tabs}</ul></nav>
</header>
<main id="main" class="wrap">
<div class="title"><span class="face big f-{face}" aria-hidden="true"></span><h1>{h(title)}</h1></div>
<div class="page">
<form class="find" role="search" data-root="{up}" hidden><label for="find">Search the wiki</label><input id="find" type="search" autocomplete="off" placeholder="Quest, pet, item, person..." maxlength="60"><div class="found" id="found" aria-live="polite"></div></form>
{inner}
</div>
</main>
<footer><div class="wrap">
<nav aria-label="Parts of the wiki"><ul class="links">{parts}<li><a href="@/working.html">What works</a></li></ul></nav>
<p>Something wrong on this page? <a href="{REPO_URL}issues/new?template=report-a-problem.yml">Tell us</a>. We make the wiki from the server's own data, so it changes when the game does. {GUESS} marks our best guess: the original server is gone, and so are some of its rules.</p>
<p>Free Realms Revival is an unofficial fan project, not affiliated with Daybreak Game Company or Sony. Free Realms and its names belong to their owners. The pages, drawings and descriptions in this wiki are ours.</p>
<p>This site has no ads, cookies or trackers. <a href="^/privacy.html">Privacy</a></p>
</div></footer>
</body>
</html>
"""
        text = re.sub(r"([!?.])</a>\.", r"\1</a>", text)   # "Win Sheep Watch!" needs no second mark
        return text.replace('"@/', f'"{up}').replace('"^/', f'"{up}../')

    def ref(self, kind, key, label=None):
        """A link to something, or just its name."""
        url, name = self.refs.get((kind, key), (None, ""))
        text = h(label or name)
        return f'<a href="{url}">{text}</a>' if url else text

    def add_refs(self, kind, folder, rows):
        """rows are (key, name). Things that share a name get their number in the address."""
        rows = list(rows)
        count = Counter(slugify(name) for _, name in rows)
        for key, name in rows:
            slug = slugify(name)
            if count[slug] > 1 or slug == "index" or slug.startswith("list-"):
                slug += f"-{slugify(str(key))}"
            self.refs[kind, key] = (f"@/{folder}/{slug}.html", name)

    def path(self, kind, key):
        return self.refs[kind, key][0][2:]

    def new(self, row):
        """The mark for something a pack adds."""
        pack = row.get("_pack")
        return f' <a class="tag new" href="{self.refs["pack", pack][0]}">New</a>' if pack else ""

    def note(self, *names):
        """What the ROADMAP says today about these parts of the game."""
        rows = [row for name in names for row in self.status if row[0].lower().startswith(name.lower())]
        body = "".join(f"<p><strong>{inline(row[0])}:</strong> {inline(row[1])} <em>What's next: {inline(row[2])}</em></p>" for row in rows)
        return panel("How well it works", body + '<p class="small"><a href="@/working.html">Everything that is still missing or rough</a></p>', "purple") if body else ""

    # ---- load

    def load(self):
        data, name = self.data, self.name
        self.jobs = [job for job in data.file("jobs.json")["records"] if job["profile_id"]]
        self.job = {job["profile_id"]: job for job in self.jobs}
        job_of_quest = {quest: job["profile_id"] for job in self.jobs if job["id"] != "adventurer" for quest in job["quest_ids"]}
        # Places
        shapes = data.file("regions.json")
        self.shapes = sorted((place for place in shapes["places"] if place["id"] != "newbiezone"), key=lambda place: -place["priority"])
        self.region = {row["id"]: row["name"] for row in shapes["regions"]}
        self.zone = {zone["id"]: AREA_NAMES.get(zone["name"], zone["name"]) for zone in data.file("zones.json")["records"]}
        self.points = data.file("travel.json")["points"]
        self.new_areas = {row["name"]: row for file in data.folder("areas") for row in file["areas"]}
        # People
        self.people, self.hidden, twins = {}, {}, {}
        spawned = {row["content_key"]: row for row in data.file("npc_spawns_extra.json")["records"] if row.get("content_key")}
        self.alias = {row["ref_id"]: row["resolution"]["npc_id"] for row in data.file("npcs_unresolved.json").get("records", [])
                      if (row.get("resolution") or {}).get("npc_id")}
        for person in data.records("npcs"):
            key, label, pack, spawn = person["npc_id"], self.person_name(person), person.get("_pack"), spawned.get(person["npc_id"])
            person["label"] = label
            for new in self.new_areas:
                if pack and new.lower() == f"the {person.get('zone')}".lower():
                    person["zone"] = new
            if pack and (pack, label) in twins:
                self.alias[key] = twins[pack, label]   # one person who stands somewhere else later in a story
            elif label and (pack or spawn or drawn(person)):
                self.people[key] = dict(person, position=spawn["position"], placement="reference_data", placement_confidence="high") if spawn else person
                twins[pack, label] = key
            else:
                self.hidden[key] = label
        # Quests
        self.quests, self.quests_off = {}, []
        for quest in data.records("quests"):
            quest["job"] = quest.get("job") or job_of_quest.get(quest["id"])
            quest["label"] = name(quest["title_string_id"], "")
            if not quest.get("enabled", True):
                self.quests_off.append(quest)
                continue
            if not quest["label"]:
                quest["label"] = f"Quest {quest['id']}"
                self.warnings.append(f"quest {quest['id']} has no title")
            self.quests[quest["id"]] = quest
        # Battles: every entrance, then the field battles that have none
        self.fights = {fight["id"]: fight for fight in data.folder("fights")}
        self.battles, self.battle_of = {}, {}
        for entrance in data.file("entrances.json")["entrances"]:
            fight = self.fights.get(entrance["fight"], {})
            if not fight or fight.get("enabled") is False:
                continue
            key = next((key for key, battle in self.battles.items() if battle["fight"] is fight), entrance["id"])
            if key == entrance["id"]:
                self.battles[key] = dict(entrance, fight=fight, label=clean(entrance["title"]), more=[])
            else:
                self.battles[key]["more"].append(entrance)
            for other in (fight["id"], entrance["encounter_id"], entrance.get("counts_as"), (fight.get("entry") or {}).get("battle_row")):
                if isinstance(other, int):
                    self.battle_of.setdefault(other, key)
        field = data.file("field_battles.json")
        same = {slugify(battle["label"]): key for key, battle in self.battles.items()}
        for row in field["battles"]:
            label = name(row["title_id"], "")
            if slugify(label) in same:
                self.battle_of.setdefault(row["id"], same[slugify(label)])
            elif label and self.fights.get(row["id"], row).get("enabled") is not False and row["id"] not in self.battle_of:
                key = f"field-{row['id']}"
                self.battles[key] = {"id": key, "label": label, "row": row, "at": row["spawner"]["position"], "guid": row["spawner"]["guid"],
                                     "name": row["spawner"]["name"], "_pack": row.get("_pack")}
                self.battle_of[row["id"]] = key
        # Foes by the number a quest or fight calls them
        self.enemy = {}
        for row in data.file("enemies.json")["definitions"]:
            for key in ("actor_kind_id", "definition_id"):
                self.enemy.setdefault(row.get(key), clean(row["kind"]))
        for row in data.file("field_enemies.json")["enemies"]:
            self.enemy.setdefault(row["definition_id"], clean(row["name"]))
        for key, row in field["skirmishes"]["encounters"].items():
            self.enemy.setdefault(int(key), clean(row["name"]))
        for fight in self.fights.values():
            for kind in fight.get("kinds", {}).values():
                self.enemy.setdefault(kind.get("definition_id"), clean(kind.get("name") or ""))
        self.enemy = {key: label for key, label in self.enemy.items() if key and label}
        self.quest_drops = defaultdict(list)
        for row in data.file("field_kill_rewards.json")["quest_drops"]:
            self.quest_drops[row["quest_id"], row["item_id"]].append(row)
        # Things in the world a quest can point at
        self.actor = {row["spawn_guid"]: clean(row.get("name") or "") for row in data.file("npc_spawns_extra.json")["records"]}
        for battle in self.battles.values():
            self.actor.setdefault(battle["guid"], clean(battle["name"]))
        self.nodes, self.pools = {}, []
        for file in ("quest_nodes.json", "harvest_nodes.json", "mining_nodes.json", "collection_nodes.json"):
            rows = data.file(file)
            self.nodes.update({row["key"]: dict(row, label=clean(row["name"])) for row in rows["node_types"]})
            if file != "quest_nodes.json":
                self.pools += rows["pools"]
        spots = defaultdict(set)
        for file in ("harvest_nodes.json", "mining_nodes.json", "collection_nodes.json"):
            for row in data.file(file)["spawns"]:
                spots[row["pool_key"]].add(self.place(row["position"]) if row["zone_definition_id"] < 100 else None)
        for pool in self.pools:
            pool["areas"] = sorted(filter(None, spots[pool["key"]]))
        # Items and shops
        self.item_rows, self.fixed_names = {}, {}
        for file in ("item-table.json", "item-table-supplement.json"):
            rows = read(RELEASE / file)
            self.item_rows.update({row[0]: row[1] for row in rows["rows"]})
            self.fixed_names.update({int(key): pair[1] for key, pair in rows.get("pc_name_ids", {}).items()})
        self.name_hints = {}   # prizes carry the names of items that the table lacks
        for value in [fight.get("rewards") for fight in self.fights.values()] + [field, data.file("minigame_rewards.json"), data.file("gift_catalog.json")]:
            for row in walk(value):
                if row.get("item_id") and row.get("name_id"):
                    self.name_hints.setdefault(row["item_id"], row["name_id"])
        self.pack_items = {row["id"]: row for row in data.file("items.json").get("items", [])}
        stores = data.file("stores.json")
        self.shop = {row["item_id"]: row for row in stores["items"]}
        self.sc_scale = stores["station_cash"].get("sc_price_scale", 1)
        self.unseen = {row["item_id"] for row in data.file("unseen_furniture.json")["items"]}
        self.categories = {row["id"]: row["name_id"] for row in read(RELEASE / "categories.json")["categories"]}
        lists = read(CONTENT / "startup/snapshot.json")["catalogues"]["coin_store"]
        self.coin_shop = {row["id"] for rows in lists.values() for row in rows}
        self.recipes = data.file("recipes.json")["records"]
        self.recipe = {row["recipe_id"]: row for row in self.recipes}
        # The calendar
        seasons = {row["name"]: row for row in data.file("client_areas.json")["seasons"]}
        self.events = {row["key"]: dict(row, dates=seasons.get(row["season"])) for row in data.file("event_calendar.json")["events"]}

    def person_name(self, person):
        own = clean(person.get("name") or "")
        if person.get("_pack"):
            return self.name(person.get("name_string_id"), own)
        label = own if own and not re.search(r"[,/:(]", own) and not NOT_A_NAME.search(own) else self.name(person.get("name_string_id"), "")
        return "" if NOT_A_NAME.search(label) else label

    def load_games(self):
        """Every minigame that has a number: (page, name, difficulty)."""
        data, name, games = self.data, self.name, {}

        def add(group, key, label, level=None):
            if key and label and key not in games:
                games[key] = (group, label, level)
        for row in data.file("kart_rows.json")["rows"]:
            add("racing", row["game_id"], name(row["name_id"], ""), row["difficulty"])
        for row in data.file("derby_minigames.json")["records"]:
            add("derby", row["id"], name(row["name_string_id"], "").rstrip(":"))
        for row in data.file("soccer.json")["games"]:
            add("soccer", row["id"], name(row["name_id"], ""), row["difficulty"])
        for file, group in (("tower_defense.json", "tower-defense"), ("music_game.json", "music"), ("spot_game.json", "spot")):
            for row in data.file(file)["games"]:
                add(group, row["game_id"], name(row["name_id"], ""), row["difficulty"])
        for file, group in (("sword_game.json", "sword"), ("mail_sorting.json", "mail"), ("artifact_hunt.json", "digging"), ("mining.json", "mining"), ("harvesting.json", "harvesting")):
            rows = data.file(file)
            add(group, rows["game_id"], name(rows["name_id"], ""), rows.get("difficulty"))
            for row in rows.get("games", []):
                add(group, row["game_id"], name(row["name_id"], ""), row.get("difficulty"))
        for row in data.file("chess.json")["rows"]:
            add("chess", row["row_id"], "Chess", row["difficulty"])
        add("chess", 21, "Checkers")
        war = data.file("treasure_war.json")
        add("treasure-war", war["game_id"], name(war["name_id"], "Treasure War"))
        for row in data.file("card_game.json")["rows"] + data.file("card_game.json")["hidden_rows"]:
            add("cards", row["minigame_id"], name(row["name_id"], ""))
        for row in data.file("fishing_spots.json")["spots"]:
            add("fishing", row["game_id"], name(row["name_id"], ""))
        for row in self.recipes:
            add("recipes", row["minigame_id"], clean(row["name"]))
        self.challenges = data.file("world_challenges.json")["challenges"]
        for row in self.challenges:
            add("challenges", row["id"], clean(row["title"]), row["difficulty"])
        for row in data.file("minigame_rewards.json")["games"]:
            add("other", row["game_id"], clean(row["name"]))
        for row in data.file("activity_catalogue.json")["rows"]:
            add("other", row["id"], name(row.get("name_id"), ""))
        self.games = games

    # ---- where things are

    def place(self, spot):
        """The area a position is in, by the most exact shape round it."""
        if spot:
            x, z = spot[0], spot[2]
            for place in self.shapes:
                for shape in place["shapes"]:
                    if (x - shape["x"]) ** 2 + (z - shape["z"]) ** 2 <= shape["r"] ** 2 if shape["shape"] == "sphere" else \
                            shape["x1"] <= x <= shape["x2"] and shape["z1"] <= z <= shape["z2"]:
                        return place["name"]
        return None

    def near(self, spot):
        """The travel point nearest to a position."""
        def far(point):
            return (point["position"][0] - spot[0]) ** 2 + (point["position"][2] - spot[2]) ** 2
        point = min((point for point in self.points if self.names_once[self.refs.get(("point", point["id"]), ("", ""))[1]] == 1), key=far)
        return point if far(point) <= 250 ** 2 else None

    def areas_of(self, thing):
        """The areas of a person or battle: the one its record names, then the one its spot is in."""
        zone = thing.get("zone")
        inside = thing.get("house_zone_id") or thing.get("placement") == "instance"
        found = [AREA_NAMES.get(zone, zone) if isinstance(zone, str) else None, None if inside else self.place(thing.get("position") or thing.get("at"))]
        found += [self.place(other["at"]) for other in thing.get("more", [])]
        return [area for area in dict.fromkeys(found) if ("area", area) in self.refs]

    def where(self, thing):
        spot = thing.get("position") or thing.get("at")
        areas = [self.ref("area", area) for area in self.areas_of(thing)]
        point = self.near(spot) if spot and areas and not thing.get("house_zone_id") else None
        if point and slugify(self.refs["point", point["id"]][1]) in [slugify(str(thing.get("label"))), *map(slugify, self.areas_of(thing))]:
            point = None
        return ", ".join(areas[::-1]) + (f", near {self.ref('point', point['id'])}" if point else "")

    # ---- names and links

    def item_name(self, key):
        if key in self.pack_items:
            return self.name(self.pack_items[key]["name"], "")
        row = self.item_rows.get(key) or [0]
        return self.name(self.fixed_names.get(key) or row[0], "") or self.name(self.name_hints.get(key), "")

    def item(self, key, count=1):
        label = self.item_name(key)
        if not label:
            self.warnings.append(f"item {key} has no name")
        return self.ref("item", key, label or "a surprise") + (f" &times; {number(count)}" if count and count > 1 else "")

    def person(self, key):
        key = self.alias.get(key, key)
        if ("person", key) in self.refs:
            return self.ref("person", key)
        return h(self.people[key]["label"] if key in self.people else self.hidden.get(key) or self.actor.get(key) or "a townsperson")

    def battle(self, key):
        return self.ref("battle", self.battle_of[key]) if key in self.battle_of else ""

    def game(self, key):
        group, label, _ = self.games.get(key, ("other", "a minigame", None))
        if group == "recipes":
            return self.ref("recipe", next(row["recipe_id"] for row in self.recipes if row["minigame_id"] == key))
        if group == "other":
            return h(label)
        folder = "gathering" if group in ("mining", "harvesting", "fishing") else "minigames"
        return f'<a href="@/{folder}/{group}.html#g{key}">{h(label)}</a>'

    def event_key(self, value):
        return value if value in self.events else "herorealms" if str(value).startswith("sides_") and "herorealms" in self.events else None

    def event(self, value):
        return self.ref("event", self.event_key(value)) if self.event_key(value) else "a special event"

    def dates(self, event):
        row = event["dates"]
        return f"{MONTHS[row['start_month'] - 1]} {row['start_day']} to {MONTHS[row['end_month'] - 1]} {row['end_day']}" if row else ""

    # ---- every page and row gets its address

    def register(self):
        data = self.data
        for pack, mod in data.packs.items():
            self.refs["pack", pack] = (f"@/new/{pack.removeprefix('plus-')}.html", mod["name"])
        for name in sorted({place["name"] for place in self.shapes} | set(self.zone.values())) + sorted(self.new_areas):
            self.refs["area", name] = (f"@/areas/{slugify(name)}.html", name)
        for point in self.points:
            label = self.name(point["name_id"], "")
            point["area"] = self.place(point["position"]) or "The Wilds"
            if label:
                self.refs["point", point["id"]] = (f"@/areas/{slugify(point['area'])}.html#p{point['id']}", label)
        self.names_once = Counter(name for (kind, _), (_, name) in self.refs.items() if kind == "point")   # there are many Cooking Tables
        self.add_refs("job", "jobs", ((key, job["name"]) for key, job in self.job.items()))
        self.add_refs("event", "events", ((key, event["name"]) for key, event in self.events.items()))
        self.add_refs("quest", "quests", ((key, quest["label"]) for key, quest in self.quests.items()))
        self.add_refs("battle", "battles", ((key, battle["label"]) for key, battle in self.battles.items()))
        self.mounts = data.file("mounts.json")["mounts"]
        self.add_refs("ride", "rides", ((mount["id"], self.name(mount["name_string_id"], clean(mount["name"]))) for mount in self.mounts))
        self.houses = [lot for lot in data.file("houses.json")["lots"] if lot["enabled"]]
        self.add_refs("house", "houses", ((lot["property_id"], self.name(lot["name_id"], "House")) for lot in self.houses))
        for row in self.recipes:
            self.refs["recipe", row["recipe_id"]] = (f"@/recipes/{slugify(self.job[row['job_profile_id']]['name'])}.html#r{row['recipe_id']}", clean(row["name"]))
        self.pets = defaultdict(list)   # one page for each name, whatever its colours
        for pet in data.file("pets.json")["items"]:
            self.pets[clean(pet["name"]).split(" (")[0]].append(pet)
        self.add_refs("pet", "pets", ((name, name) for name in self.pets))
        groups = {row["id"]: row["label"] for row in data.file("collections.json")["categories"]}
        self.collections = [row for row in data.file("collection_catalogue.json")["collections"] if self.name(row["name_id"], "")]
        for row in self.collections:
            row["group"] = groups.get(row["category_id"], "More collections")
            self.refs["collection", row["id"]] = (f"@/collections/{slugify(row['group'])}.html#c{row['id']}", self.name(row["name_id"], ""))
        # What people do
        self.gives, self.asks, self.sells, self.teaches = defaultdict(list), defaultdict(list), {}, defaultdict(list)
        self.challenge_of, self.games_at, self.packs_sold = defaultdict(list), defaultdict(list), defaultdict(list)
        for key, quest in self.quests.items():
            giver = self.alias.get(quest["giver_npc_id"], quest["giver_npc_id"])
            self.gives[giver].append(key)
            for step in every_step(quest):
                target = self.alias.get(step.get("npc_id"), step.get("npc_id"))
                if target and target != giver and key not in self.asks[target]:
                    self.asks[target].append(key)
        for row in data.file("vendors.json")["vendors"]:
            self.sells[self.alias.get(row["npc_id"], row["npc_id"])] = row
        for row in data.file("job_trainers.json")["trainers"]:
            if row["profile"] in self.job:
                self.teaches[self.alias.get(row["npc"], row["npc"])].append(row["profile"])
        for row in self.challenges:
            self.challenge_of[self.alias.get(row["giver"], row["giver"])].append(row)
        for row in data.file("tower_defense.json")["tables"]:
            self.games_at[row["npc"]] += row["games"]
        for row in data.file("fishing_spots.json")["spots"] + data.file("dig_sites.json")["sites"]:
            self.games_at[row.get("npc") or row["npc_id"]].append(row["game_id"])
        for row in data.file("card_game.json")["launch"]["packs"]["sales"]:
            self.packs_sold[row["npc_id"]].append(row)
        self.bankers = set(data.file("bank.json")["bankers"])
        busy = set().union(self.gives, self.asks, self.sells, self.teaches, self.challenge_of, self.games_at, self.packs_sold, self.bankers)
        self.add_refs("person", "people", ((key, person["label"]) for key, person in self.people.items() if key in busy or person.get("_pack")))
        # What follows what
        self.after, self.quests_of_battle = defaultdict(list), defaultdict(list)
        for key, quest in self.quests.items():
            before = quest.get("prerequisite_quest_ids", []) + quest.get("prerequisite_any_quest_ids", []) + \
                [int(other) for other in quest.get("prerequisite_completions", {})] + [quest.get("in_turn_after")]
            for other in dict.fromkeys(filter(None, before)):
                self.after[other].append(key)
            for step in every_step(quest):
                battle = self.battle_of.get(step.get("fight_id") or step.get("encounter_id"))
                if battle and key not in self.quests_of_battle[battle]:
                    self.quests_of_battle[battle].append(key)

    # ---- where each item comes from

    def find_sources(self):
        data, sources = self.data, defaultdict(list)

        def add(item, rank, text):
            if item and (rank, text) not in sources[item]:
                sources[item].append((rank, text))
        for item, row in sorted(self.shop.items()):
            if item in self.unseen or row.get("earn_only"):
                continue
            when = f" during {self.event(row['live_event'])}" if row.get("live_event") else ""
            if row.get("sc_price"):
                add(item, 0, f"Marketplace: {number(max(1, int(row['sc_price'] * self.sc_scale + .5)))} Station Cash{when}")
            elif row.get("purchase_price_coins") and (item in self.coin_shop or row.get("coin_shop")):
                add(item, 1, f"Coin Shop: {plural(row['purchase_price_coins'], 'coin')}{when}")
        for key, vendor in self.sells.items():
            for item in vendor["item_ids"] if key in self.people else []:
                price = self.shop.get(item, {}).get("purchase_price_coins")
                add(item, 2, f"Sold by {self.person(key)}" + (f" for {plural(price, 'coin')}" if price else ""))
        for rows in self.packs_sold.values():
            for row in rows:
                add(row["item_id"], 2, f"Sold by {self.person(row['npc_id'])} for {plural(row['coins'], 'coin')}")
        for key, quest in self.quests.items():
            for reward in quest["rewards"]:
                for row in reward.get("items", []):
                    add(row["definition_id"], 3, f"Quest: {self.ref('quest', key)}")
        for key, battle in self.battles.items():
            for item, _, how, _ in self.prizes(battle):
                add(item, 4, f"{how}: {self.ref('battle', key)}")
        for row in self.recipes:
            add(row["output"]["definition_id"], 5, f"Recipe: {self.ref('recipe', row['recipe_id'])}")
        for row in self.collections:
            for prize in row["reward"]["items"]:
                add(prize["item_definition_id"], 6, f"Collection: {self.ref('collection', row['id'])}")
        for pool in self.pools:
            node = self.nodes[pool["node_type"]]
            places = and_list(self.ref("area", area) for area in pool["areas"])
            for drop in (pool.get("drop_table") or []) + (node.get("drop_table") or []):
                add(drop.get("item_definition_id"), 7, f"Gather: {h(node['label'])}" + (f" in {places}" if places else ""))
        for file in ("mining.json", "harvesting.json"):
            rows = data.file(file)
            for game in rows["games"] + [dict(rows["spec"], game_id=rows["game_id"])]:
                for output in game["outputs"]:
                    add(output["definition_id"], 7, f"{'Mine' if file == 'mining.json' else 'Harvest'}: {self.game(game['game_id'])}")
        for crop in data.file("farm.json")["crops"]:
            add(crop["item"], 7, f'Grow it: <a href="@/gathering/farming.html">{h(crop["name"])}</a>')
        for row in data.file("pet_rewards.json")["rows"]:
            goal = re.sub(r"\b1 (\w+?)s\b", r"1 \1", row["goal"].split(" (kart races")[0])
            quest = row["counter"].partition("quest:")[2]
            add(row["item_id"], 3, f"Quest: {self.ref('quest', int(quest))} {GUESS}" if quest.isdigit() and int(quest) in self.quests else f"Earn it: {h(goal[0].lower() + goal[1:])} {GUESS}")
        for row in data.file("minigame_rewards.json")["games"]:
            for prize in (row.get("wheel") or {}).get("slices", []):
                add(prize["item_id"], 8, f"Prize wheel: {self.game(row['game_id'])}")
        by_key = {row["key"]: row["recipe_id"] for row in self.recipes}
        for row in data.file("minigame_rewards.json")["recipes"]:
            for prize in (row.get("wheel") or {}).get("slices", []):
                add(prize["item_id"], 8, f"Prize wheel: {self.ref('recipe', by_key.get(row['recipe']), clean(row['name']))}")
        for wheel in data.file("daily_wheel.json")["wheels"]:
            for slot in wheel["slots"]:
                for prize in slot["prizes"]:
                    for row in prize.get("items", []):
                        add(row["definition_id"], 9, f'<a href="@/minigames/wheel.html">{"Daily Wheel" if wheel["key"] == "daily" else "Coin Wheel"}</a>')
        chests = read(RELEASE / "mystery_chests.json")
        for chest in chests["chests"] + chests["gifts"]:
            for row in chest["rewards"]:
                add(row if isinstance(row, int) else row["item"], 9, f"Inside: {self.item(chest['definition_id'])}")
        for gift in data.file("gift_catalog.json")["gifts"]:
            when = f" during {self.event(gift['live_event'])}" if gift["live_event"] else ""
            for row in gift["items"] if gift["enabled"] else []:
                add(row["item_id"], 2, f'Free: <a href="@/items/list-gifts.html">Claim window</a>{when}')
        for row in data.file("achievements.json")["definitions"]:
            for item in row["reward"].get("item_ids") or []:
                add(item, 6, f'Achievement: {h(clean(row["name"]))}')
        cash = data.file("sc_rewards.json")
        first = cash.get("first_clear_ride") or {}
        if cash.get("enabled") and first:
            add(first.get("item_id"), 3, f"First win: {self.battle(first.get('dungeon_id')) or 'the hardest dungeon'}")
        for row in self.realm_events():
            for item, _ in row["reward"].get("items", []):
                add(item, 8, f"Event: {self.ref('pack', row.get('_pack'), row['title'])}")
        self.sources = {item: [text for _, text in sorted(rows, key=lambda row: row[0])] for item, rows in sources.items()}

    def place_items(self):
        """One row stands for all the items of one name, such as a shirt for boys and one for girls."""
        for name, rows in self.pets.items():
            for pet in rows:
                self.refs["item", pet["item_id"]] = (self.refs["pet", name][0], name)
        self.ride_items = {item: mount["id"] for mount in self.mounts for item in mount["item_definition_id_candidates"]}
        for lot in self.houses:
            self.refs["item", (lot.get("deed") or {}).get("item_id")] = self.refs["house", lot["property_id"]]
        deeds = {(lot.get("deed") or {}).get("item_id") for lot in self.houses}
        for item, mount in self.ride_items.items():
            self.refs["item", item] = self.refs["ride", mount]
        pets = {pet["item_id"] for rows in self.pets.values() for pet in rows}
        groups = defaultdict(list)
        for item in sorted(self.sources):
            label = self.item_name(item)
            if label and item not in pets and item not in self.ride_items and item not in deeds:
                groups[self.item_group(item), label].append(item)
        self.item_pages = defaultdict(list)
        for (group, label), items in sorted(groups.items(), key=lambda row: (row[0][0], row[0][1].lower(), row[0][1])):
            path = self.item_page(group, len(self.item_pages[group]) // ROWS_PER_PAGE)
            self.item_pages[group].append((label, items))
            for item in items:
                self.refs["item", item] = (f"@/{path}#i{items[0]}", label)

    @staticmethod
    def item_page(group, page):
        return f"items/{slugify(group)}{f'-{page + 1}' if page else ''}.html"

    def item_group(self, item):
        row = self.item_rows.get(item) or self.item_rows.get(self.pack_items.get(item, {}).get("like")) or [0] * 12
        category = self.shop.get(item, {}).get("category_id") if item in self.pack_items else None
        if row[9] == 7:
            return "Card packs"
        if row[10] == 127:   # a car body; the client has no name for this category
            return "Kart and derby parts"
        category = category or row[10]
        label = self.name(self.categories.get(category), "")
        return ITEM_GROUPS.get(label, label) or "Other things"

    def prizes(self, battle):
        """(item, count, how, job) for everything a battle can give."""
        rewards = battle["fight"].get("rewards") or {} if "fight" in battle else {"wheel": battle["row"].get("prizes", [])}
        out = [(row["item_id"], row.get("quantity", 1), "Prize wheel", row.get("job")) for row in rewards.get("wheel") or []]
        out += [(row["item_id"], row.get("quantity", 1), "Dropped in", None) for row in rewards.get("drops") or [] if row.get("item_id")]
        out += [(item, count, "Bonus goal", None) for item, count in (rewards.get("bonus") or {}).get("items", [])]
        out += [(item, 1, "Bonus goal", int(job)) for job, items in (rewards.get("bonus_by_job") or {}).items() for item in items]
        return [row for row in out if row[0]]

    def realm_events(self):
        return self.data.file("realm_events.json").get("events", [])

    # ---------------------------------------------------------------- quests

    @staticmethod
    def foe(label, many=False):
        return f'<a href="@/battles/list-foes.html#f-{slugify(label)}">{h(plural_name(label) if many else label)}</a>'

    def foes(self, step):
        """The names of what a defeat step counts, with a link to where they are."""
        labels = [self.enemy.get(key, "") for key in [step.get("model_id"), *step.get("kinds", [])] if key]
        many = step.get("count", 1) > 1
        labels = list(dict.fromkeys(filter(None, labels)))
        return and_list((self.foe(label, many) for label in labels), "or") or "foes"

    def step(self, quest, step):
        """One step of a quest in our own words."""
        kind, count = step["kind"], step.get("count") or step.get("quantity") or 1
        times = "" if count == 1 else f" {plural(count, 'time')}"
        spot = step.get("position")
        near = self.near(spot) if spot else None
        there = f" near {self.ref('point', near['id'])}" if near else f" in {self.ref('area', self.place(spot))}" if spot and self.place(spot) else ""
        if kind == "talk_to_npc":
            return f"Talk to {self.person(step['npc_id'])}."
        if kind == "deliver_item":
            return f"Bring {self.item(step['item_id'], count)} to {self.person(step['npc_id'])}."
        if kind == "collect_node":
            return f"Find {h(self.nodes[step['node_type']]['label'])}" + (f" ({count} of them)." if count > 1 else ".")
        if kind in ("gather_resource", "collect_item"):
            item = step.get("item_id") or step.get("resource_id")
            drops = self.quest_drops.get((quest["id"], item), [])
            if drops:
                what = self.item(item, count) if self.item_name(item) else plural(count, "thing") + " for this quest"
                who = and_list(dict.fromkeys(self.foe(self.enemy[row["definition_id"]]) for row in drops if row["definition_id"] in self.enemy), "or")
                battle = and_list(dict.fromkeys(filter(None, (self.battle(row.get("in_fight")) for row in drops))), "or")
                return f"Get {what}{' from ' + who if who else ''}{' in ' + battle if battle else ''}."
            return f"{'Gather' if kind == 'gather_resource' else 'Get'} {self.item(item, count) if item else plural(count, 'resource')}."
        if kind == "finish_minigame":
            need, rules = step.get("require") or {}, []
            if need.get("max_placement"):
                rules.append("in first place" if need["max_placement"] == 1 else f"in place {need['max_placement']} or better")
            score = need.get("min_score") or step.get("min_movie_score")
            if score:
                rules.append(f"with {number(score)} points or more")
            if need.get("max_elapsed_seconds"):
                rules.append(f"within {clock(need['max_elapsed_seconds'])}")
            if need.get("no_knockout"):
                rules.append("without a knockout")
            return f"Finish {self.game(step['minigame_id'])}{times}{' ' + and_list(rules) if rules else ''}."
        if kind == "defeat":
            job = (step.get("with") or {}).get("job")
            fight = step.get("in_fight")
            battle = self.battle(fight) if isinstance(fight, int) and not isinstance(fight, bool) else ""
            return (f"Defeat {number(count) + ' ' if count > 1 else ''}{self.foes(step)}" + (f" in {battle}" if battle else "")
                    + (f" as {self.ref('job', job)}" if ("job", job) in self.refs else "") + ".")
        if kind == "complete_dungeon":
            battle = self.battle(step["encounter_id"])
            return f"Win {battle}{times}." if battle else "Win any battle or dungeon."
        if kind == "enter_fight":
            return f"Go into {self.battle(step['fight_id']) or 'the battle'}."
        if kind == "fight_goal":
            return f"Reach the goal in {self.battle(step['fight_id']) or 'the battle'}."
        if kind == "craft_recipe":
            return f"Make {self.ref('recipe', step['recipe_id']) or 'the recipe'}{times}."
        if kind == "job_level":
            return f"Reach level {step['level']} as {self.ref('job', step['profile_id'])}."
        if kind == "interact_actor":
            label = self.actor.get(step.get("actor_guid")) or self.enemy.get(step.get("actor_kind_id"))
            return f"Click {h(label)}{f' ({count} of them)' if count > 1 else ''}." if label else "Click the thing the quest marker shows."
        if kind == "use_ability":
            target = self.enemy.get(step.get("target_actor_kind_id"))
            return f"Use the ability from this quest{f' on {h(target)}' if target else ''}{times}."
        if kind == "reach_poi":
            point = self.ref("point", step["poi_id"])
            return f"Go to {point}." if point else f"Go to the marked place{there}."
        if kind == "visit_position":
            return f"Go to the marked place{there}."
        if kind == "emote_at":
            return f"Do the right emote at the marked place{there}."
        if kind == "farm_work":
            seed = step.get("seed_item")
            work = {"place_soil": "Put down topsoil", "plant": "Plant a crop", "water": "Water your crops", "harvest": "Harvest your crops",
                    "clear_soil": "Clear a patch of soil"}.get(step["work"], "Do some farm work")
            return f"{work}{f' ({self.item(seed)})' if seed else ''} on your farm{times}."
        if kind == "pet_care":
            return f"{ {'feed': 'Feed', 'groom': 'Groom', 'fetch': 'Play fetch with'}.get(step.get('work'), 'Take care of')} your pet{times}."
        if kind == "perform_pet_trick":
            return f"Have your pet do a trick{times}."
        if kind == "trick_or_treat":
            return f"Go trick-or-treating{times}."
        if kind == "use_item":
            return f"Use {self.item(step['item_id'])}{times}."
        if kind == "any_of":
            return f"Do {plural(count, 'thing')} from this list:" + bullets(self.step(quest, each) for each in step["alternatives"])
        if kind == "client_reported":
            return "Follow the hint on your screen."
        self.warnings.append(f"quest {quest['id']} has a step of a new kind: {kind}")
        return "Do what the quest marker shows."

    def level(self, quest):
        job, level = quest.get("job"), quest.get("min_level")
        if level and job:
            return f"{h(self.job[job]['name'])} level {level}"
        return f"Level {level}" if level and level > 1 else ""

    def cash(self, group, key):
        """The Station Cash that one quest or battle pays, or 0."""
        rows = self.data.file("sc_rewards.json")
        if not rows.get("enabled"):
            return 0
        if group == "quest":
            return (rows.get("quest_overrides") or {}).get(str(key), rows.get("quest_complete", 0))
        keys = [number_ for number_, battle in self.battle_of.items() if battle == key]
        for number_ in keys:
            if str(number_) in (rows.get("dungeon_overrides") or {}):
                return rows["dungeon_overrides"][str(number_)]
        return rows.get("hardest_dungeon_clear" if set(keys) & set(rows.get("hardest_dungeons") or []) else "dungeon_clear", 0)

    def rewards(self, quest):
        out, guess = [], ""
        for reward in quest["rewards"]:
            if reward.get("coins"):
                out.append(plural(reward["coins"], "coin"))
            for job, amount in (reward.get("job_xp") or {}).items():
                if amount and int(job) in self.job:
                    out.append(f"{number(amount)} {self.ref('job', int(job))} experience")
            out += [self.item(row["definition_id"], row.get("count", 1)) for row in reward.get("items", [])]
            out += [f"Recipe: {self.ref('recipe', key)}" for key in reward.get("recipe_ids") or [] if ("recipe", key) in self.refs]
            if any(isinstance(row, dict) and row.get("kind") == "reconstructed" for row in reward.get("source") or []):
                guess = f'<p class="small">Some of these numbers are our best guess {GUESS}.</p>'
        cash = self.cash("quest", quest["id"])
        if cash:
            out.append(f'<a href="@/guides/money.html">{number(cash)} Station Cash</a>')
        return bullets(out) + guess if out else ""

    def quest_table(self, keys, area=True):
        rows = []
        for key in keys:
            quest = self.quests[key]
            coins = sum(reward.get("coins") or 0 for reward in quest["rewards"])
            giver = self.people.get(self.alias.get(quest["giver_npc_id"], quest["giver_npc_id"]))
            rows.append((self.ref("quest", key) + self.new(quest) + (' <span class="tag event">Event</span>' if quest.get("live_event") else ""),
                         self.person(quest["giver_npc_id"]), self.areas_of(giver)[-1] if area and giver and self.areas_of(giver) else "",
                         self.level(quest), number(coins) if coins else ""))
        return table(("Quest", "Who gives it", "Where", "You need", "Coins"), rows)

    def quest_order(self, keys):
        return sorted(keys, key=lambda key: (self.quests[key].get("min_level") or 0, key))

    def quest_pages(self):
        for key, quest in self.quests.items():
            giver_key = self.alias.get(quest["giver_npc_id"], quest["giver_npc_id"])
            giver = self.people.get(giver_key)
            job = quest.get("job")
            event = quest.get("live_event")
            hours = quest.get("repeat_hours")
            again = "Yes, every day" if hours == 24 else f"Yes, after {plural(hours, 'hour')}" if hours else "Yes" if quest.get("repeatable") else ""
            before = []
            all_of = [self.ref("quest", other) for other in quest.get("prerequisite_quest_ids", []) if other in self.quests]
            any_of = [self.ref("quest", other) for other in quest.get("prerequisite_any_quest_ids", []) if other in self.quests]
            before += all_of
            if any_of:
                before.append("One of these: " + and_list(any_of, "or"))
            before += [f"{self.ref('quest', int(other))}, {plural(count, 'time')}" for other, count in quest.get("prerequisite_completions", {}).items() if int(other) in self.quests]
            if quest.get("in_turn_after") in self.quests:
                before.append(f"{self.ref('quest', quest['in_turn_after'])} (this quest takes turns with others)")
            not_with = [self.ref("quest", other) for other in quest.get("excludes_quest_ids", []) if other in self.quests]
            after = [self.ref("quest", other) for other in self.after[key]]
            side = panel("At a glance", facts([
                ("Who gives it", self.person(quest["giver_npc_id"])), ("Where", self.where(giver) if giver else ""),
                ("You need", self.level(quest)), ("Job", self.ref("job", job) if job in self.job else ""),
                ("When", self.event(event) + (f" ({self.dates(self.events[self.event_key(event)])})" if self.event_key(event) else "") if event else ""),
                ("Can you repeat it?", again), ("Comes with", f"The pack {self.ref('pack', quest['_pack'])}" if quest.get("_pack") else "")]), "orange")
            start = quest.get("acceptance") or {}
            given = [self.item(row["definition_id"], row.get("count", 1)) for row in start.get("items", [])] + \
                [f"Recipe: {self.ref('recipe', row)}" for row in start.get("recipe_ids") or [] if ("recipe", row) in self.refs]
            steps = [self.step(quest, step) for step in quest["objectives"]]
            body = panel("What to do", "<ol>" + "".join(f"<li>{row}</li>" for row in steps) + "</ol>" if steps else f"<p>Talk to {self.person(quest['giver_npc_id'])}. That is all.</p>")
            body += panel("What you get", self.rewards(quest) or "<p>No coins or items, just the story.</p>", "green")
            body += panel("What you get at the start", bullets(given), "teal")
            body += panel("Finish this first", bullets(before), "purple") + panel("Quests that come next", few(after), "purple")
            body += panel("You can only do one", f"<p>If you pick this quest, you can't do {and_list(not_with, 'or')}.</p>" if not_with else "", "pink")
            lead = (f"<p>{self.new(quest).strip()} This quest isn't from the original game.</p>" if quest.get("_pack") else
                    f'<p><span class="tag event">Event</span> You can only play it during {self.event(event)}.</p>' if event else "")
            self.page(self.path("quest", key), quest["label"], body, "quests", side=side, lead=lead,
                      about=f"How to do the quest {quest['label']}: who gives it, every step and what you get.", kind="Quest", words=giver["label"] if giver else "")
        self.quest_lists()

    def quest_lists(self):
        free = self.quest_order(key for key, quest in self.quests.items() if not quest.get("job") and not quest.get("live_event"))
        self.page("quests/list-everyone.html", "Quests for every job", panel(f"{len(free)} quests", self.quest_table(free), "orange"), "quests",
                  lead="<p>You can do these in any job, so they're perfect for an Adventurer. The lowest level comes first.</p>")
        groups = [('<a href="@/quests/list-everyone.html">Any job</a>', len(free))]
        for key, job in self.job.items():
            keys = self.quest_order(other for other, quest in self.quests.items() if quest.get("job") == key and not quest.get("live_event"))
            if keys:
                path = f"quests/list-job-{slugify(job['name'])}.html"
                self.page(path, f"{job['name']} quests", panel(f"{len(keys)} quests", self.quest_table(keys), "orange"), "quests", face=face(job),
                          lead=f"<p>Quests that belong to the job {self.ref('job', key)}. The lowest level comes first.</p>")
                groups.append((f'<a href="@/{path}">{h(job["name"])}</a>', len(keys)))
        areas = defaultdict(list)
        for key, quest in self.quests.items():
            giver = self.people.get(self.alias.get(quest["giver_npc_id"], quest["giver_npc_id"]))
            for area in self.areas_of(giver) if giver else []:
                areas[area].append(key)
        self.quests_in = areas
        where = []
        for area in sorted(areas):
            path = f"quests/list-in-{slugify(area)}.html"
            keys = self.quest_order(areas[area])
            self.page(path, f"Quests in {area}", panel(plural(len(keys), "quest"), self.quest_table(keys, False), "teal"), "quests", face="umbrella",
                      lead=f"<p>Quests that start in {self.ref('area', area)}. The lowest level comes first.</p>")
            where.append((f'<a href="@/{path}">{h(area)}</a>', len(keys)))
        events = Counter(self.event_key(quest["live_event"]) for quest in self.quests.values() if quest.get("live_event"))
        times = [(self.ref("event", key), events[key]) for key in self.events if events[key]]
        packs = Counter(quest["_pack"] for quest in self.quests.values() if quest.get("_pack"))
        ours = [(self.ref("pack", pack), count) for pack, count in sorted(packs.items())]
        letters = defaultdict(list)
        for key, quest in self.quests.items():
            first = re.sub(r"^[^A-Za-z0-9]+", "", quest["label"])[:1].upper()
            letters[first if first.isalpha() else "0-9"].append(key)
        body = "".join(panel(h(letter), '<ul class="many">' + "".join(f"<li>{self.ref('quest', key)}{self.new(self.quests[key])}</li>" for key in sorted(
            letters[letter], key=lambda key: (self.quests[key]["label"].lower(), key))) + "</ul>", "orange", f"a-{letter.lower()}") for letter in sorted(letters))
        jump = "<p class=\"letters\">" + " ".join(f'<a href="#a-{letter.lower()}">{letter}</a>' for letter in sorted(letters)) + "</p>"
        self.page("quests/list-all.html", "All quests from A to Z", body, "quests", lead=jump)
        off = [quest for quest in self.quests_off if quest["label"]]
        why = next((text for title, text in sections(self.roadmap, "###") if title == "The quests that are off"), "")
        why = re.split(r"(?m)^## ", why)[0]
        self.page("quests/list-off.html", "Quests that are off", panel("Why", markdown(why), "orange") + panel(
            "The quests", '<ul class="many">' + "".join(f"<li>{h(quest['label'])}</li>" for quest in sorted(off, key=lambda quest: (quest["label"].lower(), quest["id"]))) + "</ul>"),
            "quests", lead=f"<p>You can't play these {len(self.quests_off)} quests in the Revival. {len(self.quests_off) - len(off)} of them don't even have a name.</p>")
        base = sum(1 for quest in self.quests.values() if not quest.get("_pack"))
        self.index("quests", f"<p class=\"lead\">There are {number(base)} quests from the original game, and {sum(packs.values())} more in our packs.</p>"
                   '<p>Pick a job or an area, or see <a href="@/quests/list-all.html">all quests from A to Z</a>.</p>',
                   panel("By job", count_list(groups), "orange") + panel("By area", count_list(where), "teal") + panel("In a season or event", count_list(times), "pink")
                   + panel("In our packs", count_list(ours), "purple")
                   + panel("Quests that are off", f'<p>{len(self.quests_off)} quests of the original game stay off. <a href="@/quests/list-off.html">See which ones, and why</a>.</p>')
                   + self.note("Quests", "Your journal", '"Tides', "Blacksmith quests"))

    def index(self, part, lead, body):
        name, _, _, about = PARTS[part]
        self.page(f"{part}/index.html", name, body, part, lead=lead, about=about, kind="Wiki")

    # ---------------------------------------------------------------- battles

    def goal(self, fight, goal):
        """One goal of a battle in our own words."""
        kinds, actors, target = fight.get("kinds", {}), fight.get("actors") or {}, goal["target"]
        count = goal.get("count") or 1

        def name(definition):
            return clean((kinds.get(definition) or {}).get("name") or "")
        labels = []
        if "actor" in target:
            labels = [name((actors.get(target["actor"]) or {}).get("definition"))]
        elif "definition" in target:
            labels = [name(target["definition"])]
        elif "tag" in target:
            labels = [name(actor.get("definition")) for actor in actors.values() if target["tag"] in (actor.get("tags") or [])]
        labels = list(dict.fromkeys(filter(None, labels)))
        who = and_list([h(plural_name(label) if count > 1 else label) for label in labels][:4])
        kind = goal["kind"]
        if kind == "defeat":
            waves = "every wave of foes" if "waves" in target or "all_waves" in target else ""
            return f"Defeat {number(count) + ' ' if count > 1 and who else ''}{and_list(filter(None, (waves, who))) or 'every foe'}."
        if kind == "destroy":
            return f"Break {number(count) + ' ' if count > 1 else ''}{who or ('things' if count > 1 else 'the marked thing')}."
        if kind == "free":
            return f"Set {number(count) + ' ' if count > 1 else ''}{who or 'the prisoners'} free."
        if kind == "escort":
            return f"Bring {who or 'your friends'} safely to the end."
        if kind == "defend":
            return f"Keep {who or 'your friends'} safe."
        if kind == "collect":
            return f"Find {plural(count, 'marked thing')}."
        if kind == "hold":
            return "Stand on all the marked places at the same time, and share them if you're in a group."
        if kind == "reach":
            return "Get to the marked place."
        self.warnings.append(f"fight {fight['id']} has a goal of a new kind: {kind}")
        return "Do what the goal in the game says."

    def battle_facts(self, battle):
        """(kind, level, difficulty, group, foes) of an entrance or a field battle."""
        if "row" in battle:
            row = battle["row"]
            foes = [(clean(foe["name"]), bool(foe.get("boss"))) for foe in row["enemies"]]
            return "Battle", row.get("required_combat_level") or 0, row["difficulty"], 4, foes
        fight = battle["fight"]
        friends = {kind.get("name") for kind in fight["kinds"].values() if kind.get("side") == "ally"}
        foes = [(clean(kind.get("name") or ""), bool(kind.get("boss")) or "boss" in str(kind.get("rank"))) for kind in fight["kinds"].values()
                if kind.get("name") not in friends and kind.get("side", "enemy") not in ("ally", "neutral", "friend") and kind.get("rank") != "object" and kind.get("nameplate") != "hidden"]
        return ("Dungeon" if fight["kind"] == "dungeon" else "Battle", (fight.get("entry") or {}).get("min_combat_level") or 0,
                fight["difficulty"], fight["rules"].get("group_max") or 1, foes)

    def battle_pages(self):
        rows, foes = [], defaultdict(lambda: ([], []))
        for key, battle in self.battles.items():
            kind, level, difficulty, group, enemies = self.battle_facts(battle)
            enemies = [row for row in dict.fromkeys(enemies) if row[0]]
            for label, _ in enemies:
                if key not in foes[label][0]:
                    foes[label][0].append(key)
            rows.append((battle, kind, level, difficulty, group))
            fight = battle.get("fight") or {}
            rules, rewards, gate = fight.get("rules", {}), fight.get("rewards") or {}, battle.get("quest_gate") or {}
            how = f"Click {h(clean(battle['name']))}" if battle.get("kind", "starter") == "starter" else "Go in through the door"
            needs = ""
            if gate.get("quest") in self.quests:
                needs = f"You're on the quest {self.ref('quest', gate['quest'])}"
            elif gate.get("after_completed") in self.quests:
                needs = f"You've finished the quest {self.ref('quest', gate['after_completed'])}"
            side = panel("At a glance", facts([
                ("Kind", kind), ("Difficulty", stars(difficulty)), ("Combat level", f"{level} or higher" if level > 1 else "Any"),
                ("Players", "1" if group == 1 else f"1 to {group}"), ("Where", "<br>".join(dict.fromkeys(map(self.where, [battle, *battle.get("more", [])])))), ("How to start", how), ("Opens when", needs),
                ("Knockouts", f"{rules['knockouts']} before you lose" if rules.get("knockouts") else ""),
                ("Time limit", clock(rules["time_limit_s"]) if rules.get("time_limit_s") else ""),
                ("When", self.event(battle["live_event"]) if battle.get("live_event") else ""),
                ("Comes with", f"The pack {self.ref('pack', battle['_pack'])}" if battle.get("_pack") else "")]), "pink")
            if fight:
                main = [self.goal(fight, goal) for goal in fight["objectives"] if not goal.get("bonus")]
                bonus = [self.goal(fight, goal) for goal in fight["objectives"] if goal.get("bonus")]
            else:
                main, bonus = ["Defeat every foe."], []
            body = panel("Goals", bullets(dict.fromkeys(main)) + (f"<h3>Bonus goals</h3>{bullets(dict.fromkeys(bonus))}" if bonus else ""), "pink")
            body += panel("Foes", bullets(f'<a href="@/battles/list-foes.html#f-{slugify(label)}">{h(label)}</a>{" <strong>Boss</strong>" if boss else ""}'
                                          for label, boss in sorted(enemies, key=lambda row: (-row[1], row[0]))), "orange")
            wins = []
            coins = rewards.get("coins") if fight else battle["row"].get("reward_coins")
            if coins:
                wins.append(plural(coins, "coin"))
            if rewards.get("job_xp"):
                wins.append(f"{number(rewards['job_xp'])} experience for your combat job")
            cash = self.cash("battle", key)
            if cash:
                wins.append(f'<a href="@/guides/money.html">{number(cash)} Station Cash</a>')
            first = self.data.file("sc_rewards.json").get("first_clear_ride") or {}
            if self.data.file("sc_rewards.json").get("enabled") and self.battle_of.get(first.get("dungeon_id")) == key:
                wins.append(f"The first time: {self.item(first['item_id'])}")
            by_job, bonus_prizes, dropped = defaultdict(list), [], []
            for item, count, how, job in self.prizes(battle):
                text = self.item(item, count)
                target = dropped if how == "Dropped in" else bonus_prizes if how == "Bonus goal" and not job else by_job[(how, job)]
                if text not in target:
                    target.append(text)
            wheel = "".join(f"<h3>{h(self.job[job]['name']) if job in self.job else 'For every job'}</h3>{few(items, 6)}"
                            for (how, job), items in sorted(by_job.items(), key=lambda row: (row[0][1] or 0, row[0][0])) if how == "Prize wheel" and items)
            by_bonus = "".join(f"<h3>Bonus goal: {h(self.job[job]['name'])}</h3>{few(items, 4)}" for (how, job), items in sorted(by_job.items(), key=lambda row: row[0][1] or 0)
                               if how == "Bonus goal" and job in self.job)
            body += panel("What you get when you win", bullets(wins) + (f"<h3>For the bonus goals</h3>{bullets(bonus_prizes)}" if bonus_prizes else ""), "green")
            body += panel("On the prize wheel", (f"<p>You spin the wheel after you win. It can also stop on {number(rewards['wheel_coins'])} coins.</p>" if rewards.get("wheel_coins") else "")
                          + (f'<div class="columns">{re.sub("(<h3>.*?)(?=<h3>|$)", lambda part: f"<div>{part.group(1)}</div>", wheel)}</div>' if wheel else ""), "green")
            body += panel("Extra prizes for the bonus goals", f'<details><summary>See the prizes for each job</summary>{by_bonus}</details>' if by_bonus else "", "green")
            body += panel("Dropped by foes", few(dropped), "teal")
            body += panel("Quests that bring you here", few(self.ref("quest", quest) for quest in self.quests_of_battle[key]), "purple")
            body += panel("Good to know", f"<p>We rebuilt this fight from old videos and texts. How strong the foes are, and many prizes, are our best guess {GUESS}. "
                          'Stuck? <a href="' + REPO_URL + 'issues/new?template=report-a-problem.yml">Tell us</a> what the last thing was that worked.</p>') if not battle.get("_pack") else ""
            self.page(self.path("battle", key), battle["label"], body, "battles", side=side, kind="Dungeon" if kind == "Dungeon" else "Battle",
                      lead=f"<p>{self.new(battle).strip()} We made this one ourselves. It isn't from the original game.</p>" if battle.get("_pack") else "",
                      about=f"{battle['label']}: goals, foes, level and prizes.")

        def battle_rows(kind):
            chosen = sorted((row for row in rows if row[1] == kind), key=lambda row: (row[2], row[3], row[0]["label"].lower(), row[0]["id"]))
            return table((kind, "Level", "Difficulty", "Players", "Where"), [
                (self.ref("battle", battle["id"]) + self.new(battle) + (' <span class="tag event">Event</span>' if battle.get("live_event") else ""), str(level) if level > 1 else "Any",
                 stars(difficulty), "1" if group == 1 else f"1 to {group}", and_list(map(h, self.areas_of(battle)[-1:]))) for battle, _, level, difficulty, group in chosen])
        for key, quest in self.quests.items():
            for step in every_step(quest):
                drops = self.quest_drops.get((key, step.get("item_id") or step.get("resource_id")), []) if step["kind"] in ("gather_resource", "collect_item") else []
                for foe in [step.get("model_id"), *step.get("kinds", [])] if step["kind"] == "defeat" else [row["definition_id"] for row in drops]:
                    if self.enemy.get(foe) and key not in foes[self.enemy[foe]][1]:
                        foes[self.enemy[foe]][1].append(key)
        labels, seen, table_rows, anchors = sorted(foes, key=lambda label: (label.lower(), label)), set(), [], []
        for label in labels:
            anchor = f"f-{slugify(label)}"
            anchors.append("" if anchor in seen else anchor)
            seen.add(anchor)
            table_rows.append((h(label), few([self.ref("battle", key) for key in foes[label][0]], 4), few([self.ref("quest", key) for key in foes[label][1]], 4)))
        self.foe_count = len(labels)
        self.page("battles/list-foes.html", "Foes", panel(f"{len(labels)} kinds of foes", table(("Foe", "Battles", "Quests that need it"), table_rows, anchors), "orange"), "battles", face="ninja",
                  lead="<p>Looking for something to defeat? This list shows the battles it's in and the quests that ask for it. Many foes also walk around outside.</p>")
        self.index("battles", f"<p class=\"lead\">There are {len(rows)} battles and dungeons. You can bring friends to most of them: everyone in the group fights the same foes.</p>"
                   '<p>Looking for one foe? See <a href="@/battles/list-foes.html">all foes</a>.</p>',
                   panel("Dungeons", battle_rows("Dungeon"), "purple") + panel("Battles", battle_rows("Battle"), "pink") + self.note("Balance of battles", "Battle effects"))

    # ---------------------------------------------------------------- jobs

    def job_pages(self):
        abilities = {row["profile_id"]: row["slots"] for row in self.data.file("job_abilities.json")["jobs"]}
        curve = {row["profile_id"]: row for row in read(RELEASE / "job_xp_curve.json")["jobs"]}
        titles = defaultdict(list)
        for row in self.data.file("achievements.json")["definitions"]:
            if str(row["counter_key"]).startswith("job_rank:"):
                titles[row["counter_key"].split(":")[1]] += row["reward"]["title_names"]
        trainers, rows = defaultdict(list), []
        for person, jobs in self.teaches.items():
            for job in jobs:
                if person in self.people:
                    trainers[job].append(person)
        about = dict(sections((SOURCE / "jobs.md").read_text(encoding="utf-8")))
        for key, job in self.job.items():
            label, words = job["name"], markdown(about.get(job["name"], ""))
            free = job["id"] == "adventurer"
            quests = self.quest_order(other for other, quest in self.quests.items() if (quest.get("job") == key or free and not quest.get("job")) and not quest.get("live_event"))
            listed = f"@/quests/{'list-everyone' if free else 'list-job-' + slugify(label)}.html"
            kind = {"combat": "Combat job", "crafting": "Crafting job", "freestyle": "Fun and games"}.get(job["category"], "Job")
            title = and_list(map(h, titles[slugify(label).replace("-", "_")]), "or")
            xp = curve.get(key, {}).get("total_to_20")
            side = panel("At a glance", facts([("Kind", kind), ("Highest level", str(job["max_level"])), ("Experience to level 20", f"{number(xp)} {GUESS}" if xp else ""),
                                               ("Title at level 20", title), ("Quests", f'<a href="{listed}">{len(quests)}</a>' if quests else "")]), "orange")
            body = panel("Who can teach you", few(self.person(person) + f" ({and_list(map(h, self.areas_of(self.people[person])[-1:])) or 'on the map'})" for person in trainers[key]), "teal")
            slots = sorted(abilities.get(key, []), key=lambda slot: (slot["min_level"], slot["slot"]))
            body += panel("Abilities", table(("Ability", "Level", "Energy", "Wait"), [
                (h(self.name(slot["name_id"], "Ability")), str(slot["min_level"]), str(slot.get("energy_cost") or ""),
                 f"{slot['cooldown_ms'] / 1000:g} seconds" if slot.get("cooldown_ms") else "") for slot in slots]), "pink")
            recipes = [row for row in self.recipes if row["job_profile_id"] == key]
            body += panel("Recipes", f'<p>There are <a href="@/recipes/{slugify(label)}.html">{len(recipes)} recipes</a> for this job.</p>' if recipes else "", "green")
            body += panel("Quests", self.quest_table(quests[:15]) + (f'<p><a href="{listed}">All {len(quests)} {h(label)} quests</a></p>' if len(quests) > 15 else ""), "orange")
            challenges = [row for row in self.challenges if row.get("profile") == key]
            body += panel("Challenges", few(self.game(row["id"]) + f" ({self.person(row['giver'])})" for row in challenges), "purple")
            body += self.note(label + " job")
            self.page(self.path("job", key), label, body, "jobs", side=side, face=face(job), lead=words, kind="Job", about=f"The job {label}: who teaches it, abilities and quests.")
            rows.append((job["category"], f'<li>{self.ref("job", key)}<span class="face f-{face(job)}" aria-hidden="true"></span><p>{len(quests)} quests</p></li>'))
        body = "".join(panel(title, '<ul class="tiles">' + "".join(row for kind, row in rows if kind == group) + "</ul>", colour)
                       for group, title, colour in (("combat", "Combat jobs", "pink"), ("crafting", "Crafting jobs", "teal"), ("freestyle", "Fun and games", "green")))
        self.index("jobs", f"<p class=\"lead\">You can have all {len(self.job)} jobs, and change your job whenever you like. Each job has its own level.</p>"
                   '<p>Not sure where to begin? Read <a href="@/guides/choosing-a-job.html">Choosing a job</a>.</p>', body)

    # ---------------------------------------------------------------- areas and people

    def area_pages(self):
        people, battles, points = defaultdict(list), defaultdict(list), defaultdict(list)
        for key, person in self.people.items():
            for area in self.areas_of(person):
                people[area].append(key)
        for key, battle in self.battles.items():
            for area in self.areas_of(battle):
                battles[area].append(key)
        for point in self.points:
            if ("point", point["id"]) in self.refs:
                points[point["area"]].append(point)
        gather = defaultdict(list)
        for pool in self.pools:
            for area in pool["areas"]:
                gather[area].append(h(self.nodes[pool["node_type"]]["label"]))
        rows = []
        for name in sorted({key for kind, key in self.refs if kind == "area"}):
            new = self.new_areas.get(name)
            known = sorted((key for key in people[name] if ("person", key) in self.refs), key=lambda key: (self.people[key]["label"], key))
            others = sorted({self.people[key]["label"] for key in people[name]} - {self.people[key]["label"] for key in known})
            quests = self.quests_in.get(name, [])
            body = ""
            for title, kinds in (("Warpstones", {7}), ("On the map", {point["notification_type"] for point in self.points} - {7})):
                listed = sorted((self.refs["point", point["id"]][1], point["id"]) for point in points[name] if point["notification_type"] in kinds)
                body += panel(title, '<ul class="many">' + "".join(f'<li id="p{key}">{h(label)}</li>' for label, key in listed) + "</ul>" if listed else "", "teal")
            body += panel("Battles and dungeons", few(sorted((self.ref("battle", key) + self.new(self.battles[key]) for key in battles[name]), key=str.lower), 20), "pink")
            body += panel("Quests that start here", self.quest_table(self.quest_order(quests)[:12], False) + (
                f'<p><a href="@/quests/list-in-{slugify(name)}.html">All {len(quests)} quests in {h(name)}</a></p>' if len(quests) > 12 else ""), "orange")
            body += panel("People with something to do", '<ul class="many">' + "".join(f"<li>{self.person(key)}{self.new(self.people[key])}</li>" for key in known) + "</ul>" if known else "", "purple")
            body += panel("Also here", f"<details><summary>{plural(len(others), 'more name')}</summary><p>{h(', '.join(others))}</p></details>" if others else "")
            body += panel("Things to gather", bullets(sorted(set(gather[name]))) + '<p><a href="@/gathering/wild.html">What you can find in them</a></p>' if gather[name] else "", "green")
            lead = ""
            if new:
                way = next((actor for actor in new["actors"] if actor.get("zone") == 0 and actor.get("to") == new["key"]), None)
                lead = f"<p>{self.new(new).strip()} We made this place ourselves. It comes with the pack {self.ref('pack', new['_pack'])}.</p>"
                if way:
                    lead += f"<p>To get there, click “{h(way['name'])}”{' in ' + self.ref('area', self.place(way['at'])) if self.place(way['at']) else ''}.</p>"
            self.page(self.refs["area", name][0][2:], name, body or panel("Quiet here", "<p>There are no quests here. It's a place to look around.</p>"), "areas", lead=lead, kind="Area", about=f"{name}: quests, battles, people and travel points.")
            rows.append((self.ref("area", name) + (self.new(new) if new else ""), str(len(quests) or ""), str(len(battles[name]) or ""), str(len(points[name]) or ""), str(len(known) or "")))
        self.index("areas", f"<p class=\"lead\">There are {len(self.points)} travel points. Walk up to one to switch it on. Then you can travel there from the map.</p>"
                   "<p>Small places lie inside bigger ones, so some quests and people are on two pages.</p>",
                   panel("All areas", table(("Area", "Quests", "Battles", "Travel points", "People"), rows), "teal") + self.note("Things you can't see", '"Take Me There"'))

    def person_pages(self):
        roles = defaultdict(list)
        for key, person in self.people.items():
            if ("person", key) not in self.refs:
                continue
            link, body = self.ref("person", key) + self.new(person), ""
            role = []
            teaches = [self.ref("job", job) for job in dict.fromkeys(self.teaches.get(key, []))]
            if teaches:
                body += panel("Teaches", bullets(teaches), "teal")
                role.append("Job trainer")
                roles["Job trainers"].append((link, person, and_list(teaches)))
            gives = self.quest_order(self.gives.get(key, []))
            if gives:
                body += panel("Gives these quests", self.quest_table_short(gives), "orange")
                role.append("Quest giver")
                roles["Quest givers"].append((link, person, plural(len(gives), "quest")))
            stock = self.sells.get(key, {}).get("item_ids", [])
            if stock:
                body += panel("Sells", table(("Item", "Coins"), sorted(((self.item(item), number(self.shop[item]["purchase_price_coins"]) if self.shop.get(item, {}).get("purchase_price_coins") else "")
                                                                        for item in stock), key=lambda row: re.sub("<[^>]+>", "", row[0]).lower())) + f'<p class="small">Many prices are our best guess {GUESS}.</p>', "green")
                role.append("Shop")
                roles["Shops"].append((link, person, plural(len(stock), "thing") + " to buy"))
            packs = self.packs_sold.get(key, [])
            if packs:
                body += panel("Sells card packs", bullets(f"{self.item(row['item_id'])} for {plural(row['coins'], 'coin')}" for row in packs), "green")
                role.append("Card seller")
                roles["Shops"].append((link, person, "Card packs"))
            if key in self.bankers:
                body += panel("Bank", "<p>Keeps things for you when your bag is full. Every character starts with "
                              f"{self.data.file('bank.json')['base_slots']} places in the bank {GUESS}.</p>", "teal")
                role.append("Banker")
                roles["Bankers"].append((link, person, ""))
            challenges = self.challenge_of.get(key, [])
            if challenges:
                body += panel("Challenges", bullets(self.game(row["id"]) for row in challenges), "purple")
                role.append("Challenges")
                roles["Challenges and games"].append((link, person, plural(len(challenges), "challenge")))
            games = [self.game(game) for game in dict.fromkeys(self.games_at.get(key, []))]
            if games:
                body += panel("Games", bullets(games), "pink")
                role.append("Games")
                roles["Challenges and games"].append((link, person, and_list(games)))
            asks = self.quest_order(self.asks.get(key, []))
            body += panel("Also part of these quests", few(self.ref("quest", other) for other in asks), "orange")
            unsure = person.get("placement") in ("unanchored", "poi_anchor") or person.get("placement_confidence") == "low"
            event = person.get("live_event")
            side = panel("At a glance", facts([("Where", self.where(person)), ("What they do", ", ".join(role)), ("When", self.event(event) if event else ""),
                                               ("Comes with", f"The pack {self.ref('pack', person['_pack'])}" if person.get("_pack") else "")])
                         + (f'<p class="small">We aren\'t sure where they stood in the original game {GUESS}.</p>' if unsure and not person.get("_pack") else ""), "purple")
            self.page(self.path("person", key), person["label"], body or panel("Hello!", "<p>Click them in the game to have a chat.</p>"), "people", side=side, kind="Person",
                      words=and_list(self.areas_of(person)[-1:]), about=f"{person['label']}: where to find them, and their quests and wares.")
        body = ""
        for title, colour in (("Job trainers", "teal"), ("Shops", "green"), ("Bankers", "teal"), ("Challenges and games", "pink"), ("Quest givers", "orange")):
            listed = table(("Name", "Where", "What"), [(link, and_list(map(h, self.areas_of(person)[-1:])), what)
                                                       for link, person, what in sorted(roles[title], key=lambda row: (row[1]["label"].lower(), row[1]["npc_id"]))])
            path = f"people/list-{slugify(title)}.html"
            self.page(path, title, panel(plural(len(roles[title]), "person", "people"), listed, colour), "people")
            body += f'<li><a href="@/{path}">{title}</a><p>{len(roles[title])}</p></li>'
        count = sum(1 for kind, _ in self.refs if kind == "person")
        self.index("people", f"<p class=\"lead\">{number(count)} people have a quest, a shop, a job or a game for you. {number(len(self.people))} people live in the realm in all.</p>"
                   f"<p>Everyone you can click has something to say. We wrote many of those lines ourselves {GUESS}.</p>",
                   panel("Who are you looking for?", f'<ul class="tiles">{body}</ul>', "purple"))

    def quest_table_short(self, keys):
        return table(("Quest", "You need"), [(self.ref("quest", key) + (' <span class="tag event">Event</span>' if self.quests[key].get("live_event") else ""), self.level(self.quests[key])) for key in keys])

    # ---------------------------------------------------------------- items, pets, rides, houses, recipes

    def item_pages_all(self):
        total, tiles = 0, []
        for group, rows in sorted(self.item_pages.items()):
            total += len(rows)
            pages = (len(rows) + ROWS_PER_PAGE - 1) // ROWS_PER_PAGE
            tiles.append(f'<li><a href="@/{self.item_page(group, 0)}">{h(group)}</a><p>{number(len(rows))}</p></li>')
            for page in range(pages):
                part = rows[page * ROWS_PER_PAGE:(page + 1) * ROWS_PER_PAGE]
                path = self.item_page(group, page)
                turn = "" if pages == 1 else '<nav class="turn" aria-label="More pages"><ul>' + "".join(
                    f'<li><a href="@/{self.item_page(group, other)}"{" aria-current=" + chr(34) + "page" + chr(34) if other == page else ""}>{h(rows[other * ROWS_PER_PAGE][0][:18].rpartition(" ")[0] or rows[other * ROWS_PER_PAGE][0])}</a></li>'
                    for other in range(pages)) + "</ul></nav>"
                listed = []
                for label, items in part:
                    ways = list(dict.fromkeys(way for item in items for way in self.sources[item]))
                    new = next((self.pack_items[item] for item in items if item in self.pack_items), {})
                    listed.append((h(label) + self.new(new), few(ways, 3)))
                    self.search.append([label, "Item", f"{path}#i{items[0]}", group])
                body = panel(f"{h(group)}{f', page {page + 1} of {pages}' if pages > 1 else ''}", turn + table(("Item", "Where to get it"), listed, [f"i{items[0]}" for _, items in part]) + turn, "orange")
                self.page(path, group if not page else f"{group}, page {page + 1}", body, "items")
        gifts = [gift for gift in self.data.file("gift_catalog.json")["gifts"] if gift["enabled"]]
        rows = [(h(clean(gift["name"])), ", ".join(self.item(row["item_id"], row["count"]) for row in gift["items"]),
                 f"<code>{h(gift['code'])}</code>" if gift["code"] else "No code needed", self.event(gift["live_event"]) if gift["live_event"] else "")
                for gift in sorted(gifts, key=lambda gift: (bool(gift["code"]), gift["name"].lower(), gift["key"]))]
        self.page("items/list-gifts.html", "Free gifts and codes", panel(plural(len(gifts), "gift"), table(("Gift", "What's inside", "Code", "When"), rows), "green"), "items",
                  lead="<p>These gifts come from the original game's promotions. In the Revival, they're free for everyone. You find them in the Claim window, once for each account. For some, type in the code.</p>")
        tiles.append(f'<li><a href="@/items/list-gifts.html">Free gifts and codes</a><p>{len(gifts)}</p></li>')
        self.item_total = total
        self.index("items", f"<p class=\"lead\">{number(total)} things, and where to get each of them. Looking for one thing? Use the search box.</p>"
                   f"<p>Everything costs play money only. Nobody can pay with real money. Many prices are our best guess {GUESS}.</p>",
                   panel("What are you looking for?", f'<ul class="tiles">{"".join(tiles)}</ul>', "orange"))

    def ways(self, items):
        return list(dict.fromkeys(way for item in items for way in self.sources.get(item, [])))

    def pet_pages(self):
        kinds = {row["name"]: row["species_kind"] for row in self.data.file("pets.json")["species"] if row.get("species_kind")}
        rows, gone = [], []
        for name, pets in sorted(self.pets.items(), key=lambda row: (row[0].lower(), row[0])):
            colours = [(clean(pet["name"]), self.ways([pet["item_id"]])) for pet in pets]
            ways = list(dict.fromkeys(way for _, found in colours for way in found))
            kind = (kinds.get(name) or "").replace("_", " ").capitalize()
            side = panel("At a glance", facts([("Kind", h(kind)), ("Looks", str(len(pets)) if len(pets) > 1 else ""), ("Can you get it?", "Yes" if ways else "Not at the moment")]), "green")
            looks = defaultdict(list)
            for label, found in colours:
                looks[label] += found
            if len(looks) > 1:
                body = panel("How to get each look", table(("Look", "How"), [(h(label), bullets(dict.fromkeys(found)) or "Not at the moment") for label, found in looks.items()]), "green")
            else:
                body = panel("How to get it", bullets(ways) or "<p>You can't get this pet at the moment.</p>", "green")
            body += panel("Care for your pet", '<p>Feed it, wash it and play with it to keep it happy. You can teach it tricks, too. A happy pet can dig up treasure.</p>', "orange")
            self.page(self.path("pet", name), name, body, "pets", side=side, kind="Pet", words=kind, about=f"The pet {name} and how to get it.")
            if ways:
                rows.append((self.ref("pet", name), h(kind), str(len(looks)) if len(looks) > 1 else "", few(ways, 2)))
            else:
                gone.append(self.ref("pet", name))
        rest = f'<p>Nobody can get these pets at the moment. If you own one, you keep it.</p>{bullets(gone, "many")}' if gone else ""
        self.index("pets", f"<p class=\"lead\">There are {len(self.pets)} pets, and {sum(map(len, self.pets.values()))} when you count every color.</p>"
                   f"<p>You earn many pets by playing. Which pet you get for what is our best guess {GUESS}.</p>",
                   panel("All pets", table(("Pet", "Kind", "Looks", "How to get it"), rows), "green") + panel("Pets you can't get", rest) + self.note("Pet items", "Pet Trainer"))

    def ride_pages(self):
        foot = self.data.file("mounts.json")["on_foot"]["max_movement_speed"]
        rows = []
        for mount in sorted(self.mounts, key=lambda mount: (self.refs["ride", mount["id"]][1].lower(), mount["id"])):
            name = self.refs["ride", mount["id"]][1]
            ways = self.ways(mount["item_definition_id_candidates"])
            speed = f"{mount['max_movement_speed'] / foot:.1f} times as fast as on foot"
            side = panel("At a glance", facts([("Speed", speed), ("Seats", str(mount["seat_count"]) if (mount.get("seat_count") or 1) > 1 else ""),
                                               ("Can you get it?", "Yes" if ways else "Not at the moment"),
                                               ("Comes with", f"The pack {self.ref('pack', mount['_pack'])}" if mount.get("_pack") else "")]), "pink")
            self.page(self.path("ride", mount["id"]), name, panel("How to get it", bullets(ways) or "<p>You can't get this ride at the moment.</p>", "green"), "rides", side=side, kind="Ride",
                      lead=f"<p>{self.new(mount).strip()} We made this ride ourselves.</p>" if mount.get("_pack") else "", about=f"The ride {name}: how fast it is and how to get it.")
            rows.append((self.ref("ride", mount["id"]) + self.new(mount), speed, few(ways, 3) or "Not at the moment"))
        self.index("rides", f"<p class=\"lead\">There are {len(rows)} rides. All of them are faster than your feet.</p>",
                   panel("All rides", table(("Ride", "Speed", "How to get it"), rows), "pink"))

    def house_pages(self):
        start = self.data.file("houses.json")["starter_property_id"]
        farms = {lot for row in [self.data.file("farm.json")] for lot in row["lots"]}
        rows = []
        for lot in sorted(self.houses, key=lambda lot: (self.refs["house", lot["property_id"]][1], lot["property_id"])):
            key = lot["property_id"]
            ways = self.ways([(lot.get("deed") or {}).get("item_id")])
            if key == start or lot.get("granted_with_starter"):
                ways.insert(0, "Everyone gets it for free")
            body = panel("How to get it", bullets(ways) or f"<p>We don't sell this one {GUESS}. It may be a prize.</p>", "green")
            if key in farms:
                body += panel("Farming", '<p>You can farm on this lot. See <a href="@/gathering/farming.html">Farming</a>.</p>', "teal")
            body += panel("What you can do", "<ul><li>Put down furniture, pictures, walls and floors.</li><li>Give it a name, and lock it if you like.</li><li>Invite friends, or let everybody visit.</li>"
                          "<li>Build a race with checkpoints.</li></ul>", "orange")
            self.page(self.path("house", key), self.refs["house", key][1], body, "houses", kind="House", about=f"{self.refs['house', key][1]}: how to get this house lot.")
            rows.append((self.ref("house", key), bullets(ways)))
        self.index("houses", f"<p class=\"lead\">There are {len(rows)} house lots. Everyone owns a first house: {self.ref('house', start)}.</p>"
                   '<p>Furniture is on the page <a href="@/items/index.html">Items</a>.</p>',
                   panel("All house lots", table(("House", "How to get it"), rows), "teal") + self.note("House lots", "Lots of furniture"))

    def recipe_pages(self):
        given = defaultdict(list)
        for key, quest in self.quests.items():
            for recipe in [row for reward in quest["rewards"] for row in reward.get("recipe_ids") or []] + list((quest.get("acceptance") or {}).get("recipe_ids") or []):
                given[recipe].append(self.ref("quest", key))
        tiles = []
        for key in sorted({row["job_profile_id"] for row in self.recipes}):
            job = self.job[key]
            rows = sorted((row for row in self.recipes if row["job_profile_id"] == key), key=lambda row: (row["required_job_rank"], row["name"], row["recipe_id"]))
            path = f"recipes/{slugify(job['name'])}.html"
            listed = [(h(clean(row["name"])), str(row["required_job_rank"]), bullets(self.item(part["definition_id"], part["count"]) for part in row["ingredients"]),
                       self.item(row["output"]["definition_id"], row["output"]["count"]), few(dict.fromkeys(given[row["recipe_id"]]), 2)) for row in rows]
            self.page(path, f"{job['name']} recipes", panel(f"{len(rows)} recipes", table(("Recipe", "Level", "You need", "You get", "Comes with the quest"), listed, [f"r{row['recipe_id']}" for row in rows]), "green"),
                      "recipes", face=face(job), lead=f"<p>What you can make as {self.ref('job', key)}. How many of each thing you need is partly our best guess {GUESS}.</p>")
            self.search += [[clean(row["name"]), "Recipe", f"{path}#r{row['recipe_id']}", job["name"]] for row in rows]
            tiles.append(f'<li><a href="@/{path}">{h(job["name"])}</a><span class="face f-{face(job)}" aria-hidden="true"></span><p>{len(rows)} recipes</p></li>')
        self.index("recipes", f"<p class=\"lead\">There are {len(self.recipes)} recipes. You learn most of them from quests.</p>", panel("Pick a job", f'<ul class="tiles">{"".join(tiles)}</ul>', "green"))

    # ---------------------------------------------------------------- gathering

    def gathering_pages(self):
        data = self.data
        fishing = data.file("fishing.json")
        fish = {row["key"]: row for row in fishing["species"]}
        spots = defaultdict(list)
        for spot in data.file("fishing_spots.json")["spots"]:
            spots[spot["area"]].append(spot)
        lures = defaultdict(list)
        for lure in fishing["lures"]:
            for key in lure["fish"]:
                lures[key].append(self.item(lure["item_id"]))
        body, junk = "", set()
        for area in fishing["areas"]:
            junk |= set(area["junk"])
            rows = sorted((fish[key] for key in area["fish"]), key=lambda row: (row["minimum_level"], row["name"]))
            who = [self.person(spot["npc"]) for spot in spots[area["key"]]]
            anchors = "".join(f'<span id="g{spot["game_id"]}"></span>' for spot in spots[area["key"]])
            body += panel(h(area["name"]), anchors + (f"<p>Go to {and_list(dict.fromkeys(who), 'or')} to fish here.</p>" if who else "") + table(("Fish", "Level", "Good lures"), [
                (h(self.name(row["name_id"], row["name"])), str(row["minimum_level"]), few(lures[row["key"]], 3)) for row in rows]), "teal")
            self.search += [[self.name(row["name_id"], row["name"]), "Fish", "gathering/fishing.html", area["name"]] for row in rows]
        caught = {key for area in fishing["areas"] for key in area["fish"]}
        other = sorted(self.name(fish[key]["name_id"], fish[key]["name"]) for key in junk - caught)
        body += panel("What else is on the hook", bullets(map(h, other)))
        self.page("gathering/fishing.html", "Fishing", body, "gathering", face="fisherman", lead=f"<p class=\"lead\">Catch {len(caught)} kinds of fish in {len(fishing['areas'])} places, and {len(other)} things that aren't fish at all.</p>"
                  f"<p>You need the right level as {self.job_named('Fisherman')} for each fish. How often a fish bites is our best guess {GUESS}.</p>", kind="Gathering")
        for file, name, colour in (("mining.json", "Mining", "orange"), ("harvesting.json", "Harvesting", "green")):
            rows, listed, anchors = data.file(file), [], []
            first = dict(rows["spec"], game_id=rows["game_id"])
            for game in sorted([first] + rows["games"], key=lambda game: self.games[game["game_id"]][1]):
                listed.append((h(self.games[game["game_id"]][1]), bullets(dict.fromkeys(self.item(row["definition_id"]) for row in game["outputs"]))))
                anchors.append(f"g{game['game_id']}")
                self.search.append([self.games[game["game_id"]][1], name, f"gathering/{name.lower()}.html#g{game['game_id']}", ""])
            self.page(f"gathering/{name.lower()}.html", name, panel(f"{len(listed)} places to try", table(("Where", "What you can get"), listed, anchors), colour), "gathering",
                      face="miner" if name == "Mining" else "chef", lead=markdown(self.overview[name]), kind="Gathering")
        farm = data.file("farm.json")
        crops = [(h(crop["name"]), str(crop["farm_level"]), self.item(crop["seed_item"]), self.item(crop["item"], crop["harvest"]["crops"]), str(crop["harvest"].get("farm_points") or "")) for crop in farm["crops"]]
        tools = [(h(clean(tool["name"])), str(tool["farm_level"])) for tool in farm["tool_shed"]["tools"]]
        lots = and_list(self.ref("house", lot) for lot in farm["lots"])
        self.page("gathering/farming.html", "Farming", panel(f"{len(crops)} crops", table(("Crop", "Farm level", "Seed", "You harvest", "Farm points"), crops), "green")
                  + panel("Tools from the shed", table(("Tool", "Farm level"), tools), "orange") + self.note("Farming"), "gathering", face="umbrella",
                  lead=f"{markdown(self.overview['Farming'])}<p>You can farm on this lot: {lots}.</p>", kind="Gathering")
        wild = defaultdict(lambda: (set(), {}))
        for pool in self.pools:
            node = self.nodes[pool["node_type"]]
            areas, drops = wild[node["label"]]
            areas.update(self.ref("area", area) for area in pool["areas"])
            for drop in (pool.get("drop_table") or []) + (node.get("drop_table") or []):
                if drop.get("item_definition_id"):
                    drops[self.item(drop["item_definition_id"])] = 1
        rows = [(h(label), bullets(sorted(areas)), few(drops, 6)) for label, (areas, drops) in sorted(wild.items()) if areas]
        self.page("gathering/wild.html", "Things to pick up outside", panel(f"{len(rows)} kinds", table(("What to look for", "Where", "What's inside"), rows), "purple"), "gathering", face="button",
                  lead=f'<p>Look for these on the ground. Many of the finds belong to a <a href="@/collections/index.html">collection</a>. Where they grow is partly our best guess {GUESS}.</p>', kind="Gathering")
        self.index("gathering", "<p class=\"lead\">The realm is full of things to catch, dig up, pick and grow.</p>", panel("What would you like to do?", '<ul class="tiles">' + "".join(
            f'<li><a href="@/gathering/{path}.html">{name}</a><span class="face f-{look}" aria-hidden="true"></span><p>{about}</p></li>' for path, name, look, about in (
                ("fishing", "Fishing", "fisherman", f"{len(caught)} kinds of fish"), ("mining", "Mining", "miner", "Copper, tin, iron, silver and gold"), ("harvesting", "Harvesting", "chef", "Food for the kitchen"),
                ("farming", "Farming", "umbrella", f"{len(crops)} crops on your own lot"), ("wild", "Things to pick up", "button", "Mushrooms, fossils and more"))) + "</ul>", "teal"))

    def job_named(self, name):
        return next((self.ref("job", key) for key, job in self.job.items() if job["name"] == name), h(name))

    # ---------------------------------------------------------------- collections, achievements

    def collection_pages(self):
        visits = {row["entry_id"] for row in self.data.file("collection_places.json")["places"]}
        coins = {row["entry_id"] for row in self.data.file("collection_coins.json")["records"]}
        groups = defaultdict(list)
        for row in self.collections:
            groups[row["group"]].append(row)
        tiles = []
        for group, rows in sorted(groups.items()):
            path, body = f"collections/{slugify(group)}.html", ""
            for row in sorted(rows, key=lambda row: (self.refs["collection", row["id"]][1].lower(), row["id"])):
                name, entries = self.refs["collection", row["id"]][1], []
                for entry in row["entries"]:
                    item = entry.get("item_definition_id")
                    label = self.name(entry["name_id"], "") or (self.item_name(item) if item else "") or "One more thing"
                    how = "Go there" if entry["id"] in visits else "Find the shining coin there" if entry["id"] in coins else few(self.sources.get(item, []), 2)
                    entries.append((h(label), how))
                reward, prizes = row["reward"], []
                if reward.get("coins"):
                    prizes.append(plural(reward["coins"], "coin"))
                for xp in reward.get("xp") or []:
                    if xp["profile_id"] in self.job:
                        prizes.append(f"{number(xp['amount'])} {self.ref('job', xp['profile_id'])} experience")
                for prize in reward["items"]:
                    if self.item_name(prize["item_definition_id"]):
                        prizes.append(self.item(prize["item_definition_id"], prize.get("count", 1)))
                body += panel(h(name), table((plural(len(entries), "thing") + " to find", "How"), entries) + (f"<p><strong>You get:</strong> {', '.join(prizes)}</p>" if prizes else ""), "purple", f"c{row['id']}")
                self.search.append([name, "Collection", f"{path}#c{row['id']}", group])
            links = '<ul class="many">' + "".join(f'<li>{self.ref("collection", row["id"])}</li>' for row in sorted(rows, key=lambda row: (self.refs["collection", row["id"]][1].lower(), row["id"]))) + "</ul>"
            self.page(path, f"{group} collections", body, "collections", lead=f"<details><summary>All {len(rows)} on this page</summary>{links}</details>" if len(rows) > 3 else "")
            tiles.append(f'<li><a href="@/{path}">{h(group)}</a><p>{len(rows)}</p></li>')
        self.index("collections", f"<p class=\"lead\">There are {len(self.collections)} collections. Find every part of one and you get a prize.</p>"
                   f"<p>An empty place in the list means that we don't know yet where that part was {GUESS}.</p>", panel("Pick a kind", f'<ul class="tiles">{"".join(tiles)}</ul>', "purple"))

    def achieve(self, row):
        """What to do for an achievement, from what the server counts."""
        key, need = row["counter_key"] or "", row["threshold"]
        kind, _, rest = key.partition(":")
        many = f"{number(need)} " if need > 1 else ""

        def quest_links(text):
            return [self.ref("quest", int(each)) for each in text.split("|") if each.isdigit() and int(each) in self.quests]

        def battle(text):
            found = text if text in self.battles else next((each for each, one in self.battles.items() if slugify(one["label"]) == slugify(text)), None)
            return self.ref("battle", found) if found else h(text.replace("_", " ").capitalize())
        job = next((each for each in self.job if self.job[each]["id"] == rest), None)
        card = {"chaos": "Chaos", "body": "Body", "mind": "Mind", "spirit": "Spirit"}.get(rest, rest.capitalize())
        cards = 'in one <a href="@/minigames/cards.html">card game</a>'
        if kind == "job_rank":
            return f"Reach level {need + 1} as {self.ref('job', job)}." if job else ""
        if kind == "job_rank_max":
            return f"Reach level {need + 1 if need < 20 else 20} in any job. Then you can start a guild."
        if kind == "kill":
            zone, _, foe = rest.partition(":")
            area = self.region.get(int(zone)) if zone.isdigit() else None
            where = " in " + self.ref("area", area) if area else ""
            return f"Defeat {many or 'one '}{h(plural_name(foe.title()) if need > 1 else foe.title())}{where}."
        if kind == "kinds_beaten":
            return f"Defeat each of these: {h(and_list(foe.title() for foe in rest.split('|')))}."
        if kind in ("dungeon_clear", "group_clear"):
            return f"Win {battle(rest)}{' with a full group' if kind == 'group_clear' else ''}{f' {need} times' if need > 1 else ''}."
        if kind == "quest_done":
            return f"Finish the quest {and_list(quest_links(rest), 'or')}." if quest_links(rest) else ""
        if kind == "quest_repeat_completions":
            return f"Finish {and_list(quest_links(rest)[:3], 'or')} {plural(need, 'time')}." if quest_links(rest) else ""
        if kind == "quests_done_of":
            return f"Finish {need} of these quests: {few(quest_links(rest), 5)}" if quest_links(rest) else ""
        if kind == "quest_completed_count":
            return f"Finish {plural(need, 'quest')}."
        if kind == "event_repeats_each":
            return f"Finish every quest of {self.event(rest)} that you can repeat at least once."
        if kind == "event_repeat_completions":
            return f"Finish repeatable quests of {self.event(rest)} {plural(need, 'time')}."
        if kind == "completed_of":
            ids = {each["key"].split(":")[2]: h(clean(each["name"])) for each in self.data.file("achievements.json")["definitions"] if each["key"].count(":") >= 2}
            return f"Earn these achievements: {few([ids[each] for each in rest.split('|') if each in ids], 6)}"
        if kind == "minigame_win":
            return f"Win {and_list(dict.fromkeys(self.game(int(each)) for each in rest.split('|')), 'or')}{f' {need} times' if need > 1 else ''}."
        if kind == "recipes_all":
            return f"Learn all the recipes of {self.ref('job', next(each for each in self.job if self.job[each]['id'] == rest.split(':')[0]))} from {'Sunstone Valley' if 'ge' in rest else 'Sacred Grove'}."
        if kind == "mounts_owned_of":
            rides = [int(each) for each in rest.split("|") if each.isdigit()]
            known = [self.item(each) for each in rides if self.item_name(each)]
            return f"Own all of these rides: {bullets(known + ['One more ride'] * (len(known) < len(rides)))}"
        if kind == "item_equipped":
            return f"Get and put on {self.item(int(rest))}."
        if kind == "pet_out":
            return f"Call your pet {self.item(int(rest))}."
        words = {
            "house_items_max": f"Put {plural(need, 'thing')} in one house.", "rocket_launched": "Launch a rocket ship in a house.", "house_visited": "Visit somebody else's house.",
            "house_customized": "Change the walls, floor or sky of your house.", "cow_tipped": f"Tip {plural(need, 'cow')} over.", "pvp_duel_won": f"Win {plural(need, 'duel')} against another player.",
            "opening_complete": "Finish the opening story.", "coins_rewarded": f"Earn {plural(need, 'coin')} by playing.", "pets_owned": f"Own {plural(need, 'pet')}.",
            "style_card_equipped": "Put on a style card.", "mounts_owned": f"Own {plural(need, 'ride')}.", "pet_trick": f"Do {plural(need, 'trick')} with your pet.",
            "consumable_use": f"Use {plural(need, 'thing')} such as food or a potion.", "marketplace_visited": "Open the Marketplace.",
            "costume_shop_visited": f"Visit the costume shop in Sanctuary during {self.event('halloween')}.", "join_dance_team": f"Join the {h(rest)} team at the dance-off during {self.event('halloween')}.",
            "tcg_cards_played": f"Play {plural(need, card + ' card')} {cards}.", "tcg_cards_played_type": f"Play {plural(need, h(rest) + ' card')} {cards}.",
            "tcg_battle_margin": f"Win a battle by {need} {cards}.", "tcg_win": f"Win {plural(need, 'card game')}.", "tcg_game_turns": f"Play a card game that lasts {plural(need, 'turn')}.",
            "tcg_cards_destroyed": f"Destroy {plural(need, card + ' card')} {cards}.", "tcg_win_under": f"Win a card game in less than {clock(int(rest)) if rest.isdigit() else 'a few minutes'}.",
            "tcg_point_margin": f"Win a card game by {plural(need, 'point')}.", "pvp_duel_won_with_gleam": f"Win {plural(need, 'duel')} on the side of the Gleam during {self.event('herorealms')}.",
            "pvp_duel_won_with_gloam": f"Win {plural(need, 'duel')} on the side of the Gloam during {self.event('herorealms')}.",
            "pvp_duel_won_with_buff": f"Win {plural(need, 'duel')} on either side during {self.event('herorealms')}.",
            "love_arrows_hit_stone_heart": f"Hit Stone Heart with {plural(need, 'love arrow')} during {self.event('festival_of_hearts')}."}
        return words.get(kind, "")

    def achievement_pages(self):
        rows = self.data.file("achievements.json")
        categories = {row["id"]: self.name(row["name_id"], "") for row in rows["client_categories"]}
        groups, titles, tiles = defaultdict(list), {}, []
        for row in rows["definitions"]:
            how = self.achieve(row)
            if not how:
                self.warnings.append(f"achievement {row['key']} has no words for {row['counter_key']}")
                how = "We don't know the exact rule."
            groups[categories.get(row["client_category_id"]) or "More"].append((row, how))
            for title in row["reward"]["title_names"]:
                titles[clean(title)] = how
        for group, listed in sorted(groups.items()):
            label = {"TCG": "Card game", "Opponents": "Foe", "Spooktacular": "Super Spooktacular", "Combat": "Battle", "Quests": "Quest", "Items": "Item", "Minigames": "Minigame", "Holidays & Events": "Event", "Events": "Event", "Levels": "Job level"}.get(group, group)
            path = f"achievements/{slugify(label)}.html"
            lines, anchors = [], []
            for row, how in listed:
                prizes = [plural(row["reward"]["trophy_points"], "point")] if row["reward"].get("trophy_points") else []
                prizes += [f"Title: {h(clean(title))}" for title in row["reward"]["title_names"]] + [self.item(item) for item in row["reward"].get("item_ids") or []]
                lines.append((h(clean(row["name"])), how, ", ".join(prizes)))
                anchors.append(f"a{row['key'].split(':')[2]}")
                self.search.append([clean(row["name"]), "Achievement", f"{path}#{anchors[-1]}", label])
            extra = ("<p>These count in matches against another player. In a world only for yourself, matches against the computer players count too, but not as wins.</p>" if group == "TCG" else
                     "<p>For “with a full group” you need other players. In a world only for yourself, it counts when you play alone, too.</p>" if any(row["counter_key"].startswith("group_clear") for row, _ in listed) else "")
            self.page(path, f"{label} achievements", panel(plural(len(listed), "achievement"), table(("Achievement", "What to do", "You get"), lines, anchors), "orange"), "achievements", lead=extra)
            tiles.append(f'<li><a href="@/{path}">{h(label)}</a><p>{len(listed)}</p></li>')
        names = sorted({self.name(row["name_id"], clean(row["name"])) for row in self.data.file("titles.json")["definitions"]}, key=str.lower)
        found = [(h(name), titles[name]) for name in names if name in titles]
        rest = [h(name) for name in names if name not in titles]
        self.page("achievements/titles.html", "Titles", panel(f"{len(found)} titles you can earn", table(("Title", "How"), found), "orange") + panel(
            "Other titles", f"<p>The game knows these titles, but we don't know what they were for.</p>{bullets(rest, 'many')}" if rest else ""), "achievements", lead="<p>A title stands next to your name, so everybody can see what you did.</p>")
        tiles.append(f'<li><a href="@/achievements/titles.html">Titles</a><p>{len(names)}</p></li>')
        self.index("achievements", f"<p class=\"lead\">There are {len(rows['definitions'])} achievements. Each one gives you points, and some give you a title.</p>"
                   f"<p>What exactly counts is our best guess for many of them {GUESS}.</p>", panel("Pick a kind", f'<ul class="tiles">{"".join(tiles)}</ul>', "orange") + self.note("Achievements"))

    # ---------------------------------------------------------------- minigames

    def minigame_pages(self):
        data, tiles = self.data, []
        rewards = {row["game_id"]: row for row in data.file("minigame_rewards.json")["games"]}
        used = defaultdict(list)
        for key, quest in self.quests.items():
            for step in every_step(quest):
                if step["kind"] == "finish_minigame" and key not in used[step["minigame_id"]]:
                    used[step["minigame_id"]].append(key)

        def game_rows(group, path):
            rows, anchors = [], []
            for key, (own, label, level) in self.games.items():
                if own != group:
                    continue
                same = next((index for index, row in enumerate(rows) if row[:2] == (h(label), stars(level))), None)
                if same is not None and not used[key]:
                    rows[same] = (rows[same][0], *rows[same][1:4], rows[same][4] + f'<span id="g{key}"></span>')
                    continue
                prize = rewards.get(key) or {}
                coins = [goal["coins"] for goal in prize.get("goals", []) if goal.get("coins")]
                rows.append((h(label), stars(level), few([self.ref("quest", quest) for quest in used[key]], 3), and_list([number(coin) for coin in dict.fromkeys(coins)], "or"), ""))
                anchors.append(f"g{key}")
                self.search.append([label, "Minigame", f"{path}#g{key}", ""])
            order = sorted(range(len(rows)), key=lambda index: (rows[index][0].lower(), rows[index][1], anchors[index]))
            return table(("Game", "Difficulty", "Quests", "Coins for the goals"), [(rows[index][0] + rows[index][4], *rows[index][1:4]) for index in order], [anchors[index] for index in order])

        def add(group, title, look, body, note=(), lead=""):
            path = f"minigames/{group}.html"
            self.page(path, title, body + self.note(*note), "minigames", face=look, lead=markdown(self.overview[title]) + lead, kind="Minigame")
            tiles.append(f'<li><a href="@/{path}">{h(title)}</a><span class="face f-{look}" aria-hidden="true"></span></li>')
        for group, title, look, note in (
                ("racing", "Kart racing", "kart_driver", ("Racing Tutorial",)), ("derby", "Demolition derby", "demo_derby_driver", ()), ("soccer", "Soccer", "soccer_star", ()),
                ("tower-defense", "Tower Defense", "fisherman", ("Tower Defense",)), ("chess", "Chess and checkers", "clock", ()), ("music", "Feeling the Beat!", "brawler", ()),
                ("spot", "Spot the Difference", "duck", ()), ("sword", "Hack 'n' Slash", "ninja", ()), ("mail", "Mail sorting", "postman", ()), ("digging", "Digging for artifacts", "miner", ())):
            add(group, title, look, panel("The games", game_rows(group, f"minigames/{group}.html"), "green"), note)
        # Challenges out in the world
        rows, anchors = [], []
        for row in sorted(self.challenges, key=lambda row: (row["title"].lower(), row["id"])):
            what = {"collect": "Collect things", "use": "Click things", "deliver": "Deliver things", "return": "Come back", "race": "Run to the flags", "carry": "Carry things", "catch": "Catch runaways", "volley": "Throw things"}
            does = and_list(dict.fromkeys(f"{what.get(stage['kind'], 'Follow the goals')}{count_of(stage)}" for stage in row["stages"]))
            rows.append((h(clean(row["title"])), self.person(row["giver"]), self.ref("job", row["profile"]) if row["profile"] in self.job else "Any", does, clock(row["time_limit_seconds"]) if row.get("time_limit_seconds") else "",
                         number(row["coins"]), number(row["xp"])))
            anchors.append(f"g{row['id']}")
            self.search.append([clean(row["title"]), "Challenge", f"minigames/challenges.html#g{row['id']}", ""])
        add("challenges", "Challenges", "archer", panel(f"{len(rows)} challenges", table(("Challenge", "Who", "Job", "What to do", "Time", "Coins", "Experience"), rows, anchors), "purple"))
        # Cards
        cards = data.file("card_game.json")
        launch = cards["launch"]
        events = launch["lobby"]["events"]
        body = panel("Win a match", bullets([f"{plural(launch['duel']['win_coins'], 'coin')} for a win {GUESS}", "Practice against Kai, or duel another player.",
                                             "In a world only for yourself, computer players also wait at the card tables."]), "green")
        body += panel("Tournaments", f"<p>There are {events['per_day']} tournaments a day, for {clock(events['length_minutes'] * 60)} each {GUESS}.</p>" + table(
            ("Place", "Coins"), [(str(place), number(coins)) for place, coins in enumerate(events["place_coins"], 1)] + [("Everyone who takes part", number(events["taking_part_coins"]))]), "orange")
        body += panel("Card packs", bullets(f"{self.item(row['item_id'])} from {self.person(row['npc_id'])} for {plural(row['coins'], 'coin')}" for rows_ in self.packs_sold.values() for row in rows_), "teal")
        body += panel("Matches", game_rows("cards", "minigames/cards.html"), "purple")
        add("cards", "Card game", "card_duelist", body, ("Card tournaments", "Watching other"))
        war = data.file("treasure_war.json")
        if war.get("open"):
            where = data.file("treasure_war.json").get("arena", {}).get("npc")
            body = panel("How to play", bullets([f"Go to {self.person(where)}." if where else "", f"Win a game for {plural(war['win_coins'], 'coin')} {GUESS}." if war.get("win_coins") else "",
                                                 f"There are {len(war['cards'])} cards. You hold {war['hand_size']} at a time and guard {war['treasures']} treasures."]), "green") + panel(
                "Cards", table(("Card", "Color", "Power"), [(h(self.name(card["name_id"], "Card")), h(str(card.get("color") or "").capitalize()), str(card.get("power") or "")) for card in war["cards"]]), "purple")
        else:
            body = panel("Closed", "<p>You can't play this game yet.</p>", "pink")
        add("treasure-war", "Treasure War", "jar", f'<span id="g{war["game_id"]}"></span>' + body, ("Treasure War",))
        # The two wheels
        body = ""
        for wheel in data.file("daily_wheel.json")["wheels"]:
            prizes = [self.item(row["definition_id"], row.get("count", 1)) for slot in wheel["slots"] for prize in slot["prizes"] for row in prize.get("items", [])]
            streak = [f"{plural(row['days'], 'day')} in a row: {plural(row['spins'], 'extra spin')}" for row in wheel.get("streak_bonuses") or []]
            body += panel("Daily Wheel" if wheel["key"] == "daily" else "Coin Wheel", bullets(streak) + "<h3>Prizes</h3>" + few(dict.fromkeys(prizes), 20), "orange" if wheel["key"] == "daily" else "teal")
        add("wheel", "Wheels", "button", body)
        duel = data.file("duels.json")
        add("duels", "Duels", "warrior", panel("How it goes", bullets([
            "Click another player and ask for a duel. They can say no.", f"You fight in an arena for up to {clock(duel['limit_ms'] // 1000)} {GUESS}.", "Nobody loses coins or things."]), "pink"), ("Playing with real",))
        self.index("minigames", f"<p class=\"lead\">Take a break from saving the realm. There are {number(sum(1 for row in self.games.values() if row[0] not in ('other', 'recipes', 'fishing', 'mining', 'harvesting')))} games and challenges.</p>"
                   '<p>Fishing, mining and harvesting have <a href="@/gathering/index.html">their own pages</a>. So do <a href="@/recipes/index.html">recipes</a>.</p>',
                   panel("Pick a game", f'<ul class="tiles">{"".join(tiles)}</ul>', "green") + self.note("Leaderboards", "Pirate's Plunder"))

    # ---------------------------------------------------------------- events, packs

    def event_pages(self):
        special = {"halloween": ["The Pumpkin Prince visits three places in turn.", "At the dance-off, two teams dance for votes."], "festival_of_hearts": ["Stone Heart goes on a rampage a few times every hour."]}
        order = sorted(self.events, key=lambda key: (self.events[key]["dates"]["start_month"], self.events[key]["dates"]["start_day"]) if self.events[key]["dates"] else (13, 0))
        rows = []
        visits = Counter(row["during"] for row in self.data.file("event_calendar.json").get("visits", []))
        for key in order:
            event = self.events[key]
            quests = self.quest_order(other for other, quest in self.quests.items() if quest.get("live_event") and self.event_key(quest["live_event"]) == key)
            battles = [self.ref("battle", other) for other, battle in self.battles.items() if battle.get("live_event") and self.event_key(battle["live_event"]) == key]
            people = [self.person(other) for other, person in self.people.items() if person.get("live_event") and self.event_key(person["live_event"]) == key]
            things = sorted({self.refs["item", item] for item, row in self.shop.items() if row.get("live_event") and self.event_key(row["live_event"]) == key and ("item", item) in self.refs}, key=lambda row: (row[1].lower(), row))
            body = panel("Quests", self.quest_table(quests), "orange") + panel("Battles", bullets(battles), "pink")
            body += panel("What else happens", bullets(special[key]), "teal") if key in special and visits[key] else ""
            body += panel("People", few(sorted(set(people)), 20), "purple") + panel("Only in the shops during this event", few([f'<a href="{url}">{h(name)}</a>' for url, name in things], 15), "green")
            self.page(self.path("event", key), event["name"], body or panel("What happens", "<p>The town dresses up. There are no special quests that we know of.</p>", "pink"), "events", kind="Event",
                      lead=f"<p class=\"lead\">Every year from {self.dates(event)} {GUESS}.</p><p>An admin can start it in their own world at any time.</p>", about=f"{event['name']}: dates, quests and special things.")
            rows.append((self.ref("event", key), self.dates(event), str(len(quests) or ""), str(len(things) or "")))
        ours = "".join(f"<li>{self.ref('pack', row['_pack'], row['title'])}{self.new(row)}</li>" for row in self.realm_events())
        self.event_rows = table(("Event", "Dates", "Quests", "Special things"), rows)
        self.index("events", f"<p class=\"lead\">Events follow the real calendar and come back every year {GUESS}.</p>",
                   panel("The year", self.event_rows, "pink") + panel("Every day", "<p>Bruce plays a concert every four hours, once in Snowhill and once in Wugachug.</p>", "teal")
                   + panel("Our own small events", f"<ul>{ours}</ul>" if ours else "", "purple"))

    def pack_pages(self):
        tiles = []
        for pack, mod in self.data.packs.items():
            quests = self.quest_order(key for key, quest in self.quests.items() if quest.get("_pack") == pack)
            battles = [self.ref("battle", key) for key, battle in self.battles.items() if battle.get("_pack") == pack]
            people = [self.person(key) for key, person in self.people.items() if person.get("_pack") == pack]
            rides = [self.ref("ride", mount["id"]) for mount in self.mounts if mount.get("_pack") == pack]
            items = [(self.item(key), self.sources.get(key, [])) for key, row in self.pack_items.items() if row["_pack"] == pack and key not in self.ride_items]
            places = [self.ref("area", name) for name, row in self.new_areas.items() if row["_pack"] == pack]
            body = panel("Quests", self.quest_table(quests), "orange") + panel("Battles", bullets(battles), "pink") + panel("Places", bullets(places), "teal")
            for event in [row for row in self.realm_events() if row.get("_pack") == pack]:
                reward = event["reward"]
                gets = [plural(reward["coins"], "coin")] + [self.item(item, count) for item, count in reward.get("items", [])]
                spots = list(dict.fromkeys(place["name"] for place in event.get("places", [])))
                target = next((row["target"] for row in walk(event["goal"]) if isinstance(row.get("target"), int)), "some")
                start = event["text"]["start"].replace("{place}", and_list(spots, "or")).replace("{target}", str(target))
                body += panel(h(event["title"]), f"<p>{h(start)}</p>" + facts([
                    ("Where", h(and_list(spots, "or"))), ("How long", clock(event["length_s"])), ("You get", ", ".join(gets))]), "pink")
            realm = self.data.file("realm_events.json") if pack == self.data.file("realm_events.json").get("_pack") else {}
            for key, title in (("daily", "Small tasks for each day"), ("weekly", "Tasks for the week"), ("realm_goals", "Goals for the whole realm"), ("club_goals", "Goals for a guild")):
                rows = (realm.get(key) or {}).get("tasks", []) if isinstance(realm.get(key), dict) else realm.get(key) or []
                body += panel(title, table(("Task", "Coins"), [(h(row["text"].replace("{target}", number(row["target"]))), number(row["reward"]["coins"])) for row in rows]), "teal")
            body += panel("People", bullets(people), "purple") + panel("Rides", bullets(rides), "green")
            body += panel("Things to own", table(("Item", "Where to get it"), [(name, bullets(ways)) for name, ways in items]), "green")
            needs = {3: "0.7.0", 4: "0.8.0"}.get(mod.get("format"))
            side = panel("At a glance", facts([("Version", h(mod["version"])), ("Needs the server", f"Version {needs} or newer" if needs else ""), ("Price", "Free")]), "purple") + panel("How to get it", (
                "<ol><li>Open the launcher and go to <strong>Mods</strong>.</li><li>Look under <strong>Made by this project</strong> and press <strong>Get</strong>.</li><li>It turns on right away. Press <strong>PLAY NOW!</strong></li></ol>"
                '<p class="small">To turn it off, close the game and press its green <strong>ON</strong> button. On somebody else\'s server, the host decides which quests, battles and shops there are.</p>'), "green")
            face_ = PACK_FACES.get(pack, "button")
            self.page(self.path("pack", pack), mod["name"], body or panel("What changes", "<p>This pack only changes how things look. It adds no quests or items.</p>" if "looks" in pack or "town" in pack or "-ui-" in pack
                                                                         else "<p>Read above what this pack does.</p>"), "new", side=side, face=face_, kind="Pack",
                      lead=f'<p class="lead">{h(mod["description"])}</p>', about=mod["description"][:150])
            adds = ", ".join(filter(None, (plural(len(quests), "quest") if quests else "", plural(len(battles), "battle") if battles else "", plural(len(rides), "ride") if rides else "",
                                           plural(len(items), "item") if items else "", plural(len(places), "place") if places else "")))
            tiles.append(f'<li>{self.ref("pack", pack)}<span class="face f-{face_}" aria-hidden="true"></span><p>{adds or "Looks, sounds or events"}</p></li>')
        self.index("new", f"<p class=\"lead\">Free Realms had {len(self.jobs)} jobs and more than a thousand quests. We keep all of that, and we add to it.</p>"
                   f"<p>The {len(tiles)} packs below are optional and free. Look for the mark <span class=\"tag new\">New</span> in this wiki.</p>",
                   panel(f"{len(tiles)} packs", f'<ul class="tiles">{"".join(tiles)}</ul>', "purple") + "".join(
                       panel(inline(title), markdown(text), colour) for (title, text), colour in zip(sections((SOURCE / "added.md").read_text(encoding="utf-8"))[1:], ("orange", "teal", "green", "pink") * 3)))

    # ---------------------------------------------------------------- guides and front page

    def money_table(self):
        """How to earn Station Cash, whatever sc_rewards.json holds today."""
        cash = self.data.file("sc_rewards.json")
        if not cash.get("enabled"):
            return "<p>You can't earn Station Cash by playing at the moment.</p>"
        words = {"kart_race": "Finish a kart race", "derby_match": "Finish a demolition derby", "soccer_match": "Finish a soccer match", "chess_game": "Finish a game of chess", "dungeon_clear": "Win a battle or dungeon",
                 "hardest_dungeon_clear": "Win one of the hardest battles", "quest_complete": "Finish a quest", "minigame_win": "Win any other minigame", "daily_first_activity": "Your first activity of the day", "welcome_grant": "A welcome gift, once"}
        rows = []
        for key, value in cash.items():
            if isinstance(value, int) and not isinstance(value, bool) and value > 0 and key != "schema_version" and not key.endswith(("_plies", "_minutes", "_seconds", "_ms", "_cap", "_limit")) and not key.startswith(("min_", "max_")):
                rows.append((words.get(key, key.replace("_", " ").capitalize()), number(value)))
        drop = cash.get("kill_drop") or {}
        if drop.get("chance_percent"):
            rows.append((f"Defeat an enemy ({drop['chance_percent']} times out of 100)", f"{drop['min']} to {drop['max']}"))
        hard = [self.battle(key) for key in cash.get("hardest_dungeons") or []]
        return table(("What you do", "Station Cash"), rows) + (f"<p>The hardest battles are {and_list(dict.fromkeys(filter(None, hard)))}.</p>" if any(hard) else "") + f'<p class="small">All these numbers are our best guess {GUESS}.</p>'

    def guide_pages(self):
        blocks = {"{{station-cash}}": self.money_table, "{{events}}": lambda: self.event_rows}
        tiles = []
        for path in sorted((SOURCE / "guides").glob("*.md")):
            text = path.read_text(encoding="utf-8")
            title = re.match(r"# (.+)", text).group(1)
            parts = sections(text.split("\n", 1)[1])
            slug = re.sub(r"^\d+-", "", path.stem)

            def fill(part):
                out = markdown(part)
                for mark, make in blocks.items():
                    if mark in out:
                        out = out.replace(f"<p>{mark}</p>", make())
                return out
            body = "".join(panel(inline(head), fill(part), colour) for (head, part), colour in zip(parts[1:], ("green", "orange", "teal", "pink", "purple") * 4))
            self.page(f"guides/{slug}.html", title, body, "guides", lead=fill(parts[0][1]), kind="Guide")
            tiles.append(f'<li><a href="@/guides/{slug}.html">{h(title)}</a><p>{inline(parts[0][1].strip().split(". ")[0].rstrip(".") + ".")}</p></li>')
        self.index("guides", "<p class=\"lead\">New here? Start with your first hour.</p>", panel("Guides", f'<ul class="tiles">{"".join(tiles)}</ul>', "green"))

    def working_page(self):
        body = ""
        for (title, text), colour in zip(sections(self.roadmap), ("", "orange", "green", "teal") * 3):
            if title and title != "How you can help":
                body += panel(inline(title), markdown(text), colour)
        self.page("working.html", "What works, and what's still missing", body, lead=markdown(sections(self.roadmap)[0][1].split("\n", 1)[1]), face="clock", kind="Wiki", words="known problems missing broken")

    def front(self):
        base = [quest for quest in self.quests.values() if not quest.get("_pack")]
        counts = {"quests": len(self.quests), "battles": len(self.battles), "jobs": len(self.job), "areas": sum(1 for kind, _ in self.refs if kind == "area"), "items": self.item_total, "pets": len(self.pets),
                  "rides": len(self.mounts), "houses": len(self.houses), "recipes": len(self.recipes), "collections": len(self.collections),
                  "people": sum(1 for kind, _ in self.refs if kind == "person"), "achievements": len(self.data.file("achievements.json")["definitions"]), "events": len(self.events)}
        self.counts = dict(counts, quests_original=len(base), packs=len(self.data.packs), foes=self.foe_count, minigames=len(self.games), recipes=len(self.recipes))
        tiles = "".join(f'<li><a href="@/{part}/index.html">{h(name)}</a><span class="face f-{look}" aria-hidden="true"></span><p>{h(about)}{f" <strong>{number(counts[part])}</strong>" if part in counts else ""}</p></li>'
                        for part, (name, look, _, about) in PARTS.items() if part not in ("guides", "new"))
        guides = bullets(f'<a href="@/{path}">{h(title)}</a>' for title, kind, path, _ in self.search if kind == "Guide")
        side = (panel("New here?", guides, "green") + panel("New in the Revival", f'<p>Our {len(self.data.packs)} packs add quests, battles, rides and outfits.</p><p><a class="button blue" href="@/new/index.html">See what\'s new</a></p>', "purple")
                + panel("Good to know", f'<p>We rebuild the game bit by bit. <a href="@/working.html">See what works</a>, and what doesn\'t yet.</p><p>{GUESS} marks our best guess.</p>', "pink"))
        body = panel("Look around", f'<ul class="tiles">{tiles}</ul>', "orange")
        self.page("index.html", "Player wiki", body, side=side, face="adventurer", kind="Wiki", about="The player wiki of Free Realms Revival: quests, battles, jobs, items, pets, rides and everything we added.",
                  lead=markdown(self.overview["Front"]) + '<noscript><p>The search box needs JavaScript. Without it, you can still use every page.</p></noscript>'
                  '<p><img class="wide" src="^/assets/game/friends-small.webp" alt="Friends in the game" width="640" height="360"></p>')

    def build(self):
        self.overview = {title: text for title, text in sections((SOURCE / "overview.md").read_text(encoding="utf-8")) if title}
        self.quest_pages()
        self.battle_pages()
        self.job_pages()
        self.area_pages()
        self.person_pages()
        self.item_pages_all()
        self.pet_pages()
        self.ride_pages()
        self.house_pages()
        self.recipe_pages()
        self.gathering_pages()
        self.collection_pages()
        self.achievement_pages()
        self.minigame_pages()
        self.event_pages()
        self.pack_pages()
        self.guide_pages()
        self.working_page()
        self.front()
        return self


# ---------------------------------------------------------------- small words

PACK_FACES = {"plus-area-bare-hill": "umbrella", "plus-area-lost-property-room": "biscuit", "plus-creatures-attic": "jar", "plus-dungeon-remembers": "warrior", "plus-dungeon-soup": "chef",
              "plus-dungeon-tears": "wizard", "plus-events-lively-days": "jar", "plus-expansion-unfinished-tales": "ninja", "plus-foes-big-nap": "clock", "plus-home-open-door": "clock",
              "plus-mounts-garage": "kart", "plus-outfits-oddjobs": "sock", "plus-porters-wardrobe": "umbrella", "plus-ui-postcards": "duck", "plus-looks-candy": "chef"}


def face(job):
    known = ("adventurer", "archer", "blacksmith", "brawler", "card_duelist", "chef", "demo_derby_driver", "fisherman", "kart_driver", "medic", "miner", "ninja", "postman", "soccer_star", "warrior", "wizard")
    name = slugify(job["name"]).replace("-", "_")
    return name if name in known else "duck"


def plural_name(name):
    """'Frost Wolf' is 'Frost Wolves'; a name that is plural already stays."""
    irregular = {"wolf": "wolves", "thief": "thieves", "elf": "elves", "dwarf": "dwarves", "mouse": "mice", "sheep": "sheep", "cray": "cray", "floren": "floren", "fish": "fish", "foe": "foes", "goose": "geese"}
    first, space, last = name.rpartition(" ")
    if last.lower() in irregular:
        word = irregular[last.lower()]
        return first + space + (word.capitalize() if last[:1].isupper() else word)
    if re.search(r"man$", last) and last.lower() not in ("human", "shaman"):
        return name[:-2] + "en"
    if re.search(r"(ss|x|z|ch|sh)$", last):
        return name + "es"
    if last.endswith("s") or not last[-1:].isalpha():
        return name
    return name[:-1] + "ies" if re.search(r"[^aeiou]y$", last) else name + "s"


def clock(seconds):
    if seconds >= 3600 and seconds % 3600 == 0:
        return plural(seconds // 3600, "hour")
    if seconds >= 60 and seconds % 60 == 0:
        return plural(seconds // 60, "minute")
    return f"{seconds // 60}:{seconds % 60:02} minutes" if seconds >= 60 else plural(seconds, "second")


def count_of(stage):
    return f" ({stage['count']})" if stage.get("count") else ""


def count_list(rows):
    return '<ul class="tiles small-tiles">' + "".join(f"<li>{link}<p>{plural(count, 'quest')}</p></li>" for link, count in rows) + "</ul>" if rows else ""


# ---------------------------------------------------------------- output

def write(wiki, out):
    out = Path(out).resolve()
    if out == SOURCE.resolve() or SOURCE.resolve() in out.parents or out in SOURCE.resolve().parents:
        sys.exit("wiki: write the pages somewhere else, not over their sources")
    if out.exists():
        shutil.rmtree(out)
    for path, text in wiki.pages.items():
        target = out / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(text, encoding="utf-8", newline="\n")
    for name in ("wiki.css", "wiki.js"):
        (out / name).write_text((SOURCE / name).read_text(encoding="utf-8"), encoding="utf-8", newline="\n")
    rows = sorted(wiki.search, key=lambda row: (row[0].lower(), row[1], row[2]))
    (out / "search.json").write_text("[\n" + ",\n".join(json.dumps(row, ensure_ascii=False, separators=(",", ":")) for row in rows) + "\n]\n", encoding="utf-8", newline="\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--out", required=True, help="the folder for the pages; its content is replaced")
    parser.add_argument("--locale", help="a table of {id, text} rows from a client, to refresh names.json")
    options = parser.parse_args()
    names = SOURCE / "names.json"
    table_ = {int(key): text for key, text in read(names).items()} if names.exists() else {}
    if options.locale:
        table_ = {row["id"]: row["text"] for row in read(options.locale)}
    wiki = Wiki(table_).build()
    if options.locale:
        rows = ",\n".join(f'"{key}":{json.dumps(wiki.name.used[key], ensure_ascii=False)}' for key in sorted(wiki.name.used))
        names.write_text("{\n" + rows + "\n}\n", encoding="utf-8", newline="\n")
    write(wiki, options.out)
    for line in sorted(set(wiki.warnings)):
        print(f"wiki: {line}", file=sys.stderr)
    print(f"wiki: {len(wiki.pages)} pages, {len(wiki.search)} things to search, {json.dumps(wiki.counts)}")


if __name__ == "__main__":
    main()
