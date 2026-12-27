---
type: design
updated: 2026-12-27
status: proposal, nothing built
---
# Choosing a world

With `worlds = 2` or more the login server chooses the world ([[Realm Copies]]). Players will want to choose: to meet somebody who is not on their friends list, to found a club (only in world 1), or to find a quiet place. This page compares three ways for the 2014 client. (R) marks our own choices.

## What limits every way
We know no message that moves a playing client to another server address; the only place is the login reply (`SendPacketLogin` 00acdf30). So a change of world always means leaving the game and pressing PLAY, unlike the realm list in Wizard101. Every way below only tells the login server a **wish**.

## A. The client's own server list
The client asks for a list of servers before its character screen and keeps the rows that are online and not locked (`ClientAccountManager::OnRequestServerList` 00711ca0). It offers that list to its interface as `BaseClient.ServerList` with name, online and locked (00c2a020), and its login request carries a server number.
- **For it:** the game's own way, and "World 2" could be a row.
- **Against it:** among the names of the client's 53 login states (00705610) none is a choice of a server, so a screen for it is probably missing. We would have to add one to the interface files, on every platform.
- **Not known:** which number the client sends back when there are two rows. One run of the real client with two rows answers that.

## B. A chat command: `realm world 1`
The game server checks the number, stores the wish and answers: "Leave the game and press PLAY within five minutes to go to world 1." `realm world` alone lists the worlds as quiet, lively or full, and says which one you are in.
- **For it:** no change to the client or the launcher, works on phones too.
- **Against it:** players have to know it. A line in the welcome text and in the answer "Clubs can be changed only in world 1" would tell them where it matters.

## C. A choice in the launcher
Beside PLAY: "World: automatic, 1, 2", with quiet, lively or full. The launcher sends the wish with its login.
- **For it:** visible, and closest to the owner's idea of a realm list.
- **Against it:** a new field between launcher and login server, and work in the computer launcher and in both phone apps. Older launchers go on without it.

## Rules for the wish, the same for A, B and C (R)
1. One wish for each character, good for five minutes and for one login. It is a small file beside the worlds' reports, written whole.
2. The login server still asks first where the character is not saved yet or has lost the line: that world wins, always. No wish may let a character play twice.
3. Then the wish, then friends, then the fullest world with room, as today.
4. Is the wished world full, busy or off, the player goes where they would have gone and is told why in chat. A wish never opens a full world and gives no place in front of others.
5. Nobody learns who is in a world, only how full it is. Where a friend plays is told to friends only, as now.

## Recommendation
Build B first. It is small, and its wish file is what C needs as well. Then C, when servers with several worlds really exist. Try A once with two rows, because the answer is cheap; build it only if a screen for it turns up in the client's files.
