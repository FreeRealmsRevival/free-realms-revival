"""An older server on a world that a newer one has been on, and forward again: who gets in, and what is there.

    python3 scripts/stress/way_back.py --old FOLDER --new FOLDER --out NEW_FOLDER

Each FOLDER has the programs in `bin/` (`freerealms-server`, `osfr-gateway`, `osfr-login`, `osfr-bot`; the new one also
`osfr-swarm`) and that version's own world in `content/` (`data/content` with `data/release` over it). About one
minute, on this computer only, with made-up players in a throwaway folder:
  1. old: a world is made and played.   2. new: the same folder, with everything that only the new one has.
  3. old again, after what the release notes say about going back.   4. new again.
With `--worlds 2` everybody plays in the second world of the new version, two of them are still there when the server is
killed and later when it stops, and in the end the host goes back to one world without changing the version.
What a program did and what this script wrote into the folder itself ("planted") is said in the report.
SPDX-License-Identifier: AGPL-3.0-or-later
"""
from __future__ import annotations

import argparse
import collections
import concurrent.futures
import hashlib
import json
import os
import re
import shutil
import signal
import struct
import subprocess
import time
from pathlib import Path

import rush
import scale
from copies import Hosted, World, text

# The lines that the release notes tell a host to delete from server.conf before going back.
NOTES_SAY = ("listed", "team_dungeons", "team_size", "duels", "leaderboards", "solo_achievements")
PLAYERS, LATER, FIRST = 8, 7, 1001
ADA, HOME, PET, QUESTS, GUILD, MATE, MAIL, BANNED = range(FIRST, FIRST + PLAYERS)
THINGS, TALES, DONE, TRAINER, NOBODY, WOKEN, SLEPT = range(FIRST + PLAYERS, FIRST + PLAYERS + LATER)
ALL = range(FIRST, FIRST + PLAYERS + LATER)


