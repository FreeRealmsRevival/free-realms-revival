#!/usr/bin/env python3
"""Writes packs/plus-dungeon-tears: the team dungeon "Under the Isle of Tears".

Lukov dug up a grave that should have stayed shut. Iliya's plan: small pieces of crystal break its hold on
him. What the original tells of the two (client texts 385040 to 385590) stays as it is; the plan, the words
and the end are ours, like the places, attacks and numbers. The tunnels and the shapes of the creatures are
the client's. All of it is (R), chosen by us, and tuned with tests/team_packs.rs."""
import json

from team_dungeon_kit import PACKS, Texts, after, errand, finish_kinds, wave, write

PACK = "plus-dungeon-tears"
FIGHT, DOOR = 3540021, 3540022
KEEPER = 9790300030
BOSS_HEALTH = 85000
TASK_MS = 120000  # (R) how long a task at the shielded boss may take
SOURCE = [{"kind": "reconstructed", "evidence": "(R) Under the Isle of Tears: new content by this project, not part of the original game."}]
WHY = "(R) Under the Isle of Tears: numbers and timing chosen by us; the animation and the effect are the client's."

FED = "They fed him too long! We have to start over. Beat the wraiths next time!"
HELD = "It has him again! We have to start over. Stand in the rings next time!"
t = Texts(7520000, late={FED: 7520048, HELD: 7520049})
say = t.say


def rest(at):
    """Hearts for everybody: a break between two rooms."""
    return {"drop_power_ups": {"table": "healing", "at": at}}


def tell(line, on="actor:iliya", wait=0):
    return t.tell(line, on, wait)


attacks = {
    "uit_claw": {"kind": "melee", "reach": 2.5, "hit": 0.8, "interval_ms": 2300, "animation": 1001, "effect": 5409},
    "uit_wail": {"kind": "lob", "range": 14, "radius": 1.6, "hit": 0.7, "interval_ms": 3200, "travel_ms": 900,
                 "animation": 1101, "land_effect": 5707},
    "uit_slam": {"kind": "burst", "at": "self", "radius": 6, "hit": 2.8, "windup_ms": 2200, "animation": 1012,
                 "land_effect": 5707, "riders": [{"status": "knock_down", "ms": 1000, "knockback": 4}]},
    "uit_swipe": {"kind": "melee", "reach": 4.0, "hit": 0.8, "interval_ms": 2500, "windup_ms": 500, "animation": 1001,
                  "effect": 5409},
    "uit_grave": {"kind": "lob", "range": 26, "radius": 3, "hit": 2.0, "travel_ms": 1600, "animation": 1111,
                  "land_effect": 15194},
    "uit_howl": {"kind": "burst", "at": "self", "radius": 9, "hit": 3.0, "windup_ms": 3000, "animation": 1112,
                 "land_effect": 15626, "riders": [{"status": "knock_down", "ms": 1200, "knockback": 5}]},
}
for row in attacks.values():
    row["note"] = WHY

# Names with a number are the client's own.
name = {
    "wraith": 141352, "spirit": 76190, "grave": 115827, "lukov": 78458, "iliya": 45777,
    "keeper": t("The Grave Warden"), "stone": t("Leaning Grave Stone"), "lamp": t("Grave Lamp"),
    "piece": t("Piece of Crystal"), "ring": t("Ring of Dust"), "chest": t("What Iliya Packed"),
}


def melee(attack="uit_claw", speed=4.5, reach=2.5, rules=()):
    return {"use": "melee", "stance": {"move": "chase", "attack": attack}, "reach": reach, "move_speed": speed,
            "notice": 40, "chase_limit": 90, "rules": list(rules)}


def howl(id, part, ms):
    return {"id": id, "when": {"every": {"ms": ms, "first_ms": ms - 4000}}, "if": [{"phase": part}, {"health_above": 0}], "do": [
        {"stance": {"move": "hold"}},
        {"telegraph": {**say("It's coming out again. Get back! Get BACK!", how="red"), "ms": 400, "attack": "uit_howl"}},
        {"stance": {"move": "chase", "attack": "uit_swipe", "wait_ms": 4000}}]}


