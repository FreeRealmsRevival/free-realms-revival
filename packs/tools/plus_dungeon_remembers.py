#!/usr/bin/env python3
"""Writes packs/plus-dungeon-remembers: the team dungeon "The Room That Remembers".

Everything in it is ours: story, words, places of the enemies, attacks and numbers. The cave and
the shapes of the creatures are the client's. All of it is (R), chosen by us, and tuned with
`simulate_team` (tests/team_packs.rs). Run it from anywhere; it needs nothing but Python."""
from team_dungeon_kit import Texts, after, finish_kinds, giver, wave, write

FIGHT, DOOR = 3540001, 3540002
POSY, KEEPER = 9790300001, 9790300010
QUEST = 4130001
BOSS_HEALTH = 95000
SOURCE = [{"kind": "reconstructed", "evidence": "(R) The Room That Remembers: new content by this project, not part of the original game."}]
WHY = "(R) The Room That Remembers: numbers and timing chosen by us; the animation and the effect are the client's."

t = Texts(7500000)
say = t.say


def tell(line, on="actor:pim", wait=0):
    return t.tell(line, on, wait)


# ---------------------------------------------------------------- attacks
attacks = {
    "trr_nip": {"kind": "melee", "reach": 2.5, "hit": 0.8, "interval_ms": 2300, "animation": 1001, "effect": 5409},
    "trr_dust": {"kind": "lob", "range": 14, "radius": 1.6, "hit": 0.7, "interval_ms": 3000, "travel_ms": 800,
                 "animation": 1101, "land_effect": 5707},
    "trr_stamp": {"kind": "burst", "at": "self", "radius": 5, "hit": 3.0, "windup_ms": 1800, "animation": 1012,
                  "land_effect": 5707, "riders": [{"status": "knock_down", "ms": 1000}]},
    "trr_swipe": {"kind": "melee", "reach": 4.5, "hit": 0.8, "interval_ms": 2500, "windup_ms": 500, "animation": 1001,
                  "effect": 5409},
    "trr_number": {"kind": "lob", "range": 26, "radius": 3, "hit": 2.2, "travel_ms": 1500, "animation": 1111,
                   "land_effect": 15194},
    "trr_zero": {"kind": "burst", "at": "self", "radius": 9, "hit": 3.2, "windup_ms": 3000, "animation": 1112,
                 "land_effect": 15626, "riders": [{"status": "knock_down", "ms": 1200, "knockback": 5}]},
}
for row in attacks.values():
    row["note"] = WHY

# ---------------------------------------------------------------- creatures
name = {
    "wheel": t("Small Wheel"), "imp": t("Wound-up Gloamling"), "clerk": t("The Head Wheel"),
    "copy": t("Copy, Just to Be Sure"), "boss": t("The Last Councillor"), "pim": t("Pim"),
    "lever": t("Winding Post"), "clock": t("Clock of the Room"), "wicket": t("Wicket"), "tree": t("The Quiet Corner"),
}


def melee(attack="trr_nip", speed=4.5, reach=2.5, rules=()):
    return {"use": "melee", "stance": {"move": "chase", "attack": attack}, "reach": reach, "move_speed": speed,
            "notice": 40, "chase_limit": 90, "rules": list(rules)}