class Realm:
    """`freerealms-server` of either version on one folder."""

    def __init__(self, folder: Path, old: Path, new: Path):
        self.at, self.old, self.new, self.data = folder, old, new, folder / "host"
        self.checks: list[tuple[str, bool, object]] = []
        self.now, self.run, self.turn = old, None, ""
        self.notes: dict[str, object] = {}
        self.worlds, self.copy, self.second = 1, 1, 0
        folder.mkdir(parents=True)
        self.data.mkdir()

    check = World.check

    def host(self, *words: object, tool: Path | None = None) -> tuple[int, str]:
        done = subprocess.run(self.command(*words, tool=tool), capture_output=True, text=True, stdin=subprocess.DEVNULL, timeout=600)
        with (self.at / "commands.log").open("a") as log:
            log.write(f"$ [{self.turn}] {' '.join(map(str, words))}\n{done.stdout}{done.stderr}\n")
        return done.returncode, done.stdout + done.stderr

    def command(self, *words: object, tool: Path | None = None) -> list[str]:
        return [str((tool or self.now) / "bin/freerealms-server"), *map(str, words), "--data", str(self.data), "--allow-root"]

    def begin(self, turn: str, version: Path) -> bool:
        """Starts it, as a host does after unpacking that version. False when it does not get ready."""
        self.turn, self.now, log = turn, version, self.at / f"run-{turn}.log"
        with log.open("w") as file:
            self.run = subprocess.Popen(self.command("run"), stdin=subprocess.DEVNULL, stdout=file, stderr=file)
        for _ in range(1200):
            said = log.read_text("utf-8", "replace")
            if "  Ready " in said:
                # As `osfr_tools::playing::ticket_key` does it; every run has a new key.
                (self.at / "key-2").write_bytes(hashlib.sha256(b"copy" + struct.pack("<I", 2) + (self.data / "keys/handoff.key").read_bytes()).digest())
                self.host("players")  # signs in to the admin service
                return True
            if self.run.poll() is not None:
                return False
            time.sleep(0.1)
        return False

    def said(self) -> str:
        return (self.at / f"run-{self.turn}.log").read_text("utf-8", "replace")

    def end(self) -> int:
        if self.run and self.run.poll() is None:
            self.host("stop")
            try:
                self.run.wait(90)
            except subprocess.TimeoutExpired:
                self.run.kill()
        return self.run.wait() if self.run else 0

    ask = Hosted.ask

    def player(self, guid: int, *steps: object) -> list[str]:
        key = self.data / "keys/handoff.key"
        if self.copy > 1:
            key = self.at / "key-2"
        words = [str(self.now / "bin/osfr-bot"), "--gateway", f"127.0.0.1:{self.port if self.copy == 1 else self.second}", "--account-store",
                 str(self.data / "state/identity.accounts.json"), "--handoff-key-file", str(key), "--guid", str(guid)]
        for step in steps:
            words += ["--cmd", f"raw {step.hex()}" if isinstance(step, bytes) else str(step)]
        return words

    def more_worlds(self) -> None:
        """As the guide says it; the port is a free one."""
        if self.worlds > 1:
            code, said = self.host("setup", "--yes", "--worlds", self.worlds)
            config = self.data / "server.conf"
            config.write_text(re.sub(r"(?m)^worlds_port = .*", f"worlds_port = {self.second}", config.read_text("utf-8")))
            self.check(f"several worlds are turned on ({self.turn})", code == 0, None if code == 0 else said[-300:])
            self.copy = 2

    def play(self, guid: int, *steps: object) -> str:
        """One character comes in, does this and leaves."""
        words = self.player(guid, *steps)
        done = subprocess.run(words, capture_output=True, text=True, stdin=subprocess.DEVNULL, timeout=120)
        with (self.at / "players.log").open("a") as log:
            log.write(f"$ [{self.turn}] {guid} {words[9:]}\n{done.stdout[-6000:]}{done.stderr[-2000:]}\nexit {done.returncode}\n")
        return done.stdout + done.stderr if done.returncode == 0 else f"FAILED {done.stdout[-300:]} {done.stderr[-300:]}"

    def did(self, what: str, answer: object) -> None:
        """What only prepares the check has to work too."""
        if isinstance(answer, dict) and "refused" in answer or isinstance(answer, str) and answer.startswith("FAILED"):
            self.check(f"{what} ({self.turn})", False, answer)

    def friends(self, one: int, other: int) -> None:
        self.play(one, self.befriend(self.name(other)), "wait 500")
        self.play(other, self.say_yes(one, *self.name(one).split(" ")), "wait 500")

    def other_files(self) -> dict[str, str]:
        """What is in `state` beside the saves of the characters."""
        at = self.data / "state"
        return {str(path.relative_to(at)): path.read_text("utf-8", "replace")[:300] for path in sorted(at.rglob("*")) if path.is_file()}

    def name(self, guid: int) -> str:
        book = json.loads((self.data / "state/identity.accounts.json").read_text("utf-8"))["store"]["characters"]
        who = book[str(guid)]["identity"]
        return f"{who['first_name']} {who['last_name']}"

    def save(self, guid: int) -> dict:
        return json.loads((self.data / f"state/characters/{guid}.json").read_text("utf-8"))

    def game(self, guid: int) -> dict:
        return self.save(guid)["gameplay"]

    def change(self, guid: int, how) -> None:
        """Planted, while no server runs."""
        save = self.save(guid)
        how(save["gameplay"])
        (self.data / f"state/characters/{guid}.json").write_text(json.dumps(save, indent=2), "utf-8")

    # What a player's game sends.
    @staticmethod
    def befriend(name: str) -> bytes:
        return struct.pack("<HH", 26, 14) + text(name)

    @staticmethod
    def say_yes(friend: int, first: str, last: str) -> bytes:
        return struct.pack("<HHQIiii", 26, 17, friend, 0, 0, 0, 0) + text(first) + text(last)

    @staticmethod
    def enter(house: int) -> bytes:
        return struct.pack("<HHQiB", 127, 19, house, 0, 0)

    @staticmethod
    def put(item: int, x: float, y: float, z: float) -> list:
        """The bag's row `item` is asked for, and stood there."""
        return [struct.pack("<HHIiiB", 127, 1, item, -1, -1, 0), "wait 200",
                struct.pack("<HHI4f4ff", 127, 2, item, x, y, z, 1, 0, 0, 0, 0, 1), "wait 200"]


ASK_HOUSES, EDIT, BUILT = struct.pack("<HH", 127, 23), struct.pack("<HHB", 127, 6, 1), struct.pack("<HHB", 127, 6, 0)
BLOCK, SOIL, SEED = 32647, 911400, 38715
# "Eight berries", which both versions have.
ORDINARY = 3070012
# `housing_service::fixture_actor_guid`; a battle of the new version.
ACTOR, BATTLE = 1 << 55, 14141


def furnish(realm: Realm, guid: int, item: int, where: dict[int, list]) -> None:
    """Goes into each of the player's lots and puts the item there."""
    realm.play(guid, ASK_HOUSES, "wait 300")
    for lot in realm.game(guid)["housing"]["lots"]:
        rows = [row["id"] for row in realm.game(guid)["inventory"]["items"] if row["definition_id"] == item]
        places = where.get(lot["property_id"])
        if places and rows:
            steps = [step for place in places for step in realm.put(rows[0], *place)]
            realm.did("furniture stands", realm.play(guid, realm.enter(lot["lot_guid"]), "wait 1500", EDIT, "wait 200", *steps, BUILT, "wait 200"))


def together(*work) -> None:
    """Different players at the same time."""
    with concurrent.futures.ThreadPoolExecutor(8) as pool:
        for done in [pool.submit(one) for one in work]:
            done.result()