def grave(id, part, ms):
    return {"id": id, "when": {"every": {"ms": ms, "first_ms": ms - 2000}}, "if": [{"phase": part}, {"health_above": 0}], "do": [
        {"target": {"rule": "nearest"}},
        {"telegraph": {**say("It wants you to lie down.", "Don't stand there. It knows where you are."),
                       "ms": 600, "attack": "uit_grave"}}]}


kinds = {
    "wraith": {"definition_id": 3540301, "name": "Vengeful Wraith", "name_id": name["wraith"], "model_id": 751, "rank": "normal",
               "behaviour": melee()},
    "spirit": {"definition_id": 3540302, "name": "Tormented Spirit", "name_id": name["spirit"], "model_id": 751, "rank": "minion",
               "scale": 0.7, "behaviour": melee(speed=5.0)},
    "wailer": {"definition_id": 3540303, "name": "Graveyard Wraith", "name_id": name["grave"], "model_id": 751, "rank": "normal",
               "scale": 0.85, "behaviour": {
                   **melee(), "stance": {"move": "keep_away", "min": 5, "max": 12, "attack": "uit_wail"}}},
    # It has no eyes for players: it goes to Lukov, who can't be hurt while it feeds.
    "drainer": {"definition_id": 3540304, "name": "Vengeful Wraith", "name_id": name["wraith"], "model_id": 751, "rank": "normal",
                "behaviour": {"use": "melee", "reach": 2.5, "move_speed": 3.0, "notice": 60, "chase_limit": 200, **errand("to_lukov")}},
    # Nothing here can hurt it. One player leads it round until the pieces are found, and then it lies down again.
    "keeper": {"definition_id": 3540305, "name": "The Grave Warden", "name_id": name["keeper"], "model_id": 73, "rank": "boss",
               "boss": True, "scale": 1.8, "behaviour": melee("uit_swipe", 3.2, 4.0, [
                   {"id": "hello", "when": {"spawned": {"after_ms": 300}}, "once": True, "do": [
                       {"set": {"invulnerable": True}}, say("WHO. WOKE. ME.", how="red")]},
                   {"id": "slam", "when": {"every": {"ms": 10000, "first_ms": 7000}}, "if": [{"health_above": 0}], "do": [
                       {"stance": {"move": "hold"}},
                       {"telegraph": {**say("LIE. DOWN.", how="red"), "ms": 400, "attack": "uit_slam"}},
                       {"stance": {"move": "chase", "attack": "uit_swipe", "wait_ms": 3400}}]},
               ])},
    "lukov": {"definition_id": 3540310, "name": "Lukov", "name_id": name["lukov"], "model_id": 404, "rank": "dungeon_boss", "boss": True,
              "max_health": BOSS_HEALTH, "behaviour": melee("uit_swipe", 3.8, 4.0, [
                  {"id": "hello", "when": {"spawned": {"after_ms": 800}}, "once": True, "do": [
                      say("You again. You still didn't bring her."),
                      {**say("I'm not tired anymore. I'm never tired. It does that for me.", how="red"), "wait_ms": 5000}]},
                  # Part one: he fights, and what holds him comes out now and then.
                  grave("grave", 0, 7000), howl("howl", 0, 16000),
                  # Part two, after the wraiths fed him: faster.
                  grave("grave_back", 2, 5500), howl("howl_back", 2, 18000),
                  # Nobody can wait beside him while he can't be hurt: he fights now and then.
                  grave("grave_fed", 1, 12000), grave("grave_grip", 3, 12000),
                  # Part three, its hold is cracked: it hardly stops.
                  grave("grave_last", 4, 6000), howl("howl_last", 4, 11500),
                  {"id": "feed", "when": {"health_below": {"pct": 66}}, "once": True, "if": [{"health_above": 0}], "do": [
                      {"set": {"invulnerable": True}}, {"phase": {"n": 1}}, {"stance": {"move": "hold"}},
                      say("Come here, all of you. Give it back to me!", how="red"), {"signal": {"name": "feeding"}}]},
                  {"id": "starved", "when": {"signal": {"name": "starved"}}, "if": [{"phase": 1}], "do": [
                      {"phase": {"n": 2}}, {"set": {"invulnerable": False}},
                      say("No! I need them. It needs them.", how="red"),
                      {"status": {"id": "stun", "to": "self", "ms": 5000}},
                      {"stance": {"move": "chase", "attack": "uit_swipe"}}]},
                  {"id": "grip", "when": {"health_below": {"pct": 33}}, "once": True, "if": [{"health_above": 0}], "do": [
                      {"set": {"invulnerable": True}}, {"phase": {"n": 3}}, {"stance": {"move": "hold"}},
                      say("It won't let go. I can't... I can't make it let go!", how="red"), {"signal": {"name": "gripping"}}]},
                  {"id": "cracked", "when": {"signal": {"name": "cracked"}}, "if": [{"phase": 3}], "do": [
                      {"phase": {"n": 4}}, {"set": {"invulnerable": False}},
                      say("Iliya? Was that you?", how="red"),
                      {"status": {"id": "stun", "to": "self", "ms": 6000}},
                      {"stance": {"move": "chase", "attack": "uit_swipe"}}]},
                  # He is freed, not beaten dead: the win counts and he stays standing.
                  {"id": "freed", "when": {"died": {}}, "once": True, "do": [
                      {"yield": {}}, say("It's quiet. It's finally quiet.")]},
              ])},
    "iliya": {"definition_id": 3540320, "name": "Iliya", "name_id": name["iliya"], "model_id": 662, "side": "ally", "nameplate": "normal"},
    "stone": {"definition_id": 3540321, "name": "Leaning Grave Stone", "name_id": name["stone"], "model_id": 3934, "side": "ally",
              "rank": "object", "nameplate": "normal", "scale": 0.4, "overhead_effect_id": 5486},
    "lamp": {"definition_id": 3540322, "name": "Grave Lamp", "name_id": name["lamp"], "model_id": 3935, "side": "ally", "rank": "object",
             "nameplate": "normal", "scale": 0.5, "overhead_effect_id": 5486,
             "interact": {"goal": "lamps", "cursor": 17, "single_use": True}},
    "piece": {"definition_id": 3540323, "name": "Piece of Crystal", "name_id": name["piece"], "model_id": 3935, "side": "ally",
              "rank": "object", "nameplate": "normal", "scale": 0.3, "overhead_effect_id": 5486,
              "interact": {"goal": "pieces", "cursor": 17, "single_use": True}},
    "ring": {"definition_id": 3540324, "name": "Ring of Dust", "name_id": name["ring"], "model_id": 3934, "side": "ally",
             "rank": "object", "nameplate": "normal", "scale": 0.4, "overhead_effect_id": 5486},
    "chest": {"definition_id": 3540325, "name": "What Iliya Packed", "name_id": name["chest"], "model_id": 151, "side": "ally",
              "rank": "object", "nameplate": "normal", "scale": 1.4, "interact": {"goal": "treasure", "cursor": 17, "single_use": True}},
}
finish_kinds(kinds)

