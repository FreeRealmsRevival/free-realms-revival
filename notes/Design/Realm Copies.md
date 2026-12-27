---
type: design
updated: 2026-12-27
status: accepted for 0.8.1; steps 1 to 3 written, see the last section
---
# Realm copies

How one community server grows past what one game server process holds. Off by default: `worlds = 1` is today's server, unchanged. Numbers are from simulated players on one fast Mac. Everything marked (R) is our own choice, not a fact about the original game.

## Why, and when not
The game server does its work in one loop, so it uses one processor core. More cores do not help one process; a second process does. One process first: on 27 December 100 simulated players walked, travelled and fought with 0.41 of a fast core, in three runs of three. Copies are for hosts who fill that, not for the ordinary host.

## What it is
`freerealms-server` starts N game servers ("copies") beside its one login server. Each has its own port and the whole world. A player is in exactly one copy and sees only the players there. The login server picks the copy and puts its address into the character's login reply, which already carries an address. The client needs no change, and the launcher none either, except that the host opens one more UDP port and one more TCP port for the card game per copy.

We found no message with which the original client moves to another server address while it plays; the only place we know is the login reply (`SendPacketLogin` 00acdf30, `CompleteConnectionSetup` 00938a50). So changing copies means leaving the game and pressing PLAY. This is the main limit of the whole design.

## How friends end up together
1. The login server asks, in this order (R): the copy where the character was less than five minutes ago (a lost line); the copy with most of the player's friends and guild members in it; the fullest copy below 70 % of its places, so that the world does not feel empty; any copy with a place.
2. A copy keeps some places (R: one in ten) for friends of those inside.
3. The friends list shows friends in other copies as online, with "in world 2". "Go to friend" then answers in chat: "Ann is in world 2. Leave the game and press PLAY to join."; the next login within five minutes goes there if it has a place, and says so if not.

## Shared and not shared

| Shared by all copies | First version | Later |
|---|---|---|
| Accounts, bans, roles; gift and redeem codes; limited shop stock; marketplace sales | yes: every change already reads the file again under a lock between programs (`AccountStoreLock`) | |
| Character: items, coins, quests, pets, house | yes, one file, one copy at a time | |
| Friends and ignore list | yes, one file for each character; who is online comes from each copy's report | |
| A friend request, or mail, to somebody in another copy | no: "is in world 2, try again later" | through a small mail folder |
| Private messages | no: "is in world 2" | through the same folder |
| Guilds, list of open houses, community goals and task boards, card tournaments, leaderboards | **one writer needed**, see below | |
| Groups, trades, battles, duels, races, public chat | never across copies | |
| Creatures, cakes, boom boxes | each copy its own | |

**The rule against doubled items.** Today one lock gives a game server the whole folder of characters. With copies each character gets its own lock file, held as long as the character plays. The system releases it when a process dies, so there is no timer that could hand out a character twice. A copy that cannot get the lock refuses the login; the login server has asked before, so the player hears "still in world 1" from the launcher. A trade is always between two characters in the same copy, and its journal names the copy, which alone finishes it. A copy that starts takes only journals whose two characters it can lock.

The same lock guards what others write into a character's own files. A copy that wants to change the friends list or the mailbox of somebody who is not
inside takes that character's lock first, and gives it back at once. Is it held, the player is in another copy and the sender is told so.

**Files of the whole world with one writer.** Guilds, open houses, goals, tournaments and leaderboards are kept in memory or written whole by one game
server today. Two writers would lose changes. First version (R): copy 1 owns them. In the other copies guilds and leaderboards can be read; changing a
guild, opening a house to visitors, tournaments and community goals answer "only in world 1". That is honest and small, but players will notice it. Each
of these files can later get the treatment that shop stock has already: read again under a lock for every change.

## Failure cases
- A copy crashes: its players lose what they lose today (five seconds of place and wounds). Their locks are free at once; the login server sends them to a copy with a place. The others play on.
- The login server stops: those inside play on, nobody new gets in, as today.
- A copy hangs but lives: it keeps its locks. The supervisor ends a copy whose report is 30 seconds old (R), and only then are its characters free.
- An update or a backup needs all copies stopped. The backup takes all locks, and so notices if one still runs.

## What a small host gets
A computer with 2 cores and 2 GB: nothing, and the server should say so. One copy needs about 830 MB and 6 MB for each player; two would fill the memory, and login server, copies and system would share two cores. The setup refuses more copies than cores minus one, or than fit the memory (R).

**The shapes of walls, rocks and buildings read from the disk when needed** (`--paged-terrain`; the ground itself stays in memory): in one run with 40 players the server used 550 MB instead of 1,048 MB, and answered as fast (middle 25 ms both, on a slowed processor). That helps every small host more than copies do. Whether it becomes the default is a separate decision, after three
runs with 100 players who walk and change areas. Those runs are still owed; nothing in this design waits for them.

## Later: areas on different machines
Several machines need one place that can say yes to only one of them. A shared folder over the network cannot: its locks are not reliable. The candidate is one PostgreSQL database for characters, the owner of each character, guilds and the marketplace, with each trade as one transaction. Files stay the default for everybody on one machine. An area could then belong to one machine, but the client still changes machines only through a login, so walking from one area to the next would mean a restart of the game. Therefore: battles and dungeons cannot move out of the process either, unless a small relay stands in front and keeps the player's one connection while it passes the messages to the right process. That relay is the real first step to areas; copies do not need it, and nothing in copies stands in its way.

## Smallest useful first step
1. A lock for each character instead of one for the folder. Useful by itself, no visible change.
2. `copies = 2` on one machine: the login server chooses, each copy reports who is inside, the files with one writer belong to copy 1.
3. Friends in other worlds shown as online, and the next login goes to them.
4. Trial with 2 × 100 simulated players, a kill of one copy in the middle, and two real clients.

**Recommendation:** build step 1 to 3 only when a real server is full. Until then `--paged-terrain`, the clear refusal at a full server, and hosting advice help more people.

## As built (27 December)
Code: `playing.rs` (locks), `osfr_gateway/copies.rs`, `places.rs` (`Copies`), `freerealms_server/run.rs`. Proof: `scripts/stress/copies.py`. What differs from the text above:
- The setting is `worlds` with `worlds_port`; players read "world 2".
- The list of open houses is written by every world under a lock. Only clubs, community goals and events belong to world 1.
- Only a friend is told in which world somebody is. "Go to friend" and the next login that follows it are not built: friends in a world draw a player there at every PLAY in any case.
- Each world finishes the trades that a killed one left, when somebody wants one of the two characters.
- A login ticket is good for one world only, and a kick reaches the others through a small file beside the locks.
- Card tournaments and leaderboards are not on this branch. When both are joined they need "only in world 1" too (`playing::is_first`).