def more_accounts(realm: Realm, first: int, count: int) -> None:
    """Planted: accounts with one character each, as `osfr-swarm` makes them, in the way this world's file is written."""
    made = json.loads((realm.at / "accounts.json").read_text("utf-8"))["store"]
    path = realm.data / "state/identity.accounts.json"
    before = path.read_text("utf-8")
    book = json.loads(before)
    store = book["store"]
    for n in range(first, first + count):
        guid, number = str(FIRST + n), store["next_account_id"]
        store["accounts"][str(number)] = {**made["accounts"][str(n + 1)], "id": number}
        store["characters"][guid] = {**made["characters"][guid], "owner_account_id": number}
        for part in ("roles", "public_keys"):
            if str(n + 1) in made[part]:
                store[part][str(number)] = made[part][str(n + 1)]
        store["next_account_id"], store["next_character_guid"] = number + 1, FIRST + 1 + n
    path.write_text(json.dumps(book, **({"indent": 2} if before.startswith("{\n") else {"separators": (",", ":")})), "utf-8")


def make(realm: Realm) -> None:
    """The host's folder, as the old version's setup leaves it."""
    rush.tables(realm.data / "client/Resources")
    for name, content in (("client/locale/en_us_data.dat", b"1\tucdt\tBriarwood\n"), ("keys/client-login-key.bin", bytes(16))):
        (realm.data / name).parent.mkdir(exist_ok=True)
        (realm.data / name).write_bytes(content)
    realm.port, login, accounts, realm.second, *_ = Hosted.ports()
    realm.turn = "1-old"
    code, said = realm.host("setup", "--yes", "--name", "Test Realm", "--private", "--cheats", "on", "--game-port", realm.port, "--login-port",
                            login, "--account-port", accounts, "--content", realm.old / "content")
    if code:
        raise SystemExit(f"setup: {said}")
    # No bot can draw a character, so the accounts are planted.
    (realm.at / "plan.json").write_text(json.dumps([{"at": scale.SANCTUARY, "radius": 8}] * (PLAYERS + LATER)))
    subprocess.run([str(realm.new / "bin/osfr-swarm"), "--count", str(PLAYERS + LATER), "--plan", str(realm.at / "plan.json"), "--make-store",
                    str(realm.at / "accounts.json"), "--keys", "yes"], check=True, stdout=subprocess.DEVNULL)
    more_accounts(realm, 0, PLAYERS)


def first_turn(realm: Realm) -> None:
    """A world made and played by the old version."""
    make(realm)
    if not realm.begin("1-old", realm.old):
        raise SystemExit("the old version does not start on its own world")
    realm.host("admin", "add", realm.name(ADA))
    everybody(realm, ALL[:PLAYERS], "everybody gets in")
    for guid in ALL[:PLAYERS]:
        realm.did("coins", realm.ask(f"/players/{guid}/coins", {"op": "give", "amount": guid}))
    realm.did("furniture", realm.ask(f"/players/{HOME}/inventory/add", {"item_id": BLOCK, "count": 6}))
    for op, quest in (("grant", ORDINARY), ("grant", 3000361), ("complete", 3000302)):
        realm.did(f"quest {op}", realm.ask(f"/players/{QUESTS}/quests", {"op": op, "quest_id": quest}))
    for job in (52, 4):
        realm.did("a job", realm.ask(f"/players/{QUESTS}/jobs", {"job_id": job, "op": "learn"}))
    realm.did("its level", realm.ask(f"/players/{QUESTS}/jobs", {"job_id": 1, "level": 7}))
    # A guild needs a founder with a job of level 15.
    realm.did("the founder's level", realm.ask(f"/players/{GUILD}/jobs", {"job_id": 1, "level": 15}))
    realm.did("mail", realm.ask("/mail", {"to": {"characters": [MAIL]}, "subject": "A gift", "body": "For you",
                                          "attachments": {"items": [{"item_id": BLOCK, "count": 1}], "coins": 25}}))

    def guild() -> None:
        realm.friends(GUILD, MATE)
        realm.play(GUILD, struct.pack("<HH", 129, 1) + text("Way Back Friends") + text("en_US") + text("Way Back Friends"), "wait 300")
        path = realm.data / "state/guilds.json"
        if path.exists():
            number = int(next(iter(json.loads(path.read_text())["store"]["guilds"])))
            both = (lambda: realm.play(MATE, "wait 1500", struct.pack("<HHQ", 129, 8, number), "wait 800"),
                    lambda: realm.play(GUILD, "wait 700", struct.pack("<HHQQ", 129, 3, MATE, number) + text(realm.name(MATE)), "wait 1500"))
            together(*both)

    def pet() -> None:
        # The host's cheats give the pet; the player calls and names it.
        realm.play(PET, "chat realm give 2152", "wait 300")
        realm.play(PET, struct.pack("<HBIB", 53, 4, 1, 1), "wait 300", struct.pack("<HB", 53, 6) + text("Rex"), "wait 300")

    # The bed on the farm is plain furniture: crops came later.
    together(guild, pet, lambda: furnish(realm, HOME, BLOCK, {25: [(100, 0, -30), (103, 0, -30)], 34: [(1380, 0, 750)]}))
    realm.end()
    # Planted: five of the eight berries found.
    realm.change(QUESTS, lambda game: game["npc_quests"]["quests"][str(ORDINARY)].update(counts=[5, 0]))
    realm.begin("1-old-again", realm.old)
    realm.play(QUESTS, "wait 300")
    realm.end()
    realm.first = {guid: seen(realm, guid) for guid in ALL[:PLAYERS]}


