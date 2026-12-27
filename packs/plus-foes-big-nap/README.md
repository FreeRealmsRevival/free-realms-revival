# The Big Nap

Six new foes for beginners and strong players, five quests, four items and a battle for one to four.
Old Rumblesnore the yeti cannot sleep: tire him out, and stop hitting him when he nods off.
Everything here is new content by this project, not part of the original game. The pack has no pictures
of its own; it names those that the client already has, by number. Its only own sounds are the spoken words of its quests.

- **Edit the JSON files by hand.** The program that wrote the first version is not in the repository.
- Numbers: texts 7070000 to 7079999, foes, items and the battle 3515000 to 3517999, quests 4105000 to
  4105999, people and bodies 9790060000 to 9790069999.
- In the world +x is north and +z is east.
- Check it after every change, from the root of the repository:

```
python3 scripts/foes_pack_check.py packs/plus-foes-big-nap --client <folder of the game client>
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
