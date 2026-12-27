"""Two game servers on one world: nobody plays twice, a killed one loses nothing, a full one sends players to the other.

    python3 scripts/stress/copies.py --bin FOLDER --out NEW_FOLDER [--alone OLDER_FOLDER]

About three minutes, on this computer only. Two worlds side by side, each with simulated players (`osfr-swarm`):
  - doors: the login server and two game servers with ten places each. Players come in as with a launcher; one of them
    has friends in a world where nobody else would be sent any more; one too many is refused.
  - locks: two game servers without a login server. Characters of the first are tried in the second; the first is
    killed in the middle of a trade and its characters go to the second at once; the killed one starts again.
  - hangs: `freerealms-server` with two worlds. The first is paused, not killed, until `freerealms-server` ends it. Its
    characters stay out of the second until then, and get in afterwards.
  - waits, crashes: the second world hangs with the lock for gifts. It is ended, and not the first one, which only waits.
  - loops: the second world crashes again and again, and the first one once meanwhile.
  - damaged: the note of a claim cannot be read.   - invited: the list of invited names changes, and the login server fails.
  - stops: one world that hangs, and how long Ctrl+C takes then.
  - meets: who sees and hears whom, and a club.   - writes: a letter, what only the first world may change, files both write.
  - tables: card tournaments and the boards.   - falls: the first world crashes, then both start again.
    None from "hangs" on is for Windows. These four come after the others, so that no more than sixteen game servers run at once.
At the end a game server without copies takes over the same world, `--alone` too: one of an older version, whose folder has
`bin/osfr-gateway` and that version's own `content/`, as for `way_back.py`.
SPDX-License-Identifier: AGPL-3.0-or-later
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import signal
import re
import shutil
import socket
import struct
import subprocess
import sys
import threading
import time
import urllib.error
import urllib.request
from pathlib import Path

import kill
import rush
import scale

PLACES = 10


def text(words: str) -> bytes:
    return struct.pack("<I", len(words)) + words.encode()


class World:
    def __init__(self, tools: Path, folder: Path, rows: list[dict]):
        self.tools, self.at, self.rows = tools, folder, rows
        self.programs: list[subprocess.Popen] = []
        self.checks: list[tuple[str, bool, object]] = []
        folder.mkdir(parents=True)
        self.content = scale.release_content(folder / "content")
        (folder / "plan.json").write_text(json.dumps(rows), "utf-8")
        for name, size in (("key", 32), ("login-key", 16), ("server.id", 32)):
            (folder / name).write_bytes(os.urandom(size))
        # As `osfr_tools::playing::ticket_key` does it.
        (folder / "key-2").write_bytes(hashlib.sha256(b"copy" + struct.pack("<I", 2) + (folder / "key").read_bytes()).digest())
        self.accounts = folder / "identity.accounts.json"
        self.characters = folder / "state/characters"
        subprocess.run([str(tools / "osfr-swarm"), "--count", str(len(rows)), "--plan", str(folder / "plan.json"), "--make-store",
                        str(self.accounts), "--keys", "yes", "--content", str(self.content), "--saves", str(self.characters)],
                       check=True, stdout=subprocess.DEVNULL)

    def check(self, what: str, good: bool, seen: object = None) -> None:
        self.checks.append((what, bool(good), seen))
        print(("ok    " if good else "WRONG ") + f"{self.at.name}: {what}" + (f": {json.dumps(seen)}" if seen is not None else ""), flush=True)

    def start(self, name: str, *options: object, event: str = "listening", log: str = "", tool: Path | None = None):
        path = self.at / f"{log or name}.log"
        with path.open("w") as file:
            program = subprocess.Popen([str(tool or self.tools / name), *map(str, options), "--stop-with-stdin"], stdin=subprocess.PIPE,
                                       stdout=file, stderr=file)
        self.programs.append(program)
        for _ in range(600):
            for row in self.events(path):
                if row.get("event") == event:
                    return program, row["address"]
            if program.poll() is not None:
                return program, None
            time.sleep(0.05)
        raise SystemExit(f"{name} did not start in time, see {path}")

    @staticmethod
    def events(path: Path) -> list[dict]:
        rows = []
        for line in path.read_text("utf-8", "replace").splitlines():
            try:
                rows.append(json.loads(line))
            except ValueError:
                pass
        return [row for row in rows if isinstance(row, dict)]

    def gateway(self, copy: int | None, places: int, log: str, tool: Path | None = None):
        return self.start("osfr-gateway", "127.0.0.1:0", "--state", self.at / "state/character.json", "--account-store", self.accounts,
                          "--content", self.content, "--handoff-key-file", self.at / "key", "--max-sessions", places,
                          *(["--copy", copy] if copy else []), log=log, tool=tool)

    def swarm(self, first: int, count: int, gateway: str, seconds: float, *more: object, copy: int = 1) -> subprocess.Popen:
        return subprocess.Popen([str(self.tools / "osfr-swarm"), "--count", str(count), "--first", str(first), "--plan",
                                 str(self.at / "plan.json"), "--gateway", gateway, "--account-store", str(self.accounts),
                                 "--handoff-key-file", str(self.at / ("key" if copy == 1 else f"key-{copy}")), "--seconds", str(seconds),
                                 "--join-per-second", "20", *map(str, more)], stdout=subprocess.PIPE, text=True)

    @staticmethod
    def result(swarm: subprocess.Popen) -> dict:
        return json.loads(swarm.communicate(timeout=120)[0].splitlines()[-1])

    def playing(self, copy: int) -> set[int]:
        path = self.accounts.with_name("identity.accounts." + ("places.json" if copy == 1 else f"places-{copy}.json"))
        for _ in range(20):
            try:
                return set(json.loads(path.read_text("utf-8")).get("characters", []))
            except (OSError, ValueError):
                time.sleep(0.05)
        return set()

    def wait_for(self, what, seconds: float = 40) -> bool:
        until = time.time() + seconds
        while time.time() < until:
            if what():
                return True
            time.sleep(0.1)
        return False

    def close(self) -> None:
        for program in reversed(self.programs):
            if program.poll() is None:
                program.stdin.close()
                program.wait(timeout=60)


def standing(count: int) -> list[dict]:
    return [{"at": scale.SANCTUARY, "radius": 8} for _ in range(count)]


def doors(tools: Path, folder: Path) -> list:
    world = World(tools, folder, standing(2 * PLACES + 1))
    swarms = []
    try:
        rush.tables(folder / "resources")
        _, one = world.gateway(1, PLACES, "one")
        _, two = world.gateway(2, PLACES, "two")
        login = world.start("osfr-login", "--bind", "127.0.0.1:0", "--auth-bind", "127.0.0.1:0", "--gateway", one, "--copy-port",
                            two.rsplit(":", 1)[1], "--resources", folder / "resources", "--state", folder / "state/character.json",
                            "--identity", folder / "identity.json", "--account-store", world.accounts, "--key-file",
                            folder / "login-key", "--handoff-key-file", folder / "key", "--server-id-file", folder / "server.id",
                            event="auth_listening")[1]
        native = next(row["address"] for row in world.events(folder / "osfr-login.log") if row.get("event") == "listening")
        front = ("--broker", login, "--login", native, "--login-key", folder / "login-key", "--hurry", 10)

        def come(first: int, count: int, *more: object) -> subprocess.Popen:
            swarms.append(world.swarm(first, count, one, 300, *front, *more))
            return swarms[-1]

        def inside() -> int:
            return len(world.playing(1)) + len(world.playing(2))

        come(0, 8)
        world.wait_for(lambda: inside() == 8)
        sizes = [len(world.playing(copy)) for copy in (1, 2)]
        world.check("the first world fills to seven of ten, the next player goes to the second", sizes == [7, 1], sizes)
        friend = min(world.playing(1), default=1001)
        name = json.loads(world.accounts.read_text("utf-8"))["store"]["characters"][str(friend)]["identity"]
        (world.characters / "1009.social.json").write_text(json.dumps({"schema_version": 1, "profile": {
            "account_id": 9, "character_guid": 1009, "name": {"first": "Botiaaa", "last": "Test"},
            "friends": {str(friend): {"first": name["first_name"], "last": name["last_name"]}}, "ignored": {}}}), "utf-8")
        come(8, 1)
        world.wait_for(lambda: inside() == 9)
        world.check("somebody with a friend in the first world goes there", 1009 in world.playing(1))
        come(9, 2 * PLACES - 9)
        world.wait_for(lambda: inside() == 2 * PLACES)
        sizes = [len(world.playing(copy)) for copy in (1, 2)]
        world.check("both worlds are full, and nobody is in both", sizes == [PLACES, PLACES] and not world.playing(1) & world.playing(2), sizes)
        late = world.result(world.swarm(2 * PLACES, 1, one, 0.1, *front, "--give-up", 4))
        world.check("one more is refused", late["in_at_end"] == 0, late["refused"])
    finally:
        for swarm in swarms:
            swarm.kill()
            swarm.wait()
        world.close()
    return world.checks


def send(pid: int, what: int) -> None:
    """0 is "not found", and to the system it means this script and whoever started it."""
    if pid <= 1:
        raise RuntimeError("the program to stop does not run")
    os.kill(pid, what)


def locks(tools: Path, folder: Path, older: Path | None) -> list:
    pairs = kill.plan(8)[:4]
    world = World(tools, folder, pairs * 3)
    swarms = []

    def pair_coins() -> list[int]:
        saves = kill.saves(folder)
        return [kill.coins(saves[guid]) + kill.coins(saves[guid + 1]) for guid in range(1001, 1013, 2)]

    try:
        before = pair_coins()
        first, one = world.gateway(1, 40, "one")
        second, two = world.gateway(2, 40, "two")
        third, address = world.gateway(2, 40, "two-again")
        world.check("no second server with the same number", address is None and third.poll() != 0)
        alone, address = world.gateway(None, 40, "alone-meanwhile")
        world.check("a server without copies stays out meanwhile", address is None and alone.poll() != 0)
        swarms += [world.swarm(0, 8, one, 300), world.swarm(8, 4, two, 30, "--diary", folder / "second.json", copy=2)]
        world.wait_for(lambda: len(world.playing(1)) == 8 and len(world.playing(2)) == 4)
        twice = world.result(world.swarm(0, 8, two, 0.1, "--patience", 4, copy=2))
        world.check("nobody who plays in the first world gets into the second", twice["in_at_end"] == 0 and len(world.playing(1)) == 8,
                    twice["refused"])
        # `trade-SESSION-ONE-OTHER`. The second world's own players trade too, and it finishes those by itself.
        mine = lambda: [name for name in os.listdir(world.characters) if name.endswith(".trade-journal") and int(name.split(".")[0].split("-")[-1]) < 1009]
        until, journal = time.time() + 15, False
        while time.time() < until and not journal:
            journal = bool(mine())
        send(first.pid, signal.SIGKILL)
        first.wait()
        left = len(mine())
        swarms[0].kill()
        began = time.time()
        moved = world.swarm(0, 8, two, 0.1, copy=2)
        theirs = set(range(1001, 1009))
        world.wait_for(lambda: theirs <= world.playing(2), 15)
        world.check("the killed world's players are in the other", theirs <= world.playing(2), {
            "after_s": round(time.time() - began, 1), "killed_in_a_trade": journal})
        done = sum(row.get("event") == "trade_journal_recovered" for row in world.events(folder / "two.log"))
        world.check("which has finished the trades that were left", done == left, {"left": left, "finished": done})
        moved = world.result(moved)
        world.check("and stay there", moved["in_at_end"] == 8, [moved["refused"], moved["lost"]])
        _, one = world.gateway(1, 40, "one-again")
        world.check("the killed server starts again beside the other", one is not None)
        others = world.result(swarms[1])
        world.check("the players of the second world noticed nothing", others["in_at_end"] == 4 and not others["lost"], others["lost"])
        # What the server told them of their coins, after a trade.
        told = [row["coins"] for row in json.loads((folder / "second.json").read_text("utf-8"))]
        world.check("and traded with each other", len(told) == 4 and any(coins not in (None, kill.COINS) for coins in told), told)
    finally:
        for swarm in swarms:
            swarm.kill()
            swarm.wait()
        world.close()
    clean = [program.returncode for program in (second, world.programs[-1])]
    world.check("both stop cleanly", clean == [0, 0], clean)
    world.check("no trade is half done and no coin is lost", pair_coins() == before and not list(world.characters.glob("*.trade-journal")),
                {"before": before, "after": pair_coins()})
    for name, tool in (("alone", None), ("older", older)):
        if name == "alone" or tool:
            world.programs.clear()
            if tool:  # It does not know what is new in the content.
                world.content, tool = tool / "content", tool / "bin/osfr-gateway"
            program, address = world.gateway(None, 40, name, tool)
            seen = world.result(world.swarm(0, 12, address, 0.1)) if address else {"in_at_end": 0, "refused": "no start"}
            world.close()
            world.check(f"a server without copies takes the world over ({name})", seen["in_at_end"] == 12 and program.returncode == 0,
                        seen["refused"])
    return world.checks


class Hosted(World):
    """`freerealms-server` with one or two worlds, as a host runs it."""

    def __init__(self, tools: Path, folder: Path, players: int, *setup: object, worlds: int = 2):
        super().__init__(tools, folder, standing(players))
        self.data, self.log, self.swarms = folder / "host", folder / "run.log", []
        self.data.mkdir()
        (folder / "state").rename(self.data / "state")
        self.accounts = self.accounts.rename(self.data / "state/identity.accounts.json")
        self.characters = self.data / "state/characters"
        rush.tables(self.data / "client/Resources")
        for name, content in (("client/locale/en_us_data.dat", b"1\tucdt\tBriarwood\n"), ("keys/client-login-key.bin", bytes(16))):
            (self.data / name).parent.mkdir(exist_ok=True)
            (self.data / name).write_bytes(content)
        game, login, accounts, further, cards, _ = self.ports()
        # Its own card game too, beside other servers on this computer.
        rules = json.loads((self.content / "card_game.json").read_text("utf-8"))
        rules["launch"]["port"] = self.cards = cards
        (self.content / "card_game.json").write_text(json.dumps(rules), "utf-8")
        made = self.host("setup", "--yes", "--name", "Test Realm", "--private", "--game-port", game, "--login-port", login,
                         "--account-port", accounts, "--content", self.content, *setup)
        if made.returncode:
            raise SystemExit(f"setup: {made.stdout}{made.stderr}")
        if worlds > 1:
            with (self.data / "server.conf").open("a", encoding="utf-8") as settings:
                settings.write(f"\nworlds = {worlds}\nworlds_port = {further}\n")
        self.one, self.two = f"127.0.0.1:{game}", f"127.0.0.1:{further}"
        self.begin()

    taken, one_at_a_time = 0, threading.Lock()

    @classmethod
    def ports(cls) -> list[int]:
        """Six in a row, below those that systems hand out, and never the same for two parts."""
        with cls.one_at_a_time:
            while cls.taken < 1_000:
                first = 23_000 + (os.getpid() % 100 * 50 + 6 * cls.taken) % 6_000
                cls.taken += 1
                try:
                    for port in range(first, first + 6):
                        for kind in (socket.SOCK_DGRAM, socket.SOCK_STREAM):
                            with socket.socket(socket.AF_INET, kind) as probe:
                                probe.bind(("127.0.0.1", port))
                    return list(range(first, first + 6))
                except OSError:
                    continue
        raise SystemExit("no free ports")

    def command(self, *words: object) -> list[str]:
        return [str(self.tools / "freerealms-server"), *map(str, words), "--data", str(self.data), "--allow-root"]

    def host(self, *words: object) -> subprocess.CompletedProcess:
        return subprocess.run(self.command(*words), capture_output=True, text=True)

    def begin(self) -> None:
        """`freerealms-server run`, until every world is ready."""
        with self.log.open("w") as file:
            self.run = subprocess.Popen(self.command("run"), stdin=subprocess.DEVNULL, stdout=file, stderr=file)
        if not self.wait_for(lambda: self.said("  Ready ") or self.run.poll() is not None, 60) or self.run.poll() is not None:
            self.end()
            raise SystemExit(f"freerealms-server did not start, see {self.log}")
        # Every run makes a new one.
        key = (self.data / "keys/handoff.key").read_bytes()
        (self.at / "key").write_bytes(key)
        (self.at / "key-2").write_bytes(hashlib.sha256(b"copy" + struct.pack("<I", 2) + key).digest())

    def ask(self, path: str, body: object = None) -> object:
        """The admin service, as the panel uses it."""
        key = json.loads((self.data / "run/session.json").read_text())
        head = {"Authorization": f"Bearer {key['token']}", "X-CSRF-Token": key["csrf"], "Content-Type": "application/json"}
        data = None if body is None else json.dumps(body).encode()
        try:
            with urllib.request.urlopen(urllib.request.Request(f"http://{key['address']}/admin/api{path}", data, head), timeout=40) as reply:
                return json.loads(reply.read())
        except urllib.error.HTTPError as error:
            return {"refused": error.code, "why": error.read().decode("utf-8", "replace")[:300]}

    def bot(self, guid: int, copy: int, *steps: object) -> subprocess.Popen:
        """One scripted player (`osfr-bot`) in one of the worlds."""
        words = [str(self.tools / "osfr-bot"), "--gateway", self.one if copy == 1 else self.two, "--account-store", str(self.accounts),
                 "--handoff-key-file", str(self.at / ("key" if copy == 1 else f"key-{copy}")), "--guid", str(guid)]
        for step in steps:
            words += ["--cmd", f"raw {step.hex()}" if isinstance(step, bytes) else str(step)]
        return subprocess.Popen(words, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)

    def play(self, *players: tuple) -> list[str]:
        """`bot` for all of them at once; what each saw. One that did not get through its steps begins with FAILED."""
        bots = [self.bot(*player) for player in players]
        out = []
        for player, bot in zip(players, bots):
            said = bot.communicate(timeout=120)[0]
            out.append(said if bot.returncode == 0 else f"FAILED {said[-400:]}")
            with (self.at / "players.log").open("a") as log:
                log.write(f"$ {player}\n{said[-8000:]}\nexit {bot.returncode}\n")
        return out

    def said(self, words: str) -> bool:
        return words in self.log.read_text("utf-8", "replace")

    def pid(self, copy: int) -> int:
        """Its game server now, among the programs that `freerealms-server` has started."""
        rows = subprocess.run(["ps", "-axwwo", "pid=,ppid=,command="], capture_output=True, text=True).stdout.splitlines()
        for row in rows:
            pid, parent, command = row.split(None, 2)
            if int(parent) == self.run.pid and "osfr-gateway" in command and (copy == 1) != (" --copy 2 " in command + " "):
                return int(pid)
        return 0

    def end(self) -> int:
        for swarm in self.swarms:
            swarm.kill()
            swarm.wait()
        if self.run.poll() is None:
            self.host("stop")
        try:
            return self.run.wait(timeout=60)
        except subprocess.TimeoutExpired:
            self.run.kill()
            return self.run.wait()


def hangs(tools: Path, folder: Path) -> list:
    world = Hosted(tools, folder, 6)
    try:
        theirs = set(range(1001, 1005))
        world.swarms += [world.swarm(0, 4, world.one, 300), world.swarm(4, 2, world.two, 85, copy=2)]
        world.check("freerealms-server runs two worlds with players in both",
                    world.wait_for(lambda: world.playing(1) == theirs and len(world.playing(2)) == 2))
        paused, began = world.pid(1), time.time()
        send(paused, signal.SIGSTOP)
        world.swarms[0].kill()
        early = world.result(world.swarm(0, 4, world.two, 0.1, "--patience", 4, copy=2))
        world.check("while the first world hangs, its players stay out of the second", early["in_at_end"] == 0, early["refused"])
        ended = world.wait_for(lambda: world.said("The game server does not answer any more"), 80)
        world.check("freerealms-server ends the world that hangs", ended, {"after_s": round(time.time() - began)})
        moved = world.result(world.swarm(0, 4, world.two, 0.1, copy=2))
        world.check("then its players get into the second", moved["in_at_end"] == 4, [moved["refused"], moved["lost"]])
        others = world.result(world.swarms[1])
        world.check("whose own players noticed nothing", others["in_at_end"] == 2 and not others["lost"], others["lost"])
        world.check("the first world runs again", world.wait_for(lambda: world.pid(1) not in (0, paused) and world.playing(1) == set()))
    finally:
        code = world.end()
    world.check("everything stops cleanly", code == 0, code)
    return world.checks


def waits(tools: Path, folder: Path, crash: bool = False) -> list:
    """The second world hangs with the gift lock. This program holds the lock in its place, until that world is ended."""
    import fcntl
    world = Hosted(tools, folder, 2)
    how = "a first world that crashes meanwhile" if crash else "a first world that only waits for it"
    first, second = world.pid(1), world.pid(2)
    gifts = (world.data / "state.playing/gifts").open("r+b")
    try:
        fcntl.flock(gifts, fcntl.LOCK_EX)
        began = time.time()
        # Whoever comes in needs the lock, so the first world stops here, and before the second one: the hard order.
        world.swarms.append(world.swarm(0, 1, world.one, 1, "--patience", 5))
        said = world.wait_for((world.data / "state.playing/waits-1").exists, 10)
        world.check("the first world says that it waits", said)
        time.sleep(6)
        send(second, signal.SIGSTOP)
        if crash:
            send(first, signal.SIGKILL)
        ended = world.wait_for(lambda: world.pid(2) != second, 100)
        world.check(f"the world that hangs with the gift lock is ended, beside {how}", ended, {"after_s": round(time.time() - began)})
        fcntl.flock(gifts, fcntl.LOCK_UN)  # As the system does it for a program that has ended.
        if crash:
            good = world.wait_for(lambda: world.pid(1) not in (0, first) and world.playing(1) == set(), 30)
            world.check("the first world has started again", good)
        else:
            world.check("the first world was not ended", world.pid(1) == first and not world.said("The game server"))
        # Another one: whoever waited at the lock has been let in by now, though the program that asked is gone.
        came = world.result(world.swarm(1, 1, world.one, 0.1))
        world.check("and lets players in", came["in_at_end"] == 1, came["refused"])
        world.check("the second world runs again", world.wait_for(lambda: world.pid(2) not in (0, second)))
    finally:
        gifts.close()
        code = world.end()
    world.check("everything stops cleanly", code == 0, code)
    return world.checks


def crashes(tools: Path, folder: Path) -> list:
    return waits(tools, folder, crash=True)


def loops(tools: Path, folder: Path) -> list:
    """The second world crashes again and again. The first one, which crashes meanwhile, does not wait for it."""
    world = Hosted(tools, folder, 2)
    try:
        last = 0
        for _ in range(4):  # Its next starts are 1, 2, 4 and 8 seconds later.
            world.wait_for(lambda: world.pid(2) not in (0, last), 20)
            last = world.pid(2)
            send(last, signal.SIGKILL)
        waits = world.wait_for(lambda: world.said("Starting it again in 8 s (4 of 5)"), 5)
        first, began = world.pid(1), time.time()
        send(first, signal.SIGKILL)
        report = world.accounts.with_name("identity.accounts.places.json")  # Taken away after a crash, written when it is ready.
        back = world.wait_for(lambda: world.pid(1) not in (0, first) and report.exists(), 30)
        alone = world.pid(2) == 0
        world.check("a world that crashes starts again while another one still waits for its own start", waits and back and alone,
                    {"after_s": round(time.time() - began, 1), "second": world.pid(2)})
        came = world.result(world.swarm(0, 1, world.one, 0.1))
        world.check("and lets players in", came["in_at_end"] == 1, came["refused"])
        world.check("the other one starts when its time has come", world.wait_for(lambda: world.pid(2) not in (0, last) and world.playing(2) == set()))
    finally:
        code = world.end()
    world.check("everything stops cleanly", code == 0, code)
    return world.checks


def damaged(tools: Path, folder: Path) -> list:
    """The note of a claim that was cut short cannot be read: nobody gets in, and the host reads which file it is."""
    world = Hosted(tools, folder, 2)
    note = world.accounts.with_name("gifts") / "claim-undo.json"
    advice = lambda: world.log.read_text("utf-8").count("move this file to another place")
    try:
        note.parent.mkdir(exist_ok=True)
        note.write_text("{ damaged")
        tries = [world.result(world.swarm(0, 1, world.one, 0.1, "--patience", 4)) for _ in range(2)]
        world.check("with a damaged claim note nobody gets in", not any(one["in_at_end"] for one in tries), [one["refused"] for one in tries])
        world.check("the host reads which file it is and what to do, once for two tries", advice() == 1 and world.said(str(note)), advice())
        world.end()
        world.run = subprocess.Popen(world.command("run"), stdin=subprocess.DEVNULL, stdout=world.log.open("w"), stderr=subprocess.STDOUT)
        world.wait_for(lambda: world.run.poll() is not None, 30)
        world.check("the next start fails and says the same", world.run.poll() not in (None, 0) and advice() >= 1 and world.said(str(note)),
                    world.log.read_text("utf-8")[-500:])
        note.rename(folder / "claim-undo.json")
        world.begin()
        came = world.result(world.swarm(0, 1, world.one, 0.1))
        world.check("without the file everything starts and lets players in", came["in_at_end"] == 1, came["refused"])
    finally:
        code = world.end()
    world.check("everything stops cleanly", code == 0, code)
    return world.checks


def invited(tools: Path, folder: Path) -> list:
    """The list of invited names changes and the login server does not come back at once. A world crashes meanwhile."""
    own = folder.parent / "invited-bin"
    shutil.copytree(tools, own)
    login, away = own / "osfr-login", own / "osfr-login-away"
    world = Hosted(own, folder, 1, "--invited-only", worlds=1)
    try:
        login.rename(away)
        world.host("invite", "somebody")
        failed = world.wait_for(lambda: world.said("The login server did not start"), 15)
        first, began = world.pid(1), time.time()
        send(first, signal.SIGKILL)
        back = world.wait_for(lambda: world.pid(1) not in (0, first), 5)
        away.rename(login)
        world.check("a changed list whose login server does not start stops nothing", failed and world.run.poll() is None)
        world.check("and a world that crashes meanwhile starts again", back, {"after_s": round(time.time() - began, 1)})
        listens = lambda: "osfr-login" in subprocess.run(["ps", "-axwwo", "ppid=,command="], capture_output=True, text=True).stdout.split(f"{world.run.pid} ", 1)[-1]
        world.check("the login server comes back by itself", world.wait_for(listens, 40))
        # One that hangs while it has the account file, at the next change of the list.
        ready = lambda: (world.data / "logs/osfr-login.log").read_text("utf-8", "replace").count('"auth_listening"')
        world.wait_for(lambda: ready() >= 2, 20)
        rows = subprocess.run(["ps", "-axwwo", "pid=,ppid=,command="], capture_output=True, text=True).stdout.splitlines()
        hangs = next((int(row.split()[0]) for row in rows if int(row.split()[1]) == world.run.pid and "osfr-login" in row), 0)
        send(hangs, signal.SIGSTOP)
        lock = world.accounts.with_name("identity.accounts.json.lock")
        world.host("invite", "somebody-else")
        lock.write_text(f"pid={hangs}\n")
        times, began = ready(), time.time()
        back = world.wait_for(lambda: ready() > times, 30)
        world.check("one that hangs with the account file in its hand is replaced within seconds", back and time.time() - began < 15 and not lock.exists()
                    and world.said("The login server did not answer and was ended."),
                    {"after_s": round(time.time() - began, 1), "lock": lock.exists()})
    finally:
        code = world.end()
        shutil.rmtree(own)
    world.check("everything stops cleanly", code == 0, code)
    return world.checks


def stops(tools: Path, folder: Path) -> list:
    """A server with one world, as most hosts have it."""
    world = Hosted(tools, folder, 1, worlds=1)
    try:
        send(world.pid(1), signal.SIGSTOP)
        time.sleep(7)  # By then it has been asked who is online, and has not answered.
        began = time.time()
        world.run.send_signal(signal.SIGINT)
        ended = world.wait_for(lambda: world.run.poll() is not None, 80)
        took = round(time.time() - began, 1)
        world.check("Ctrl+C ends a server whose only world hangs, 30 s for saving included", ended and took < 36, {"after_s": took})
        world.check("and says that the world was ended", world.said("did not stop in time and was ended"))
    finally:
        world.end()
    return world.checks


def starts(tools: Path, folder: Path) -> list:
    """The game server crashes and is slow to start again: `status` says so, and a stop does not wait for it."""
    own = folder.parent / "starts-bin"
    shutil.copytree(tools, own)
    real, moved, slow = own / "osfr-gateway", own / "osfr-gateway-real", own / "slow"
    real.rename(moved)
    real.write_text(f'#!/bin/sh\n[ -e "{slow}" ] && exec sleep 60\nexec "{moved}" "$@"\n', "utf-8")
    real.chmod(0o755)
    world = Hosted(own, folder, 1, worlds=1)
    try:
        slow.touch()
        first = world.pid(1)
        send(first, signal.SIGKILL)
        world.wait_for(lambda: world.said("Starting it again in 1 s"), 5)
        time.sleep(2)
        told = world.host("status")
        world.check("status says in one line that it is starting again", told.returncode == 0 and "starting again" in told.stdout
                    and len(told.stdout.splitlines()) == 1 and not told.stderr, [told.stdout, told.stderr])
        began = time.time()
        code = world.end()
        took = round(time.time() - began, 1)
        world.check("a stop meanwhile takes about 5 s and is no error", code == 0 and took < 8 and not world.said("did not stop in time"),
                    {"after_s": took, "code": code})
    finally:
        world.end()
        shutil.rmtree(own)
    return world.checks


def number(value: int) -> bytes:
    """A whole number as the card game writes it, for those that are not negative."""
    more = max(value.bit_length() - 4, 0)
    size = (more + 7) // 8
    return bytes([size << 5 | value & 15]) + (value >> 4).to_bytes(size, "little")


def words(value: str) -> bytes:
    return number(len(value)) + value.encode() + b"\0"


class CardWindow:
    """The card game's window of one player, as far as the lobby (`tests/support/card_packets.rs` has the layouts)."""

    ROUTING = struct.pack(">III", 1_000_000_000, 0, 0)

    def __init__(self, port: int, character: int, ticket: str):
        self.line = socket.create_connection(("127.0.0.1", port), timeout=5)
        self.account = 0
        login = self.head(411, 8) + words("w-session") + bytes([3, 1, 0x22, 0x52, 2, 7, 4, 9])
        for value in ("winXP", ""):
            login += words(value)
        login += b"\1"
        for value in ("FR", "en_US", "Tester", str(character), ticket, "STATION"):
            login += words(value)
        self.send(login)

    @staticmethod
    def head(kind: int, version: int) -> bytes:
        return (number(kind) + number(version)) * 3

    def send(self, body: bytes) -> None:
        self.line.sendall(struct.pack(">I", len(self.ROUTING + body)) + self.ROUTING + body)

    def heard(self, seconds: float) -> list[int]:
        """The kinds of the messages that come until it has been silent for so long."""
        kinds = []
        self.line.settimeout(seconds)
        try:
            while size := self.line.recv(4, socket.MSG_WAITALL):
                body = self.line.recv(struct.unpack(">I", size)[0], socket.MSG_WAITALL)
                extra = body[0] >> 5
                kinds.append(body[0] & 15 | int.from_bytes(body[1:1 + extra], "little") << 4)
        except TimeoutError:
            pass
        return kinds

    def join(self, group: int) -> None:
        self.send(self.head(92, 4) + number(1) + number(group) + number(1))