def seen(realm: Realm, guid: int) -> dict:
    """What a character has, as its save tells it. The parts that wait are named so."""
    save = realm.save(guid)
    game, pets = save["gameplay"], save.get("pets") or {}
    items = collections.Counter()
    for row in game["inventory"]["items"]:
        items[row["definition_id"]] += row["count"]
    state = realm.data / "state"

    def read(name: str) -> dict:
        path = state / name
        return json.loads(path.read_text("utf-8")) if path.exists() else {}

    quests = game.get("npc_quests") or {}
    extras = game.get("progression_extras") or {}
    counters = extras.get("achievements", {}).get("counters", {})
    refs = read("guilds.json").get("store", {}).get("character_refs", {})
    jobs = game.get("profiles") or {}
    return {
        "coins": game["inventory"]["coins"],
        "items": dict(sorted(items.items())),
        # What was counted for a finished quest shows nowhere, and an older version empties it.
        "quests": {i: [row["status"], [] if row["status"] == "completed" else row["counts"]] for i, row in sorted({**quests.get("quests", {}), **quests.get("aside", {})}.items())},
        "jobs": {"known": sorted(jobs.get("unlocked", [])), "active": jobs.get("active"), "stars": jobs.get("experience", {})},
        "houses": {str(lot["property_id"]): sorted([p["fixture_definition_id"], *p["transform"]["position"]] for p in lot["fixtures"])
                   for lot in (game.get("housing") or {}).get("lots", [])},
        "pets": [[pet["name"], pet["adoption_item_definition_id"]] for pet in pets.get("pets", [])],
        "friends": sorted(read(f"characters/{guid}.social.json").get("profile", {}).get("friends", {})),
        "guild": refs.get(str(guid), {}).get("guild_guid"),
        "mail": [[row["subject"], row.get("attachments")] for row in read(f"mail/{guid}.json").get("messages", [])],
        "notes": sorted(re.sub(r'"seen":\d+|"points":\d+', "", key) for key in counters if key.startswith(("farm:", "team_clears:"))),
        "cards": game.get("earned_cards"),
    }


def lost(before: dict, after: dict) -> dict:
    """What is less or other than before."""
    return {part: [value, after[part]] for part, value in before.items() if value != after[part]}


def place(realm: Realm, guid: int) -> list:
    who = realm.save(guid)["character"]
    return [who["zone_id"], *(round(value, 1) for value in who["position"])]


def leave(realm: Realm, way: float) -> list:
    """Everybody walks to a place of their own in the second world. GUILD and MATE stay there until the server goes; the
    others have left."""
    def walk(guid: int, wait: int) -> list:
        x, y, z = realm.save(guid)["character"]["position"]
        return [step for n in range(1, 6) for step in (f"move {x + way * n / 5 * (1 + guid % 5 / 5)} {y} {z + n / 5}", "wait 400")] + [f"wait {wait}"]

    out = [guid for guid in ALL if guid != BANNED]
    realm.stood = {guid: place(realm, guid) for guid in out}
    together(*(lambda guid=guid: realm.play(guid, "wait 300", *walk(guid, 300)) for guid in out if guid not in (GUILD, MATE)))
    stay = [subprocess.Popen(realm.player(guid, "wait 300", *walk(guid, 60_000)), stdout=subprocess.DEVNULL) for guid in (GUILD, MATE)]
    time.sleep(10)  # A position is saved within five seconds.
    realm.check("two players are in the second world as the server goes", all(one.poll() is None for one in stay)
                and {GUILD, MATE} <= set(json.loads((realm.data / "state/identity.accounts.places-2.json").read_text()).get("characters", [])))
    return stay


def moved(realm: Realm) -> None:
    realm.places = {guid: place(realm, guid) for guid in ALL}
    still = {guid: at for guid, at in realm.stood.items() if at == realm.places[guid]}
    realm.check(f"everybody's save has the place where they left the second world ({realm.turn})", not still, still or realm.places)


def same_places(realm: Realm, what: str) -> None:
    now = {guid: place(realm, guid) for guid in ALL}
    other = {guid: [at, now[guid]] for guid, at in realm.places.items() if at != now[guid]}
    realm.check(what, not other, other or None)