kinds = {
    "wheel": {"definition_id": 3540101, "name": "Small Wheel", "name_id": name["wheel"], "model_id": 3885,
              "rank": "minion", "behaviour": melee(speed=5.0)},
    "imp": {"definition_id": 3540102, "name": "Wound-up Gloamling", "name_id": name["imp"], "model_id": 4201,
            "rank": "normal", "behaviour": {
                **melee(), "stance": {"move": "keep_away", "min": 5, "max": 12, "attack": "trr_dust"},
                "rules": [{"id": "bark", "when": {"engaged": {}}, "if": [{"chance": 0.3}], "cooldown_ms": 15000,
                           "do": [say("Tick!", "Tock!", "Is it over? It is never over!")]}]}},
    "clerk": {"definition_id": 3540103, "name": "The Head Wheel", "name_id": name["clerk"], "model_id": 3885,
              "rank": "boss", "boss": True, "scale": 2.4, "behaviour": melee("trr_swipe", 4.0, 4.0, [
                  {"id": "hello", "when": {"spawned": {"after_ms": 500}}, "once": True,
                   "do": [say("Tickets, please. Nobody has a ticket? How untidy.")]},
                  {"id": "stamp", "when": {"every": {"ms": 11000, "first_ms": 7000}}, "if": [{"health_above": 0}],
                   "do": [{"stance": {"move": "hold"}},
                          {"telegraph": {**say("STAMP coming! Please step back!", how="red"), "ms": 400,
                                         "attack": "trr_stamp"}},
                          {"stance": {"move": "chase", "attack": "trr_swipe", "wait_ms": 3000}}]},
              ])},
    "copy": {"definition_id": 3540104, "name": "Copy, Just to Be Sure", "name_id": name["copy"], "model_id": 3970,
             "rank": "normal", "behaviour": melee(speed=4.0)},
    "boss": {"definition_id": 3540110, "name": "The Last Councillor", "name_id": name["boss"], "model_id": 3933,
             "rank": "dungeon_boss", "boss": True, "scale": 2.0, "max_health": BOSS_HEALTH, "behaviour": melee("trr_swipe", 3.8, 4.5, [
                 {"id": "hello", "when": {"spawned": {"after_ms": 800}}, "once": True, "do": [
                     say("One. Two. Three. You are visitor number four. Please be sorry quietly."),
                     {**say("I remember this day. I lost it. I would like to win it now.", how="red"), "wait_ms": 5000}]},
                 {"id": "number", "when": {"every": {"ms": 7000, "first_ms": 5000}},
                  "if": [{"phase": 0}, {"health_above": 0}], "do": [
                      {"target": {"rule": "nearest"}},
                      {"telegraph": {**say("You have no number. That is a mistake. Hold still.", "This number is yours. Catch."),
                                     "ms": 600, "attack": "trr_number"}}]},
                 {"id": "zero", "when": {"every": {"ms": 15000, "first_ms": 11000}},
                  "if": [{"phase": 0}, {"health_above": 0}], "do": [
                      {"stance": {"move": "hold"}},
                      {"telegraph": {**say("Three. Two. One. ZERO! Everybody stand back, please.", how="red"),
                                     "ms": 400, "attack": "trr_zero"}},
                      {"stance": {"move": "chase", "attack": "trr_swipe", "wait_ms": 4000}}]},
             ] + [
                 {"id": f"count_{pct}", "when": {"health_below": {"pct": pct}}, "once": True, "if": [{"health_above": 0}],
                  "do": [{"set": {"invulnerable": True}}, {"phase": {"n": 1}}, {"stance": {"move": "hold"}},
                         say("Nobody leaves before zero. I am counting. One. Two. Three...", how="red"),
                         {"signal": {"name": "counting"}}]}
                 for pct in (75, 50, 25)
             ] + [
                 {"id": "again", "when": {"every": {"ms": 9000, "first_ms": 4000}}, "if": [{"phase": 1}],
                  "do": [say("Seven. Eight. Nine. Please do not touch the clocks.", "I do not hate you. Hating takes minutes.")]},
                 {"id": "lost", "when": {"signal": {"name": "lost_count"}}, "if": [{"phase": 1}], "do": [
                     # Nothing here waits but the last words: a strong group reaches the next count before the
                     # stun is over, and a late step would undo it.
                     {"phase": {"n": 0}}, {"set": {"invulnerable": False}},
                     say("Eleven. Eleven. Ele... Where was I?", how="red"),
                     {"status": {"id": "stun", "to": "self", "ms": 6000}},
                     {"stance": {"move": "chase", "attack": "trr_swipe"}},
                     {**say("Never mind. From the beginning."), "wait_ms": 6000}]},
                 {"id": "bye", "when": {"died": {}}, "once": True, "do": [
                     say("Zero. Oh. So that is what comes after.")]},
             ])},
    "pim": {"definition_id": 3540120, "name": "Pim", "name_id": name["pim"], "model_id": 458, "side": "ally",
            "nameplate": "normal", "interact": {"goal": "pim", "cursor": 5}},
    "lever": {"definition_id": 3540121, "name": "Winding Post", "name_id": name["lever"], "model_id": 3935,
              "side": "ally", "rank": "object", "nameplate": "normal", "scale": 0.4, "overhead_effect_id": 5486},
    "clock": {"definition_id": 3540122, "name": "Clock of the Room", "name_id": name["clock"], "model_id": 3935,
              "side": "ally", "rank": "object", "nameplate": "normal", "scale": 0.4, "overhead_effect_id": 5486},
    "corner": {"definition_id": 3540123, "name": "The Quiet Corner", "name_id": name["tree"], "model_id": 256,
               "side": "ally", "rank": "object", "nameplate": "normal"},
}