# ---------------------------------------------------------------- places
# One road through the old tunnels: the landing in the west, the hall of stones in the north, the gallery, the
# crossing, and the round chamber in the east. Heights by the server's own terrain files.
stones = [[92, 19.91, 47], [104, 19.83, 35], [116, 21.7, 51], [98, 19.03, 23]]
lamps = [[157, 15.95, 56], [161, 16.11, 60], [161, 17.84, 68], [155, 16.49, 64]]
pieces = [[151, 20.05, 135], [157, 20.05, 125], [145, 13.78, 165], [170, 12.84, 166], [168, 14.47, 185], [188, 12.56, 157],
          [193, 14.28, 136], [165, 19.79, 205]]
rings = [[222, 20.02, 123], [224, 20.98, 134], [235, 20.7, 122], [232, 20.73, 132]]
points = {
    "stones": stones, "rings": rings,
    # 1. the landing
    "landing": [[46, 10.41, 98]],
    "landing_a": [[52, 10.41, 97], [58, 10.41, 94], [46, 10.41, 98]],
    "landing_b": [[60, 11.03, 86], [52, 10.41, 97], [36, 10.41, 100]],
    "rest_landing": [[48, 18.16, 75], [50, 17.92, 72], [46, 17.3, 64]],
    # 2. the hall of stones
    "hall": [[104, 19.83, 35]],
    "hall_a": [[108, 20.41, 46], [116, 21.7, 51], [92, 19.91, 47]],
    "hall_b": [[98, 19.03, 23], [104, 19.24, 14], [112, 19.55, 24]],
    "rest_hall": [[128, 16.8, 24], [137, 16.96, 23], [146, 16.22, 28]],
    # 3. the gallery
    "gallery": [[157, 15.95, 56]],
    "gallery_a": [[150, 15.28, 38], [162, 20.31, 77]],
    "gallery_b": [[162, 20.31, 77], [161, 17.84, 68]],
    "rest_gallery": [[164, 19.44, 92], [150, 19.54, 92], [164, 19.44, 104]],
    # 4. the crossing
    "crossing": [[157, 20.05, 125]],
    "cross_a": [[159, 19.63, 142], [164, 20.05, 130]],
    "cross_b": [[157, 13.68, 164], [170, 12.84, 166]],
    "cross_c": [[190, 13.95, 142], [193, 14.28, 136]],
    "rest_cross": [[204, 16.77, 127], [209, 17.17, 125], [195, 16.41, 124]],
    # 5. the round chamber
    "heart": [[229, 20.75, 128]],
    "to_lukov": [[230.5, 20.75, 128], [228, 20.75, 129.5], [228, 20.75, 126.5]],
    "chamber": [[209, 17.17, 125], [222, 20.36, 115], [220, 25.06, 150]],
    "rest_rings": rings[:3],
}

