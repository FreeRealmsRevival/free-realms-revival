# What works, and what's still missing

This page describes version 0.7.4, and what we're working on for 0.8.0 and later. The [release notes](https://github.com/Thomasc33/free-realms-revival/releases) say what changed in each version. Known problems are in the [issues](https://github.com/Thomasc33/free-realms-revival/issues).

**How sure are we?** We have three kinds of proof, and some are better than others:

- **Seen:** we watched it work in the original game client.
- **Tested by a program:** automated tests or a scripted test player did it. Nobody has watched it.
- **(R):** our best guess. The original server is gone, so we made up this rule from old texts and videos. It's easy to change if you know better.

Programs have tested most quests and battles, but nobody has played them all to the end. Some may get stuck. If you find one, [tell us](https://github.com/Thomasc33/free-realms-revival/issues) its name and the last step that worked.

## Everything that's missing or still rough

This is the full list. The website shows the most important ones. We only take something off the list when it's built, checked, and seen working in the game, or when we can prove that it can't be done.

- **Being built:** it's part of our current work.
- **Planned:** we know how to do it, but nobody has started.
- **Needs players:** we can't finish it without help from real people.

There are no dates here, because we don't want to promise something we can't keep.

### Things to do in the game

| What | Today | What's next |
|---|---|---|
| Duels between players, outside the card game | You can't challenge anyone yet. Four achievements wait for it. | Being built. The rules are still in the game's own files. |
| Leaderboards | There aren't any. | Being built, after duels. |
| Farming on your own lot | You can't plant anything at home yet. The farm plots out in the world start the Harvesting game. | Being built. The game still has the 21 crops, their growing times and the tools. Old player guides gave us most of the rest. |
| Treasure War, the second card game | Closed. | Planned. We know the rules and prizes. We only found the color and power of 27 of the 82 cards, so the others will be (R). |
| Card tournaments, and watching other people's matches | Not there. | Being built. |
| Racing Tutorial and Advanced Racing Tutorial | Closed. | Planned. We thought their tracks were lost, but two old videos show them: Frost Ridge and Tangletrack. |
| Pet Trainer job | Not there. The original game removed it on December 14, 2009. | Planned: we're bringing it back. Its quests and tricks are still in the game's files. How many points and coins you earn will be (R). |
| Tower Defense | It has 44 games. We've recorded a win in only 10 of them, and 17 quests need one of the others. | Being built. |
| Achievements | You can't earn 61 of the 331 yet, so the game doesn't show them. 30 are about the card game, and our server can't count what they ask for. Five belong to the Pet Trainer job. The other 26 wait for quests, battles and other things that aren't in the game yet. | Being built. |
| Quests | 1,195 of 1,296 are switched on. See [the quests that are off](#the-quests-that-are-off). | Being built. |
| "Tides of Change" (Seaside) and "A Brewing Darkness" (Wugachug) | Off. | Built, and tested by a program. We still have to see them in the game. |
| Pet items | You can't find 143 of them anywhere. | Being built. |
| House lots | Seven of the 31 are closed, for example because we couldn't match them to a place. | Being built. |

### Things that don't work well yet

| What | Today | What's next |
|---|---|---|
| Balance of battles | In our simulator, a hero alone lost 29 battles and ran out of time in 10. We've made some easier since then. | Being built. |
| Battle effects | A few never go away, such as the glow next to Brienne in "This Glade is Ours!". Some attacks don't show an effect on the enemies they hit. | Being built. |
| "Take Me There" | Sometimes it only turns your character. Press it again. | Being built. |
| Quest arrow after a challenge | Once you start a challenge out in the world, the quest arrow, the dots on the ground and "Take Me There" can stay away until you restart the game. | Being repaired. |
| Lots of furniture | If one character has about 1,300 pieces placed, counting all its lots, its save is full. The server then disconnects you when you place another piece or get a new item. What's already saved is safe. To fix it, log in again and pick up some pieces. We've only seen this with a test program, so the number is approximate. | Being repaired. |
| Your journal | With 100 open quests, you don't get new ones until you finish one or give one up. That's our own limit, not the original's. | Being built. |
| Playing with friends | Small problems. For example, when the host quits, nobody tells you, and leaving a card duel makes the other player wait three minutes. | Being built. |
| Joining a friend by address | You have to type numbers, such as 203.0.113.5. A name such as friend.example.org doesn't work. | Being built. |
| Crashes | We fixed the ones we could repeat. A few weak spots in the old program are left. | Being built. The size "Original" runs the game without our fixes, so we also plan a version that has only the crash fixes. |
| The game's own video button | It shows an error. On Windows, press Win+G to record. | Being built. |
| Backup before an update | You have to make it yourself. | Being built. |
| Sandbox on Mac and Linux | There isn't one, so only join servers run by people you trust. | We're finding out if it can be done. |

### Things only people can tell us

| What | Today | What's next |
|---|---|---|
| Playing with real people | AI agents and test programs did most of our testing. Groups, trades and card duels need real evenings with real friends. | Needs players. |
| Windows | A test program played 0.7.4 on one PC, in an installation that was already there. It entered the world with an old and a new character, took a quest, won a challenge, and found its progress again after a restart. We haven't tried the installer or a fresh installation of a finished 0.7 version there. | Needs players. |
| Linux | Experimental. We haven't heard from anyone who's played on it. | Needs players. |
| Macs with an Intel chip | We don't have one, so we don't know if it works. | Needs players. |
| Rented servers | We've only tried hosting on computers at home, not with any of the companies in our guide. | Needs someone who rents one. |
| Warnings when you open the launcher | We don't have a paid certificate, so Windows and macOS warn you. | Stays for now, because certificates cost money every year. |
| Phones and tablets | A small, invitation-only test runs on iPhone and iPad. The Android version has only run in an emulator. You can't download either one. | We don't have a date. |

### The quests that are off

101 of the 1,296 quests are off. Here's why:

| How many | Why | What's next |
|---|---|---|
| 21 | We hadn't connected their steps yet. The game still has the words. | Being built. |
| 26 | They belong to the Pet Trainer job. | Planned: they come back with the job. |
| 13 | They're from an older opening. Ours replaces them. | They stay off. |
| 13 | They're old introductions to jobs. We hadn't found their goals. | We're checking them again. |
| 9 | We only had a title. We've now found the full text of four. The other five were never quests of their own: three are names of derby arenas, and two are old copies of race quests that already work. | Four are being built. We'll take the other five off the list. |
| 4 | Lucky Chance McXander's coin hunt for Saint Patrick's. We've now found all of its text, and a fan wiki lists the 16 hiding places. | Being built. |
| 15 | Something else is missing, such as the person who gives the quest, the place or the words. | We look at each one. Some can't come back. |

## What works, area by area

### Quests and the world

87 of the 1,195 quests only show up during a season or an event. The quests run from the opening story to the job quests, and none of them waits for one that's off. There are 137 travel points in ten regions, and everyone you can click has something to say. Many of those lines are new and written by us (R).

### Combat, dungeons and jobs

All six combat jobs work: Brawler, Archer, Medic, Ninja, Warrior and Wizard. There are 131 entrances to battles and dungeons. A test player that can't be hurt has won them all, so we know they can be finished, but not whether they're fair. When you win, an exit door opens near you. We've seen that three times out of three in the first battle.

Leveling a combat job gets slow once you've done its quests.

### Groups, guilds, friends and trade

All of these work, but we've mostly tested them with scripted players. Everyone in a group fights the same enemies.

### Card game

You can practice against Kai and earn coins. You can also duel another player. We've seen a whole match in the game, but never between two real people. To play one, the host has to open TCP port 17782.

### Minigames

You can mine, harvest, cook, forge, smelt, sort mail, race karts, crash cars, play chess and checkers, play soccer with computer players, keep the beat, and spot the difference. You can also play Pirate's Plunder, and catch 47 kinds of fish in six places. Fishing and soccer don't give much experience.

### Pets, rides and houses

There are 113 kinds of pets that you can care for and teach tricks, and 92 rides. Everyone owns a first house. You can decorate it, hang pictures on the walls, give it a name, lock it, visit other houses and look them up in the directory.

### Shops and money

Everything is free, including Station Cash and membership. You can get most of the original shop items with coins or Station Cash. Many prices are (R).

### Events

Events follow the real calendar and come back every year (R):

| Event | Dates |
|---|---|
| Festival of Hearts | February 1 to March 31 |
| Saint Patrick's | March 14 to 20 |
| Spring Eggstravaganza | March 28 to April 7 |
| Birthday Bash | April 28 to May 24 |
| Summer Camp | June 4 to September 6 |
| World Cup | June 11 to July 11 |
| Seaside Summer Splash | July 3 to 15 |
| Super Spooktacular | October 1 to November 12 |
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