finish_kinds(kinds)

# ---------------------------------------------------------------- places (all on walkable ground)
levers = [[414, 21.23, 371], [445, 20.31, 370], [415, 20.24, 320], [446, 21.61, 320]]
clocks = [[260, 20.05, 370], [294, 20.03, 374], [260, 20.6, 402], [290, 19.96, 402]]
points = {
    "hall": [[430, 20.13, 368]],
    "north": [[418, 20.45, 330], [434, 20.15, 318], [444, 20.27, 328]],
    "south": [[416, 20.43, 362], [432, 20.26, 376], [446, 20.04, 362]],
    "sides": [[450, 20.06, 340], [420, 20.23, 320], [412, 20.18, 350], [448, 19.93, 352]],
    "walk_1": [[392, 20.69, 312], [390, 20.3, 320]],
    "walk_2": [[372, 22.1, 312], [360, 21.23, 328], [374, 21.02, 326]],
    "walk_3": [[350, 21.26, 342], [340, 22.04, 330], [336, 20.06, 346]],
    "walk_4": [[320, 20.18, 350], [325, 20.71, 360], [315, 20.49, 365]],
    "heart": [[275, 19.4, 386]],
    "copies": [[266, 20.05, 378], [286, 19.83, 378], [266, 19.6, 396], [284, 20.32, 396]],
    "levers": levers, "clocks": clocks,
}


