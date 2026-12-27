"""Everybody wants in at once, through the real login server, on this computer only.

    python3 scripts/stress/rush.py --bin FOLDER --out NEW_FOLDER [--players 100] [--within 120] [--terrain DIR]

Each bot does what a launcher and its game do (`osfr-swarm --broker`), and whoever is refused tries again after five
seconds. A login server built for a test can be told to see other addresses (`--seen many` or `one`), since this
computer has only one."""
from __future__ import annotations

import argparse
import json
import os
import subprocess
import time
from pathlib import Path

import scale


def tables(folder: Path) -> None:
    """The smallest tables with which the login server starts, made up here."""
    (folder / "CharacterCreate").mkdir(parents=True)
    model = ["0"] * 17
    model[0], model[1], model[5], model[13] = "1", "person.adr", "1", "1"
    (folder / "Models.txt").write_text("^".join(model))
    for name, row in (("Head", "1^head.adr^"), ("Hair", "2^hair.adr^"), ("ModelCustomization", "1^beard.adr^"),
                      ("FacePaint", "0^none^"), ("SkinTone", "1^skin.adr^")):
        (folder / f"CharacterCreate/{name}Mappings.txt").write_text(row)
    rows = []
    for item, slot in ((201, 5), (189, 4), (199, 3)):
        row = ["0"] * 42
        row[0], row[12], row[17], row[16], row[18], row[41] = str(item), str(slot), "1", "item.adr", "cloth", "tint"
        rows.append("^".join(row))
    (folder / "CharacterCreate/ItemDefinitions.txt").write_text("\n".join(rows))


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--bin", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--players", type=int, default=100)
    parser.add_argument("--within", type=float, default=120, help="seconds in which all of them press PLAY")
    parser.add_argument("--seen", choices=("many", "one"))
    parser.add_argument("--terrain", type=Path)
    args = parser.parse_args()
    out = args.out.resolve()
    out.mkdir(parents=True)
    content = scale.release_content(out / "content")
    tables(out / "resources")
    (out / "plan.json").write_text(json.dumps(scale.plan("mixed", args.players)), "utf-8")
    for name, size in (("key", 32), ("login-key", 16), ("server.id", 32)):
        (out / name).write_bytes(os.urandom(size))
    accounts = out / "identity.accounts.json"
    swarm = [str(args.bin / "osfr-swarm"), "--count", str(args.players), "--plan", str(out / "plan.json")]
    subprocess.run([*swarm, "--make-store", str(accounts), "--keys", "yes", "--content", str(content), "--saves",
                    str(out / "state/characters")], check=True, stdout=subprocess.DEVNULL)
    env = dict(os.environ, **({"OSFR_LAB_SEEN": args.seen} if args.seen else {}))
    programs = []

    def start(name: str, event: str, *options: str) -> dict[str, str]:
        log = out / f"{name}.log"
        with log.open("w") as file:
            program = subprocess.Popen([str(args.bin / name), *options, "--stop-with-stdin"], env=env,
                                       stdin=subprocess.PIPE, stdout=file, stderr=file)
        programs.append(program)
        for _ in range(600):
            rows = [json.loads(row) for row in log.read_text("utf-8", "replace").splitlines() if row.startswith("{")]
            found = {row["event"]: row["address"] for row in rows if row.get("event", "").endswith("listening")}
            if event in found:
                return found
            if program.poll() is not None:
                raise SystemExit(f"{name} did not start, see {log}")
            time.sleep(0.1)
        raise SystemExit(f"{name} did not start in time, see {log}")

    try:
        game = start("osfr-gateway", "listening", "127.0.0.1:0", "--state", str(out / "state/character.json"),
                     "--account-store", str(accounts), "--content", str(content), "--handoff-key-file", str(out / "key"),
                     "--max-sessions", str(args.players + 8), "--tick-stats-seconds", "10",
                     *(["--terrain", str(args.terrain)] if args.terrain else []))["listening"]
        login = start("osfr-login", "auth_listening", "--bind", "127.0.0.1:0", "--auth-bind", "127.0.0.1:0", "--gateway",
                      game, "--resources", str(out / "resources"), "--state", str(out / "state/character.json"),
                      "--identity", str(out / "identity.json"), "--account-store", str(accounts), "--key-file",
                      str(out / "login-key"), "--handoff-key-file", str(out / "key"), "--server-id-file",
                      str(out / "server.id"), "--authenticated")
        rows = subprocess.run([*swarm, "--gateway", game, "--account-store", str(accounts), "--handoff-key-file",
                               str(out / "key"), "--broker", login["auth_listening"], "--login", login["listening"],
                               "--login-key", str(out / "login-key"), "--seconds", "5", "--join-per-second",
                               str(args.players / args.within)], stdout=subprocess.PIPE, text=True, check=True).stdout
        all_in, end = (json.loads(row) for row in rows.splitlines())
        waited = {name: round(value / 1000) if name != "count" else value for name, value in end["login_ms"].items()}
        print(json.dumps({"players": args.players, "within_s": args.within, "seen": args.seen or "one, this computer",
                          "everybody_in_after_s": round(all_in["seconds"] - 10), "in_at_end": end["in_at_end"],
                          "from_play_to_world_s": waited, "never_got_in": end["refused"], "lost": end["lost"],
                          "tried_again": end["tried_again"]}))
        return 0 if end["in_at_end"] == args.players else 1
    finally:
        for program in reversed(programs):
            program.stdin.close()
            program.wait(timeout=60)


if __name__ == "__main__":
    raise SystemExit(main())
