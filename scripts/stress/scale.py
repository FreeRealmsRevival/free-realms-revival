#!/usr/bin/env python3
"""How many players does one server hold? Starts a scratch gateway on this computer, lets
`osfr-swarm` play on it, and writes one row of numbers per step. macOS and Linux.

    python3 scripts/stress/scale.py --bin TARGET/release --out DIR --mode mixed --steps 50,100,200

Modes: spread (all over the overworld), crowd (all within 40 m in Sanctuary), fight (groups of four on the
overworld's always-on enemies), mixed (half spread, a quarter each of the others).
Never points at another computer: the swarm refuses that."""
from __future__ import annotations

import argparse
import json
import math
import os
import random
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
    enemies = [row for row in json.loads((CONTENT / "field_enemies.json").read_text("utf-8"))["enemies"]
               if not row.get("quest_ids") and int(row.get("level", 1)) <= 5]
    rows = []
    for n in range(count):
        kind = mode if mode != "mixed" else ("spread", "crowd", "spread", "fight")[n % 4]
        if kind == "spread":
            rows.append({"at": rng.choice(spots), "radius": 30})
        elif kind == "crowd":
            angle, far = rng.uniform(0, math.tau), 40 * math.sqrt(rng.random())
            at = [SANCTUARY[0] + far * math.cos(angle), SANCTUARY[1], SANCTUARY[2] + far * math.sin(angle)]
            rows.append({"at": at, "radius": 10})
        else:
            enemy = enemies[n // (16 if mode == "mixed" else 4) % len(enemies)]
            x, y, z = enemy["position"]
            rows.append({"at": [x + rng.uniform(-3, 3), y, z + rng.uniform(-3, 3)], "radius": 2,
                         "target": enemy["guid"]})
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


def step(args, count: int) -> dict:
    run = args.out / f"{args.mode}-{count}"
    run.mkdir(parents=True)
    (run / "plan.json").write_text(json.dumps(plan(args.mode, count)), "utf-8")
    (run / "key").write_bytes(os.urandom(32))
    swarm = [str(args.bin / "osfr-swarm"), "--count", str(count), "--plan", str(run / "plan.json")]
    subprocess.run([*swarm, "--make-store", str(run / "accounts.json")], check=True)
    log = (run / "gateway.log").open("w")
    command = [str(args.gateway or args.bin / "osfr-gateway"), "127.0.0.1:0", "--state", str(run / "state/character.json"),
               "--account-store", str(run / "accounts.json"), "--content", str(CONTENT),
               "--handoff-key-file", str(run / "key"), "--security-log", str(run / "security.jsonl"),
               "--max-sessions", str(min(1024, count + 8)), "--tick-stats-seconds", "10", "--stop-with-stdin",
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

    try:
        for _ in range(1200):
            if events("listening") or gateway.poll() is not None:
                break
            time.sleep(0.1)
        address = events("listening")[0]["address"]
        time.sleep(1)
        idle_mb = usage(gateway.pid)[1]
        limit = count / args.join_per_second + args.seconds + 400
        player = subprocess.Popen(
            [*swarm, "--gateway", address, "--account-store", str(run / "accounts.json"),
             "--handoff-key-file", str(run / "key"), "--seconds", str(args.seconds),
             "--join-per-second", str(args.join_per_second)], stdout=subprocess.PIPE, text=True)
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
        "tick_ms": {"p50": middle("tick_p50_us"), "p99": top("tick_p99_us"), "max": top("tick_max_us")},
        "ticks_per_s": round(sum(row["ticks"] for row in ticks) / seconds, 1),
        "cores": round(cores, 2), "idle_mb": round(idle_mb), "mb": round(peak),
        "down_kbit_s": round(felt["player_down_bytes_s"] * 8 / 1000, 1),
        "up_kbit_s": round(felt["player_up_bytes_s"] * 8 / 1000, 1),
        "down_packets_s": round(felt["player_down_packets_s"], 1),
        "saves_per_s": round(written / seconds, 1),
        "save_ms": round(sum(row.get("save_total_us", 0) for row in ticks) / 1000 / written, 2) if written else None,
        "save_max_ms": top("save_max_us") if written else None,
        "save_share": round(sum(row.get("save_total_us", 0) for row in ticks) / 1e6 / seconds, 3),
        "slow_saves": len(events("slow_save")), "knockouts": felt["knockouts"],
        "stop_s": round(leaving, 1), "stopped_clean": gateway.returncode == 0,
        "saves": len(saves), "unreadable_saves": unread,
    }


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--bin", type=Path, required=True, help="folder with osfr-gateway and osfr-swarm")
    parser.add_argument("--gateway", type=Path, help="another osfr-gateway, to compare two builds")
    parser.add_argument("--out", type=Path, required=True, help="a new folder for logs, saves and results")
    parser.add_argument("--mode", choices=("mixed", "spread", "crowd", "fight"), default="mixed")
    parser.add_argument("--steps", default="50,100,200,400,800")
    parser.add_argument("--seconds", type=int, default=60)
    parser.add_argument("--join-per-second", type=float, default=8)
    parser.add_argument("--terrain", type=Path)
    parser.add_argument("--gateway-args", default="", help="more options for the gateway, in one text")
    parser.add_argument("--sample", action="store_true", help="macOS: a 15 s profile of the full server")
    args = parser.parse_args()
    args.out = args.out.resolve()
    args.out.mkdir(parents=True, exist_ok=True)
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