def everybody(realm: Realm, guids: list[int], what: str) -> None:
    """All of them, eight at a time, each with the bot of the version that runs."""
    told: dict[int, str] = {}
    together(*(lambda guid=guid: told.update({guid: realm.play(guid, "wait 300")}) for guid in guids))
    out = {guid: said[:200] for guid, said in sorted(told.items()) if said.startswith("FAILED") or " in world" not in said}
    realm.check(what, not out, out or f"{len(guids)} of {len(guids)}")


def seen_quest(realm: Realm, guid: int, quest: int) -> str | None:
    """As the last save has it."""
    return seen(realm, guid)["quests"].get(str(quest), [None])[0]


def not_as_they_were(realm: Realm) -> list[int]:
    """Of the quests that the old version has switched off."""
    return [quest for quest in realm.running if seen_quest(realm, WOKEN, quest) != "active"] + [
        quest for quest in realm.finished if seen_quest(realm, SLEPT, quest) != "completed"]


def new_things(old: Path, new: Path) -> dict[str, list]:
    """The items and quests that only the new content has, and the quests that the old one has switched off."""
    def items(at: Path) -> set[int]:
        return {row[0] for name in ("item-table", "item-table-supplement") for row in json.loads((at / f"content/{name}.json").read_text())["rows"]}

    def quests(at: Path) -> dict[int, dict]:
        found = {}

        def walk(part) -> None:
            if isinstance(part, dict):
                if "objectives" in part and isinstance(part.get("id"), int):
                    found[part["id"]] = part
                part = list(part.values())
            for one in part if isinstance(part, list) else ():
                walk(one)

        for path in (at / "content/quests").glob("*.json"):
            walk(json.loads(path.read_text("utf-8")))
        return found

    fresh, known = quests(new), quests(old)
    woken = [quest for quest, row in known.items() if row.get("enabled") is False and fresh.get(quest, row).get("enabled") is not False]
    # A quest of an event ends by itself while the event is not on.
    always = [quest for quest in woken if "live_event" not in fresh[quest]]
    return {"items": sorted(items(new) - items(old)), "quests": sorted(set(fresh) - set(known)), "woken": sorted(woken), "always": sorted(always)}


