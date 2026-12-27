"""Small language for "The Unfinished Tales": people, quests, pickups and battles, written out as the pack's JSON.

Each tale is a file of its own (tale4.py and so on) that begins with `tale(4)` and calls these with small numbers:
quest 1 of tale 4 is 4120401. `python3 make.py` writes everything again. Numbers never move once a version is out: a
quest's texts start at 7400000 + 100 * its number, every tale has its own block for names and battle texts, and new
lines of a finished tale go to the end of their block.
"""
import json
from pathlib import Path

PACK = Path(__file__).resolve().parent.parent
ID = PACK.name
SOURCE = "(R) The Unfinished Tales: a new story by this project, not part of the original game."
QUEST, TEXT, SMALL, PERSON = 4120000, 7400000, 3530000, 9790200000
TAKEN = {7430430}  # the client's own text file has another text under the key of this number
text, quests, people, nodes, spawns, bodies, fights, doors, items, attacks = {}, [], [], [], [], [], [], [], [], {}
pacing = {}


def why(more=""):
    return [{"kind": "reconstructed", "evidence": (SOURCE + " " + more).strip()}]


class Texts:
    """Hands out the numbers of one block."""
    def __init__(self, start, room):
        self.at, self.end = start, start + room

    def __call__(self, words):
        if words is None:
            return None
        self.at += self.at in TAKEN
        assert self.at < self.end, f"block full at {self.at}"
        text[self.at] = words
        self.at += 1
        return self.at - 1


base, names, spoken, labels = 0, None, None, {}


def tale(number):
    """Everything after this belongs to this tale."""
    global base, names, spoken, labels
    base, labels = number * 100, {}
    names, spoken = Texts(TEXT + 80000 + number * 400, 400), Texts(TEXT + 85000 + number * 800, 800)


def battle(words):
    """A title, a goal or a line of a battle."""
    return spoken(words)


def label(words):
    """A name that several things of a tale share."""
    if words not in labels:
        labels[words] = names(words)
    return labels[words]


def foe(number):
    """The number of a kind of enemy, or of a new item (from 90)."""
    return SMALL + base + number


def line(t, said, answer=None):
    """One page of a talk. `answer` is the button, or a list of (button, [pages that follow])."""
    row = {"text_id": t(said)}
    if isinstance(answer, list):
        row["choices"] = []
        for button, then in answer:
            choice = {"response_text_id": t(button)}
            if then:
                choice["then"] = [line(t, *page) for page in then]
            row["choices"].append(choice)
    elif answer:
        row["response_text_id"] = t(answer)
    return row


def person(number, name, model, at, heading, greeting, zone=("Sanctuary", 10), gate=None, scale=1.0, pages=()):
    """`pages`: (button, text) of what this person explains to everybody."""
    row = {
        "npc_id": PERSON + base + number, "name": name, "name_string_id": label(name), "zone": zone[0], "zone_id": zone[1],
        "roles": ["quest_giver"], "model_id": model, "position": at, "heading": heading, "scale": scale,
        "placement": "reference_data", "placement_source": "plus-story", "placement_confidence": "low",
        "position_reason": "(R) Chosen by us; on the ground, clear of walls and other people by the server's own terrain files.",
        "greeting_string_id": label(greeting), "quest_ids_given": [], "quests_given": [], "quests_accepted": [],
        "vendor_stock": None, "services": [], "source": why(),
    }
    if gate:  # one gate, or a list of gates that must all be open
        full = [{key: QUEST + base + value if key != "objectives" else value for key, value in one.items()}
                for one in (gate if isinstance(gate, list) else [gate])]
        row["quest_gate"] = full if isinstance(gate, list) else full[0]
    if pages:
        row["explainer_topics"] = [{"label_string_id": names(button), "body_string_id": names(page)} for button, page in pages]
    people.append(row)
    return row["npc_id"]


def thing(number, name, model, file, at, heading=0.0):
    """Something that only stands there."""
    bodies.append({"spawn_guid": PERSON + base + number, "legacy_npc_id": None, "model_id": model, "model_file_name": file,
                   "name": name, "name_string_id": label(name), "position": at, "heading": heading,
                   "capture_match": None, "source": why("Place chosen by us.")})


