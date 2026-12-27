#!/usr/bin/env python3
"""Writes packs/plus-dungeon-soup: the short team dungeon "Soup for Everyone", for one to five players.

Three kettles stand in three tunnels of the cellar, and every one of them must stay on the fire. Everything
in it is ours: story, words, places, attacks and numbers. The cellar and the shapes of the creatures are the
client's. All of it is (R), chosen by us, and tuned with tests/team_packs.rs."""
from team_dungeon_kit import Texts, after, errand, finish_kinds, giver, leave, wave, write

PACK = "plus-dungeon-soup"
FIGHT, DOOR = 3540011, 3540012
BERTA, OSKAR = 9790300020, 9790300021
QUEST = 4130002
SOURCE = [{"kind": "reconstructed", "evidence": "(R) Soup for Everyone: new content by this project, not part of the original game."}]
WHY = "(R) Soup for Everyone: numbers and timing chosen by us; the animation and the effect are the client's."

t = Texts(7510000)
say = t.say


def tell(line, wait=0, on="actor:berta"):
    return t.tell(line, on, wait)


attacks = {
    "sfe_peck": {"kind": "melee", "reach": 2.5, "hit": 0.7, "interval_ms": 2200, "animation": 1001, "effect": 5409},
    "sfe_butt": {"kind": "melee", "reach": 3, "hit": 0.9, "interval_ms": 2600, "windup_ms": 300, "animation": 1001,
                 "effect": 5409},
    "sfe_stomp": {"kind": "burst", "at": "self", "radius": 7, "hit": 2.4, "windup_ms": 2500, "animation": 1012,
                  "land_effect": 5707, "riders": [{"status": "knock_down", "ms": 1000}]},
}
for row in attacks.values():
    row["note"] = WHY

name = {"duck": t("Soup Duck"), "goat": t("Uninvited Goat"), "boss": t("The Appetite"), "kettle": t("Soup Kettle"),
        "fire": t("Cooking Fire"), "berta": t("Berta Ladle"), "oskar": t("Oskar Crumb")}
LANES = ("west", "east", "south")


def eater(lane, model, name_id, title, id, attack, speed, rank, **more):
    """Walks to one kettle and eats there, until somebody hits it."""
    return {"definition_id": id, "name": title, "name_id": name_id, "model_id": model, "rank": rank, "tags": ["eaters"], **more,
            "behaviour": {"use": "melee", "reach": 2.5, "move_speed": speed, "notice": 40, "chase_limit": 120, **errand(
                f"to_{lane}", {"id": "cross", "when": {"hit": {}}, "once": True,
                               "do": [{"stance": {"move": "chase", "attack": attack}}]})}}