def second_turn(realm: Realm) -> None:
    """The update, as the guide says it, and everything that only the new version has."""
    before = {path.name: path.read_bytes() for path in (realm.data / "state/characters").glob("*.json")}
    config = realm.data / "server.conf"
    realm.turn, realm.now = "2-new", realm.new
    code, said = realm.host("setup", "--yes", "--content", realm.new / "content")
    realm.check("the update is set up", code == 0, None if code == 0 else said[-400:])
    copies = sorted((realm.data / "backups").glob("freerealms-from-*"))
    whole = len(copies) == 1 and all((copies[0] / "state/characters" / name).read_bytes() == was for name, was in before.items())
    realm.check("there is one whole copy of the old world", whole, [copy.name for copy in copies])
    # The terms: nobody else can reach this world, so for this step alone it says "friends", and does not start.
    usual = config.read_text("utf-8")
    config.write_text(re.sub(r"(?m)^access = .*", "access = friends", re.sub(r"(?m)^address = .*", "address = 100.64.0.1", usual)))
    ready = realm.begin("2-new-terms", realm.new)
    realm.check("for friends it waits for the terms", not ready and "Operator terms not accepted" in realm.said())
    realm.end()
    code, _ = realm.host("terms", "accept")
    realm.check("a throwaway world's terms are accepted", code == 0 and (realm.data / "operator-terms.txt").exists())
    config.write_text(re.sub(r"(?m)^duels = .*", "duels = even", usual))
    more_accounts(realm, PLAYERS, LATER)
    realm.more_worlds()
    fresh = new_things(realm.old, realm.new)
    ready = realm.begin("2-new", realm.new)
    realm.check("the new version starts", ready)
    if not ready:
        raise SystemExit(realm.said()[-1500:])
    everybody(realm, ALL, "everybody gets into the new version, the new characters too")
    odd = {item: answer["why"] for item in fresh["items"]
           if "refused" in (answer := realm.ask(f"/players/{THINGS}/inventory/add", {"item_id": item, "count": 2}))}
    realm.notes["new items that the admin service did not give"] = odd
    half = len(fresh["quests"]) // 2
    refused = collections.Counter()
    for n, quest in enumerate(fresh["quests"]):
        guid, op = (TALES, "grant") if n < half else (DONE, "complete")
        answer = realm.ask(f"/players/{guid}/quests", {"op": op, "quest_id": quest})
        if "refused" in answer:
            refused[f"{op}: {answer['why'][:90]}"] += 1
    realm.notes["new quests that the admin service did not give"] = dict(refused)
    # Quests that the old version has switched off: all running for one player, beside an ordinary one, and all finished for another,
    # since finishing a quest finishes those before it too.
    realm.running, realm.finished = fresh["always"], fresh["woken"]
    for quest in (ORDINARY, *realm.running):
        realm.did(f"quest {quest}", realm.ask(f"/players/{WOKEN}/quests", {"op": "grant", "quest_id": quest}))
    for quest in realm.finished:
        if seen_quest(realm, SLEPT, quest) != "completed":
            realm.did(f"quest {quest}", realm.ask(f"/players/{SLEPT}/quests", {"op": "complete", "quest_id": quest}))
    for job, more in ((121, {"op": "learn", "active": True}), (121, {"level": 4})):
        realm.did("Pet Trainer", realm.ask(f"/players/{TRAINER}/jobs", {"job_id": job, **more}))
    realm.did("furniture and seeds", realm.ask(f"/players/{HOME}/inventory/add", {"item_id": SOIL, "count": 4}))
    realm.did("furniture and seeds", realm.ask(f"/players/{HOME}/inventory/add", {"item_id": SEED, "count": 4}))
    realm.did("mail", realm.ask("/mail", {"to": {"characters": [MAIL]}, "subject": "Seeds", "body": "New", "attachments": {
        "items": [{"item_id": SEED, "count": 3}], "coins": 0}}))

    def farm() -> None:
        furnish(realm, HOME, SOIL, {34: [(1384, 0, 750), (1388, 0, 750)]})
        lot = next(lot for lot in realm.game(HOME)["housing"]["lots"] if lot["property_id"] == 34)
        beds = [piece["fixture_guid"] for piece in lot["fixtures"] if piece["fixture_definition_id"] == 10226]
        steps = [step for bed in beds[:1] for step in (
            struct.pack("<HHiQ", 188, 2, SEED, bed), "wait 300", struct.pack("<HHQB", 26, 8, bed | ACTOR, 0), "wait 300")]
        realm.play(HOME, realm.enter(lot["lot_guid"]), "wait 1500", *steps)
        farms = seen(realm, HOME)["notes"]
        realm.check("a bed is planted and watered", bool(farms) and '"watered":true' in farms[0], farms)

    def pet() -> None:
        realm.play(TRAINER, "chat realm give 910310", "wait 300")
        realm.play(TRAINER, struct.pack("<HBIB", 53, 4, 1, 1), "wait 300")

    def board() -> None:
        realm.play(ADA, f"chat realm battle {BATTLE}", "wait 1500", "chat realm win", "wait 800")

    together(farm, pet, board)
    code, said = realm.host("ban", realm.name(BANNED))
    realm.check("a player is banned", code == 0 and realm.play(BANNED, "wait 100").startswith("FAILED"), None if code == 0 else said[-200:])
    realm.did("coins", realm.ask(f"/players/{NOBODY}/coins", {"op": "give", "amount": 77}))
    realm.end()
    # Planted, as the new version writes them: no fight file uses the team rules, and a bot cannot win a minigame or hold a tournament.
    day = int(time.time()) // 86_400
    note = "team_clears:" + json.dumps({"14141": {"day": day, "count": 1}}, separators=(",", ":"))
    realm.change(GUILD, lambda game: game["progression_extras"]["achievements"]["counters"].update({note: 1}))
    realm.change(MATE, lambda game: game.update(earned_cards={"copies": {"7": 1}, "beaten": [(1 << 31) | 144_001]}))
    (realm.data / "state/card_events.json").write_text(json.dumps({"session": 144_001, "closed": True, "owed": {
        str(PET): [{"session": 144_001, "place": 1, "coins": 500, "pack": 0}]}}))
    realm.check("the new version takes what was planted", realm.begin("2-new-again", realm.new))
    everybody(realm, [guid for guid in ALL if guid != BANNED], "everybody but the banned player gets in")
    if realm.worlds > 1:
        stay = leave(realm, 8)
        # Everything at once, the servers before the one that would start them again.
        rows = subprocess.run(["ps", "-axo", "pid=,ppid="], capture_output=True, text=True).stdout.split("\n")
        servers = [int(row.split()[0]) for row in rows if row.split()[1:] == [str(realm.run.pid)]]
        realm.check("two game servers and a login server are killed", len(servers) == 3 and min(servers) > 1, len(servers))
        os.kill(realm.run.pid, signal.SIGSTOP)
        for pid in servers:
            if pid > 1:
                os.kill(pid, signal.SIGKILL)
        realm.run.kill()
        for one in stay:
            one.kill()
            one.wait()
        moved(realm)
    realm.end()
    shutil.copytree(realm.data, realm.at / "restored")


def restored(realm: Realm) -> None:
    """The other way back, that the new version itself names: the copy from before the update."""
    usual, realm.data = realm.data, realm.at / "restored"
    try:
        realm.turn, realm.now, realm.copy = "3-restored", realm.old, 1
        copy = next(iter(sorted((realm.data / "backups").glob("freerealms-from-*"))))
        code, said = realm.host("restore", copy, "--yes")
        realm.check("the old version restores the copy, with server.conf as the new version left it", code == 0, said.strip()[-500:])
        code, said = realm.host("setup", "--yes", "--content", realm.old / "content")
        realm.check("and is set up without a line deleted", code == 0, None if code == 0 else said.strip()[-300:])
        ready = realm.begin("3-restored", realm.old)
        realm.check("and starts", ready, None if ready else realm.said()[-400:])
        if ready:
            everybody(realm, ALL[:PLAYERS], "everybody from before the update gets in, with the ban undone too")
            realm.end()
            out = {guid: gone for guid in ALL[:PLAYERS] if (gone := lost(realm.first[guid], seen(realm, guid)))}
            realm.check("they have what they had before the update", not out, out or None)
    finally:
        realm.end()
        realm.data = usual


