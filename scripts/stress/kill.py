#!/usr/bin/env python3
"""Kill a busy server in the middle and look for anything a player lost: kill.py --bin FOLDER --out FOLDER [--rounds 5]

Half of the bots trade coins in pairs, the others beat enemies for coins. Each round starts the server on the saves
the last one left, kills it (SIGKILL, so nothing is tidied up) at a random moment, every second time while it writes
a trade, starts it again and checks:
  - every save can be read, and no trade is left half done: a pair owns together what it owned at the start;
  - nobody has fewer coins than the server had told them, unless their partner has them by an untold trade;
  - how old the saved place of each player is, against the places it had sent.
A killed process cannot show what a power cut does; for that the files are synced before they are renamed.
SPDX-License-Identifier: AGPL-3.0-or-later
"""
import argparse
import json
import math
import os
import random
import signal
import subprocess
import sys
import time
from pathlib import Path

import scale

COINS = 1000


def plan(count: int) -> list[dict]:
    """Rows 0-1 and 4-5 of every eight trade, and so on; the others fight in fours."""
    fighters, rows, rng = iter(scale.plan("fight", count)), [], random.Random(3)
    for n in range(count):
        if n % 8 < 4:
            pair, at = n // 2, scale.SANCTUARY
            turn = pair * 2.4
            far = 4 * math.sqrt(pair)
            rows.append({"at": [at[0] + far * math.cos(turn) + rng.random(), at[1], at[2] + far * math.sin(turn)],
                         "radius": 8, "coins": COINS})
        else:
            rows.append(next(fighters))
    return rows


def start(args, run: Path, name: str) -> tuple[subprocess.Popen, Path, str]:
    log = run / name
    command = [str(args.bin / "osfr-gateway"), "127.0.0.1:0", "--state", str(run / "state/character.json"),
               "--account-store", str(run / "accounts.json"), "--content", str(args.content), "--handoff-key-file",
               str(run / "key"), "--max-sessions", str(args.players + 8), "--tick-stats-seconds", "5", "--stop-with-stdin"]
    server = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=log.open("w"), stderr=subprocess.STDOUT)
    for _ in range(600):
        for line in log.read_text("utf-8", "replace").splitlines():
            if '"event":"listening"' in line:
                return server, log, json.loads(line)["address"]
        if server.poll() is not None:
            break
        time.sleep(0.1)
    sys.exit(f"The server did not start, see {log}")


def saves(run: Path) -> dict[int, dict]:
    return {int(path.stem): json.loads(path.read_text("utf-8")) for path in (run / "state/characters").glob("*.json")
            if path.stem.isdigit()}


def coins(save: dict) -> int:
    return save["gameplay"]["inventory"]["coins"]


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--bin", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--players", type=int, default=80)
    parser.add_argument("--rounds", type=int, default=5)
    args = parser.parse_args()
    run = args.out
    run.mkdir(parents=True)
    args.content = scale.release_content(run / "content")
    rows = plan(args.players)
    (run / "plan.json").write_text(json.dumps(rows), "utf-8")
    (run / "key").write_bytes(os.urandom(32))
    swarm = [str(args.bin / "osfr-swarm"), "--count", str(args.players), "--plan", str(run / "plan.json")]
    subprocess.run([*swarm, "--make-store", str(run / "accounts.json"), "--content", str(args.content),
                    "--saves", str(run / "state/characters")], check=True, stdout=subprocess.DEVNULL)
    bad = 0
    for turn in range(args.rounds):
        before = saves(run)
        server, log, address = start(args, run, f"gateway-{turn}.log")
        diary, wait = run / f"diary-{turn}.json", random.uniform(6, 16)
        players = subprocess.Popen(
            [*swarm, "--gateway", address, "--account-store", str(run / "accounts.json"), "--handoff-key-file",
             str(run / "key"), "--seconds", str(wait + 12 * (turn % 2) + 2), "--join-per-second", "40", "--diary", str(diary)],
            stdout=subprocess.PIPE, text=True)
        players.stdout.readline()
        time.sleep(wait)
        folder, until = run / "state/characters", time.time() + 10
        # Every second round in the middle of a trade: its journal is there for a few milliseconds only.
        while turn % 2 and time.time() < until and not any(n.startswith("trade-") for n in os.listdir(folder)):
            pass
        os.kill(server.pid, signal.SIGKILL)
        killed = time.time() * 1000
        server.wait()
        players.communicate()
        journals = len(list(folder.glob("trade-*")))
        torn = saves(run)
        half = sum(rows[guid - 1001].get("coins", 0) > 0 and coins(torn[guid]) + coins(torn[guid + 1])
                   != coins(before[guid]) + coins(before[guid + 1]) for guid in torn if guid % 2)
        again, _, _ = start(args, run, f"again-{turn}.log")
        after = saves(run)
        again.stdin.close()
        again.wait()

        faults, ages, untold, traded, earned = [], [], 0, 0, 0
        told = {row["guid"]: row for row in json.loads(diary.read_text("utf-8"))}
        for guid in before.keys() - after.keys():
            faults.append(f"{guid}: the save is gone")
        for guid, save in after.items():
            n, know = guid - 1001, told.get(guid)
            have, had = coins(save), coins(before[guid])
            if rows[n].get("coins"):
                partner = 1001 + (n ^ 1)
                if guid < partner:
                    pair, was = have + coins(after[partner]), had + coins(before[partner])
                    traded += have != had
                    if pair != was:
                        faults.append(f"{guid} and {partner}: {was} coins before, {pair} after")
            else:
                earned += have - had
            if know and know["coins"] is not None and know["coins"] != have:
                untold += 1
                if have < know["coins"] and not rows[n].get("coins"):
                    faults.append(f"{guid}: told of {know['coins']} coins, has {have}")
            if know:
                sent = [(at, place) for at, place in know["path"] if at <= killed]
                at = save["character"]["position"]
                match = [when for when, place in sent if math.dist(place, at) < 0.02]
                if sent and match:
                    # Standing still at the end is not old: count from the first step after the saved place.
                    later = [when for when, _ in sent if when > max(match)]
                    ages.append((killed - later[0]) / 1000 if later else 0.0)
        ages.sort()
        bad += len(faults)
        print(json.dumps({"round": turn, "players": len(told), "journals_at_kill": journals, "half_written_at_kill": half,
                          "pairs_changed": traded,
                          "coins_earned": earned, "saved_but_not_told": untold, "places_checked": len(ages),
                          "place_age_s": {"p50": round(ages[len(ages) // 2], 1), "max": round(ages[-1], 1)} if ages else None,
                          "faults": faults[:10]}), flush=True)
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
