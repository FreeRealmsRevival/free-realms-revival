# What works, and what's still missing

This page describes version 1.0.2, and what we're working on for later versions. The [release notes](https://github.com/FreeRealmsRevival/free-realms-revival/releases) say what changed in each version. Known problems are in the [issues](https://github.com/FreeRealmsRevival/free-realms-revival/issues).

**How sure are we?** We have three kinds of proof, and some are better than others:

- **Seen:** we watched it work in the original game client.
- **Tested by a program:** automated tests or a scripted test player did it. Nobody has watched it.
- **(R):** our best guess. The original server is gone, so we made up this rule from old texts and videos. It's easy to change if you know better.

Programs have tested most quests and battles, but nobody has played them all to the end. Some may get stuck. If you find one, [tell us](https://github.com/FreeRealmsRevival/free-realms-revival/issues) its name and the last step that worked.

## Everything that's missing or still rough

This is the full list. The website shows the most important ones. We only take something off the list when it's built, checked, and seen working in the game, or when we can prove that it can't be done.

- **To be seen:** it's in this version, and programs have tested it. Nobody has watched it work in the finished version yet.
- **Being built:** it's part of our current work.
- **Planned:** we know how to do it, but nobody has started.
- **Needs players:** we can't finish it without help from real people.

There are no dates here, because we don't want to promise something we can't keep.

### Things to do in the game

| What | Today | What's next |
|---|---|---|
| Leaderboards | New in 0.8.0, for races, derbies, soccer, mining and many other minigames. They show the best scores or times on your own server. A win counts, and so does any race you finish, or a Pirate's Plunder match you finish with gold. Cooking, smelting, Hack 'n' Slash, Feeling the Beat!, Tower Defense, Spot the Difference and fishing don't have them yet. Since 0.8.1, chess and checkers have them too, for wins against the computer. We've seen the pages in the game, with a race time we drove ourselves. We've also seen the server save the score of a Pirate's Plunder match we finished, and of chess and checkers. | To be seen: more of the games. |
| Farming on your own lot | New in 0.8.0. On the Wilds Farm lot, you can put down topsoil, plant, water and harvest. Since 0.8.1, there's a shed with better tools. Weeds, crop samples and the Farm-O-Matic are still missing. We haven't seen yet how a visitor sees your farm. | The missing parts are planned. |
| Treasure War, the second card game | New in 1.0.2, against the computer. We've played, won and quit whole matches in the game. The table is our own drawing, and a card's picture fills only half of its frame. We only found the color and power of 27 of the 82 cards, so the others are (R). | Planned: better pictures. To be seen: a match against a friend at a table. |
| Card tournaments | New in 0.8.1. There are seven a day, for three hours each. The times and prizes are (R). AI testers have played whole games in one. | Needs players. |
| Watching other people's card matches | Switched off. | Being built. |
| Racing Tutorial and Advanced Racing Tutorial | New in 0.8.0. The tracks are Frost Ridge and Tangletrack, as in two old videos. We've finished the first tutorial in the game, but haven't finished the advanced one there yet. | To be seen: the advanced one. |
| Pet Trainer job | New in 0.8.0. The original game removed this job on December 14, 2009. 25 of its 26 quests are on. How many points and coins you earn is (R). | To be seen. We've only looked at it in an earlier test build. |
| Tower Defense | It has 44 games. A scripted player has won all of them, two only just. That was in our own Flash player, not in the original game client. | Being built. |
| Achievements | Since 0.8.1, you can earn all 331. Eight of the last ten need an event: the Super Spooktacular, Lost Treasures Month, HeroRealms Month or the Festival of Hearts. 24 only count in card matches against another player. In a world only for yourself, matches against the computer players count for them too, but not as wins. 36 are for clearing a dungeon with a full group. In a world only for yourself, those count when you play alone, too. | To be seen: some of the last ten. |
| Quests | 1,445 of 1,480 are switched on. 91 of them are new in 0.8.1, and only a scripted player has finished most of those. See [the quests that are off](#the-quests-that-are-off). | To be seen. |
| "Tides of Change" (Seaside) and "A Brewing Darkness" (Wugachug) | New in 0.8.0, with new stories in the Southern Wilds and about the ninja Kazuo. We've seen how four of them begin in the game. Only a scripted player has finished them. | To be seen, from start to end. |
| Blacksmith quests that need a Miner | For "Grave Discovery" you need Miner level 13, and for "Hammering It Out" level 17. You only find out when you're at the vein. Since 0.8.1, a chat line there says which job you need and where to learn it. | Planned. |
| Pet items | You can now find more of them (R). Fan wikis name 11 pets that aren't in the game's files, so nobody can have those. Since 0.8.1, three more are off sale and no longer a reward, because the files don't include their bodies: Bear Cub, Faerie Drake and Firefly. If you own one, you keep it. | These 14 stay out. |
| House lots | 30 of the 31 are open. The Castle Test Lot stays closed, because the game's files don't include its castle. | To be seen: the six lots that opened in 0.8.0. |

### Things that don't work well yet

| What | Today | What's next |
|---|---|---|
| Balance of battles | We made four long dungeons easier in 0.8.0, and twelve more battles easier for one player in 0.8.1. In our simulator, one hero then tried 146 fights alone, 20 times each, at the lowest level that can enter. The hero won 145 of them at least once. The last one needs a Medic's shock paddles, which the simulator can't use. Some are still close. | To be seen. We don't know yet how they feel to a person. |
| Things you can't see | About 70 more models in the world have no body in the original game's files. Most are scenery, such as lamps, fences and tables. A few are characters. | Planned. |
| Battle effects | Some looked wrong or never went away. In 0.8.0, we changed the ones we knew about, such as the glow next to Brienne in "This Glade is Ours!". | To be seen. If you see one, tell us which battle it was. |
| "Take Me There" | Sometimes it only turns your character. Press it again. | Being built. |
| Pirate's Plunder on a slow computer | Since 0.8.1, the game waits up to two minutes for the first player to load. Everyone else then has 20 seconds more. If you're too slow, the game tells you and takes you back. | To be seen. |
| A loading screen that stays | In rare cases, the server turns you away after the launcher has let you in. Then the loading screen just stays. We found this in the code and haven't seen it happen. | Planned. |
| Lots of furniture | One character can place up to 2,000 pieces in one house and 9,999 in all its houses. That's our own limit. If the character's save is nearly full, the limit is lower. If you already have more, you keep them all, but you can't place another one until you pick some up. Since 0.8.1, very full houses take less space in the save. | To be seen. |
| Your journal | With 100 open quests, you don't get new ones until you finish one or give one up. That's our own limit, not the original's. | Planned. |
| Playing with friends | In 0.8.0, you see why your game ended when a host quits, and leaving a card duel ends it right away. In group battles, everyone sees what one player's click changes. | To be seen. |
| Joining a friend by address | New in 0.8.0. You can type a name such as friend.example.org:20042 instead of numbers. We've seen it with a name on a home network, but not yet with an internet name. | To be seen. |
| Several worlds on one server | New in 0.8.1, and off unless the host turns it on. One computer can run several copies of the world for more players. We've only tested it with simulated players on one Mac. | Needs players. |
| Crashes | We fixed the ones we could repeat. From 0.8.0 on, every interface size has these fixes. 1.0 has a repair that should help against a rare one after teleporting, but we couldn't prove it. A few weak spots in the old program are left. | Being built. |
| The game's own video button | It can't record. In 0.8.0, it tells you which keys to press instead, such as Win+G on Windows. | To be seen. |
| Backup before an update | New in 0.8.0. The launcher makes one before every update and keeps the last five. We've seen going back to one, but not yet the backup during a real update. | To be seen. |
| Sandbox on Mac and Linux | There isn't one, so only join servers run by people you trust. | We're finding out if it can be done. |

### Things only people can tell us

| What | Today | What's next |
|---|---|---|
| Playing with real people | AI agents and test programs did most of our testing. Groups, trades and card duels need real evenings with real friends. | Needs players. |
| Windows | A test program played 0.7.4 on one PC, in an installation that was already there. For 0.8.0, we only had a short look at the last test build there, without the new launcher. We haven't looked at 0.8.1 there. We haven't tried the installer or a fresh installation of a finished version there. | Needs players. |
| Linux | Experimental. We haven't heard from anyone who's played on it. | Needs players. |
| Macs with an Intel chip | We don't have one, so we don't know if it works. | Needs players. |
| Rented servers | We've only tried hosting on computers at home, not with any of the companies in our guide. | Needs someone who rents one. |
| Warnings when you open the launcher | We don't have a paid certificate, so Windows and macOS warn you. | Stays for now, because certificates cost money every year. |
| Phones and tablets | A small, invitation-only test runs on iPhone and iPad. The Android version has only run in an emulator. You can't download either one. | We don't have a date. |

### The quests that are off

35 of the 1,480 quests are off, and all of them stay off. Here's why:

| How many | Why |
|---|---|
| 12 | You already play them as part of our opening story. |
| 6 | They're from the old Sacred Glade tutorial, which our opening replaces. |
| 6 | They're only names, such as names of jobs and derby arenas, and have no quest text. |
| 5 | They're second copies of quests that are on. |
| 2 | Their text only asks you to tell the developers that you found them. |
| 2 | The original game's own files mark them as not live. |
| 1 | "Art of Brawling" has nothing in it that you could find. |
| 1 | It belongs to the Pet Trainer job, and the game has no words for it. |

## What works, area by area

### Quests and the world

115 of the 1,445 quests only show up during a season or an event. The quests run from the opening story to the job quests, and none of them waits for one that's off. There are 137 travel points in ten regions, and everyone you can click has something to say. Many of those lines are new and written by us (R).

0.8.1 adds what happens at Briarheart Palace after Geoffrey, stories in Pony Vale and on the Gateway mesa, and smaller quests such as The Missing Mural.

### Combat, dungeons and jobs

All six combat jobs work: Brawler, Archer, Medic, Ninja, Warrior and Wizard. There are 148 entrances to battles and dungeons. A test player that can't be hurt has won the 131 that were in 0.7.4, so we know they can be finished, but not whether they're fair. The other 17 are new in 0.8.0 and belong to the new stories and quests. When you win, an exit door opens near you. We've seen that three times out of three in the first battle.

Leveling a combat job gets slow once you've done its quests.

### Groups, guilds, friends and trade

All of these work, but we've mostly tested them with scripted players. Everyone in a group fights the same enemies.

### Card game

You can practice against Kai and earn coins. Since 1.0, five computer players also wait at the card tables in a world only for yourself. You can also duel another player. We've seen a whole match in the game, but never between two real people. In tournaments, you play against whoever else is there, for coins and boosters. To play against others, the host has to open TCP port 17782.

### Minigames

You can mine, harvest, cook, forge, smelt, sort mail, race karts, crash cars, play chess and checkers, play soccer with computer players, keep the beat, and spot the difference. You can also play Pirate's Plunder, and catch 47 kinds of fish in six places. Fishing and soccer don't give much experience.

### Pets, rides and houses

There are more than 500 pets, counting every color, that you can care for and teach tricks, and 92 rides. Everyone owns a first house. You can decorate it, hang pictures on the walls, give it a name, lock it, visit other houses and look them up in the directory. Since 0.8.1, doors open and close, many pieces do something when you click them, and you can build a race with checkpoints.

### Shops and money

Everything is free, including Station Cash and membership. You can get most of the original shop items with coins or Station Cash. Many prices are (R).

You earn Station Cash by playing, and since 1.0.2 much more of it (R): enemies sometimes drop 2 to 5, any other minigame you win pays 8 (not fishing, practice games, or a game that a friend gives up), a quest 5, a chess game 10, a race, derby or soccer match 15, and a dungeon 40 or 100. The first time you earn some each day, you get 50 more. A new character starts with 250. Half of the things in the Marketplace cost 50 or less.

### Events

Events follow the real calendar and come back every year (R):

| Event | Dates |
|---|---|
| HeroRealms Month | January 14 to February 13 |
| Festival of Hearts | February 1 to March 31 |
| Saint Patrick's | March 14 to 20 |
| Spring Eggstravaganza | March 28 to April 7 |
| Birthday Bash | April 28 to May 24 |
| Summer Camp | June 4 to September 6 |
| World Cup | June 11 to July 11 |
| Seaside Summer Splash | July 3 to 15 |
| 8-Bit Month | September 1 to October 7 |
| Super Spooktacular | October 1 to November 12 |
| Lost Treasures Month | November 1 to December 10 |
| Turkey Dance | November 22 to 29 |
| Snow Days | December 1 to January 14 |
| Child's Play Charity Drive | December 6 to 31 |
| 12 Days of Presents | December 13 to 25 |

An admin can start any event in their own world at any time.

### Computers

Windows works best, because the game was made for it. Mac and Linux are experimental: the game runs in Wine there. We've played it on Macs with Apple chips.

## How you can help

- **Play and tell us.** Click **Report a problem** in the launcher. The name of the place or quest and the last step that worked help us most.
- **Play with a friend.** Groups, trades and card duels need two real people.
- **Remember.** Old videos, screenshots, price lists and memories show us how the original worked. Even a fuzzy memory helps if you know about when it was. Right now, we're looking for pictures of Treasure War cards.
- **Write code or check facts.** Start with the [README](README.md#working-on-the-code). For a big change, open an issue first.

Please don't send us game files, anything you're not allowed to share, or other players' private details.