manual = "manual"
far = 600000
waves = [
    wave("land_1", {"player_within": {"point": "landing", "m": 18}}, [("spirit", 4, "landing_a")]),
    wave("land_2", after("land_1", 1), [("wraith", 2, "landing_b"), ("spirit", 2, "landing_a")], or_after_ms=30000),
    wave("land_3", after("land_2", 1), [("wraith", 2, "landing_a"), ("wailer", 2, "landing_b")], or_after_ms=35000),
    wave("land_end", after("land_3", 1), [("spirit", 4, "landing_b")], or_after_ms=35000),
    wave("land_5", manual, [("wraith", 2, "landing_a")]),
    wave("hall_1", {"player_within": {"point": "hall", "m": 26}}, [("wraith", 3, "hall_a"), ("wailer", 1, "hall_b")]),
    wave("hall_2", after("hall_1", 1), [("spirit", 4, "hall_b"), ("wailer", 2, "hall_a")], or_after_ms=35000),
    wave("risen", manual, [("spirit", 3, "hall_b")], repeat={"times": 5, "every_ms": far}),
    wave("lamp_a", manual, [("spirit", 3, "gallery_a"), ("wraith", 1, "gallery_b")], repeat={"times": 3, "every_ms": far}),
    wave("lamp_b", {"objective_done": {"id": "lamps"}}, [("wraith", 3, "gallery_b"), ("wailer", 2, "gallery_a")]),
    wave("lamp_c", after("lamp_b", 1), [("wraith", 2, "gallery_a"), ("spirit", 4, "gallery_b")], or_after_ms=35000),
    wave("cross_a", manual, [("spirit", 3, "cross_b"), ("wailer", 1, "cross_c")], repeat={"times": 4, "every_ms": far}),
    wave("way_1", {"objective_done": {"id": "pieces"}}, [("wraith", 3, "cross_c"), ("wailer", 2, "rest_cross")]),
    wave("way_2", after("way_1", 1), [("spirit", 4, "rest_cross"), ("wraith", 2, "cross_c")], or_after_ms=35000),
    wave("drain", manual, [("drainer", 6, "chamber")]),
    wave("grip", manual, [("spirit", 4, "chamber")]),
    wave("last", manual, [("spirit", 3, "chamber")], repeat={"times": 4, "every_ms": far}),
    # Only larger groups meet these; no goal counts them.
    wave("land_4", manual, [("wraith", 2, "landing_a"), ("spirit", 2, "landing_b")]),
    wave("hall_4", manual, [("wraith", 2, "hall_b"), ("spirit", 3, "hall_a")]),
    wave("hall_7", manual, [("wraith", 3, "hall_a"), ("wailer", 2, "hall_b")]),
    wave("lamp_4", manual, [("wraith", 2, "gallery_a"), ("spirit", 2, "gallery_b")]),
    wave("cross_4", manual, [("wraith", 2, "cross_a"), ("spirit", 2, "cross_c")], repeat={"times": 3, "every_ms": far}),
    wave("grip_4", manual, [("wraith", 3, "chamber")]),
]


