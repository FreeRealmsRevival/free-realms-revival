#!/usr/bin/env python3
"""Does the game server read the memory limit of its service on a real Linux as the system itself counts it, and does
its door close before the limit? For a Linux with systemd, sudo without a password and, for the second part, Docker.

    python3 scripts/stress/linux_memory.py --bin TARGET/release --out DIR [--image ubuntu:24.04]

`--bin` holds osfr-gateway and osfr-swarm. Each part starts the server twice in one group, so that the second start
finds its files in the system's memory (`active_file`), lets 12 simulated players in, and compares what the server
says with the figures of the group. The last part gives it so little that the door must close. Ends with 1 when one
of these is wrong."""
from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import scale

PLAYERS = 12
GROUPS = Path("/sys/fs/cgroup")
UNIT = "free-realms-memory-check"


def group(folder: Path) -> dict:
    """The system's own figures, read from outside."""
    number = lambda name: int((folder / name).read_text())
    stat = dict(line.split() for line in (folder / "memory.stat").read_text().splitlines())
    row = {"max": number("memory.max"), "current": number("memory.current"),
           "inactive_file": int(stat["inactive_file"]), "active_file": int(stat["active_file"])}
    row["needed"] = row["current"] - row["inactive_file"] - row["active_file"]
    row["left_percent"] = round(100 * (1 - row["needed"] / row["max"]), 1)
    return row


def events(log: Path) -> list[dict]:
    rows = []
    for line in log.read_text("utf-8", "replace").splitlines() if log.exists() else []:
        try:
            rows.append(json.loads(line))
        except json.JSONDecodeError:
            pass
    return [row for row in rows if isinstance(row, dict)]


def run(args, name: str, limit: int, image: str | None) -> dict:
    """Two starts of the server in one group of `limit` bytes. What it said, and what the system counted."""
    out = args.out / name
    out.mkdir(parents=True)
    swarm = [str(args.bin / "osfr-swarm"), "--count", str(PLAYERS), "--plan", str(out / "plan.json")]
    (out / "plan.json").write_text(json.dumps(scale.plan("mixed", PLAYERS)), "utf-8")
    (out / "key").write_bytes(os.urandom(32))
    subprocess.run([*swarm, "--make-store", str(out / "accounts.json"), "--content", str(args.content),
                    "--saves", str(out / "state/characters")], check=True)
    server = [str(args.bin / "osfr-gateway"), "127.0.0.1:20941", "--state", str(out / "state/character.json"),
              "--account-store", str(out / "accounts.json"), "--content", str(args.content),
              "--handoff-key-file", str(out / "key"), "--max-sessions", "40", "--seconds"]
    (out / "run.sh").write_text(
        f"{' '.join(server)} 15 > {out}/first.log 2>&1\nexec {' '.join(server)} 100 > {out}/second.log 2>&1\n")
    me = f"{os.getuid()}:{os.getgid()}"
    if image:
        subprocess.run(["docker", "run", "--detach", "--name", UNIT, "--network", "host", "--memory", str(limit),
                        "--memory-swap", str(limit), "--user", me, "--volume", f"{args.bin}:{args.bin}:ro",
                        "--volume", f"{args.out}:{args.out}", image, "sh", str(out / "run.sh")], check=True)
        number = subprocess.run(["docker", "inspect", "--format", "{{.State.Pid}}", UNIT],
                                check=True, capture_output=True, text=True).stdout.strip()
        folder = GROUPS / Path(f"/proc/{number}/cgroup").read_text().strip().split("::/")[1]
    else:
        subprocess.run(["sudo", "systemd-run", "--collect", f"--unit={UNIT}", f"--uid={os.getuid()}",
                        f"--gid={os.getgid()}", f"--property=MemoryMax={limit}", "--property=MemorySwapMax=0",
                        "/bin/sh", str(out / "run.sh")], check=True)
        folder = GROUPS / "system.slice" / f"{UNIT}.service"
    try:
        for _ in range(900):
            if any(row.get("event") == "listening" for row in events(out / "second.log")):
                break
            time.sleep(0.1)
        time.sleep(3)
        idle = group(folder)
        player = subprocess.Popen(
            [*swarm, "--gateway", "127.0.0.1:20941", "--account-store", str(out / "accounts.json"),
             "--handoff-key-file", str(out / "key"), "--seconds", "25", "--join-per-second", "4"],
            stdout=subprocess.PIPE, text=True)
        # Once a second, so that the system's figure and the server's belong to the same moment.
        pairs, full, seen = [], idle, 0
        while player.poll() is None:
            time.sleep(0.2)
            told = [row for row in events(out / "second.log") if row.get("event") == "memory"]
            now = group(folder)
            full = max(full, now, key=lambda row: row["needed"])
            if len(told) > seen:
                seen = len(told)
                pairs.append({"server": told[-1]["left_percent"], "system": now["left_percent"]})
        played = json.loads(player.stdout.read().splitlines()[-1])
    finally:
        stop = ["docker", "rm", "--force", UNIT] if image else ["sudo", "systemctl", "stop", UNIT]
        subprocess.run(stop, check=False, stdout=subprocess.DEVNULL)
    said = [row for log in ("first.log", "second.log") for row in events(out / log)
            if row.get("event") in ("memory", "server_short_of_memory", "server_has_little_memory", "listening")]
    return {"part": name, "limit_mb": limit // 10**6, "idle": idle, "with_players": full, "pairs": pairs,
            "server_said": said, "in_at_end": played["in_at_end"], "lost": played["lost"]}


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--bin", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--image", help="also in Docker, in this image; its system must be as new as the one that built the server")
    args = parser.parse_args()
    args.bin, args.out = args.bin.resolve(), args.out.resolve()
    args.out.mkdir(parents=True)
    args.content = scale.release_content(args.out / "content")
    parts = [run(args, "systemd", 2560 * 2**20, None)]
    if args.image:
        parts.append(run(args, "docker", 2560 * 2**20, args.image))
    # Now with 7 % to spare when all are in: the door has to close.
    parts.append(run(args, "small", int(parts[0]["with_players"]["needed"] / 0.93), None))
    wrong = []
    for part in parts:
        print(json.dumps(part, indent=1), flush=True)
        if not part["pairs"] and part["part"] == "small":
            wrong.append("small: the server said nothing about its memory while players came")
        if not any(row["event"] == "memory" for row in part["server_said"]):
            wrong.append(f"{part['part']}: the server never read its limit")
        # The server looks once a second, and four players may come meanwhile.
        allowed = max(4.0, 100 * 30 / part["limit_mb"])
        wrong += [f"{part['part']}: the server says {pair['server']} % left, the system {pair['system']} %"
                  for pair in part["pairs"] if abs(pair["server"] - pair["system"]) > allowed]
        short = any(row["event"] == "server_short_of_memory" for row in part["server_said"])
        if short != (part["part"] == "small"):
            wrong.append(f"{part['part']}: the door {'closed with plenty of memory' if short else 'did not close'}")
        if part["in_at_end"] != PLAYERS:
            wrong.append(f"{part['part']}: {part['in_at_end']} of {PLAYERS} players in at the end")
    print("\n".join(wrong) or "The server's readings are the system's.")
    return 1 if wrong else 0


if __name__ == "__main__":
    sys.exit(main())
