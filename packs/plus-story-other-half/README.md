# The Other Half

A new main story of thirty quests in five chapters. It goes on where the original stopped: half of the Heartseed is
stolen, and nobody knows who the heroes of the Unbinding were. Everything in it is ours (R).

Start: Penny Inkwell on the plaza in Sanctuary, from level 1. No other quest is needed, and nobody needs to know the old story.

| Chapter | Place | Quests | Boss |
| --- | --- | --- | --- |
| 1 Nobody's Statue | Sanctuary | 1 to 7 | The Overwind |
| 2 The Quiet Castle | Briarheart | 8 to 13 | The Shush |
| 3 Five Nobodies | Snowhill, Merry Vale, Perry's Pasture, Seaside, Wugachug; five quests in any order | 14 to 20 | Number Ten |
| 4 The Thief Who Counted | Wilds, Blackspore, Brambleback's Bayou | 21 to 25 | Number Eleven |
| 5 The Room That Counts | Briarheart, Sanctuary | 26 to 30 | The Last Councillor |

Choices change words, never the way. Every battle can be won alone.

The JSON is written by `source/make.py`; edit `source/chapter*.py`, then:

```
python3 packs/plus-story-other-half/source/make.py
python3 scripts/foes_pack_check.py packs/plus-story-other-half --client CLIENT_FOLDER
cargo test --test enabled_quest_menu_offers story_packs
```

Numbers (never moved once released): quests 4120001 to 4120030; texts 7400000 to 7499999, a hundred for each quest;
battles, doors and pick-ups from 3530000; people from 9790200000. New lines of a finished quest go to the end of its block.
