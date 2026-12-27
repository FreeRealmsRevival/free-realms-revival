---
type: design
section: Design
updated: 2026-12-27
---
# Saves and Crashes

What a player can lose when the server stops without warning. Written 2026-12-26 for the server after 0.7.3. Checked in the code
(`game_store.rs`, `position_saves.rs`, `character_store.rs`, `osfr-gateway.rs`) and with `scripts/stress/kill.py`.

## The promise

| What | 0.7.3 | Now |
|---|---|---|
| Items, coins, quests, levels, friends, a change of zone, leaving | in the file before the player is told | the same |
| Where a player stands | at most 5 s old | at most 5 s old, plus the time a slow disk keeps the writer busy |
| A trade between two characters | both sides or neither | the same |
| A gift or reward by claim | once | the same |

"In the file" means: the new save is written beside the old one, flushed to the disk (`sync_all`), then renamed over it. So a save is
always a whole old one or a whole new one.

- **The server program dies** (a crash, `kill -9`): nothing is lost except the last seconds of walking.
- **The power fails:** the files themselves are flushed, but not the folder that names them. On the usual Linux file system (ext4) the
  last renames can be missing, a few seconds at most, always the newest ones first, so the order stays right. This was so in 0.7.3, too.
  Not tried: we have never cut the power of a computer for a test.

## Position saves beside the loop

The loop used to wait for the disk at each save, and most saves only hold a new position. Those go to one writer thread now.

- Whoever reads or writes a character's file through `game_store` first drops or writes the position that waits. So an old position never
  lands on a newer save, and nobody who leaves and comes back finds an older state.
- A position that waits is replaced by the next one of the same player. A slow disk makes them rarer; no queue grows.
- When such a save fails, the player's session ends with the usual message, one tick later than before.
- Leaving saves everything at once, on the loop, as before.

## Trades

The journal `trade-<session>-<a>-<b>.json` holds both new saves. It is written and flushed first, then the two saves, then it is
removed. At the start the server finishes a whole journal and deletes a torn one. Neither player may play before that.

## Test

`python3 scripts/stress/kill.py --bin FOLDER --out FOLDER` lets bots trade, fight and earn, kills the server in the middle, every second
time while a trade is being written, starts it again and compares all saves with what the players had been told.

## Going back to an older server

Go back only with the copy that the new version makes, never by putting single files back. The numbers of characters
and accounts go on: an old account file beside newer saves gives a new player somebody else's character. Servers up to
0.7.3 also open an account file of at most 1 MiB, and some newer saves they cannot read at all.

`older_world.rs` makes that copy at the first start on a world of an older version, before anything is written:

- **All of it:** accounts, characters, houses, guilds and the rest of `state/`. `freerealms-server` adds its settings
  and keys, so its `restore` takes the folder: `backups/freerealms-from-0.7-or-older-<date>`. The launcher and the phone
  have `server/world-from-0.7-or-older-<date>`; to go back, put its `state` in the place of `server/state`.
- **Which version:** worlds up to 0.7.3 do not say who wrote them. From 0.8.0 on `state/world-format.json` does.
- **Whole or not at all:** the folder is called `.partial` until all of it is on the disk. One that was cut off is made
  again.
- **Once:** not with every release, only when `FORMAT` goes up, and again if an older server was on the world since. No
  program of ours overwrites or deletes it.
- **No room, no start:** the server says how much is needed and leaves the world as it is.
- **One set of data:** the cloud installer backs up before an update, for its own way back. If those files are the same,
  the copy shares them (hard links), and the nightly cleaning of old backups does not touch the copy.

What was played since the update is lost on the way back. The copy holds the same private data as the world, so an
account removed later is still in it: a host who has settled on the new version may delete it.

Tried with the public 0.7.3 server for macOS and ten bots: played there, updated, played, went back with the copy, played
there again, updated again; and with a full disk.