def cp(at, heading):
    return {"at": at, "heading": heading}


objectives = [
    {"id": "landing", "kind": "defeat", "text_id": t("Drive the wraiths off the landing"), "primary": True,
     "target": {"waves": ["land_1", "land_2", "land_3", "land_end"]}, "checkpoint": cp([48, 18.16, 75], [0, 0, -1])},
    {"id": "quiet", "kind": "defeat", "text_id": t("Clear the hall of stones"), "primary": True, "target": {"waves": ["hall_1", "hall_2"]}},
    {"id": "stones", "kind": "hold", "text_id": t("Hold up the Leaning Grave Stones together"), "target": {"point": "stones"}, "primary": True,
     "checkpoint": cp([128, 16.8, 24], [1, 0, 0])},
    {"id": "lamps", "kind": "destroy", "text_id": t("Put out the Grave Lamps in the gallery"), "target": {"definition": "lamp"},
     "count": len(lamps), "primary": True},
    {"id": "gallery", "kind": "defeat", "text_id": t("Beat the wraiths the lamps were holding"), "target": {"waves": ["lamp_b", "lamp_c"]},
     "primary": True, "checkpoint": cp([164, 19.44, 92], [0, 0, 1])},
    {"id": "pieces", "kind": "destroy", "text_id": t("Collect the pieces of crystal in the crossing"), "target": {"definition": "piece"},
     "count": len(pieces), "primary": True},
    {"id": "way", "kind": "defeat", "text_id": t("Clear the way to the round chamber"), "target": {"waves": ["way_1", "way_2"]},
     "primary": True, "checkpoint": cp([204, 16.77, 127], [1, 0, 0])},
    {"id": "lukov", "kind": "defeat", "text_id": t("Free Lukov from the thing in the grave"), "target": {"actor": "boss"}, "primary": True,
     "delay_ms": 2500, "checkpoint": cp([224, 20.98, 134], [0.6, 0, 0.8])},
    {"id": "treasure", "kind": "free", "text_id": t("Take what Iliya packed for you"), "target": {"actor": "treasure"}, "primary": True},
]
hand = {"tag_alive": {"tag": "actor:keeper", "min": 1}}
script = [
    {"id": "enter", "when": {"fight_started": {"after_ms": 1500}}, "once": True, "do": [
        tell("He went down there with a thing from a grave, and now it has a hold on him."),
        tell("Don't hurt him more than you have to. Please. He's still Lukov.", wait=5500)]},
    {"id": "landed", "when": {"objective_done": {"id": "landing"}}, "once": True, "do": [
        rest("rest_landing"),
        tell("I'll wait at the boat. If you all fall, you only have to start that room over.", wait=1500)]},
    {"id": "stones_open", "when": {"objective_done": {"id": "quiet"}}, "once": True, "do": [
        {"phase": {"n": 5}},
        tell("The stones under the arrows are tipping! Spread out and hold them up together!")]},
    # They come back until the stones stand, and then lie down for good.
    {"id": "rise", "when": {"every": {"ms": 11000, "first_ms": 3000}}, "if": [{"phase": 5}], "max": 5, "do": [{"spawn_wave": {"id": "risen"}}]},
    {"id": "stones_done", "when": {"objective_done": {"id": "stones"}}, "once": True, "do": [
        {"phase": {"n": 1}}, rest("rest_hall"),
        tell("They're standing. Take a breath, and pick up the hearts on your way down.", wait=1500)]},
    {"id": "dark", "when": {"player_within": {"point": "gallery", "m": 18}}, "if": [{"phase": 1}], "once": True, "do": [
        {"phase": {"n": 2}},
        tell("Those lamps call them. They won't stop until every lamp is out!")]},
    {"id": "called", "when": {"every": {"ms": 14000, "first_ms": 1000}}, "if": [{"phase": 2}], "max": 3, "do": [{"spawn_wave": {"id": "lamp_a"}}]},
    {"id": "out", "when": {"objective_done": {"id": "lamps"}}, "once": True, "do": [
        {"phase": {"n": 0}}, tell("All out! Now for the ones they were holding.", wait=500)]},
    {"id": "gallery_done", "when": {"objective_done": {"id": "gallery"}}, "once": True, "do": [
        {"phase": {"n": 3}}, rest("rest_gallery"),
        tell("There's crystal in the walls ahead, like in the old mine. We need eight pieces.", wait=1500),
        tell("Something big sleeps there. You can't hurt it. One of you has to lead it away!", wait=7000)]},
    {"id": "warden", "when": {"player_within": {"point": "crossing", "m": 22}}, "if": [{"phase": 3}], "once": True, "do": [
        {"wake": {"tag": "actor:keeper"}, "wait_ms": 1500}, {"wake": {"tag": "kind:piece"}, "wait_ms": 3000}]},
    {"id": "cross", "when": {"every": {"ms": 18000, "first_ms": 1000}}, "if": [{"phase": 3}, hand], "max": 4, "do": [
        {"spawn_wave": {"id": "cross_a"}, "wait_ms": 5000}]},
    {"id": "sleep", "when": {"objective_done": {"id": "pieces"}}, "once": True, "do": [
        {"phase": {"n": 0}}, {"leave": {}, "on": "actor:keeper"},
        tell("Eight! It's gone back to sleep. Lukov is in the round chamber.", wait=1500)]},
    {"id": "way_clear", "when": {"objective_done": {"id": "way"}}, "once": True, "do": [
        rest("rest_cross"),
        tell("He's in there. When wraiths come to feed him, don't let them!", wait=7000),
        {"phase": {"n": 4}}]},
    {"id": "lukov_in", "when": {"player_within": {"point": "heart", "m": 20}}, "if": [{"phase": 4}], "once": True, "do": [
        {"wake": {"tag": "actor:boss"}, "wait_ms": 1500}]},
    {"id": "feeding", "when": {"signal": {"name": "feeding"}}, "once": True, "do": [
        {"phase": {"n": 7}}, {"spawn_wave": {"id": "drain"}, "wait_ms": 1500},
        tell("He can't be hurt while they feed him. Beat every wraith that goes to him!", wait=1000),
        {"signal": {"name": "fed"}, "wait_ms": TASK_MS}]},
    # Whoever doesn't do the task isn't left standing beside a boss nobody can hurt: the room starts over.
    {"id": "fed", "when": {"signal": {"name": "fed"}}, "if": [{"phase": 7}], "do": [
        {"phase": {"n": 9}}, tell(FED),
        {"fail": {}, "wait_ms": 4000}]},
    # Said again until it is done: he can't be hurt before that.
    {"id": "feeding_still", "when": {"every": {"ms": 25000}}, "if": [{"phase": 7}], "do": [
        tell("He can't be hurt while they feed him. Beat every wraith that goes to him!")]},
    {"id": "gripping_still", "when": {"every": {"ms": 25000}}, "if": [{"phase": 11}], "do": [
        tell("The rings! Stand in them with the crystal, all together!")]},
    {"id": "starved", "when": {"tag_dead": {"tag": "wave:drain", "left": 0}}, "if": [{"phase": 7}], "once": True, "do": [
        {"phase": {"n": 8}}, {"signal": {"name": "starved"}, "on": "actor:boss"}, rest("rest_rings"),
        tell("That's all of them. Now, while he's dizzy!", wait=500)]},
    {"id": "gripping", "when": {"signal": {"name": "gripping"}}, "once": True, "do": [
        # The rings appear only now: before, nobody has to stand in them.
        {"phase": {"n": 11}}, {"wake": {"tag": "kind:ring"}}, {"spawn_wave": {"id": "grip"}, "wait_ms": 1500},
        tell("The rings! Stand in them with the crystal, all together!", wait=1000),
        {"signal": {"name": "held_fast"}, "wait_ms": TASK_MS}]},
    {"id": "held_fast", "when": {"signal": {"name": "held_fast"}}, "if": [{"phase": 11}], "do": [
        {"phase": {"n": 9}}, tell(HELD),
        {"fail": {}, "wait_ms": 4000}]},
    {"id": "cracked", "when": {"signal": {"name": "held:rings"}}, "if": [{"phase": 11}], "do": [
        {"phase": {"n": 12}}, {"leave": {}, "on": "kind:ring"}, {"signal": {"name": "cracked"}, "on": "actor:boss"}, rest("rest_rings"),
        tell("It cracked! He heard me. Once more!", wait=500)]},
    {"id": "last", "when": {"every": {"ms": 16000, "first_ms": 8000}}, "if": [{"phase": 12}, {"players": {"min": 2, "max": 10}}], "max": 4,
     "do": [{"spawn_wave": {"id": "last"}}]},
    {"id": "won", "when": {"objective_done": {"id": "lukov"}}, "once": True, "do": [
        {"phase": {"n": 0}},
        tell("I'm sorry. I only wanted us to have more time.", "actor:boss", wait=2500),
        tell("We had time, you fool. Come home. We'll talk there.", wait=7500)]},
    {"id": "opened", "when": {"objective_done": {"id": "treasure"}}, "once": True, "do": [
        tell("I packed that in case nobody came with me. Thank you for coming with me.")]},
]
for when, least, more in [
    (after("land_1", 1), 4, "land_4"), (after("land_3", 1), 2, "land_5"), (after("hall_1", 1), 4, "hall_4"), (after("hall_2", 3), 7, "hall_7"),
    ({"objective_done": {"id": "lamps"}}, 4, "lamp_4"), ({"signal": {"name": "gripping"}}, 4, "grip_4"),
]:
    script.append({"id": f"more_{more}", "when": when, "if": [{"players": {"min": least, "max": 10}}], "once": True,
                   "do": [{"spawn_wave": {"id": more}}]})
