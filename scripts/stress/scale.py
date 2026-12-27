#!/usr/bin/env python3
"""How many players does one server hold? Starts a scratch gateway on this computer, lets
`osfr-swarm` play on it, and writes one row of numbers per step. macOS and Linux.

    python3 scripts/stress/scale.py --bin TARGET/release --out DIR --mode mixed --steps 50,100,200

Modes: spread (all over the overworld), crowd (all within 40 m in Sanctuary), fight (groups of four on the
overworld's camps, following their enemy), mixed (half spread, a quarter each of the others), errands (of ten bots two
travel from area to area, two open battles of their own, fight and leave, one does both, the rest as in mixed).
Never points at another computer: the swarm refuses that."""
from __future__ import annotations

import argparse
import json
import math
import os
import random
import shutil
import subprocess
import sys
import threading
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
CONTENT = ROOT / "prototype/osfr-tools/data/content"
SANCTUARY = [-1250.0, -15.0, 310.0]


def plan(mode: str, count: int) -> list[dict]:
    rng = random.Random(7)
    spots = [row["position"] for path in sorted((CONTENT / "npcs").glob("*.json"))
             for row in json.loads(path.read_text("utf-8")).get("records", [])
             if row.get("position") and row.get("placement") == "legacy_data"]
    # These camps are the enemies that everybody meets and can hit where they stand. Those of `field_enemies.json`
    # show with their quest only, and an `instance_enemy` opens a battle of its own.
    bodies = {row["spawn_guid"]: row["position"]
              for row in json.loads((CONTENT / "npc_spawns_extra.json").read_text("utf-8"))["records"]}
    enemies = [(guid, bodies[guid]) for camp in json.loads((CONTENT / "field_camps.json").read_text("utf-8"))["camps"]
               if camp["level"] <= 8 and not camp.get("instance_enemy") and camp.get("attacks_in_overworld", True)
               for guid in camp["members"]]
    points = [row["id"] for row in json.loads((CONTENT / "travel.json").read_text("utf-8"))["points"]]
    battles = [row for row in json.loads((CONTENT / "field_battles.json").read_text("utf-8"))["battles"]
               if row["id"] in (12301, 12302, 12311)]
    rows = []
    for n in range(count):
        errand = n % 10 if mode == "errands" else 9 if mode == "both" else 5
        if errand in (0, 1):
            first = rng.choice(spots)
            rows.append({"at": first, "radius": 8, "tours": rng.sample(points[:15], 6)})
            continue
        if errand in (2, 3):
            battle = battles[n // 10 % len(battles)]
            rows.append({"at": battle["spawner"]["position"], "radius": 1, "battle": battle["spawner"]["guid"],
                         "enemies": [enemy["guid"] for enemy in battle["enemies"]],
                         "enemy_at": battle["enemies"][0]["position"]})
            continue
        if errand == 9:
            # This battle begins beside a place of the Atlas: to Sanctuary, back, and in again.
            rows.append({"at": [-1908.9, -39.4, 410.7], "radius": 1, "battle": 100000124000, "enemies": [100000124001],
                         "enemy_at": [136.0, -0.6, 175.0], "tours": [5, 7]})
            continue
        kind = mode if mode not in ("mixed", "errands") else ("spread", "crowd", "spread", "fight")[n % 4]
        if kind == "spread":
            rows.append({"at": rng.choice(spots), "radius": 30})
        elif kind == "crowd":
            angle, far = rng.uniform(0, math.tau), 40 * math.sqrt(rng.random())
            at = [SANCTUARY[0] + far * math.cos(angle), SANCTUARY[1], SANCTUARY[2] + far * math.sin(angle)]
            rows.append({"at": at, "radius": 10})
        else:
            enemy, (x, y, z) = enemies[n // (4 if mode == "fight" else 16) % len(enemies)]
            rows.append({"at": [x + rng.uniform(-3, 3), y, z + rng.uniform(-3, 3)], "radius": 2, "target": enemy})
    return rows


def usage(pid: int) -> tuple[float, float]:
    """CPU seconds and resident MB of a process."""
    out = subprocess.run(["ps", "-o", "time=,rss=", "-p", str(pid)], capture_output=True, text=True).stdout.split()
    if len(out) != 2:
        return 0.0, 0.0
    days, _, clock = out[0].rpartition("-")
    cpu = 0.0
    for part in clock.split(":"):
        cpu = cpu * 60 + float(part)
    return cpu + 86400 * int(days or 0), int(out[1]) / 1024


def write_accounts(path: Path, over: threading.Event) -> None:
    """What the game server sees when somebody makes and deletes a character every second."""
    plain, new, extra = path.read_bytes(), path.with_name("accounts.new"), False
    while not over.wait(0.5):
        extra = not extra
        with new.open("wb") as file:
            file.write(plain + b" " * extra)
            os.fsync(file.fileno())
        new.replace(path)


def step(args, count: int) -> dict:
    run = args.out / f"{args.mode}-{count}"
    run.mkdir(parents=True)
    (run / "plan.json").write_text(json.dumps(plan(args.mode, count)), "utf-8")
    (run / "key").write_bytes(os.urandom(32))
    swarm = [str(args.bin / "osfr-swarm"), "--count", str(count), "--plan", str(run / "plan.json")]
    # Accounts beyond the players' belong to people who are not there.
    subprocess.run([swarm[0], "--count", str(max(count, args.accounts)), *swarm[3:], "--make-store", str(run / "accounts.json"), "--content", str(args.content),
                    "--saves", str(run / "state/characters")], check=True)
    log = (run / "gateway.log").open("w")
    command = [str(args.gateway or args.bin / "osfr-gateway"), "127.0.0.1:0", "--state", str(run / "state/character.json"),
               "--account-store", str(run / "accounts.json"), "--content", str(args.content),
               "--handoff-key-file", str(run / "key"), "--security-log", str(run / "security.jsonl"),
               "--max-sessions", str(args.places or min(1024, count + 8)), "--tick-stats-seconds", "10", "--stop-with-stdin",
               *args.gateway_args.split()]
    if args.terrain:
        command += ["--terrain", str(args.terrain)]
    gateway = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=log, stderr=log)

    def events(name: str) -> list[dict]:
        rows = []
        for line in (run / "gateway.log").read_text("utf-8", "replace").splitlines():
            if f'"{name}"' in line:
                try:
                    rows.append(json.loads(line))
                except json.JSONDecodeError:
                    pass
        return [row for row in rows if row.get("event") == name]

    shut, joined = [], []

    def watch_door() -> None:
        """Seconds from the first join at which the door closes, opens, closes..."""
        with (run / "gateway.log").open(encoding="utf-8", errors="replace") as new:
            rest = ""
            while not over.wait(0.2):
                # Only what came since the last look: this runs on the computer that is measured.
                whole, _, rest = (rest + new.read()).rpartition("\n")
                changes = whole.count('"server_busy"') + whole.count('"server_busy_over"')
                shut.extend([round(time.monotonic() - joined[0], 1)] * changes)

    over = threading.Event()
    try:
        for _ in range(1200):
            if events("listening") or gateway.poll() is not None:
                break
            time.sleep(0.1)
        address = events("listening")[0]["address"]
        time.sleep(1)
        idle_mb = usage(gateway.pid)[1]
        if args.account_writes:
            threading.Thread(target=write_accounts, args=(run / "accounts.json", over), daemon=True).start()
        joined.append(time.monotonic())
        threading.Thread(target=watch_door, daemon=True).start()
        limit = count / args.join_per_second + args.seconds + 400
        player = subprocess.Popen(
            [*swarm, "--gateway", address, "--account-store", str(run / "accounts.json"),
             "--handoff-key-file", str(run / "key"), "--seconds", str(args.seconds),
             "--join-per-second", str(args.join_per_second), *(["--door", "yes"] if args.door else [])], stdout=subprocess.PIPE, text=True)
        killer = threading.Timer(limit, player.kill)
        killer.start()
        first, then, felt, windows, peak = (0.0, 0.0), 0.0, {}, 0, 0.0
        for line in player.stdout:
            row = json.loads(line)
            if row["event"] == "all_in":
                first, then, windows = usage(gateway.pid), time.monotonic(), len(events("tick_stats"))
                if args.sample:
                    subprocess.Popen(["/usr/bin/sample", str(gateway.pid), "15", "-file", str(run / "sample.txt")],
                                     stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            else:
                felt = row
                last = usage(gateway.pid)
                cores, peak = (last[0] - first[0]) / (time.monotonic() - then), last[1]
        killer.cancel()
        # The window that began before everybody was in does not count.
        ticks = events("tick_stats")[windows + 1:]
        if not felt:
            return {"mode": args.mode, "players": count, "broke": f"the swarm did not finish in {limit:.0f} s",
                    "gateway": gateway.poll()}
        began = time.monotonic()
        gateway.stdin.close()
        gateway.wait(timeout=300)
        leaving = time.monotonic() - began
    finally:
        over.set()
        if gateway.poll() is None:
            gateway.kill()
        log.close()
    unread = 0
    saves = sorted((run / "state/characters").glob("[0-9]*[0-9].json"))
    for path in saves:
        try:
            json.loads(path.read_bytes())["character"]
        except (ValueError, KeyError):
            unread += 1
    seconds = sum(row["window_s"] for row in ticks) or 1
    top = lambda key: max((row[key] for row in ticks), default=0) / 1000
    middle = lambda key: sorted(row[key] for row in ticks)[len(ticks) // 2] / 1000 if ticks else None
    written = sum(row.get("saves", 0) for row in ticks)
    return {
        "mode": args.mode, "players": count, "in_at_end": felt["in_at_end"],
        "login_failed": sum(felt["refused"].values()), "refused": felt["refused"], "lost": felt["lost"],
        "login_ms": felt["login_ms"], "ping_ms": felt["ping_ms"], "chat_ms": felt["chat_ms"],
        "busy": len(events("server_busy")), "door_shut_and_open_at_s": shut, "tick_ms": {"p50": middle("tick_p50_us"), "p99": top("tick_p99_us"), "max": top("tick_max_us")},
        "ticks_per_s": round(sum(row["ticks"] for row in ticks) / seconds, 1),
        "cores": round(cores, 2), "idle_mb": round(idle_mb), "mb": round(peak),
        "down_kbit_s": round(felt["player_down_bytes_s"] * 8 / 1000, 1),
        "up_kbit_s": round(felt["player_up_bytes_s"] * 8 / 1000, 1),
        "down_packets_s": round(felt["player_down_packets_s"], 1),
        "saves_per_s": round(written / seconds, 1),
        "save_ms": round(sum(row.get("save_total_us", 0) for row in ticks) / 1000 / written, 2) if written else None,
        "save_max_ms": top("save_max_us") if written else None,
        "save_share": round(sum(row.get("save_total_us", 0) for row in ticks) / 1e6 / seconds, 3),
        "position_saves_per_s": round(sum(row.get("position_saves", 0) for row in ticks) / seconds, 1),
        "positions_waiting": max((row.get("positions_waiting", 0) for row in ticks), default=0),
        "slow_saves": len(events("slow_save")), "knockouts": felt["knockouts"], "errands": felt["errands"],
        "enemies_beaten": len(events("gameplay_saved")), "pings_lost": felt["pings_lost"], "kinds": felt["kinds"],
        "stop_s": round(leaving, 1), "stopped_clean": gateway.returncode == 0,
        "saves": len(saves), "unreadable_saves": unread,
    }


def release_content(folder: Path) -> Path:
    """What a released server loads: data/content with data/release over it."""
    if not folder.is_dir():
        shutil.copytree(CONTENT, folder)
        shutil.copytree(CONTENT.parent / "release", folder, dirs_exist_ok=True)
    return folder


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--bin", type=Path, required=True, help="folder with osfr-gateway and osfr-swarm")
    parser.add_argument("--gateway", type=Path, help="another osfr-gateway, to compare two builds")
    parser.add_argument("--out", type=Path, required=True, help="a new folder for logs, saves and results")
    parser.add_argument("--mode", choices=("mixed", "spread", "crowd", "fight", "errands", "both"), default="mixed")
    parser.add_argument("--steps", default="50,100,200,400,800")
    parser.add_argument("--seconds", type=int, default=60)
    parser.add_argument("--join-per-second", type=float, default=8)
    parser.add_argument("--terrain", type=Path)
    parser.add_argument("--gateway-args", default="", help="more options for the gateway, in one text")
    parser.add_argument("--door", action="store_true", help="ask first, as the login server does, whether the server is full or overloaded")
    parser.add_argument("--accounts", type=int, default=0, help="accounts in the file, if more than the players")
    parser.add_argument("--account-writes", action="store_true", help="a new account file every half second")
    parser.add_argument("--places", type=int, help="max_players of the server; else room for all")
    parser.add_argument("--sample", action="store_true", help="macOS: a 15 s profile of the full server")
    args = parser.parse_args()
    args.out = args.out.resolve()
    args.out.mkdir(parents=True, exist_ok=True)
    args.content = release_content(args.out / "content")
    for count in map(int, args.steps.split(",")):
        row = step(args, count)
        with (args.out / "results.jsonl").open("a") as out:
            out.write(json.dumps(row) + "\n")
        print(json.dumps(row), flush=True)
        if "broke" in row or row["in_at_end"] < count * 0.9:
            print("It broke here; the larger steps are left out.")
            break
    return 0


if __name__ == "__main__":
    sys.exit(main())
