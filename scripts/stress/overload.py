"""Prove what an overloaded server does, on this Mac only: bots play, the server's processor is taken away
(`taskpolicy -b`: the slow cores only) and given back, and other bots knock at the door before, during and after.

    python3 scripts/stress/overload.py --bin FOLDER --out NEW_FOLDER [--players 100] [--terrain DIR]

Good: nobody who plays is lost, the newcomers are turned away only while the server cannot keep up."""
from __future__ import annotations

import argparse
import json
import os
import subprocess
import time
from pathlib import Path

import scale

KNOCKERS = 5


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--bin", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--players", type=int, default=100)
    parser.add_argument("--squeeze", type=int, default=60, help="seconds on the slow cores")
    parser.add_argument("--terrain", type=Path)
    args = parser.parse_args()
    out = args.out.resolve()
    out.mkdir(parents=True)
    content = scale.release_content(out / "content")
    everybody = args.players + 3 * KNOCKERS
    (out / "plan.json").write_text(json.dumps(scale.plan("mixed", everybody)), "utf-8")
    (out / "key").write_bytes(os.urandom(32))
    accounts, log = out / "accounts.json", out / "gateway.log"
    swarm = [str(args.bin / "osfr-swarm"), "--plan", str(out / "plan.json")]
    subprocess.run([*swarm, "--count", str(everybody), "--make-store", str(accounts), "--content", str(content),
                    "--saves", str(out / "state/characters")], check=True)
    command = [str(args.bin / "osfr-gateway"), "127.0.0.1:0", "--state", str(out / "state/character.json"),
               "--account-store", str(accounts), "--content", str(content), "--handoff-key-file", str(out / "key"),
               "--security-log", str(out / "security.jsonl"), "--max-sessions", str(everybody + 8),
               "--tick-stats-seconds", "5", "--stop-with-stdin"]
    if args.terrain:
        command += ["--terrain", str(args.terrain)]
    with log.open("w") as file:
        gateway = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=file, stderr=file)
    began = time.monotonic()

    def say(what: str, **more) -> None:
        print(json.dumps({"s": round(time.monotonic() - began), "what": what, **more}), flush=True)

    def events(name: str) -> list[dict]:
        rows = (line for line in log.read_text("utf-8", "replace").splitlines() if f'"event":"{name}"' in line)
        return [json.loads(row) for row in rows]

    def until(name: str, count: int, seconds: float) -> bool:
        end = time.monotonic() + seconds
        while len(events(name)) < count and gateway.poll() is None and time.monotonic() < end:
            time.sleep(0.2)
        return len(events(name)) >= count

    def play(first: int, count: int, seconds: int) -> subprocess.Popen:
        return subprocess.Popen([*swarm, "--gateway", address, "--account-store", str(accounts), "--handoff-key-file",
                                 str(out / "key"), "--first", str(first), "--count", str(count), "--seconds",
                                 str(seconds), "--door", "yes"], stdout=subprocess.PIPE, text=True)

    def knock(when: str, turn: int) -> dict:
        rows = play(args.players + turn * KNOCKERS, KNOCKERS, 1).communicate(timeout=300)[0].splitlines()
        row = json.loads(rows[-1])
        say(f"knock {when}", let_in=row["in_at_end"], turned_away=row["refused"])
        return row

    try:
        if not until("listening", 1, 120):
            raise SystemExit("the server did not start")
        address = events("listening")[0]["address"]
        players = play(0, args.players, args.squeeze + 150)
        players.stdout.readline()
        say("all in")
        before = knock("before", 0)
        early = len(events("server_busy"))
        subprocess.run(["/usr/sbin/taskpolicy", "-b", "-p", str(gateway.pid)], check=True)
        say("squeezed")
        closed = until("server_busy", early + 1, args.squeeze)
        say("door closed" if closed else "door did not close")
        during = knock("during", 1)
        time.sleep(max(0, args.squeeze - 15))
        subprocess.run(["/usr/sbin/taskpolicy", "-B", "-p", str(gateway.pid)], check=True)
        say("released")
        opened = until("server_busy_over", early + 1, 90)
        say("door open" if opened else "door still closed")
        after = knock("after", 2)
        end = json.loads(players.stdout.readlines()[-1])
        ticks = [(row["tick_p50_us"] // 1000, row["tick_p99_us"] // 1000) for row in events("tick_stats")]
        good = (not early and closed and opened and end["in_at_end"] == args.players and not end["lost"]
                and before["in_at_end"] == after["in_at_end"] == KNOCKERS and during["in_at_end"] == 0)
        say("end", still_in=end["in_at_end"], lost=end["lost"], ping_ms=end["ping_ms"],
            closed=len(events("server_busy")), opened=len(events("server_busy_over")), ticks_ms=ticks, good=good)
        return 0 if good else 1
    finally:
        gateway.stdin.close()
        try:
            gateway.wait(timeout=120)
        except subprocess.TimeoutExpired:
            gateway.kill()


if __name__ == "__main__":
    raise SystemExit(main())