# (R) Who goes alone has nobody to help them up: a fall is a new try. More hearts for them.
for name_, when, mark in [("landing", after("land_1", 1), "rest_landing"), ("landing_2", after("land_3", 1), "rest_landing"),
                          ("rings", {"signal": {"name": "gripping"}}, "rest_rings")]:
    script.append({"id": f"alone_{name_}", "when": when, "if": [{"players": {"min": 1, "max": 1}}], "once": True, "do": [rest(mark)]})
script.append({"id": "more_cross_4", "when": {"every": {"ms": 23000, "first_ms": 9000}},
               "if": [{"phase": 3}, hand, {"players": {"min": 4, "max": 10}}], "max": 3, "do": [{"spawn_wave": {"id": "cross_4"}}]})
for goal, gone in [("landing", ["land_4", "land_5"]), ("stones", ["risen", "hall_4", "hall_7"]), ("lamps", ["lamp_a"]), ("gallery", ["lamp_4"]),
                   ("pieces", ["cross_a", "cross_4"]), ("lukov", ["grip", "grip_4", "last", "drain"])]:
    script.append({"id": f"rest_{goal}", "when": {"objective_done": {"id": goal}}, "once": True,
                   "do": [{"leave": {}, "on": f"wave:{wave_id}"} for wave_id in gone]})

