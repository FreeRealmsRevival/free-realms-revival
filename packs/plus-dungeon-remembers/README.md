# The Seal Under Briarheart

A team dungeon for one to ten players in Briarwood, from level 18, after the original quest 3000050. The story,
the words, the attacks and the numbers are new content by this project, not part of the original game. The pack
has no pictures, shapes or sounds of its own; it names those that the client already has, by number. It needs
format 4: a server and a launcher of 0.8.0 or newer.

1. **The entrance.** Drive back the Gloam, stand at the seal stones together, and beat the Elite Gloam Construct.
2. **The way down.** Guard Reli shows the way as far as the basin.
3. **The basin.** Nothing stops the Empowered Construct while the splinters of the seal are missing: one player
   leads it away, the others collect six splinters.
4. **The pass.** Defend Darkthorne from both sides while she renews the seal.
5. **The great hall.** Latchwick picks three locks. Between them nothing hurts him, until players stand on the
   marks of the seal at the same time.
6. **What the seal kept.** The treasure, and a sign of something else.

How many stones and marks need somebody goes with the number of players, from one to four. If everybody falls,
only the room starts again. The door stands beside the original one of the Briarheart Caverns, which keeps its
own dungeon.

- **Do not edit the JSON files by hand.** `python3 packs/tools/plus_dungeon_remembers.py` writes them.
- Numbers: texts 7500000 to 7509999, kinds and the battle 3540000 to 3540199, the door 9790300010.
- In the world +x is north and +z is east.
- After a change run the simulated groups (`cargo test --test team_packs`) and, from the root of the repository:

```
python3 scripts/foes_pack_check.py packs/plus-dungeon-remembers --client <folder of the game client>
```