def pickup(key, name, model, number, spots, effect=5386, scale=1.0):
    """Things to pick up, each player their own."""
    nodes.append({
        "key": f"{ID}-{key}", "name": name, "name_id": label(name), "model_id": model, "scale": scale,
        "composite_effect_id": effect, "interact_range": 6, "cursor_id": 17, "hide_nameplate": False,
        "notifications": [{"image_id": 6, "name_id": label(name), "hide_overhead": True}],
        "placement_y_offset": 0.0, "drop_table": [], "source_tag": "reconstructed", "source_tags": {"key": SOURCE},
    })
    for index, at in enumerate(spots):
        spawns.append((f"{ID}-{key}", base + number + index, at))


def talk(npc, goal, pages):
    return {"kind": "talk_to_npc", "npc_id": npc}, goal, pages


def visit(at, goal, radius=8, zone=0):
    return {"kind": "visit_position", "zone_id": zone, "position": at, "radius": radius}, goal, None


def emote(phrase, at, goal, radius=12):
    return {"kind": "emote_at", "phrase_id": phrase, "zone_id": 0, "position": at, "radius": radius}, goal, None


def collect(key, count, goal):
    return {"kind": "collect_node", "node_type": f"{ID}-{key}", "quantity": count}, goal, None


def win(fight, goal):
    return {"kind": "complete_dungeon", "encounter_id": fight}, goal, None


def game(minigame, goal, **require):
    row = {"kind": "finish_minigame", "minigame_id": minigame, "count": 1}
    return ({**row, "require": require} if require else row), goal, None


def quest(number, title, giver, description, intro, steps, end, after=None, follows=(), coins=15, stars=100, things=(), any_after=None):
    """`after`: quests of this tale (the one before, when nothing is said). `follows`: quests of the original."""
    number += base
    t = Texts(TEXT + number * 100, 100)
    own = [number - 1] if after is None and number % 100 > 1 else [base + n for n in after or []]
    row = {"id": QUEST + number, "title_string_id": t("Tales: " + title), "giver_npc_id": giver,
           "prerequisite_quest_ids": [*follows, *(QUEST + n for n in own)], "objectives": []}
    if any_after:
        row["prerequisite_any_quest_ids"] = [QUEST + base + n for n in any_after]
    row["description_string_id"], row["intro_text_string_id"], row["end_text_string_id"] = t(description), t(intro), t(end)
    for index, (kind, goal, pages) in enumerate(steps, 1):
        step = {"kind": kind["kind"], "id": index, "text_string_id": t(goal), **{k: v for k, v in kind.items() if k != "kind"}}
        if pages:
            step["lines"] = [line(t, *page) for page in pages]
            step["complete_after_dialogue"] = True
        step["source"] = why()
        row["objectives"].append(step)
    row["rewards"] = [{"coins": coins, "items": [{"definition_id": i, "count": n, "source": why()} for i, n in things],
                       "job_xp": {"0": stars}, "source": why("Coins and stars stay within what the original pays for quests of this level.")}]
    row["source"], row["enabled"] = why(), True
    quests.append(row)
    by_id = {person["npc_id"]: person for person in people}
    if giver in by_id:  # a person of the original finds the quest by its giver
        by_id[giver]["quest_ids_given"].append(row["id"])


def door(number, title, name, model, at, heading, fight, scene, quest_step, scale=1.0):
    """Whoever stands in the world and opens a battle, for players at that step of a quest."""
    doors.append({"id": f"{ID.replace('-', '_')}_{fight['id'] - SMALL}", "kind": "starter", "title": title,
                  "guid": PERSON + base + number, "encounter_id": fight["id"] + 50, "name": name, "name_id": label(name),
                  "model_id": model, "scale": scale, "at": at, "heading": heading, "roam": 0, "fight": fight["id"],
                  "scene": scene, "quest_gate": {"quest": QUEST + base + quest_step[0], "objectives": quest_step[1]},
                  "source": why("The person who opens the battle, in a place chosen by us.")})


RULES = {"knockouts": 10, "group_max": 4, "time_limit_s": 0, "retry": True,
         "score": {"per_enemy": 300, "per_knockout_left": 25000, "knockout_penalty": 5000, "quick_value": 100000,
                   "quick_loss_per_s": 500}}


def prizes(shipped):
    """The prize wheel of one of the original's battles. Without prizes the start window shows the client's stand-in
    picture. Each battle here opens for one step of one quest, so nobody can collect them again and again."""
    file = PACK.parents[1] / f"prototype/osfr-tools/data/content/fights/{shipped}.json"
    return json.loads(file.read_text(encoding="utf-8"))["rewards"]["wheel"]