# (R) What the original dungeon of these tunnels gives (14072): nothing here is better than the original.
original = json.loads((PACKS.parent / "prototype/osfr-tools/data/content/fights/14072.json").read_text())["rewards"]
# Item 10482 of it is in no item table of ours.
wheel = [prize for prize in original["wheel"] if prize["item_id"] != 10482]
door_at = [-2026, -32.6, 1180.5]
needs = [1, 2, 2, 2, 3, 3, 4, 4, 4, 4]
fight = {
    "schema_version": 1, "id": FIGHT, "kind": "dungeon",
    "title_id": t("Under the Isle of Tears"),
    "description_id": t("For one to ten players, best with friends. Lukov opened a grave, and what was in it won't let him go. Hold up "
                        "the stones together, put out the lamps, collect crystal under the Warden's nose, and get Lukov back for "
                        "Iliya. If everyone falls, you only have to start that room over."),
    "icon_id": 11413, "difficulty": 5,
    "entry": {"min_combat_level": 13, "starter": {"definition": "door", "at": door_at, "roam": 0}},
    "place": {"zone": 1214, "arena": "sg_haunted_mines_150", "arrive": [29.6, 10.81, 78.1], "heading": [0.53, 0, 0.848],
              "exit_door": [239, 14.02, 153]},
    "rules": {"grow_with_level": True, "group_max": 10, "time_limit_s": 0, "retry": True, "recover_s": 8,
              "score": {"per_enemy": 300, "per_knockout_left": 0, "knockout_penalty": 0, "quick_value": 100000, "quick_loss_per_s": 100},
              "team": {"health_per_player": 95, "damage_per_player": 10, "lives_per_player": 2, "restarts": 10,
                       "least_share": 25, "full_rewards_per_day": 1, "repeat_percent": 25, "keep_s": 180}},
    "kinds": {**kinds, "door": {"definition_id": 3540330, "name": "Under the Isle of Tears", "name_id": t("Under the Isle of Tears"),
                                "model_id": 251, "rank": "object"}},
    "actors": {
        "iliya": {"definition": "iliya", "at": [34, 10.41, 84], "heading": 0.6},
        "keeper": {"definition": "keeper", "at": [157, 13.68, 164], "heading": 3.1, "boss": True, "dormant": True},
        "boss": {"definition": "lukov", "at": [229, 20.75, 128], "heading": -1.6, "boss": True, "dormant": True},
        "treasure": {"definition": "chest", "at": [222, 20.36, 115], "heading": 0.2, "guarded_by": "actor:boss",
                     "guarded_text_id": t("You can't open this until Lukov is free.")},
        **{f"stone_{i + 1}": {"definition": "stone", "at": at} for i, at in enumerate(stones)},
        **{f"lamp_{i + 1}": {"definition": "lamp", "at": at} for i, at in enumerate(lamps)},
        **{f"piece_{i + 1}": {"definition": "piece", "at": at, "dormant": True} for i, at in enumerate(pieces)},
        **{f"ring_{i + 1}": {"definition": "ring", "at": at, "dormant": True} for i, at in enumerate(rings)},
    },
    "points": points,
    "holds": {"stones": {"points": "stones", "radius": 4, "needs": needs, "ms": 5000},
              "rings": {"points": "rings", "radius": 4, "needs": needs, "ms": 4000}},
    "waves": waves, "objectives": objectives, "script": script,
    "rewards": {"coins": original["coins"], "job_xp": original["job_xp"], "wheel": wheel, "wheel_coins": original["wheel_coins"]},
    "source": SOURCE,
}