ADA, BOB, CYD, DEE = range(1001, 1005)


class Shared(Hosted):
    """Two worlds with scripted players: ADA and DEE are staff."""

    def __init__(self, tools: Path, folder: Path):
        super().__init__(tools, folder, 12)
        for guid in (ADA, DEE):
            made = self.host("admin", "add", self.name(guid))
            if made.returncode:
                self.end()
                raise SystemExit(f"admin add: {made.stdout}{made.stderr}")
        self.host("players")  # Signs in to the admin service.

    def name(self, guid: int) -> str:
        who = json.loads(self.accounts.read_text("utf-8"))["store"]["characters"][str(guid)]["identity"]
        return f"{who['first_name']} {who['last_name']}"

    def things(self, guid: int) -> dict:
        return json.loads((self.characters / f"{guid}.json").read_text("utf-8"))["gameplay"]["inventory"]


def good(told: list[str]) -> bool:
    return not any(one.startswith("FAILED") for one in told)


def tails(told: list[str]) -> list[str] | None:
    return [one[-300:] for one in told if one.startswith("FAILED")] or None


def in_vain(told: str) -> bool:
    """The script waited for words that never came, and nothing else went wrong."""
    return told.startswith("FAILED") and "expect-text" in told[-200:] and "timed out" in told[-200:]


