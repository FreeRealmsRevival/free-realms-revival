# Host a server from the command line

`freerealms-server` runs a Free Realms Revival server without the launcher, on Windows, Linux or a Mac. It's for a
computer that stays on, such as a spare PC or a rented server. To play with friends for an evening, use **Host** in
the launcher instead. It's easier.

**Never rented a server before?** [Rent a server for your realm](hosting/README.md) walks you through it step by step.

This is an unofficial fan project, not affiliated with Daybreak Game Company or Sony.

> This is new. We've tested it on one Windows computer, without friends joining from other computers. On Linux, automatic tests
> run it on Ubuntu, but nobody has played on it with the real game yet. On a Mac, we've
> started and stopped it on one computer with Apple silicon. One player also played the real game there for a few minutes, with
> the same game servers started by the launcher. Nobody has joined a Mac server from another computer, and nobody has run it
> on an Intel Mac.

## What you need

- **The server download** for your system, from our
  [download page](https://freerealmsrevival.github.io/free-realms-revival/download.html). Unpack all of it and keep the files
  together, because the programs only work with others from the same version.
- **Your own copy of the game**, installed by the launcher. The server copies a few things out of it: some
  tables from the `Resources` folder, the English text and a login key. We're not allowed to give you these. Your game is never changed.
- **The world content.** The Windows and Mac downloads include it. On Linux, `prepare.py` in the server download fetches it (about
  650 MB).

## Windows

Unpack `free-realms-server-windows-x86_64.zip`, then open PowerShell in the folder with the programs.

```powershell
.\freerealms-server setup
.\freerealms-server run
```

`setup` asks what your server is called and who may join. It finds the launcher's copy of the game automatically. If your game is
somewhere else, add `--game "D:\Games\Free Realms"`.

Keep the window open while people play. **Ctrl+C** saves everything and stops. Type other commands in a second window.

The download doesn't include the shape of the land (570 MB). Without it, creatures may walk through hills. If you've played with the launcher on
this computer before, `setup` copies the land from there. Otherwise, copy the folder
`%LOCALAPPDATA%\FreeRealmsExpanded\server\terrain` from a computer that has it into your server folder.

**To update:** stop the server and make a backup first. An older version can't always open what a newer one has saved, so this
backup is the safe way back. See "Going back" under [Backups](#backups).

```powershell
.\freerealms-server stop
.\freerealms-server backup
```

Then unpack the new download over the old one, and add the new world content. You keep your players and settings.

```powershell
.\freerealms-server setup --yes --content content
```

## Mac

The download is `free-realms-server-macos-universal.zip`, for Apple Silicon and Intel, macOS 11 or later. It doesn't need Wine
or Rosetta 2. It's new: v0.5.1 and older versions don't have a Mac server.

Apple hasn't checked these programs, so macOS blocks them the first time. `READ-ME-FIRST.txt` in the download says how
to check the file and how to allow the programs. Nobody has tried those steps with a downloaded file yet. In Terminal,
in the unpacked folder:

```sh
./freerealms-server setup
./freerealms-server run
```

`setup` finds the launcher's copy of the game on this Mac automatically and copies the land from it too. If your game is somewhere
else, add the folder that contains `FreeRealms.exe`: `--game "/path/to/your/game/folder"`. Without the launcher's copy, the
land is missing, as in the Windows download. If the Mac goes to sleep, the realm stops. `caffeinate -i ./freerealms-server run` keeps it awake.

## Linux

Unpack the server download in `/opt`, and copy your game folder (the one with `FreeRealms.exe`) to the server. Then:

```sh
sudo useradd --system --home-dir /var/lib/free-realms-server --shell /usr/sbin/nologin free-realms
sudo install -d -m 700 -o free-realms -g free-realms /var/lib/free-realms-server

cd /opt/free-realms-server
sudo -u free-realms python3 prepare.py /var/lib/free-realms-server
sudo -u free-realms bin/freerealms-server setup --data /var/lib/free-realms-server --game /path/to/game/folder
sudo -u free-realms bin/freerealms-server run --data /var/lib/free-realms-server
```

It won't run as root. To start it automatically with the computer, use the systemd service from the download. The service runs without
special privileges and can only write to the server's own folder:

```sh
sudo cp free-realms-server.service /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now free-realms-server
journalctl -u free-realms-server -f
```

`sudo systemctl stop free-realms-server` saves everything first. If you write your own service, keep its
`KillMode=mixed` and `TimeoutStopSec=90`: they give the server time to save.

## How to type the commands

The examples below are short. On Windows, in PowerShell, put `.\` in front: `.\freerealms-server status`. On a
Mac, put `./` in front. On Linux, with the setup above, run them as the server's own user:

```sh
sudo -u free-realms /opt/free-realms-server/bin/freerealms-server status
```

## Who may join

A new server is private: only this computer can join. Stop the server, change it with `setup`, and run it again.

| Command | Who can reach it |
|---|---|
| `freerealms-server setup --private` | only this computer |
| `freerealms-server setup --friends` | your home network, or a VPN such as Tailscale. **Best for friends** |
| `freerealms-server setup --public --address YOUR-INTERNET-IP` | everyone on the internet |

Before you go public, know this:

- Everyone who joins can see your internet address.
- Strangers and bots will try the ports, day and night, and someone can flood your connection.
- The old game's traffic isn't encrypted.
- Use a rented server or a spare computer, not the one with your photos and passwords.

Open only these ports, and nothing else: **UDP 20041**, **UDP 20042**, **TCP 20043** and **TCP 17782**. The last one is for the
card game and the High Scores pages. If it stays closed, players who join don't get either one, but everything else works.

A second world on the same computer, or another program, may already use TCP 17782. Then the server starts without card
games and High Scores, and tells you so. Players who try a card game get a message. Both start on their own once the port is
free.

On a public server, only people you invite can make an account. `setup --anyone` changes that.

## Accept the terms

Before other people can join, you accept the [server operator terms](Server-operator-terms.md) once. In short: this is an
unofficial fan project, you pay for your server and are responsible for it, you sell nothing, donations only cover
what it costs and bring no benefit in the game, and you shut it down when a rights holder asks.

`setup` asks you. Without that, `run` writes the file `operator-terms.txt` beside `server.conf`, says what to do, and stops
without starting the server. When you have read them and accept them, change `accepted = false` to `accepted = true` in that
file, or type:

```sh
freerealms-server terms accept
```

**You already have a server from 0.7.4 or older?** After the update to 0.8.0 or newer it stops once at its start until you do this. Your
players and settings stay as they are. Going back to 0.7.4 works too: it does not look at the file. When a later version
changes the terms, you are asked again.

Where you cannot edit a file, set the environment variable `FREEREALMS_ACCEPT_TERMS` to the date of the version you accept, for
example `2026-12-27`. A script must not do this for somebody who has not read them.

A server only for your own computer never asks.

## Invite a friend

```sh
freerealms-server invite pip
```

This lets someone make an account with the name `pip`, and prints what to send them. They paste it into the launcher.
The launcher then shows a fingerprint. It must match the one you see.

## While it runs

```sh
freerealms-server status
freerealms-server players
freerealms-server say "Party at the castle!"
freerealms-server kick "Robin Tester"
freerealms-server ban "Robin Tester" --minutes 60 --reason "Be kind"
freerealms-server unban "Robin Tester"
freerealms-server stop
```

`freerealms-server help` lists every command. If your server is not in the usual folder (see the end of this page),
add `--data FOLDER` to each one, or set `FREEREALMS_SERVER_DATA` once.

## Be the admin

Nobody is an admin at first. Join your server once, then:

```sh
freerealms-server admin add YOUR-NAME
freerealms-server cheat "coins 1000"
```

An admin can do everything, so don't make anyone an admin unless you know them well. `cheat` works on your own character,
and only while you are playing.

## Choose the rules

`setup` asks whether you want to change the rules. You can also set just some of them while the server is stopped:

```sh
freerealms-server setup --yes --cheats on --starting-coins 500 --starting-station-cash 100 --xp-rate 200
```

| In `server.conf` | Flag | What it does |
|---|---|---|
| `cheats` | `--cheats on` or `off` | `off` (the default): only admins can cheat. `on`: see below. |
| `starting_coins` | `--starting-coins N` | Coins a new character starts with, 0 to 1000000. Empty or `game`: the normal amount (none). |
| `starting_station_cash` | `--starting-station-cash N` | The same for Station Cash. Empty or `game`: the normal welcome gift of 250. |
| `coin_rate`, `xp_rate` | `--coin-rate N`, `--xp-rate N` | Coins and XP earned by playing, in percent: 100 is normal, 200 is double, 1000 is the maximum. Trades, sales, refunds and codes don't change. |
| `team_dungeons` | `--team-dungeons on` or `off` | `on` (the default): groups can enter team dungeons. `off`: nobody can start one. |
| `team_size` | `--team-size N` | The most players in one team dungeon, 1 to 10 (the default is 10). A dungeon made for fewer players keeps its own limit. |
| `duels` | `--duels on`, `off` or `even` | `on` (the default): a player can challenge another one to a duel from the click wheel. Both have to agree, and nothing is won or lost. `off`: nobody can. `even`: they can, and a low level has the same chance as a high one. |
| `leaderboards` | `--leaderboards on` or `off` | `on` (the default): the High Scores page of a minigame shows the best scores and times of your players. The server shows them to any device that shares an internet address with somebody who is playing on it at that moment, and to nobody else. `off`: the pages are closed and no new runs are kept. What was saved stays in the `leaderboards` folder beside the character saves until you delete it. |
| `solo_achievements` | `--solo-achievements on` or `off` | `off` (the default): a dungeon's "Group:" achievement needs a full group. `on`: every clear counts, also with fewer players or alone. It also puts computer players at the card tables. Matches against them count for the card achievements that need an opponent, but not as wins. Achievements that players earn this way stay when you turn it off. |

To clear old leaderboards, stop the server and delete the files in the `leaderboards` folder that end in `.other-world`
(boards of a world that was here before this one) or `.damaged` (boards the server couldn't read). Deleting a character
takes it off the boards in use, but not out of those files.

A character gets its starting coins and Station Cash once, when it first enters the world. That includes a character made before you set the
numbers, if it never entered. A character that has already played never gets them, even if its old save only has pets or
houses, and changing the numbers later doesn't affect it. A player who deletes a
character and makes a new one gets them again, so players can collect large amounts that way.

**With cheats on,** every player can type these in chat, for their own character only:

- `realm level 10` sets the level of the job they are using
- `realm coins 500` gives coins
- `realm give 5` or `realm give 5 2` gives an item by its number
- `realm goto NAME`, `realm goto X Z` or `realm goto X Y Z` moves them within the zone, to a game character
  or a place

They can't do anything to another player, find or follow one, or use an admin's or moderator's powers. They can
still trade or give away what they get this way, like anything else they own.

**Cheats leave a permanent mark.** After you start the server with cheats on for the first time, `status` and your entry in the public list
say "cheats have been used" about this world, even after you turn them off, restore an older backup or
import a world. A character that used a cheat is marked too, including admins: see the last column of `players --all`. The marks are
plain files on your computer. They help an honest host tell players the truth. They aren't proof, because anyone
can change their own server and its files.

## Several worlds

**Most servers don't need this.** Know three things before you turn it on:

1. **What it does.** One game server uses one processor core. With `worlds = 2`, your computer runs two of them side by side, each with room for
   `max_players`. Everyone keeps the same account, characters, items and friends list. A character can only be in one world at a time.
2. **What doesn't cross worlds.** Players in different worlds can't see each other. They can't chat, send private messages, join a group, trade, fight
   together or send friend requests. To meet, one of them leaves the game and presses PLAY again.
3. **When it gains nothing.** On a small computer, and as long as one world isn't full. Each world needs a processor core of its own and about 830 MB of
   memory, plus 6 MB for each player, and one more core has to stay free. With 2 processors and 2 GB, you would only split up your players
   and slow the server down. `setup` and `doctor` refuse more worlds than your processor cores allow. They check the memory only on Linux: on
   Windows and on a Mac, please check it yourself.

> **New, and only tested with simulated players on one Mac.** Nobody has played on a server with several worlds yet, and it has never run on a rented
> computer.

**Turn it on.** Check `freerealms-server status` first: is your one world really full? Then stop the server and type:

```sh
freerealms-server setup --yes --worlds 2
```

This adds two lines to `server.conf`:

```
worlds = 2
worlds_port = 20051
```

**Keep the server folder on a disk inside this computer**, not on a network drive. The worlds use locks on files to make sure that nobody plays
one character twice, and such locks don't work reliably on network drives.

Open more ports in your firewall and at your provider: **UDP 20051** for world 2, 20052 for world 3, and so on. The card game also needs **TCP 17783**
for world 2, 17784 for world 3, and so on.

**Which world a player gets** is decided when they press PLAY. After a lost connection, they go back to the world they were in. Otherwise they go to the
world with most of their friends and club members, and if none are playing, to the fullest world that still has plenty of room. When every world is
full, the launcher says so.

**The login server chooses the world. Players can't**, and neither can you for them. This matters for everything in the right column below: whoever wants
to found a club has to be in world 1. The best way there is to leave the game and press PLAY again while more of their friends play in world 1 than in any
other world. If your players found clubs often, run one world for a while.

| Works in every world | Only in world 1 |
|---|---|
| characters, items, coins, houses and mail | creating or changing a club (every world shows it) |
| friends list, with friends in other worlds shown as online | community goals and events |
| shops, the marketplace and gift codes | the admin panel's list of who is online, its announcements, its warnings and its jail (whoever is in jail is free in another world) |
| bans, mutes and kicks | card tournaments and their prizes; a prize waits until its winner is in world 1 |
| the High Scores pages, where a result from another world shows up within a minute | building with `realm place`, `realm mark`, `realm coin` and `realm text` (the other worlds follow a moment later) |

**Gifts and letters reach a player in any world, but the message about them doesn't.** It appears at once only if the player is in the world that sent
them. That is world 1 for everything from the admin panel. Otherwise they see it the next time they press PLAY. A new letter is in their mailbox at once, but a new gift
may show up in the Claim window only then, too. Letters to everyone online go to the players of every world; who is online in another world can be up to 30 seconds old. Letters to everyone in one area go only to the sender's world.

If one world crashes, the others keep running, and its players can press PLAY to join one of them right away. They lose no more than in a crash with one world.
The crashed world starts again by itself, up to five times in ten minutes. After the sixth crash in ten minutes, world 2 or higher stays off and the
others go on. **If it is world 1, the whole server stops**, just like a server with one world.

If a world hangs instead of crashing, it is ended after about a minute and starts again. Until then its players can't join another world. If it
hangs at the very moment it hands out a gift, a letter or a code, the other worlds stop too until it is ended.

**Going back to one world:** stop the server and type `freerealms-server setup --yes --worlds 1`. Your players and their things stay as they are. **Do this before you
go back to version 0.8.0 or older.** Those versions don't know the two lines and won't start with them. If you
have already installed the older version, delete `worlds` and `worlds_port` from `server.conf` by hand. That does the same.

## Rude words

New characters and guilds can't have rude names. In chat, letters, guild messages and the texts of listed houses, rude
words become stars: the message still arrives, and nobody is punished. To add words, or to allow one, make a text file
`name-filter.txt` in the `state` folder of your server folder, with one word on each line:

```text
turnip
*turnip
!scunthorpe
```

`turnip` blocks the word on its own, `*turnip` also blocks it inside other words, and `!` allows a word. Using digits for letters,
doubling letters or putting spaces between them doesn't get around the filter. Changes to the file work right away, without a restart.
Names and texts that are already saved don't change. The built-in words are in
`prototype/osfr-tools/data/name_filter.txt`.

## Player reports

Players can report each other. In the old game, they click the name in chat or type `/report NAME`. The phone
app has a page for it. The player who reports is told if the report was saved. The other player isn't told, and a report doesn't punish
anyone. You decide what to do.

```sh
freerealms-server reports
freerealms-server reports --all
```

It shows who reported whom, when and why, and the latest lines that person wrote to the reporter: up to 30 private
ones and 30 others, exactly as they were written, without stars. The lines come from the server, not from the reporter, so
nobody can make them up. What a player wrote always comes after a `>`. If a line is longer than 500 characters, the middle is
cut and replaced with `[...]`. "The server remembers no lines" doesn't mean that nothing was written: the server
forgets lines an hour after the last one, and when it restarts.

To keep someone out, use the account number from the report. It still works if the character was deleted or renamed. A
name may belong to someone else by now.

```sh
freerealms-server ban --account 12
```

`mute`, `kick`, `unban` and `unmute` take `--account` too. A number in a report is never given to anyone else, even if
you restore an old backup. But accounts made after that backup are gone, and so are any bans on them.

- Check now and then, because the server doesn't tell you about new reports.
- Each account can send five reports an hour.
- A report is deleted after 90 days while the server runs, or sooner if there are too many. In that case, the server deletes the oldest report from whoever
  sent the most. If the clock jumps ahead, nothing is deleted right away.
- "Can't be read" means that lines in the file are damaged or from a newer version. They stay in the file, even
  after 90 days, until you repair or delete them. If they fill the file (8 MB), new reports are lost, and the list tells you.
- To delete all reports, stop the server and delete everything in the `reports` folder in your server folder.
- **Keep them to yourself.** They contain account numbers and private messages, possibly from children. They aren't in any backup
  or log, or on the public list.
- If someone asks a child for pictures, an address or a meeting, keep a copy of the report and tell the police.

A server that you host with the launcher takes reports too. Read them on its **Host** page: the button there says how many
there are, even when your realm isn't running.

## Mods

Mods change your world, and can give players new pictures and sounds. They go in the `mods` folder of your server
folder and take effect the next time the server starts.

```sh
freerealms-server mods
freerealms-server mods new my-first-mod
freerealms-server mods off my-first-mod
freerealms-server mods on my-first-mod
```

[Make and use mods](Modding.md) explains how to make one, and how players get its pictures.

## Backups

Stop the server first.

```sh
freerealms-server stop
freerealms-server backup
freerealms-server restore FOLDER
```

`backup` prints the folder it made. It contains the server's secret keys, so keep it to yourself.
`restore` doesn't delete anything. It moves your current world into `backups` and tells you where. If it's interrupted, for
example by a power outage, `run` or `setup` finishes it or puts the earlier world back. If there are two worlds in the
folder after that, it doesn't change anything and shows you how to keep either one. `doctor` only checks. It never moves a world.
Don't go back to an older version while a restore is unfinished, because the older `restore` deletes the earlier world in `state.previous`.

**Going back from 0.8.0 or newer to 0.7.4 or older:**

The recommended way is the copy that 0.8.0 or newer made at its first start, `backups/freerealms-from-0.7-or-older-...`. Restore it as
described above. Anything played since then is lost.

A server with fewer than about 150 accounts can also go back with the world as it is now. Stop the server and make a backup first.
With more accounts only the copy works, because older versions can't read a longer list of accounts.

Either way, delete the lines `team_dungeons`, `team_size`, `duels`, `leaderboards`, `solo_achievements`, `worlds`, `worlds_port` and `listed`
from `server.conf` before you start the older `freerealms-server`, if they are there. An older version refuses to start with them.

The older version also needs its own world content. **Unpack its whole download into a new, empty folder, not over the newer one.**
Otherwise files that only the newer version has stay behind, and the older server stops when it starts. Your players and settings aren't in
the download's folder, so you keep them. Then, in the new folder:

- **Windows and Mac:** run `freerealms-server setup --yes --content content`.
- **Linux:** run the older download's `prepare.py`, as in the [Linux](#linux) steps. It also removes the files that only the newer version has.

If you keep your present world, this is different for your players until the server runs the newer version again:

- Quests that are new in 0.8.0 or 0.8.1 are missing from the quest list. Most come back with their progress. 56 of them, 25 for the Pet
  Trainer, were already in 0.7.4 but switched off: if one of those is running, it starts over in 0.8.0. Finished quests stay finished.
  0.8.1 switches on nine more of these.
- Crops on the farm are out of sight. The topsoil stays, and the plants are back in 0.8.0.
- New seeds and items stay in the bag, but the seeds can't be planted.
- Players keep the Pet Trainer job and its stars, but not its new activities.
- There are no player duels, High Scores, card tournaments or team dungeons.

Ask your players to change to a job other than Pet Trainer before you go back. We haven't tried it with Pet Trainer as the active job.

**Going back from 0.8.1 to 0.8.0:**

Stop the server and make a backup. Delete the lines `solo_achievements`, `worlds` and `worlds_port` from `server.conf`, if they are
there. 0.8.0 refuses to start with them. Then unpack the whole 0.8.0 download into a new, empty folder, as described above.

Going back from 0.8.1 to 0.8.0 or older also changes this until the server runs 0.8.1 again:

- Quests that are new in 0.8.1 are missing from the quest list.
- The Hat of Hats and the Quester Hat stay in the save, but nobody sees them. They come back with 0.8.1.
- A Jackpot Plant is only an ornament, and can go back into the bag. If it stays, its 30 days go on, and it withers without water.
- Teleporters pair in the old way, not in the order in which they were put down.
- A character with very full houses may be logged out again and again, because the older version can't save it.
  Nothing is lost: it works again with 0.8.1.

**Going back from 1.0 to an older version:**

Stop the server and make a backup. Then unpack the whole download of the older version into a new, empty folder, not over the newer one.
Do what the sections above say for that version, too.

A character may now have up to 2,000 pieces of furniture in one house and 9,999 in all. An older version shows only as many of them as
its save has room for, a few hundred to about 1,200. The others are out of sight, but they stay in the save and stand in their places
again with 1.0. Pieces that you add where one of them stood will stand there with it.

0.8.0 refuses new pieces while it shows 800 or more. In 0.7.4, don't add more than about 100, and fewer if the player also collects many
items there: a save that is too full can log the player out until some pieces are picked up again. The setting `save_reserve` only decides
when new pieces are refused, not how much room an older version finds.

## Bring your launcher world along (Windows)

Close the game, then import into a new server:

```powershell
.\freerealms-server setup --import launcher
```

This makes a copy, so the launcher's world doesn't change. On your new server, you sign in with a different key. Join it with
the name `local`, copy the public key the launcher shows, and allow it:

```powershell
.\freerealms-server allow-key local KEY
```

You can't turn a server made here into a launcher world.

## When something is wrong

```sh
freerealms-server doctor
```

It checks the programs, the game data, the ports, the folder's permissions and the clock, and tells you what to do. You'll find more
details in the `logs` folder.

| Where | Server folder |
|---|---|
| Windows | `%LOCALAPPDATA%\FreeRealmsServer` |
| Mac | `~/Library/Application Support/FreeRealmsServer` |
| Linux | `/var/lib/free-realms-server` if you made it there, else `~/.local/share/free-realms-server` |

**If a full house doesn't load:** a house with many hundreds of pieces takes some seconds, and longer over a slow connection. The server
sends its furniture many pieces to a message. If a game program has trouble with that, set `join_furniture` to `false` in
`content/housing_settings.json` and start the server again. Full houses then load more slowly.

`server.conf` in that folder contains your settings as plain text. **Never send anyone the `keys`, `state` or `reports` folder.**

## Get on the public list

Only for public servers. Your address and your GitHub name become public.

The [server operator terms](Server-operator-terms.md) also apply to the list, and your entry names the version you
accept, where everyone can see it. `--accept-terms` says that you do.

```sh
freerealms-server registry-entry --owner YOUR-GITHUB-NAME --region EU --accept-terms --description "Everyone is welcome"
```

It prints a file for the `servers` folder of this repository. Add it with a pull request.

The file also lists your rules: cheats, starting coins and Station Cash, and rates. Players see them in the launcher under "The host says".
If you change the rules, make the file again and send us the change.

With `listed = yes` in `server.conf`, a player who presses Check in the list also sees how many people are on your server,
how many players it has room for, its version and whether it has mod packs. Anyone can request these numbers, but no names are
shared. Before you go back to version 0.7.4 or older yourself, delete this line, because those versions don't know it and
won't start.