kinds = {
    "kettle": {"definition_id": 3540220, "name": "Soup Kettle", "name_id": name["kettle"], "model_id": 432, "side": "ally",
               "rank": "object", "nameplate": "normal", "max_health": 9000},
    "fire": {"definition_id": 3540221, "name": "Cooking Fire", "name_id": name["fire"], "model_id": 204, "side": "ally",
             "rank": "object", "nameplate": "normal", "overhead_effect_id": 5486},
    "berta": {"definition_id": 3540222, "name": "Berta Ladle", "name_id": name["berta"], "model_id": 4574, "side": "ally",
              "rank": "object", "nameplate": "normal"},
    "boss": {"definition_id": 3540210, "name": "The Appetite", "name_id": name["boss"], "model_id": 135, "rank": "dungeon_boss",
             "boss": True, "scale": 2.4, "max_health": 40000, "tags": ["eaters"],
             "behaviour": {"use": "melee", "stance": {"move": "chase", "attack": "sfe_butt"}, "reach": 3, "move_speed": 4.5,
                           "notice": 60, "chase_limit": 150, "rules": [
                 {"id": "hello", "when": {"spawned": {"after_ms": 700}}, "once": True, "do": [
                     say("I was told there was soup. I was not told there was a line.", how="red")]},
                 {"id": "stomp", "when": {"every": {"ms": 13000, "first_ms": 7000}}, "if": [{"phase": 0}, {"health_above": 0}], "do": [
                     {"stance": {"move": "hold"}},
                     {"telegraph": {**say("My tummy ROARS! Step back!", how="red"), "ms": 400, "attack": "sfe_stomp"}},
                     {"stance": {"move": "chase", "attack": "sfe_butt"}, "wait_ms": 3500}]},
             ] + [
                 {"id": f"snack_{n}", "when": {"health_below": {"pct": pct}}, "once": True, "if": [{"health_above": 0}], "do": [
                     {"set": {"invulnerable": True}}, {"phase": {"n": n}}, {"stance": {"move": "hold"}},
                     say("Waiters! Bring me the kettles. ALL the kettles!", how="red"), {"signal": {"name": f"snack_{n}"}}]}
                 for n, pct in ((1, 70), (2, 35))
             ] + [
                 {"id": f"hungry_{n}", "when": {"signal": {"name": f"no_soup_{n}"}}, "if": [{"phase": n}], "do": [
                     {"phase": {"n": 0}}, {"set": {"invulnerable": False}},
                     say("No soup? Not one spoon? I feel weak...", how="red"),
                     {"status": {"id": "stun", "to": "self", "ms": 5000}},
                     {"stance": {"move": "chase", "attack": "sfe_butt"}}]}
                 for n in (1, 2)
             ] + [
                 {"id": "bye", "when": {"died": {}}, "once": True, "do": [say("Could I... have it... to go?")]}]}},
    "starter": {"definition_id": 3540230, "name": "Berta Ladle", "name_id": name["berta"], "model_id": 4574, "rank": "normal"},
}
for i, lane in enumerate(LANES):
    kinds[f"duck_{lane}"] = eater(lane, 417, name["duck"], "Soup Duck", 3540201 + i, "sfe_peck", 3.5, "minion")
    kinds[f"goat_{lane}"] = eater(lane, 136, name["goat"], "Uninvited Goat", 3540205 + i, "sfe_butt", 3.0, "normal")
finish_kinds(kinds)

# Heights from the client's own floor; every point has two metres of free ground around it.
kettle = {"west": [106, 21.99, 57], "east": [157, 21.7, 60], "south": [122, 20.05, 93]}
fire = {"west": [108, 20.99, 62], "east": [155, 21.23, 64], "south": [126, 20.05, 91]}
doors = {"west": [80, 25.23, 60], "east": [205, 23.2, 55], "south": [114, 16.0, 120]}
points = {"middle": [[130, 19.44, 60]], "fires": list(fire.values())}
for lane in LANES:
    x, y, z = kettle[lane]
    # A route goes round; these few steps keep an eater at its kettle.
    points[f"to_{lane}"] = [[x + 1, y, z], [x - 1, y, z + 1], [x - 1, y, z - 1]]
    points[f"from_{lane}"] = [doors[lane]]


def course(id, when, lanes, **more):
    return wave(id, when, [(f"{kind}_{lane}", count, f"from_{lane}") for lane, kind, count in lanes], **more)