def chat(channel: int, guid: int, line: str, club: int = 0) -> bytes:
    return struct.pack("<HHHQQ", 15, 1, channel, guid, 0) + bytes(40) + text(line) + struct.pack("<ffffQi", 0, 0, 0, 1, club, 0)


def meets(tools: Path, folder: Path) -> list:
    world = Shared(tools, folder)
    ada, bob, cyd = ADA, BOB, CYD
    state = world.data / "state"
    try:
        first = world.name(ada).split(" ")[0]
        # Who sees and hears whom.
        told = world.play((bob, 1, "wait 500", f"expect-text {first}", "expect-text hello from Ada"),
                          (ada, 1, "wait 2500", "chat hello from Ada", "wait 1000"))
        world.check("two in one world see and hear each other", good(told), tails(told))
        told = world.play((ada, 1, "wait 2000", "chat hello again", "wait 1500"), (cyd, 2, "wait 200", "expect-text hello again"))
        world.check("somebody in the other world does not hear them", good(told[:1]) and in_vain(told[1]), told[1][-120:])
        told = world.play((ada, 1, "wait 3000"), (cyd, 2, "wait 200", f"expect-text {first}"))
        world.check("and does not see them", good(told[:1]) and in_vain(told[1]), told[1][-120:])
        told = world.play((ada, 2, "wait 2500", "chat moved over", "wait 1000"), (cyd, 2, "wait 200", f"expect-text {first}", "expect-text moved over"))
        world.check("until they go to that world", good(told), tails(told))

        # The chat settings are read once at each visit: 26/33 switches a channel off, 26/18 is the bubble.
        off = struct.pack("<HH", 26, 33) + text("WorldTrade")
        bubble = lambda color: struct.pack("<HHiiiQ", 26, 18, color, 0, 2, bob)
        told = world.play((bob, 1, "wait 500", bubble(1), "wait 500"))
        told += world.play((bob, 2, "wait 500", off, bubble(2), "wait 500"))
        told += world.play((bob, 1, "wait 500", bubble(3), "wait 500"))
        saved = [json.loads(file.read_text("utf-8")) for file in state.rglob("*chat*.json")]
        mine = [row["settings"] for row in saved if row.get("character_guid") == bob]
        world.check("chat settings changed in one world stay when the player goes back to the other",
                    good(told) and len(mine) == 1 and mine[0]["muted"] == [6] and mine[0]["bubble"]["foreground"] == 3, tails(told) or mine)

        # A club.
        world.check("the founder's level", "refused" not in (seen := world.ask(f"/players/{ada}/jobs", {"job_id": 1, "level": 15})), seen)
        found = struct.pack("<HH", 129, 1) + text("Two Worlds") + text("en_US") + text("Two Worlds")
        told = world.play((ada, 2, found, "expect-text Clubs can be changed only in world 1"))
        world.check("no club is founded in the second world", good(told) and not (state / "guilds.json").exists(), tails(told))
        befriend = struct.pack("<HH", 26, 14) + text(world.name(bob))
        yes = struct.pack("<HHQIiii", 26, 17, ada, 0, 0, 0, 0) + b"".join(map(text, world.name(ada).split(" ")))
        told = world.play((ada, 1, befriend, "wait 500"))
        told += world.play((bob, 1, yes, "wait 500"))
        told += world.play((ada, 1, found, "wait 500"))
        clubs = lambda: json.loads((state / "guilds.json").read_text())["store"]
        club = int(next(iter(clubs()["guilds"]), 0)) if (state / "guilds.json").exists() else 0
        told += world.play((bob, 1, "wait 2500", struct.pack("<HHQ", 129, 8, club), "wait 1000"),
                           (ada, 1, "wait 1500", struct.pack("<HHQQ", 129, 3, bob, club) + text(world.name(bob)), "wait 2000"))
        world.check("one is founded in the first, and a friend joins", good(told) and club and str(bob) in clubs()["character_refs"], tails(told))
        time.sleep(6)
        told = world.play((ada, 2, "wait 2500", chat(9, ada, "club in world two", club), "wait 1000"),
                          (bob, 2, "wait 300", "expect-text club in world two"))
        world.check("its chat works among members in the second world", good(told), tails(told))
        told = world.play((ada, 1, "wait 2500", chat(9, ada, "club in world one", club), "wait 1000"),
                          (bob, 2, "wait 300", "expect-text club in world one"))
        world.check("and does not cross worlds", good(told[:1]) and in_vain(told[1]), told[1][-120:])

    finally:
        code = world.end()
    world.check("everything stops cleanly", code == 0, code)
    return world.checks


