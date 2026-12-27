# The Room That Remembers

A team dungeon for one to ten players in Briarwood, from level 8. Everything in it is new content by this
project, not part of the original game. The pack has no pictures, shapes or sounds of its own; it names
those that the client already has, by number. It needs format 4: a server and a launcher of 0.8.0 or newer.

1. **The wheels.** Stop the small wheels, then stand at the winding posts together, and beat the Head Wheel.
2. **The walk.** Bring Pim to the quiet corner.
3. **The council.** The Last Councillor counts at three, two and one quarters of its health, and
   nothing hurts it then. Players at the clocks, all at the same time, make it lose count.

How many posts and clocks need somebody goes with the number of players, from one to four. If everybody falls,
only the room starts again. Wicket opens the door; Posy Almost, beside Wicket, has a quest for it.

- **Do not edit the JSON files by hand.** `python3 packs/tools/plus_dungeon_remembers.py` writes them.
- Numbers: texts 7500000 to 7509999, kinds and the battle 3540000 to 3540199, quest 4130001, people
  9790300001 and 9790300010.
- In the world +x is north and +z is east.
- After a change run the simulated groups (`cargo test --test team_packs`) and, from the root of the repository:

```
python3 scripts/foes_pack_check.py packs/plus-dungeon-remembers --client <folder of the game client>
```