# ---------------------------------------------------------------- the world: the door
# On the shore, four metres from Iliya. STORY's quest in which she explains her plan opens it; until that quest has its
# number, the last quest of the original story does ("Dead Ends").
AFTER_QUEST = 3958535
entrance = {"id": "plus_dungeon_tears", "kind": "starter", "title": "Under the Isle of Tears", "guid": KEEPER,
            "encounter_id": DOOR, "name": "Under the Isle of Tears", "name_id": t("Under the Isle of Tears"),
            "model_id": 251, "scale": 1.0, "at": door_at, "heading": 1.6, "roam": 0, "fight": FIGHT,
            "scene": "sg_haunted_mines_150", "quest_gate": {"after_completed": AFTER_QUEST}, "source": SOURCE}

write(PACK, {
    "mod.json": {
        "format": 4, "id": PACK, "name": "Under the Isle of Tears", "version": "0.1.0", "author": "Free Realms Revival",
        "description": "A team dungeon for one to ten players, level 13 and up. It has five rooms under the old ruins, tasks to do "
                       "together, and Lukov, who has to be freed, not beaten. If everyone falls, only that room starts over. "
                       "Needs server version 0.8.0 or newer. Not part of the original game."},
    f"server/fights/{FIGHT}.json": fight,
    "server/attacks.json": {"attacks": attacks},
    "server/entrances.json": {"entrances": [entrance]},
    "text/en_us.json": t,
})
print(len(t), "lines of text")