manual = "manual"
waves = [
    course("ducks_1", {"fight_started": {"after_ms": 9000}}, [("west", "duck", 3)]),
    course("ducks_2", after("ducks_1", 1), [("east", "duck", 3), ("south", "duck", 2)], or_after_ms=22000),
    course("ducks_3", after("ducks_2", 1), [("west", "duck", 2), ("east", "duck", 2), ("south", "duck", 2)], or_after_ms=25000),
    course("goats_1", {"objective_done": {"id": "fires"}}, [("south", "goat", 2), ("west", "duck", 2)]),
    course("goats_2", after("goats_1", 1), [("west", "goat", 2), ("east", "goat", 1)], or_after_ms=25000),
    course("goats_3", after("goats_2", 1), [("west", "goat", 1), ("east", "goat", 2), ("south", "duck", 3)], or_after_ms=25000),
    course("more_ducks", manual, [("east", "duck", 2), ("south", "duck", 2)]),
    course("more_goats", manual, [("east", "goat", 1), ("south", "goat", 2)]),
    course("snack_1", manual, [("west", "duck", 2), ("east", "duck", 2), ("south", "duck", 2)]),
    course("snack_2", manual, [("west", "goat", 1), ("east", "goat", 1), ("south", "goat", 1), ("south", "duck", 2)]),
]
MIDDLE = {"at": [130, 19.44, 60], "heading": [-1, 0, 0]}
objectives = [
    {"id": "ducks", "kind": "defeat", "text_id": t("Chase the Soup Ducks away"), "primary": True,
     "target": {"waves": ["ducks_1", "ducks_2", "ducks_3"]}, "checkpoint": MIDDLE},
    {"id": "fires", "kind": "hold", "text_id": t("Blow on the Cooking Fires together"), "target": {"point": "fires"}, "primary": True},
    {"id": "goats", "kind": "defeat", "text_id": t("Send the Uninvited Goats home"), "primary": True,
     "target": {"waves": ["goats_1", "goats_2", "goats_3"]}, "checkpoint": MIDDLE},
    {"id": "appetite", "kind": "defeat", "text_id": t("Defeat The Appetite"), "target": {"actor": "boss"}, "primary": True},
] + [
    {"id": f"kettle_{lane}", "kind": "defend", "text_id": t(f"Keep the {lane} kettle safe"), "target": {"actor": f"kettle_{lane}"},
     "primary": True, "concurrent": True, "until": {"defeated": {"tag": "actor:boss", "count": 1}},
     "pressure": {"within": 4, "damage": 90, "every_ms": 1000}}
    for lane in LANES
]
script = [
    {"id": "enter", "when": {"fight_started": {"after_ms": 1000}}, "once": True, "do": [
        tell("Three kettles, three tunnels, and I only have two hands. Thank you for coming!"),
        tell("Whoever smells the soup, eats the soup. Don't let them near a kettle!", 4500)]},
    {"id": "fires_open", "when": {"objective_done": {"id": "ducks"}}, "once": True, "do": [
        tell("The fires are going out! Someone at EACH fire with an arrow, and blow together!")]},
    {"id": "goats_in", "when": {"objective_done": {"id": "fires"}}, "once": True, "do": [
        tell("Lovely, it's bubbling again! Oh no. That's not bubbling. That's goats.")]},
    {"id": "boss_in", "when": {"objective_done": {"id": "goats"}}, "once": True, "do": [
        tell("Do you hear a tummy? A BIG tummy?", 1500), {"wake": {"tag": "actor:boss"}, "wait_ms": 3000}]},
    leave("rest_ducks", {"objective_done": {"id": "ducks"}}, ["more_ducks"]),
    leave("rest_goats", {"objective_done": {"id": "goats"}}, ["more_goats"]),
    {"id": "more_1", "when": after("ducks_2", 3), "if": [{"players": {"min": 4, "max": 10}}], "once": True,
     "do": [{"spawn_wave": {"id": "more_ducks"}}]},
    {"id": "more_2", "when": after("goats_1", 1), "if": [{"players": {"min": 4, "max": 10}}], "once": True,
     "do": [{"spawn_wave": {"id": "more_goats"}}]},
]
for n in (1, 2):
    script += [
        {"id": f"snack_{n}", "when": {"signal": {"name": f"snack_{n}"}}, "once": True, "do": [
            {"spawn_wave": {"id": f"snack_{n}"}, "wait_ms": 1000},
            tell("You can't hurt it while it's waiting for soup. Stop the waiters, everywhere!", 500)]},
        {"id": f"no_soup_{n}", "when": {"tag_dead": {"tag": f"wave:snack_{n}", "left": 0}}, "once": True, "do": [
            {"signal": {"name": f"no_soup_{n}"}, "on": "actor:boss"}, tell("It's weak with hunger. NOW!", 300)]},
    ]

