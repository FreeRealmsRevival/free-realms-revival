# The Unfinished Tales

Made by fans, not by the makers of Free Realms: new quests that carry on stories the original game left open. The pack
is off until somebody turns it on, and nothing in the original changes. Every quest's title begins with "Tales:".

| Tale | Begins after | Where | Level | Quests | Battle |
| --- | --- | --- | --- | --- | --- |
| 0 The Story So Far | nothing | Sanctuary | any | none: a book and Nana Yarnwell retell the original | none |
| 1 The Exiles' Letter | "Chapter 1: The Queen's Last Hope", "The Search for Snorg" (Snapdragon) and "Fond Memories" (Virtalot) | Sanctuary, Wugachug, Briarwood | 5 and up | 4120101 to 4120105 | Overdue Paperwork |
| 2 Me Not Know Why | "Hungry Wolves" (Laggosh) and "Flower BAD" (Voggun) | the Forest Troll Village, Lakeshore | 5 and up | 4120201 to 4120204 | First We Bonk |
| 3 The Snow That Melts | "Key to the City" (Mayor Crystalline) | Snowhill | 8 and up | 4120301 to 4120304 | The King of Slush |
| 4 Come Back Later | "Dead Ends" (Iliya, Blackspore) | Blackspore, the Isle of Tears, Stillwater | 13 and up | 4120401 to 4120405 | Bring Iliya |
| 5 Wake Up, Dorn | "Saving a Friend" (Dorn) and "Feel Better Flowers" (Edvard) | Sunstone Valley, Shrouded Glade | 14 and up | 4120501 to 4120505 | The Dream That Won't End |
| 6 The Dojo Opens | "Ninja: Restoring Honor" (Ty) and "Defeat the Kraken" (Kai) | Seaside, Lakeshore, the Pixie Nursery | 16 and up | 4120601 to 4120604 | Lights Out |
| 7 The Other Half | "Chapter 1: The Queen's Last Hope" (Darkthorne) | Sanctuary, the Memorial Caverns, Briarwood | 18 and up | 4120701 to 4120708 | Something's Eating the Roots; Where the Roots Meet |

The level is that of the tale's hardest battle, and the first quest asks for it. Any job of that level can begin a tale, but
the battle needs a fighting job of that level: a level 13 Chef can begin tale 4 and then has to train a fighting job for its
battle. Each tale stands alone and can be finished by one player. Answers change words, never the way. The head of each `source/tale*.py` says
which lines of the original it starts from; everything after them is ours (R).

The JSON is written by `source/make.py`; edit `source/tale*.py`, then:

```
python3 packs/plus-expansion-unfinished-tales/source/make.py
python3 scripts/foes_pack_check.py packs/plus-expansion-unfinished-tales --client CLIENT_FOLDER
cargo test --test enabled_quest_menu_offers story_packs
```

Numbers (never moved once released): tale 4 has quests 41204xx, texts from 7440100 (a hundred for each quest), names
from 7481600, battle texts from 7488200, items, battles and pick-ups 35304xx, and people 97902004xx. The other tales
follow the same pattern. New lines of a finished tale go to the end of its block.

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
