"""Two game servers on one world: nobody plays twice, a killed one loses nothing, a full one sends players to the other.

    python3 scripts/stress/copies.py --bin FOLDER --out NEW_FOLDER [--alone OLDER_GATEWAY]

About two minutes, on this computer only. Two worlds side by side, each with simulated players (`osfr-swarm`):
  - doors: the login server and two game servers with ten places each. Players come in as with a launcher; one of them
    has friends in a world where nobody else would be sent any more; one too many is refused.
  - locks: two game servers without a login server. Characters of the first are tried in the second; the first is
    killed in the middle of a trade and its characters go to the second at once; the killed one starts again.
  - hangs: `freerealms-server` with two worlds. The first is paused, not killed, until `freerealms-server` ends it. Its
    characters stay out of the second until then, and get in afterwards. Not on Windows.
At the end a game server without copies takes over the same world, `--alone` too: one of an older version.
SPDX-License-Identifier: AGPL-3.0-or-later
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import signal
import socket
import struct
import subprocess
import sys
import threading
import time
from pathlib import Path

import kill
import rush
import scale

PLACES = 10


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
        print(("ok    " if good else "WRONG ") + what + (f": {json.dumps(seen)}" if seen is not None else ""), flush=True)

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


def locks(tools: Path, folder: Path, older: Path | None) -> list:
    pairs = kill.plan(8)[:4]
    world = World(tools, folder, (pairs + pairs + standing(4)))
    swarms = []

    def pair_coins() -> list[int]:
        saves = kill.saves(folder)
        return [kill.coins(saves[guid]) + kill.coins(saves[guid + 1]) for guid in range(1001, 1009, 2)]

    try:
        before = pair_coins()
        first, one = world.gateway(1, 40, "one")
        second, two = world.gateway(2, 40, "two")
        third, address = world.gateway(2, 40, "two-again")
        world.check("no second server with the same number", address is None and third.poll() != 0)
        alone, address = world.gateway(None, 40, "alone-meanwhile")
        world.check("a server without copies stays out meanwhile", address is None and alone.poll() != 0)
        swarms += [world.swarm(0, 8, one, 300), world.swarm(8, 4, two, 30, copy=2)]
        world.wait_for(lambda: len(world.playing(1)) == 8 and len(world.playing(2)) == 4)
        twice = world.result(world.swarm(0, 8, two, 0.1, "--patience", 4, copy=2))
        world.check("nobody who plays in the first world gets into the second", twice["in_at_end"] == 0 and len(world.playing(1)) == 8,
                    twice["refused"])
        until, journal = time.time() + 15, False
        while time.time() < until and not journal:
            journal = any(name.endswith(".trade-journal") for name in os.listdir(world.characters))
        os.kill(first.pid, signal.SIGKILL)
        first.wait()
        left = len(list(world.characters.glob("*.trade-journal")))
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
            program, address = world.gateway(None, 40, name, tool)
            seen = world.result(world.swarm(0, 12, address, 0.1)) if address else {"in_at_end": 0, "refused": "no start"}
            world.close()
            world.check(f"a server without copies takes the world over ({name})", seen["in_at_end"] == 12 and program.returncode == 0,
                        seen["refused"])
    return world.checks


def free_ports(count: int) -> list[int]:
    """Ports in a row, below those that systems hand out."""
    for first in range(23_000 + os.getpid() % 100 * 50, 30_000, count):
        try:
            for port in range(first, first + count):
                for kind in (socket.SOCK_DGRAM, socket.SOCK_STREAM):
                    with socket.socket(socket.AF_INET, kind) as probe:
                        probe.bind(("127.0.0.1", port))
            return list(range(first, first + count))
        except OSError:
            continue
    raise SystemExit("no free ports")


def hangs(tools: Path, folder: Path) -> list:
    world = World(tools, folder, standing(6))
    data, log = folder / "host", folder / "run.log"
    game, login, accounts, further = free_ports(4)
    data.mkdir()
    (folder / "state").rename(data / "state")
    world.accounts = world.accounts.rename(data / "state/identity.accounts.json")
    world.characters = data / "state/characters"
    rush.tables(data / "client/Resources")
    for name, content in (("client/locale/en_us_data.dat", b"1\tucdt\tBriarwood\n"), ("keys/client-login-key.bin", bytes(16))):
        (data / name).parent.mkdir(exist_ok=True)
        (data / name).write_bytes(content)

    def host(*words: object) -> list[str]:
        return [str(tools / "freerealms-server"), *map(str, words), "--data", str(data), "--allow-root"]

    def pids() -> list[int]:
        try:
            return json.loads((data / "run/server.json").read_text("utf-8"))["servers"]
        except (OSError, ValueError, KeyError):
            return [0, 0]

    made = subprocess.run(host("setup", "--yes", "--name", "Test Realm", "--private", "--game-port", game, "--login-port", login,
                               "--account-port", accounts, "--content", world.content), capture_output=True, text=True)
    if made.returncode:
        raise SystemExit(f"setup: {made.stdout}{made.stderr}")
    with (data / "server.conf").open("a", encoding="utf-8") as settings:
        settings.write(f"\nworlds = 2\nworlds_port = {further}\n")
    one, two = f"127.0.0.1:{game}", f"127.0.0.1:{further}"
    swarms, paused = [], 0
    with log.open("w") as file:
        run = subprocess.Popen(host("run"), stdin=subprocess.DEVNULL, stdout=file, stderr=file)
    try:
        if not world.wait_for(lambda: "  Ready " in log.read_text("utf-8") or run.poll() is not None, 60) or run.poll() is not None:
            raise SystemExit(f"freerealms-server did not start, see {log}")
        # Every run makes a new one.
        key = (data / "keys/handoff.key").read_bytes()
        (folder / "key").write_bytes(key)
        (folder / "key-2").write_bytes(hashlib.sha256(b"copy" + struct.pack("<I", 2) + key).digest())
        theirs = set(range(1001, 1005))
        swarms += [world.swarm(0, 4, one, 300), world.swarm(4, 2, two, 85, copy=2)]
        world.check("freerealms-server runs two worlds with players in both",
                    world.wait_for(lambda: world.playing(1) == theirs and len(world.playing(2)) == 2))
        paused, began = pids()[0], time.time()
        os.kill(paused, signal.SIGSTOP)
        swarms[0].kill()
        early = world.result(world.swarm(0, 4, two, 0.1, "--patience", 4, copy=2))
        world.check("while the first world hangs, its players stay out of the second", early["in_at_end"] == 0, early["refused"])
        ended = world.wait_for(lambda: "does not answer any more" in log.read_text("utf-8"), 80)
        world.check("freerealms-server ends the world that hangs", ended, {"after_s": round(time.time() - began)})
        if ended:
            paused = 0
        moved = world.result(world.swarm(0, 4, two, 0.1, copy=2))
        world.check("then its players get into the second", moved["in_at_end"] == 4, [moved["refused"], moved["lost"]])
        others = world.result(swarms[1])
        world.check("whose own players noticed nothing", others["in_at_end"] == 2 and not others["lost"], others["lost"])
        world.check("the first world runs again", world.wait_for(lambda: pids()[0] not in (0, paused) and "Starting it again" in
                                                                  log.read_text("utf-8") and world.playing(1) == set()))
    finally:
        for swarm in swarms:
            swarm.kill()
            swarm.wait()
        if paused and paused in pids():
            os.kill(paused, signal.SIGCONT)
        subprocess.run(host("stop"), stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        try:
            code = run.wait(timeout=60)
        except subprocess.TimeoutExpired:
            run.kill()
            code = run.wait()
    world.check("everything stops cleanly", code == 0, code)
    return world.checks


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--bin", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--alone", type=Path, help="a gateway of an older version")
    parser.add_argument("--only", choices=("doors", "locks", "hangs"), help="one part")
    args = parser.parse_args()
    tools, out, results, began = args.bin.resolve(), args.out.resolve(), [], time.time()

    def part(run, *more) -> None:
        try:
            results.extend(run(tools, out / run.__name__, *more))
        except BaseException as error:  # A part that breaks is a failure, not a silence.
            results.append((run.__name__, False, repr(error)))
            print(f"WRONG {run.__name__}: {error!r}", flush=True)

    parts = [(doors,), (locks, args.alone)] + ([(hangs,)] if os.name == "posix" else [])
    parts = [threading.Thread(target=part, args=row) for row in parts if args.only in (None, row[0].__name__)]
    for thread in parts:
        thread.start()
    for thread in parts:
        thread.join()
    wrong = [what for what, good, _ in results if not good]
    print(json.dumps({"checks": len(results), "wrong": wrong, "seconds": round(time.time() - began)}))
    return 1 if wrong else 0


if __name__ == "__main__":
    sys.exit(main())