manual = "manual"
waves = [
    wave("hall_1", {"player_within": {"point": "hall", "m": 24}}, [("wheel", 5, "south")]),
    wave("hall_2", after("hall_1", 1), [("wheel", 4, "north"), ("imp", 2, "sides")], or_after_ms=30000),
    wave("winding", manual, [("wheel", 3, "sides")], repeat={"times": 5, "every_ms": 600000}),
    wave("walk_1", manual, [("wheel", 3, "walk_1"), ("imp", 1, "walk_1")]),
    wave("walk_2", after("walk_1", 1), [("wheel", 2, "walk_2"), ("copy", 2, "walk_2")]),
    wave("walk_3", after("walk_2", 1), [("wheel", 4, "walk_3"), ("imp", 2, "walk_3")]),
    wave("walk_4", after("walk_3", 1), [("copy", 3, "walk_4"), ("imp", 1, "walk_4")]),
    wave("copies", manual, [("copy", 4, "copies")], repeat={"times": 3, "every_ms": 600000}),
    # Only larger groups meet these; no goal counts them.
    wave("hall_4", manual, [("wheel", 3, "sides"), ("imp", 2, "north")]),
    wave("hall_7", manual, [("copy", 4, "sides"), ("imp", 2, "south")]),
    wave("walk_2_4", manual, [("copy", 2, "walk_2"), ("imp", 1, "walk_3")]),
    wave("walk_3_7", manual, [("copy", 4, "walk_3"), ("wheel", 3, "walk_4")]),
    wave("copies_4", manual, [("imp", 3, "copies")], repeat={"times": 3, "every_ms": 600000}),
    wave("copies_7", manual, [("copy", 4, "copies")], repeat={"times": 3, "every_ms": 600000}),
]
objectives = [
    {"id": "wheels", "kind": "defeat", "text_id": t("Stop the Small Wheels"), "target": {"waves": ["hall_1", "hall_2"]}, "primary": True},
    {"id": "posts", "kind": "hold", "text_id": t("Stand at the Winding Posts together"), "target": {"point": "posts"}, "primary": True},
    {"id": "clerk", "kind": "defeat", "text_id": t("Defeat the Head Wheel"), "target": {"actor": "clerk"}, "primary": True,
     "checkpoint": {"at": [408, 20.24, 314], "heading": [-1, 0, 0]}},
    {"id": "pim", "kind": "escort", "text_id": t("Bring Pim to the Quiet Corner"), "target": {"actor": "pim"}, "to": "corner",
     "speed": 6.0, "radius": 6.0, "primary": True, "follow_text_id": t("I carry half a seed. You carry the rest: the hitting."),
     "delivered_text_id": t("Here it is quiet. I wait. Please win slowly but surely."),
     "checkpoint": {"at": [302, 20.09, 368], "heading": [-0.8, 0, 0.6]}},
    {"id": "council", "kind": "defeat", "text_id": t("Defeat the Last Councillor"), "target": {"actor": "boss"}, "primary": True,
     "delay_ms": 2500},
]
script = [
    {"id": "enter", "when": {"player_within": {"point": "hall", "m": 26}}, "once": True, "do": [
        tell("Psst! I am Pim. This room remembers the day it was beaten.", wait=1500),
        tell("Today it wants to win. So today we win again. That was the plan, right?", wait=6000)]},
    {"id": "posts_open", "when": {"objective_done": {"id": "wheels"}}, "once": True, "do": [
        {"phase": {"n": 5}},
        tell("They wind themselves up again! Go to the posts with the arrows!"),
        tell("Spread out, and stand there at the same time. Then it stops!", wait=5000)]},
    # The wheels come back until the posts are held, and then lie down for good.
    {"id": "wind", "when": {"every": {"ms": 11000, "first_ms": 3000}}, "if": [{"phase": 5}], "max": 5, "do": [
        {"spawn_wave": {"id": "winding"}}]},
    {"id": "clerk_in", "when": {"objective_done": {"id": "posts"}}, "once": True, "do": [
        {"phase": {"n": 0}}, 
        tell("It stopped! Oh. Now it wants to see tickets."), {"wake": {"tag": "actor:clerk"}, "wait_ms": 2500}]},
    {"id": "clerk_out", "when": {"objective_done": {"id": "clerk"}}, "once": True, "do": [
        tell("Talk to me! I go with whoever asks. I am brave, but only behind somebody.", wait=1500)]},
    {"id": "walk", "when": {"player_within": {"point": "walk_1", "m": 14}}, "if": [{"phase": 1}], "once": True, "do": [
        {"spawn_wave": {"id": "walk_1"}}]},
    {"id": "phase_1", "when": {"objective_done": {"id": "clerk"}}, "once": True, "do": [{"phase": {"n": 1}}]},
    {"id": "phase_2", "when": {"objective_done": {"id": "pim"}}, "once": True, "do": [
        {"phase": {"n": 2}},
        tell("When it counts, nothing hurts it.", wait=2000),
        tell("Stand at the clocks together, then it forgets where it was!", wait=5000)]},
    {"id": "council_in", "when": {"player_within": {"point": "heart", "m": 26}}, "if": [{"phase": 2}], "once": True, "do": [
        {"wake": {"tag": "actor:boss"}, "wait_ms": 2500}]},
    {"id": "counting", "when": {"signal": {"name": "counting"}}, "do": [
        {"phase": {"n": 3}}, {"spawn_wave": {"id": "copies"}, "wait_ms": 1500},
        tell("The clocks! Somebody at each clock, all together!", wait=1000)]},
    {"id": "clocks_held", "when": {"signal": {"name": "held:clocks"}}, "if": [{"phase": 3}], "do": [
        {"phase": {"n": 2}}, {"signal": {"name": "lost_count"}, "on": "actor:boss"},
        tell("It lost count! NOW! Hit it!", wait=500)]},
]
for when, least, more in [
    (after("hall_1", 1), 4, "hall_4"), (after("hall_2", 3), 7, "hall_7"),
    (after("walk_1", 1), 4, "walk_2_4"), (after("walk_2", 1), 7, "walk_3_7"),
]:
    script.append({"id": f"more_{more}", "when": when, "if": [{"players": {"min": least, "max": 10}}], "once": True,
                   "do": [{"spawn_wave": {"id": more}}]})