def third_turn(realm: Realm) -> None:
    """Back, as the release notes say it. Every try before the last one is a host who follows them word by word."""
    config = realm.data / "server.conf"
    realm.before = {guid: seen(realm, guid) for guid in ALL}
    out = not_as_they_were(realm)
    realm.check("quests that the old version has switched off are running for one player and finished for another", bool(realm.running) and not out,
                out or f"{len(realm.running)} running, {len(realm.finished)} finished")
    realm.accounts = json.loads((realm.data / "state/identity.accounts.json").read_text("utf-8"))["store"]
    realm.turn, realm.now, realm.copy = "3-old", realm.old, 1

    def tries(why: str) -> bool:
        code, said = realm.host("setup", "--yes", "--content", realm.old / "content")
        realm.notes[f"the old version with {why}"] = "is set up" if code == 0 else said.strip().splitlines()[-1][:220]
        return code == 0

    def without(names) -> None:
        config.write_text("".join(line for line in config.read_text("utf-8").splitlines(True) if line.split("=")[0].strip() not in names))

    keys = {line.split("=")[0].strip() for line in config.read_text("utf-8").splitlines() if "=" in line and not line.startswith("#")}
    tries("server.conf as it is")
    without(NOTES_SAY)
    good = tries(f"the lines {', '.join(NOTES_SAY)} deleted")
    realm.check("the release notes name every line that has to go", good == (realm.worlds == 1))
    for _ in range(9):  # What is missing in the notes, one after the other.
        refusal = realm.host("config")[1] if not good else ""
        found = re.search(r"line (\d+) is not a setting", refusal + str(realm.host("status")[1]))
        if good or not found:
            break
        name = config.read_text("utf-8").splitlines()[int(found[1]) - 1].split("=")[0].strip()
        realm.notes.setdefault("lines that the notes forget", []).append(name)
        without((name,))
        good = tries(f"{name} deleted too")
    if realm.worlds > 1:
        realm.check("with several worlds these two lines more", realm.notes.get("lines that the notes forget") == ["worlds", "worlds_port"])
    left = {line.split("=")[0].strip() for line in config.read_text("utf-8").splitlines() if "=" in line and not line.startswith("#")}
    realm.notes["settings that only the new version writes"] = sorted(keys - left)
    ready = good and realm.begin("3-old", realm.old)
    realm.check("the old version starts on the world again", ready, None if ready else realm.said()[-600:])
    if not ready:
        return
    everybody(realm, [guid for guid in ALL if guid != BANNED], "every character gets into the old version")
    if realm.worlds > 1:
        same_places(realm, "and stands there where they left the second world")
    realm.check("the banned player stays out", realm.play(BANNED, "wait 100").startswith("FAILED"))
    # Whoever plays there earns something, and it has to be there in the new version.
    for guid in ALL:
        if guid != BANNED:
            realm.did("coins", realm.ask(f"/players/{guid}/coins", {"op": "give", "amount": 5}))
    # The farm with the planted bed is changed there too.
    furnish(realm, HOME, BLOCK, {34: [(1392, 0, 750)]})
    shown = {guid: {part or "player": realm.ask(f"/players/{guid}{part and '/' + part}") for part in ("", "inventory", "quests", "jobs")} for guid in ALL}
    (realm.at / "shown-by-the-old-version.json").write_text(json.dumps(shown, indent=1))
    realm.end()
    after = {guid: seen(realm, guid) for guid in ALL}
    farm = realm.before[HOME]["houses"]["34"]
    realm.check("a block is put on the farm there", len(after[HOME]["houses"]["34"]) == len(farm) + 1, after[HOME]["houses"]["34"])
    realm.before[HOME]["houses"]["34"], realm.before[HOME]["items"] = after[HOME]["houses"]["34"], after[HOME]["items"]
    realm.check("the farm's other pieces stay", all(piece in after[HOME]["houses"]["34"] for piece in farm))
    # What was running of the quests that it has switched off is dropped, and only that.
    then, now = realm.before[WOKEN]["quests"], after[WOKEN]["quests"]
    running = {str(quest) for quest in realm.running}
    realm.dropped = sorted(quest for quest in running if now.get(quest, [None])[0] != "active")
    realm.check("the old version drops the running ones that it has switched off", set(realm.dropped) == running, {
        "kept": sorted(running - set(realm.dropped)), "are now": dict(collections.Counter(now.get(quest, ["not there"])[0] for quest in running))})
    for quest in realm.dropped:
        then.pop(quest, None)
        if quest in now:
            then[quest] = now[quest]
    differences(realm, realm.before, after, "the old version keeps in the saves")


