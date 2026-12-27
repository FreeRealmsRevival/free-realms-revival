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

Servers up to 0.7.3 open an account file of at most 1 MiB; a larger one stops their start. The first save by a newer
server therefore keeps the last file of the older one as `state/identity.accounts.older.json`. To go back, stop the
server and put that file in the place of `state/identity.accounts.json`. Accounts and characters made since are then
missing. While the present file is under 1 MiB the older server opens it as it is, and the copy is not needed. The copy
holds the same private data as the account file, so an account removed later is still in it: a host who has settled on
the new version may delete it.
