# Soup for Everyone

A short team dungeon for one to five players, by the tavern in the Wilds, from level 4. Everything in it is
new content by this project, not part of the original game. The pack has no pictures or shapes of its own; it
names those that the client already has, by number. The quest's words are spoken. It needs format 4: a server and a launcher of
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

## Credits

**Voices made with AI.** The spoken lines in this pack were made on our own computer with Kokoro-82M v1.0, an open
text-to-speech model by hexgrad, licensed under Apache-2.0 (https://huggingface.co/hexgrad/Kokoro-82M). We mixed the
model's ready-made voices and changed their pitch and speed. No recording from the original game was used, and no
voice is meant to sound like an original actor or any other real person.

The model's author says it was trained on public domain and openly licensed audio, and on synthetic speech from
commercial text-to-speech services that the author does not name. Its training audio includes Koniwa (CC BY 3.0) and
SIWIS (CC BY 4.0).

The words are our own and are not part of the original game.

The sounds are not in Git: see "Spoken lines" in `packaging/README.md`.