def writes(tools: Path, folder: Path) -> list:
    world = Shared(tools, folder)
    ada, cyd, dee = ADA, CYD, DEE
    try:
        # A letter with coins, claimed by the same player from both worlds.
        before = world.things(cyd)["coins"]
        seen = world.ask("/mail", {"to": {"characters": [cyd]}, "subject": "Two worlds", "body": "For you", "attachments": {"items": [], "coins": 25}})
        time.sleep(1)
        told = world.play((cyd, 2, "wait 500", "chat realm mail 1", "expect-text Two worlds", "chat realm mail claim 1", "wait 800"))
        told += world.play((cyd, 1, "wait 500", "chat realm mail claim 1", "wait 800"))
        after = world.things(cyd)["coins"]
        world.check("a letter is read and claimed in the second world, and only once", good(told) and after == before + 25,
                    {"sent": seen, "before": before, "after": after})

        told = world.play((ada, 1, "wait 6000", "chat realm mail online | Every world | Hello", "wait 1500"),
                          (cyd, 2, "wait 10000", "chat realm mail", "expect-text Every world"))
        world.check("a letter to everyone online reaches the second world", good(told), tails(told))

        # What only the first world changes.
        refused = "expect-text only world 1 can change this"
        told = world.play((ada, 2, "wait 300", "chat realm mark second", refused, "wait 300", "chat realm place 168", refused,
                           "wait 300", "chat realm text Hello", refused))
        world.check("marks, people and texts are refused in the second world", good(told), tails(told))
        told = world.play((ada, 1, "wait 300", "chat realm mark first", "expect-text Marked first", "chat realm place 168", "wait 800"))
        told += world.play((ada, 2, "wait 300", "chat realm marks", "expect-text first (zone", "chat realm placements", "wait 500"))
        world.check("made in the first, and the second has them", good(told) and "168" in told[1], [tails(told), re.findall("server: .*", told[1])[-2:]])

        # Files that both write.
        turns = [f"spot{n}" for n in range(8)]
        told = world.play(*((guid, copy, "wait 500", *(step for turn in turns for step in (f"chat realm waypoint save {turn}", "wait 150")))
                            for guid, copy in ((ada, 1), (dee, 2))))
        spots = json.loads(next(world.data.rglob("gm-waypoints.json")).read_text("utf-8"))
        kept = sum(json.dumps(spots).count(f'"{turn}"') for turn in turns)
        world.check("both worlds save staff's waypoints at once, and none is lost", good(told) and kept == 2 * len(turns), {"kept": kept, "wrong": tails(told)})
        ours, theirs = ("halloween", "snow_days", "birthday_bash", "summer_camp"), ("festival_of_hearts", "saint_patricks", "childs_play", "turkey_dance")
        told = world.play(*((guid, copy, "wait 500", *(step for key in keys for step in (f"chat realm event season {key} on", "wait 150")))
                            for guid, copy, keys in ((ada, 1, ours), (dee, 2, theirs))))
        found_files = list(world.data.rglob("event_overrides.json"))
        modes = json.loads(found_files[0].read_text("utf-8"))["modes"] if found_files else {}
        world.check("so are events, switched in both", good(told) and set(modes) == {*ours, *theirs}, {"on": sorted(modes), "wrong": tails(told)})
        told = world.play((ada, 2, "wait 1500", *(step for key in (*ours, *theirs) for step in (f"chat realm event season {key} default", "wait 100"))))

    finally:
        code = world.end()
    world.check("everything stops cleanly", code == 0, code)
    return world.checks