def differences(realm: Realm, before: dict, after: dict, what: str, coins: int = 5) -> None:
    out = {}
    for guid in ALL:
        want = {**before[guid], "coins": before[guid]["coins"] + (coins if guid != BANNED else 0)}
        if gone := lost(want, after[guid]):
            out[guid] = gone
    realm.check(f"{what}: everything", not out, out or None)


def fourth_turn(realm: Realm) -> None:
    """Forward again."""
    old_book = (realm.data / "state/identity.accounts.json").read_text("utf-8")
    realm.turn, realm.now = "4-new", realm.new
    code, said = realm.host("setup", "--yes", "--content", realm.new / "content")
    realm.check("the second update is set up", code == 0, None if code == 0 else said[-400:])
    realm.notes["copies of the world"] = [path.name for path in sorted((realm.data / "backups").glob("freerealms-from-*"))]
    realm.check("the old version kept every account", {k: len(v) for k, v in json.loads(old_book)["store"].items() if isinstance(v, dict)}
                == {k: len(v) for k, v in realm.accounts.items() if isinstance(v, dict)})
    realm.more_worlds()
    ready = realm.begin("4-new", realm.new)
    realm.check("the new version starts again", ready, None if ready else realm.said()[-600:])
    if ready:
        everybody(realm, [guid for guid in ALL if guid != BANNED], "every character gets into the new version again")
        realm.check("the banned player still stays out", realm.play(BANNED, "wait 100").startswith("FAILED"))
        realm.end()
        differences(realm, realm.before, {guid: seen(realm, guid) for guid in ALL}, "in the new version again")
        if not realm.begin("4-new-again", realm.new):
            return realm.check("the new version starts once more", False, realm.said()[-600:])
        for quest in realm.dropped:
            realm.did(f"quest {quest} again", realm.ask(f"/players/{WOKEN}/quests", {"op": "grant", "quest_id": int(quest)}))
        realm.play(WOKEN, "wait 300")
        realm.end()
        out = not_as_they_were(realm)
        realm.check("the dropped quests can be started again, and the finished ones stay finished", not out, out or None)


def fifth_turn(realm: Realm) -> None:
    """Back to one world, in the new version."""
    realm.begin("5-new", realm.new)
    for guid in ALL:
        realm.did("coins", realm.ask(f"/players/{guid}/coins", {"op": "give", "amount": 3}))
    pieces = len(seen(realm, HOME)["houses"]["34"])
    furnish(realm, HOME, BLOCK, {34: [(1396, 0, 750)]})
    realm.check("a block is put on the farm in the second world", len(seen(realm, HOME)["houses"]["34"]) == pieces + 1)
    stay = leave(realm, -6)
    realm.check("the server stops with players in both worlds", realm.end() == 0)
    for one in stay:
        one.kill()
        one.wait()
    moved(realm)
    before = {guid: seen(realm, guid) for guid in ALL}
    code, said = realm.host("setup", "--yes", "--worlds", 1)
    left = [line for line in (realm.data / "server.conf").read_text("utf-8").splitlines() if line.startswith("worlds")]
    realm.check("one world again: the two lines are gone", code == 0 and not left, left or said[-200:])
    realm.copy = 1
    ready = realm.begin("5-one", realm.new)
    realm.check("the server starts with one world", ready, None if ready else realm.said()[-600:])
    if ready:
        everybody(realm, [guid for guid in ALL if guid != BANNED], "everybody gets into the one world")
        realm.check("the banned player stays out there", realm.play(BANNED, "wait 100").startswith("FAILED"))
        realm.end()
        differences(realm, before, {guid: seen(realm, guid) for guid in ALL}, "with one world again", 0)
        same_places(realm, "with one world again: everybody stands where they left the second world")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    for name in ("--old", "--new", "--out"):
        parser.add_argument(name, type=Path, required=True)
    parser.add_argument("--worlds", type=int, choices=(1, 2), default=1)
    args = parser.parse_args()
    realm = Realm(args.out.resolve(), args.old.resolve(), args.new.resolve())
    realm.worlds = args.worlds
    try:
        for turn in (first_turn, second_turn, restored, third_turn, fourth_turn) + ((fifth_turn,) if args.worlds > 1 else ()):
            print(f"-- {turn.__doc__}")
            turn(realm)
            realm.end()
    finally:
        realm.end()
        print(json.dumps(realm.notes, indent=1))
        (realm.at / "report.json").write_text(json.dumps({"checks": realm.checks, "notes": realm.notes}, indent=1))
    bad = sum(not good for _, good, _ in realm.checks)
    print(f"{len(realm.checks) - bad} of {len(realm.checks)}")
    return bad > 0


if __name__ == "__main__":
    raise SystemExit(main())