for goal, gone in [("posts", ("winding", "hall_4", "hall_7")), ("pim", [f"walk_{n}" for n in ("1", "2", "3", "4", "2_4", "3_7")])]:
    script.append({"id": f"rest_{goal}", "when": {"objective_done": {"id": goal}}, "once": True,
                   "do": [{"leave": {}, "on": f"wave:{wave_id}"} for wave_id in gone]})
for least in (4, 7):
    script.append({"id": f"more_copies_{least}", "when": {"signal": {"name": "counting"}},
                   "if": [{"players": {"min": least, "max": 10}}],
                   "do": [{"spawn_wave": {"id": f"copies_{least}"}, "wait_ms": 3000 * (least // 3)}]})
needs = [1, 2, 2, 2, 3, 3, 4, 4, 4, 4]
fight = {
    "schema_version": 1, "id": FIGHT, "kind": "dungeon",
    "title_id": t("The Room That Remembers"),
    "description_id": t("For one to ten players, best with friends. The counting machine was beaten once. This room remembers that day, "
                        "and the Last Councillor wants to win it this time. Stand at the posts and the clocks together, "
                        "keep Pim safe, and step back when it says so. If everybody falls, only the room starts again."),
    "icon_id": 674, "difficulty": 3,
    "entry": {"min_combat_level": 8, "starter": {"definition": "wicket", "at": [-38, -2.4, 2888], "roam": 0}},
    "place": {"zone": 1213, "arena": "sg_changeling_caverns", "arrive": [444, 21.89, 436], "heading": [-0.3, 0, -0.95],
              "exit_door": [278, 20.26, 422]},
    "rules": {"group_max": 10, "time_limit_s": 0, "retry": True, "recover_s": 8,
              "score": {"per_enemy": 300, "per_knockout_left": 0, "knockout_penalty": 0, "quick_value": 100000, "quick_loss_per_s": 100},
              "team": {"health_per_player": 80, "damage_per_player": 10, "lives_per_player": 2, "restarts": 10,
                       "least_share": 25, "full_rewards_per_day": 1, "repeat_percent": 25, "keep_s": 180}},
    "kinds": {**kinds, "wicket": {"definition_id": 3540130, "name": "Wicket", "name_id": name["wicket"], "model_id": 454, "rank": "normal"}},
    "actors": {
        "pim": {"definition": "pim", "at": [402, 20.27, 313], "heading": 1.5},
        "corner": {"definition": "corner", "at": [300, 20.05, 372]},
        "clerk": {"definition": "clerk", "at": [430, 19.65, 340], "heading": 0.4, "boss": True, "dormant": True},
        "boss": {"definition": "boss", "at": [275, 19.4, 386], "heading": 1.6, "boss": True, "dormant": True},
        **{f"lever_{i + 1}": {"definition": "lever", "at": at} for i, at in enumerate(levers)},
        **{f"clock_{i + 1}": {"definition": "clock", "at": at} for i, at in enumerate(clocks)},
    },
    "points": points,
    "holds": {"posts": {"points": "levers", "radius": 4, "needs": needs, "ms": 5000},
              "clocks": {"points": "clocks", "radius": 4, "needs": needs, "ms": 4000}},
    "waves": waves, "objectives": objectives, "script": script,
    "rewards": {"coins": 300, "job_xp": 250},
    "source": SOURCE,
}

# ---------------------------------------------------------------- the world: the door and a quest
wicket_at = [-38, -2.4, 2888]
entrance = {"id": "plus_dungeon_remembers", "kind": "starter", "title": "The Room That Remembers", "guid": KEEPER,
            "encounter_id": DOOR, "name": "Wicket", "name_id": name["wicket"], "model_id": 454, "scale": 1.0,
            "at": wicket_at, "heading": 1.6, "roam": 0, "fight": FIGHT, "scene": "sg_changeling_caverns", "source": SOURCE}

POSY_NAME = t("Posy Almost")
posy = giver(POSY, "Posy Almost", POSY_NAME, t("I nearly went in. Nearly is my best distance."), 491, [-38, -3.6, 2882], 1.6,
             "Briarwood", [QUEST], "plus-dungeon-remembers", SOURCE)
quest = {
    "id": QUEST, "title_string_id": t("Win It Again"), "giver_npc_id": POSY, "prerequisite_quest_ids": [],
    "objectives": [
        {"kind": "complete_dungeon", "id": 1, "text_string_id": t("Ask Wicket for The Room That Remembers, and win"),
         "encounter_id": FIGHT, "source": SOURCE},
        {"kind": "talk_to_npc", "id": 2, "text_string_id": t("Tell Posy Almost how it went"), "npc_id": POSY,
         "lines": [{"text_id": t("You are back! And in one piece each. Did it win?"),
                    "response_text_id": t("It lost count.")},
                   {"text_id": t("Then it lost twice now. Poor thing. Next time I nearly come with you."),
                    "response_text_id": t("Nearly?")}],
         "complete_after_dialogue": True, "source": SOURCE},
    ],
    "rewards": [{"coins": 60, "items": [], "job_xp": {}, "source": SOURCE}], "source": SOURCE,
    "description_string_id": t("The Room That Remembers wants to win the day it once lost. Take friends, and beat it again."),
    "intro_text_string_id": t("There is a room down there that remembers losing. It practises. You can hear it count. "
                              "Wicket holds the door, but Wicket holds it from outside. Would you go in? Take friends. "
                              "The room has places where several people must stand at once."),
    "end_text_string_id": t("Thank you! Now it has two days to remember. Maybe it learns to like the second one."),
    "enabled": True,
}

MANIFEST = {
    "format": 4, "id": "plus-dungeon-remembers", "name": "The Room That Remembers", "version": "0.1.0",
    "author": "Free Realms Revival",
    "description": "A team dungeon for one to ten players in Briarwood: three rooms, tasks that need several players at once, "
                   "and the Last Councillor, who remembers losing. If everybody falls, only the room starts again. "
                   "Needs a server of version 0.8.0 or newer. Not part of the original game.",
}


write("plus-dungeon-remembers", {
    "mod.json": MANIFEST,
    f"server/fights/{FIGHT}.json": fight,
    "server/attacks.json": {"attacks": attacks},
    "server/entrances.json": {"entrances": [entrance]},
    "server/npcs/plus-dungeon-remembers.json": {"schema_version": 1, "records": [posy]},
    "server/quests/plus-dungeon-remembers.json": {"schema_version": 1, "records": [quest]},
    "server/jobs.json": {"records": [{"id": "adventurer", "quest_ids": {"$append": [QUEST]}}]},
    "text/en_us.json": t,
})
print(len(t), "lines of text")