def tables(tools: Path, folder: Path) -> list:
    """The boards and the tournaments, over the card game's port of each world."""
    world = Shared(tools, folder)
    ada, bob, cyd = ADA, BOB, CYD
    state = world.data / "state"
    try:
        def look(copy: int, board: int) -> str:
            with socket.create_connection(("127.0.0.1", world.cards + copy - 1), timeout=5) as line:
                line.sendall(f"GET /leaderboard?leaderboardType=1&leaderboardId={board}&pageSize=10&page=1&topRank=true HTTP/1.1\r\n\r\n".encode())
                said = b""
                while more := line.recv(4096):
                    said += more
            return said.decode("utf-8", "replace")

        def cards(guid: int, copy: int) -> list[int]:
            """What the server of that world answers to somebody who opens the tournaments."""
            start = struct.pack("<HBBII", 167, 1, 2, 490, 0)
            bot = world.bot(guid, copy, "wait 500", start, "expect 39 16", struct.pack("<HBiii", 39, 37, 61_000_001, -1, -1), "expect 39 40", "wait 9000")
            ticket = None
            for line in bot.stdout:
                if found := re.search(r"card ticket (\d+)", line):
                    ticket = found[1]
                    break
            try:
                if ticket is None:
                    return [-1]
                window = CardWindow(world.cards + copy - 1, guid, ticket)
                entered = window.heard(1.5)
                window.join(8)
                answer = window.heard(2)
                window.line.close()
                return [len(entered), *answer]
            finally:
                bot.kill()
                bot.communicate()

        lobbies = [cards(ada, 1), cards(cyd, 2)]
        world.check("both worlds let players into the card game", all(seen[0] >= 3 for seen in lobbies), lobbies)
        world.check("only the first has tournaments", len(lobbies[0]) >= 4 and len(lobbies[1]) == 1, lobbies)
        # Planted, as another world writes it, since no bot finishes a minigame with a score.
        row = {str(bob): {"name": world.name(bob), "score": 4242, "seconds": 90, "made": None}}
        (state / "leaderboards").mkdir(exist_ok=True)
        (state / "leaderboards/91.json").write_text(json.dumps(row), "utf-8")
        bots = [world.bot(guid, copy, "wait 75000") for guid, copy in ((ada, 1), (cyd, 2))]
        shown = world.wait_for(lambda: all("4242" in look(copy, 91) for copy in (1, 2)), 70)
        world.check("a result that one world has written shows in both", shown, [look(copy, 91)[-200:] for copy in (1, 2)])
        for bot in bots:
            bot.kill()
            bot.communicate()

    finally:
        code = world.end()
    world.check("everything stops cleanly", code == 0, code)
    return world.checks


