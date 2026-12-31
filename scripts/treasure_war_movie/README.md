# The Treasure War movie

`game_treasurewar.as` is the whole movie: one frame of ActionScript 2 that draws the table, asks
the client for card pictures and words by id, and talks to the server over the Flash minigame
channel. The server side is `prototype/osfr-tools/src/treasure_war_table.rs`, which lists the
messages.

Retail played Treasure War in a card client built into the game, on data only its own servers
held. That data is gone, so this movie and the server's rules stand in for it. The look is ours,
not retail's.

## Build

    python -I build.py <java> <ffdec-cli.jar> <out>/game_treasurewar.gfx

Use absolute paths. `build.py` writes an empty one-frame SWF 8 and has JPEXS FFDec compile the
script into it. The output is a client asset: it goes into the launcher's fill pack, and is never
committed here.

## Status

Players have it: the launcher's fill pack v5 (`launcher/src/fill.rs`, `launcher/assets/fill-rows.txt`)
holds this movie, 10,305 bytes, and its load list `game_treasurewar.lst`. A changed movie needs a new
fill pack and new rows, so the client's copy and this script stay the same.

On 2026-12-31 a whole match was played and won with it in the 2014 client on Windows: the offer, the deal, hovering
and playing cards, taking treasures, the results and the way back to the world. So `data/content/treasure_war.json` has
`"open": true`. Known flaw: a card's picture fills only the left half of its frame.
