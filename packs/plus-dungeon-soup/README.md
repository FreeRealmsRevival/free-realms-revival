# Soup for Everyone

A short team dungeon for one to five players, by the tavern in the Wilds, from level 4. Everything in it is
new content by this project, not part of the original game. The pack has no pictures, shapes or sounds of its
own; it names those that the client already has, by number. It needs format 4: a server and a launcher of
0.8.0 or newer.

Three kettles stand in three tunnels, and each must stay safe for the whole dungeon.

1. **Ducks.** They walk to a kettle and eat, until somebody hits them. Then blow on the fires together.
2. **Goats.** The same, but stronger.
3. **The Appetite.** At 70 and 35 percent of its health it cannot be hurt until all its waiters are beaten.

If a kettle is eaten empty or everybody falls, only this course starts again. Berta Ladle opens the door;
Oskar Crumb, beside Berta, has a quest for it.

- **Do not edit the JSON files by hand.** `python3 packs/tools/plus_dungeon_soup.py` writes them.
- Numbers: texts 7510000 to 7519999, kinds and the battle 3540010 to 3540012 and 3540200 to 3540299, quest
  4130002, people 9790300020 and 9790300021.
- After a change run `cargo test --test team_packs` and, from the root of the repository:

```
python3 scripts/foes_pack_check.py packs/plus-dungeon-soup --client <folder of the game client>
```