fight = {
    "schema_version": 1, "id": FIGHT, "kind": "dungeon", "title_id": t("Soup for Everyone"),
    "description_id": t("Level 4 combat job needed. "
                        "For one to five players, best with three or more. Three kettles of soup stand in three tunnels, and the "
                        "whole cellar is hungry. Split up, keep every kettle safe, and blow on the fires together. If a kettle "
                        "is emptied or everyone falls, only that course starts over."),
    "icon_id": 674, "difficulty": 2,
    "entry": {"min_combat_level": 4, "starter": {"definition": "starter", "at": [-409, 16.3, -236], "roam": 0}},
    "place": {"zone": 1202, "arena": "sg_tavern_cellar", "arrive": MIDDLE["at"], "heading": [-1, 0, 0],
              "exit_door": [134, 19.44, 57]},
    "rules": {"group_max": 5, "time_limit_s": 0, "retry": True, "recover_s": 8,
              "score": {"per_enemy": 300, "per_knockout_left": 0, "knockout_penalty": 0, "quick_value": 100000, "quick_loss_per_s": 150},
              "team": {"health_per_player": 70, "damage_per_player": 8, "lives_per_player": 2, "restarts": 10,
                       "least_share": 25, "full_rewards_per_day": 1, "repeat_percent": 25, "keep_s": 180}},
    "kinds": kinds,
    "actors": {
        "berta": {"definition": "berta", "at": [128, 19.44, 64], "heading": 3.1},
        "boss": {"definition": "boss", "at": [124, 16.03, 24], "heading": 0, "boss": True, "dormant": True},
        **{f"kettle_{lane}": {"definition": "kettle", "at": at} for lane, at in kettle.items()},
        **{f"fire_{lane}": {"definition": "fire", "at": at} for lane, at in fire.items()},
    },
    "points": points,
    "holds": {"fires": {"points": "fires", "radius": 4, "needs": [1, 2, 2, 3, 3], "ms": 4000}},
    "waves": waves, "objectives": objectives, "script": script,
    "rewards": {"coins": 160, "job_xp": 120}, "source": SOURCE,
}
entrance = {"id": "plus_dungeon_soup", "kind": "starter", "title": "Soup for Everyone", "guid": BERTA, "encounter_id": DOOR,
            "name": "Berta Ladle", "name_id": name["berta"], "model_id": 4574, "scale": 1.0, "at": [-409, 16.3, -236],
            "heading": 1.6, "roam": 0, "fight": FIGHT, "scene": "sg_tavern_cellar", "source": SOURCE}
quest = {
    "id": QUEST, "title_string_id": t("A Spoon for Oskar"), "giver_npc_id": OSKAR, "prerequisite_quest_ids": [],
    "objectives": [
        {"kind": "complete_dungeon", "id": 1, "text_string_id": t("Ask Berta Ladle for Soup for Everyone, and save the soup"),
         "encounter_id": FIGHT, "source": SOURCE},
        {"kind": "talk_to_npc", "id": 2, "text_string_id": t("Tell Oskar Crumb that there is soup"), "npc_id": OSKAR,
         "lines": [{"text_id": t("Is there soup? Please say there's soup."), "response_text_id": t("There is soup.")},
                   {"text_id": t("You are the best people I know, and I know a baker."), "response_text_id": t("Enjoy!")}],
         "complete_after_dialogue": True, "source": SOURCE}],
    "rewards": [{"coins": 40, "items": [], "job_xp": {}, "source": SOURCE}], "source": SOURCE,
    "description_string_id": t("Berta cooks for the whole town, and something in the cellar eats faster than she cooks."),
    "intro_text_string_id": t("I came for a spoon of soup. That was at noon. Berta is still down there, and the cellar quacks. "
                              "Would you help her? Take two or three friends. There are three kettles."),
    "end_text_string_id": t("Hot. Salty. A little feather in it. Perfect."), "enabled": True,
}
write(PACK, {
    "mod.json": {
        "format": 4, "id": PACK, "name": "Soup for Everyone", "version": "0.1.1", "author": "Free Realms Revival",
        "description": "A short team dungeon for one to five players by the tavern: keep three soup kettles safe from ducks, goats "
                       "and The Appetite. Needs server version 0.8.0 or newer. Not part of the original game. Voices made with AI."},
    f"server/fights/{FIGHT}.json": fight,
    "server/attacks.json": {"attacks": attacks},
    "server/entrances.json": {"entrances": [entrance]},
    f"server/npcs/{PACK}.json": {"schema_version": 1, "records": [
        giver(OSKAR, "Oskar Crumb", name["oskar"], t("Smell that? That's hope. And onion."), 4571, [-405, 15.9, -236], 1.6,
              "Wilds", [QUEST], PACK, SOURCE)]},
    f"server/quests/{PACK}.json": {"schema_version": 1, "records": [quest]},
    "server/jobs.json": {"records": [{"id": "adventurer", "quest_ids": {"$append": [QUEST]}}]},
    "text/en_us.json": t,
})
print(len(t), "lines of text")