# (R) Each battle's "alone" is the share of the damage that reaches a player without a group.
# Chosen so that a player at the battle's lowest level, who makes no mistakes, keeps about a third of their health.
# The client's start window says "Requires a level 5, 9 or 13 combat job" for difficulty 3, 4 and 5 and has no words for any
# other level. A battle for another level is shown as difficulty 2, which says nothing, and names its level in its own text.
CARD_LEVEL = {3: 5, 4: 9, 5: 13}
STARS = {3: 150, 4: 225, 5: 325}  # what the server pays for that difficulty (combat_rules.json, battle_xp)


def fight(number, title, about, icon, place, kinds, actors, points, waves, goals, script, starter, quest_id, **more):
    difficulty = more["difficulty"]
    if more["level"] != CARD_LEVEL[difficulty]:
        difficulty = 2
        about = f"Level {more['level']} combat job needed. {about}"
    row = {"schema_version": 1, "id": SMALL + base + number, "kind": "battle", "title_id": battle(title),
           "description_id": battle(about), "icon_id": icon, "difficulty": difficulty,
           "entry": {"min_combat_level": more["level"], "quest_ids": [QUEST + base + quest_id], "starter": starter}, "place": place,
           "rules": {**RULES, "alone_damage_percent": more["alone"]}, "kinds": kinds, "actors": actors, "points": points, "waves": waves, "objectives": goals,
           "script": script, "rewards": {"coins": 25, "job_xp": 50 if difficulty > 2 else STARS[more["difficulty"]], "wheel": prizes(more["prizes"]), "drops": []},
           "source": why("Waves, boss, texts and rewards are ours; coins and experience stay within the shipped battles' own range.")}
    if difficulty != more["difficulty"]:
        row["loot_tier"] = more["difficulty"]  # power-ups go by the battle's real strength, not by the number on its card
    fights.append(row)
    pacing[str(row["id"])] = {"wave_gap_ms": 15000, "attack_ms": 2300,
                              "heals": {"chance": 0.8, "budget_pct": 400, "cooldown_ms": 3000},
                              "source": "(R) The healing budget the shipped battles use."}
    return row


def item(number, name, about, like, **more):
    """A keepsake: one of the original's items with our name on it."""
    items.append({"id": foe(number), "like": like, "name": names(name), "description": names(about), **more})
    return foe(number)


def say(words, how="bubble"):
    """A warning that comes back every few seconds is a `notice_red`: on the screen, but not in the chat."""
    return {"say": {"text_id": battle(words), "how": how}}


def write(path, value):
    path = PACK / path
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")


def open_at_battle_level():
    """A tale begins at the level of its hardest battle, so nobody is stopped in the middle of the story. Only its first
    quest asks for the level: who has begun goes on in any job, and needs the level again only at the battle."""
    for row in quests:
        if row["id"] % 100 == 1:
            row["min_level"] = max(f["entry"]["min_combat_level"] for f in fights
                                   if f["entry"]["quest_ids"][0] // 100 == row["id"] // 100)


def write_all():
    open_at_battle_level()
    write("text/en_us.json", {str(key): text[key] for key in sorted(text)})
    write(f"server/quests/{ID}.json", {"schema_version": 1, "records": quests})
    write(f"server/npcs/{ID}.json", {"schema_version": 1, "records": people})
    write("server/jobs.json", {"records": [{"id": "adventurer", "quest_ids": {"$append": [q["id"] for q in quests]}}]})
    places = [node_spawn(*spawn) for spawn in spawns]
    pools = [pool(kind["key"], sum(key == kind["key"] for key, _, _ in spawns)) for kind in nodes]
    write("server/quest_nodes.json", {"node_types": nodes, "pools": pools, "spawns": places})
    write("server/npc_spawns_extra.json", {"records": {"$append": bodies}})
    write("server/items.json", {"items": items})
    write("server/entrances.json", {"entrances": doors})
    write("server/attacks.json", {"attacks": attacks})
    write("server/instance_pacing.json", {"fights": pacing})
    for row in fights:
        write(f"server/fights/{row['id']}.json", row)


def node_spawn(key, number, at):
    return {"id": SMALL + number, "pool_key": key, "zone_definition_id": 1, "position": at, "heading": 0,
            "source_tag": "reconstructed",
            "source_tags": {"position": "(R) Chosen by us; on the ground and reachable by the server's own terrain files."}}


def pool(key, count):
    return {"key": key, "node_type": key, "zone_definition_id": 1, "max_active_nodes": count, "respawn_seconds": 30,
            "source_tag": "reconstructed", "source_tags": {"key": SOURCE}}