def falls(tools: Path, folder: Path) -> list:
    """The first world crashes while people play in both; then both stop and start again."""
    world = Shared(tools, folder)
    crowd = (1005, 1009)
    try:
        told = world.play((ADA, 1, "wait 300", "chat realm mark first", "expect-text Marked first", "chat realm waypoint save spot7", "wait 500"),
                          (DEE, 2, "wait 300", "chat realm waypoint save spot7", "wait 500"))
        world.check("something is made in both worlds", good(told), tails(told))
        world.swarms += [world.swarm(crowd[0] - 1001, 4, world.one, 300), world.swarm(crowd[1] - 1001, 4, world.two, 30, copy=2)]
        ready = world.wait_for(lambda: len(world.playing(1)) == 4 and len(world.playing(2)) == 4)
        crashed = world.pid(1)
        send(crashed, signal.SIGKILL)
        world.swarms[0].kill()
        began = time.time()
        back = world.wait_for(lambda: world.pid(1) not in (0, crashed), 30)
        came = None
        for _ in range(10):
            came = world.result(world.swarm(crowd[0] - 1001, 4, world.one, 0.1))
            if came["in_at_end"] == 4:
                break
            time.sleep(1)
        world.check("the first world crashes, starts again by itself and lets its players in", ready and back and came["in_at_end"] == 4,
                    {"after_s": round(time.time() - began, 1), "refused": came["refused"]})
        others = world.result(world.swarms[1])
        world.check("the second went on all the time", others["in_at_end"] == 4 and not others["lost"], others["lost"])

        # Everything stops and starts again.
        before = {guid: world.things(guid) for guid in range(1001, 1013)}
        stopped = world.end()
        world.swarms.clear()
        world.check("both worlds stop cleanly", stopped == 0, stopped)
        world.begin()
        after = {guid: world.things(guid) for guid in before}
        less = [guid for guid in before if any(before[guid][part] != after[guid][part] for part in ("coins", "items"))]
        world.check("after the restart everybody has what they had", not less, less)
        told = world.play((ADA, 1, "wait 500", "chat realm marks", "expect-text first (zone", "chat realm waypoint list", "expect-text spot7"),
                          (DEE, 2, "wait 500", "chat realm marks", "expect-text first (zone", "chat realm waypoint list", "expect-text spot7"))
        world.check("and both worlds have the marks and the waypoints", good(told), tails(told))
        seen = [world.result(world.swarm(4, 4, world.two, 0.1, copy=2)), world.result(world.swarm(8, 4, world.one, 0.1))]
        world.check("whoever was in one world gets into the other", all(one["in_at_end"] == 4 for one in seen), [one["refused"] for one in seen])
    finally:
        code = world.end()
    world.check("everything stops cleanly", code == 0, code)
    return world.checks


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--bin", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--alone", type=Path, help="the folder of an older version")
    parser.add_argument("--only", action="append", choices=("doors", "locks", "hangs", "waits", "crashes", "loops", "stops", "starts", "damaged", "invited", "meets", "writes", "tables", "falls"), help="this part; may be repeated")
    args = parser.parse_args()
    tools, out, results, began = args.bin.resolve(), args.out.resolve(), [], time.time()

    def part(run, *more) -> None:
        try:
            results.extend(run(tools, out / run.__name__, *more))
        except BaseException as error:  # A part that breaks is a failure, not a silence.
            results.append((run.__name__, False, repr(error)))
            print(f"WRONG {run.__name__}: {error!r}", flush=True)

    posix = os.name == "posix"
    turns = [[(doors,), (locks, args.alone)] + ([(hangs,), (waits,), (crashes,), (loops,), (stops,), (starts,), (damaged,), (invited,)] if posix else []),
             [(meets,), (writes,), (tables,), (falls,)] if posix else []]
    for turn in turns:
        parts = [threading.Thread(target=part, args=row) for row in turn if not args.only or row[0].__name__ in args.only]
        for thread in parts:
            thread.start()
        for thread in parts:
            thread.join()
    wrong = [what for what, good, _ in results if not good]
    print(json.dumps({"checks": len(results), "wrong": wrong, "seconds": round(time.time() - began)}))
    return 1 if wrong else 0


if __name__ == "__main__":
    sys.exit(main())
