#!/usr/bin/env python3
"""Writes packs/plus-dungeon-remembers: the team dungeon "The Seal Under Briarheart".

Everything in it is ours: story, words, places of the enemies, attacks and numbers. The cave and
the shapes of the creatures are the client's. All of it is (R), chosen by us, and tuned with
`simulate_team` (tests/team_packs.rs). Run it from anywhere; it needs nothing but Python."""
import json

from team_dungeon_kit import PACKS, Texts, after, errand, finish_kinds, wave, write

FIGHT, DOOR = 3540001, 3540002
KEEPER = 9790300010
BOSS_HEALTH = 125000
SEED_HEALTH = 100
SOURCE = [{"kind": "reconstructed", "evidence": "(R) The Seal Under Briarheart: new content by this project, not part of the original game."}]
WHY = "(R) The Seal Under Briarheart: numbers and timing chosen by us; the animation and the effect are the client's."

t = Texts(7500000)
say = t.say


def rest(at):
    """Hearts for everybody: a break between two rooms."""
    return {"drop_power_ups": {"table": "healing", "at": at}}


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
    "trr_sweep": {"kind": "burst", "at": "self", "radius": 6, "hit": 2.6, "windup_ms": 2200, "animation": 1012,
                  "land_effect": 5707, "riders": [{"status": "knock_down", "ms": 1000, "knockback": 4}]},
}
for row in attacks.values():
    row["note"] = WHY

# ---------------------------------------------------------------- creatures
# Names the client has are its own numbers; STORY's list for thread 7 says who may appear.
name = {
    "wheel": 438411, "imp": 441457, "copy": 437672, "clerk": 437171, "hand": 438533, "nibbler": 437671,
    "sprout": 91522, "pim": 116888, "boss": t("Latchwick, the Gloam Locksmith"),
    "lever": t("Seal Stone"), "clock": t("Mark of the Seal"), "tree": t("The Way Down"), "minute": t("Splinter of the Seal"),
    "chest": t("What the Seal Kept"), "shoot": t("A Small Green Shoot"),
}


def number(id, part, ms):
    return {"id": id, "when": {"every": {"ms": ms, "first_ms": ms - 2000}}, "if": [{"phase": part}, {"health_above": 0}], "do": [
        {"target": {"rule": "nearest"}},
        {"telegraph": {**say("Catch this. It's an old lock.", "You're in my light. Move!"),
                       "ms": 600, "attack": "trr_number"}}]}


def zero(id, part, ms):
    return {"id": id, "when": {"every": {"ms": ms, "first_ms": ms - 4000}}, "if": [{"phase": part}, {"health_above": 0}], "do": [
        {"stance": {"move": "hold"}},
        {"telegraph": {**say("This one's about to spring open. Get away from me!", how="red"), "ms": 400, "attack": "trr_zero"}},
        {"stance": {"move": "chase", "attack": "trr_swipe", "wait_ms": 4000}}]}


def melee(attack="trr_nip", speed=4.5, reach=2.5, rules=()):
    return {"use": "melee", "stance": {"move": "chase", "attack": attack}, "reach": reach, "move_speed": speed,
            "notice": 40, "chase_limit": 90, "rules": list(rules)}


kinds = {
    "wheel": {"definition_id": 3540101, "name": "Lesser Gloam Construct", "name_id": name["wheel"], "model_id": 3933,
              "rank": "minion", "scale": 0.6, "behaviour": melee(speed=5.0)},
    "imp": {"definition_id": 3540102, "name": "Gloamling", "name_id": name["imp"], "model_id": 4201,
            "rank": "normal", "scale": 0.7, "behaviour": {
                **melee(), "stance": {"move": "keep_away", "min": 5, "max": 12, "attack": "trr_dust"},
                "rules": [{"id": "bark", "when": {"engaged": {}}, "if": [{"chance": 0.3}], "cooldown_ms": 15000,
                           "do": [say("Pick, pick, pick!", "He's nearly through!", "The Overlord hears you!")]}]}},
    "clerk": {"definition_id": 3540103, "name": "Elite Gloam Construct", "name_id": name["clerk"], "model_id": 3933,
              "rank": "boss", "boss": True, "scale": 1.5, "max_health": 52000, "behaviour": melee("trr_swipe", 4.0, 4.0, [
                  {"id": "hello", "when": {"spawned": {"after_ms": 500}}, "once": True,
                   "do": [say("NOBODY. PASSES. HERE.")]},
                  {"id": "stamp", "when": {"every": {"ms": 11000, "first_ms": 7000}}, "if": [{"health_above": 0}],
                   "do": [{"stance": {"move": "hold"}},
                          {"telegraph": {**say("STAND STILL. BE FLATTENED.", how="red"), "ms": 400,
                                         "attack": "trr_stamp"}},
                          {"stance": {"move": "chase", "attack": "trr_swipe", "wait_ms": 3000}}]},
              ])},
    "copy": {"definition_id": 3540104, "name": "Gloam Construct", "name_id": name["copy"], "model_id": 3933,
             "rank": "normal", "behaviour": melee(speed=4.0)},
    "boss": {"definition_id": 3540110, "name": "Latchwick, the Gloam Locksmith", "name_id": name["boss"], "model_id": 3953,
             "rank": "dungeon_boss", "boss": True, "scale": 1.7, "max_health": BOSS_HEALTH, "behaviour": melee("trr_swipe", 3.8, 4.5, [
                 {"id": "hello", "when": {"spawned": {"after_ms": 800}}, "once": True, "do": [
                     say("Quiet, please. I'm listening to a lock."),
                     {**say("Three locks. The Overlord can't open them from inside, so he sent me.", how="red"), "wait_ms": 5000}]},
                 # Part one, the first lock: thrown locks, and a burst now and then.
                 number("number", 0, 7000), zero("zero", 0, 16000),
                 # Part two: both come faster, and small constructs help (the fight's script).
                 number("number_back", 2, 5000), zero("zero_back", 2, 19000),
                 # Nobody can wait beside him while he picks a lock: he still throws one now and then.
                 number("number_pick_1", 1, 12000), number("number_pick_2", 3, 12000),
                 # Part three: he hardly stops.
                 number("number_last", 4, 6000), zero("zero_last", 4, 11000),
             ] + [
                 {"id": f"count_{n}", "when": {"health_below": {"pct": pct}}, "once": True, "if": [{"health_above": 0}],
                  "do": [{"set": {"invulnerable": True}}, {"phase": {"n": n * 2 - 1}}, {"stance": {"move": "hold"}},
                         say("There it goes. One lock is open. Stay back, I'm working!", how="red"),
                         {"signal": {"name": f"counting_{n}"}}]}
                 for n, pct in ((1, 66), (2, 33))
             ] + [
                 {"id": f"again_{n}", "when": {"every": {"ms": 9000, "first_ms": 4000}}, "if": [{"phase": n * 2 - 1}],
                  "do": [say("A little to the left. Yes. Don't touch those marks.", "I don't hate you. I only hate things that are shut.")]}
                 for n in (1, 2)
             ] + [
                 {"id": f"lost_{n}", "when": {"signal": {"name": "lost_count"}}, "if": [{"phase": n * 2 - 1}], "do": [
                     # Nothing here waits but the last words: a strong group reaches the next count before the
                     # stun is over, and a late step would undo it.
                     {"phase": {"n": n * 2}}, {"set": {"invulnerable": False}},
                     say("Who shut that? It took me forever to open!", how="red"),
                     {"status": {"id": "stun", "to": "self", "ms": 6000}},
                     {"stance": {"move": "chase", "attack": "trr_swipe"}},
                     {**say(words, how="red"), "wait_ms": 6000}]}
                 for n, words in ((1, "Fine. On to the second lock. Constructs! Hold them off!"),
                                  (2, "The last lock. It's only a little rusty. I'll be quick."))
             ] + [
                 {"id": "bye", "when": {"died": {}}, "once": True, "do": [
                     say("Tell the Overlord it was a very good lock.")]},
             ])},
    "hand": {"definition_id": 3540105, "name": "The Empowered Construct", "name_id": name["hand"], "model_id": 3933, "rank": "boss",
             "boss": True, "scale": 1.9, "max_health": 60000, "behaviour": melee("trr_swipe", 3.2, 4.5, [
                 # Nothing stops it while splinters are missing: one player leads it round, the others search.
                 {"id": "hello", "when": {"spawned": {"after_ms": 300}}, "once": True, "do": [
                     {"set": {"invulnerable": True}},
                     say("THE SEAL IS BROKEN. NOTHING STOPS ME.", how="red")]},
                 {"id": "sweep", "when": {"every": {"ms": 10000, "first_ms": 8000}}, "if": [{"health_above": 0}], "do": [
                     {"stance": {"move": "hold"}},
                     {"telegraph": {**say("OUT OF THE WAY.", how="red"), "ms": 400, "attack": "trr_sweep"}},
                     {"stance": {"move": "chase", "attack": "trr_swipe", "wait_ms": 3400}}]},
                 {"id": "stopped", "when": {"signal": {"name": "minutes_back"}}, "once": True, "do": [
                     {"set": {"invulnerable": False}},
                     say("THE SEAL... IS WHOLE. I AM... SLOW.", how="red"),
                     {"status": {"id": "stun", "to": "self", "ms": 5000}}]},
             ])},
    # It has no eyes for players: it runs to Darkthorne.
    "nibbler": {"definition_id": 3540106, "name": "Gloam Hound", "name_id": name["nibbler"], "model_id": 177, "rank": "minion",
                "behaviour": {"use": "melee", "reach": 2.5, "move_speed": 3.4, "notice": 60, "chase_limit": 200, **errand("to_seed")}},
    "minute": {"definition_id": 3540124, "name": "Splinter of the Seal", "name_id": name["minute"], "model_id": 3935, "side": "ally",
               "rank": "object", "nameplate": "normal", "scale": 0.3, "overhead_effect_id": 5486,
               "interact": {"goal": "minutes", "cursor": 17, "single_use": True}},
    "sprout": {"definition_id": 3540125, "name": "Darkthorne", "name_id": name["sprout"], "model_id": 353, "side": "ally",
               "nameplate": "normal", "max_health": SEED_HEALTH},
    "shoot": {"definition_id": 3540127, "name": "A Small Green Shoot", "name_id": name["shoot"], "model_id": 256, "side": "ally",
              "rank": "object", "nameplate": "normal", "scale": 0.3},
    "chest": {"definition_id": 3540126, "name": "What the Seal Kept", "name_id": name["chest"], "model_id": 151, "side": "ally",
              "rank": "object", "nameplate": "normal", "scale": 1.6,
              "interact": {"goal": "treasure", "cursor": 17, "single_use": True}},
    "pim": {"definition_id": 3540120, "name": "Guard Reli", "name_id": name["pim"], "model_id": 65, "side": "ally",
            "nameplate": "normal", "interact": {"goal": "pim", "cursor": 5}},
    "lever": {"definition_id": 3540121, "name": "Seal Stone", "name_id": name["lever"], "model_id": 3934,
              "side": "ally", "rank": "object", "nameplate": "normal", "scale": 0.4, "overhead_effect_id": 5486},
    "clock": {"definition_id": 3540122, "name": "Mark of the Seal", "name_id": name["clock"], "model_id": 3934,
              "side": "ally", "rank": "object", "nameplate": "normal", "scale": 0.4, "overhead_effect_id": 5486},
    "corner": {"definition_id": 3540123, "name": "The Way Down", "name_id": name["tree"], "model_id": 256,
               "side": "ally", "rank": "object", "nameplate": "normal"},
}

finish_kinds(kinds)

# ---------------------------------------------------------------- places
# The Briarheart Caverns, one road from the entrance in the north-east to the platform in the west; every
# spot is on walkable ground by the server's own terrain files.
levers = [[-31, 19.74, -135], [-15, 21.06, -133], [-30, 22.12, -112], [-12, 19.19, -116]]
clocks = [[-162, 20.24, -205], [-138, 22.57, -204], [-163, 24.3, -230], [-143, 19.45, -231]]
minutes = [[-38, 7.35, -238], [-52, 8.87, -240], [-27, 8.46, -212], [-48, 8.44, -204], [-38, 8.4, -190], [-28, 7.81, -232]]
points = {
    "levers": levers, "clocks": clocks,
    # Guard Reli's way: on the floor, and at least 2.5 m from every wall.
    "way_down": [[14, 17.15, -122], [10.5, 22.3, -132.5], [10.5, 23.01, -136], [5, 22.34, -141.5], [-7, 23.08, -157],
                 [-7, 22.74, -167], [-7, 20.54, -173], [-6.5, 15.73, -182.5], [-6.5, 11.85, -189.5], [-6.5, 9.84, -200.5],
                 [-6.5, 11.26, -207.5], [-1, 13.25, -222.5], [1.5, 13.89, -228.5], [1.5, 14.09, -239.5], [-3, 14.33, -244],
                 [-13, 11.25, -244]],
    # 1. the entrance bay
    "hall": [[-20, 20.84, -125]],
    "north": [[-31, 19.74, -135], [-15, 21.06, -133], [-20, 20.84, -125]],
    "south": [[-30, 22.12, -112], [-12, 19.19, -116], [-20, 20.84, -125]],
    "sides": [[-43, 16.94, -122], [-15, 21.06, -133], [-12, 19.19, -116], [-30, 22.12, -112]],
    "rest_hall": [[-8, 14.62, -104], [2, 14.18, -100], [5, 14.6, -103], [-8, 14.41, -100]],
    # 2. the bend and the slope down
    "walk_1": [[8, 22.16, -140], [-3, 23.13, -152]],
    "walk_2": [[-7, 23.15, -165], [-3, 23.13, -152], [-8, 11.65, -190]],
    "walk_3": [[-8, 11.65, -190], [-5, 12.22, -215]],
    "walk_4": [[2, 13.91, -228], [-5, 13.94, -243], [-5, 12.22, -215]],
    "rest_corner": [[-5, 13.94, -243], [-14, 10.6, -243], [-16, 9.93, -244], [2, 13.91, -228]],
    # 3. the deep basin
    "heights": [[-38, 7.38, -218]],
    "heights_in": [[-28, 7.52, -240], [-38, 7.35, -238]],
    "heights_out": [[-34, 8.25, -204], [-48, 8.44, -204]],
    "rest_cave": [[-54, 8.41, -198], [-48, 8.44, -204], [-57, 18.79, -195], [-62, 18.61, -197]],
    # 4. the bay in the pass
    "bay": [[-88, 15.67, -198]],
    "from_south": [[-62, 18.61, -197], [-66, 18.6, -200]],
    "from_west": [[-108, 16.58, -224], [-112, 16.91, -222]],
    "from_north": [[-86, 16.42, -180]],
    "to_seed": [[-86.5, 15.67, -198], [-89, 15.67, -196.5], [-89, 15.67, -199.5]],
    "rest_bay": [[-118, 16.88, -223], [-121, 16.81, -226], [-112, 16.91, -222], [-108, 16.58, -224]],
    # 5. the great hall
    "heart": [[-150, 19.59, -213]],
    "rest_marks": [[-150, 19.59, -213], [-158, 19.63, -196], [-156, 19.57, -235], [-144, 20.05, -196]],
    "copies": [[-158, 19.63, -196], [-144, 20.05, -196], [-156, 19.57, -235], [-146, 19.24, -240]],
}


manual = "manual"
waves = [
    wave("hall_1", {"player_within": {"point": "hall", "m": 24}}, [("wheel", 5, "south")]),
    wave("hall_2", after("hall_1", 1), [("wheel", 4, "north"), ("imp", 2, "sides")], or_after_ms=30000),
    wave("hall_3", after("hall_2", 1), [("wheel", 3, "sides"), ("copy", 2, "north")], or_after_ms=40000),
    wave("winding", manual, [("wheel", 3, "sides")], repeat={"times": 5, "every_ms": 600000}),
    wave("walk_1", manual, [("wheel", 3, "walk_1"), ("imp", 1, "walk_1")]),
    wave("walk_2", manual, [("wheel", 2, "walk_2"), ("copy", 2, "walk_2")]),
    wave("walk_3", manual, [("wheel", 4, "walk_3"), ("imp", 2, "walk_3")]),
    wave("walk_4", manual, [("copy", 3, "walk_4"), ("imp", 1, "walk_4")]),
    wave("copies", manual, [("copy", 4, "copies")], repeat={"times": 2, "every_ms": 600000}),
    wave("heights", manual, [("wheel", 3, "heights_in"), ("imp", 1, "heights_out")], repeat={"times": 4, "every_ms": 600000}),
    wave("seed_south", manual, [("nibbler", 3, "from_south"), ("imp", 1, "from_south")], repeat={"times": 6, "every_ms": 600000}),
    wave("seed_west", manual, [("nibbler", 3, "from_west"), ("copy", 1, "from_west")], repeat={"times": 6, "every_ms": 600000}),
    wave("backwards", manual, [("wheel", 3, "copies")], repeat={"times": 5, "every_ms": 600000}),
    # Only larger groups meet these; no goal counts them.
    wave("heights_4", manual, [("copy", 2, "heights_out"), ("imp", 1, "heights_in")], repeat={"times": 3, "every_ms": 600000}),
    wave("seed_4", manual, [("nibbler", 2, "from_north"), ("wheel", 2, "from_south")], repeat={"times": 4, "every_ms": 600000}),
    wave("seed_7", manual, [("nibbler", 3, "from_west"), ("copy", 1, "from_north")], repeat={"times": 4, "every_ms": 600000}),
    wave("hall_4", manual, [("wheel", 3, "sides"), ("imp", 2, "north")]),
    wave("hall_7", manual, [("copy", 4, "sides"), ("imp", 2, "south")]),
    wave("walk_2_4", manual, [("copy", 2, "walk_2"), ("imp", 1, "walk_3")]),
    wave("walk_3_7", manual, [("copy", 4, "walk_3"), ("wheel", 3, "walk_4")]),
    wave("copies_4", manual, [("imp", 3, "copies")], repeat={"times": 2, "every_ms": 600000}),
    wave("copies_7", manual, [("copy", 4, "copies")], repeat={"times": 2, "every_ms": 600000}),
]
objectives = [
    {"id": "wheels", "kind": "defeat", "text_id": t("Drive back the Gloam"), "target": {"waves": ["hall_1", "hall_2", "hall_3"]}, "primary": True},
    {"id": "posts", "kind": "hold", "text_id": t("Stand at the Seal Stones together"), "target": {"point": "posts"}, "primary": True},
    {"id": "clerk", "kind": "defeat", "text_id": t("Defeat the Elite Gloam Construct"), "target": {"actor": "clerk"}, "primary": True,
     "checkpoint": {"at": [2, 14.18, -100], "heading": [0.7, 0, -0.7]}},
]
# Her two lines keep their numbers: the recorded voices go by them.
lead_reli = [t(line) for line in ("Lead Guard Reli down to the basin", "I'll show you the way under the palace. Stay close to me, please.",
                                  "This is as far as I go. Someone has to guard the way back.")]
objectives += [
    {"id": "pim", "kind": "escort", "text_id": lead_reli[0], "target": {"actor": "pim"},
     # A fixed way: behind a leader she got stuck at the first corner. She stands until somebody asks her ("ask"),
     # and waits whenever nobody is near.
     "route": "way_down", "speed": 6.0, "follow_m": 30, "primary": True,
     "stops": {"1": {"signal": "asked", "blocked_by": "actor:not_asked"}},
     "checkpoint": {"at": [-14, 10.6, -243], "heading": [-1, 0, 0]}},
    {"id": "minutes", "kind": "destroy", "text_id": t("Collect the splinters of the seal in the basin"), "target": {"definition": "minute"},
     "count": len(minutes), "primary": True},
    {"id": "hand", "kind": "defeat", "text_id": t("Defeat the Empowered Construct"), "target": {"actor": "hand"}, "primary": True,
     "checkpoint": {"at": [-62, 18.61, -197], "heading": [-1, 0, 0]}},
    {"id": "reach_bay", "kind": "reach", "text_id": t("Go up to Darkthorne in the pass"), "target": {"point": "bay"}, "primary": True},
    {"id": "seed", "kind": "defend", "text_id": t("Defend Darkthorne while she renews the seal"), "target": {"actor": "sprout"},
     "ms": 130000, "pressure": {"within": 4, "damage": 1, "every_ms": 1600}, "primary": True,
     "checkpoint": {"at": [-112, 16.91, -222], "heading": [-1, 0, 0]}},
    {"id": "council", "kind": "defeat", "text_id": t("Defeat Latchwick, the Gloam Locksmith"), "target": {"actor": "boss"}, "primary": True,
     "delay_ms": 2500, "checkpoint": {"at": [-162, 20.24, -205], "heading": [-0.8, 0, 0.6]}},
    {"id": "treasure", "kind": "free", "text_id": t("See what the seal kept"), "target": {"actor": "treasure"}, "primary": True},
]
script = [
    {"id": "enter", "when": {"player_within": {"point": "hall", "m": 26}}, "once": True, "do": [
        tell("The palace is right above us. They can't get through here!", wait=1500),
        tell("I'm a palace guard, so I'm not allowed to be afraid. You go first.", wait=6000)]},
    {"id": "posts_open", "when": {"objective_done": {"id": "wheels"}}, "once": True, "do": [
        {"phase": {"n": 5}},
        tell("They keep coming! Go to the Seal Stones, under the arrows!"),
        tell("Spread out and stay at the stones together. That'll shut the way in!", wait=5000)]},
    # They come back until the stones are held, and then lie down for good.
    {"id": "wind", "when": {"every": {"ms": 11000, "first_ms": 3000}}, "if": [{"phase": 5}], "max": 5, "do": [
        {"spawn_wave": {"id": "winding"}}]},
    {"id": "clerk_in", "when": {"objective_done": {"id": "posts"}}, "once": True, "do": [
        {"phase": {"n": 0}}, 
        tell("It's shut! Oh. That one was already inside."), {"wake": {"tag": "actor:clerk"}, "wait_ms": 2500}]},
    {"id": "clerk_out", "when": {"objective_done": {"id": "clerk"}}, "once": True, "do": [
        rest("rest_hall"), {"phase": {"n": 1}},
        tell("Take a breath, and pick up the hearts down here.", wait=1500),
        tell("Talk to me when you're ready to go down.", wait=6500)]},
    # "not_asked" is never seen: it only holds her back, and goes the moment it comes.
    {"id": "ask", "when": {"talked": {"tag": "actor:pim"}}, "if": [{"phase": 1}], "once": True, "do": [
        {"wake": {"tag": "actor:not_asked"}}, {"leave": {}, "on": "actor:not_asked"}]},
    {"id": "asked", "when": {"signal": {"name": "asked"}}, "once": True, "do": [
        tell("I'll show you the way under the palace. Stay close to me, please."), {"spawn_wave": {"id": "walk_1"}, "wait_ms": 1500}]},
    {"id": "walk", "when": {"player_within": {"point": "walk_1", "m": 22}}, "if": [{"phase": 1}], "once": True, "do": [
        {"spawn_wave": {"id": "walk_1"}}]},
    # Only while she is on her way: a group that ran past the fights gets no more of them once she is there.
    *({"id": f"walk_{n}", "when": after(f"walk_{n - 1}", 1), "if": [{"phase": 1}], "once": True, "do": [
        {"spawn_wave": {"id": f"walk_{n}"}}]} for n in (2, 3, 4)),
    {"id": "down", "when": {"objective_done": {"id": "pim"}}, "once": True, "do": [
        {"phase": {"n": 0}}, rest("rest_corner"),
        tell("This is as far as I go. Someone has to guard the way back."),
        tell("Pick up the hearts here. Six splinters of the seal are down in the basin.", wait=1500),
        tell("You can't hurt the big one yet! One of you lead it away. The rest, splinters!", wait=6500),
        {"phase": {"n": 6}}]},
    {"id": "hand_in", "when": {"player_within": {"point": "heights", "m": 24}}, "if": [{"phase": 6}], "once": True, "do": [
        {"wake": {"tag": "actor:hand"}, "wait_ms": 1500},
        # The splinters come after it. A quick group that had them all before it stood there could never hurt it.
        {"wake": {"tag": "kind:minute"}, "wait_ms": 4000}]},
    {"id": "heights", "when": {"every": {"ms": 18000, "first_ms": 1000}}, "if": [{"phase": 6}, {"tag_alive": {"tag": "actor:hand", "min": 1}}],
     "max": 4, "do": [{"spawn_wave": {"id": "heights"}, "wait_ms": 4000}]},
    {"id": "heights_4", "when": {"every": {"ms": 24000, "first_ms": 9000}},
     "if": [{"phase": 6}, {"tag_alive": {"tag": "actor:hand", "min": 1}}, {"players": {"min": 4, "max": 10}}],
     "max": 3, "do": [{"spawn_wave": {"id": "heights_4"}}]},
    {"id": "minutes_back", "when": {"objective_done": {"id": "minutes"}}, "once": True, "do": [
        {"phase": {"n": 0}}, {"signal": {"name": "minutes_back"}, "on": "actor:hand"},
        tell("All six! Now you can hurt it. Everyone, together!", "actor:sprout", wait=1000)]},
    {"id": "hand_out", "when": {"objective_done": {"id": "hand"}}, "once": True, "do": [rest("rest_cave")]},
    # The hounds wait until somebody stands in the bay.
    {"id": "plant", "when": {"objective_done": {"id": "reach_bay"}}, "once": True, "do": [
        tell("I need my hands for the seal. They're coming from both sides. Split up!", "actor:sprout", wait=1000),
        {"phase": {"n": 4}, "wait_ms": 7000}]},
    {"id": "seed_south", "when": {"every": {"ms": 21000, "first_ms": 500}}, "if": [{"phase": 4}], "max": 6, "do": [
        {"spawn_wave": {"id": "seed_south"}}, {"spawn_wave": {"id": "seed_west"}, "wait_ms": 6000}]},
    {"id": "phase_2", "when": {"objective_done": {"id": "seed"}}, "once": True, "do": [
        {"phase": {"n": 2}}, rest("rest_bay"),
        tell("It's holding. Pick up the hearts, then go to the great hall. Someone's there!", "actor:sprout", wait=1500),
        tell("When he picks a lock, marks appear. Stand on them together to stop him!", "actor:sprout", wait=8000)]},
    {"id": "council_in", "when": {"player_within": {"point": "heart", "m": 22}}, "if": [{"phase": 2}], "once": True, "do": [
        {"wake": {"tag": "actor:boss"}, "wait_ms": 1500}]},
    # While the boss picks a lock, the script stands at 11 or 12; between and after, at 8 and 9.
    *({"id": f"counting_{n}", "when": {"signal": {"name": f"counting_{n}"}}, "do": [
        # The marks are there only while they count.
        {"phase": {"n": 10 + n}}, {"wake": {"tag": f"marks_{n}"}}, {"spawn_wave": {"id": "copies"}, "wait_ms": 1500},
        tell("The marks! Stand on them, all together!", "actor:sprout", wait=1000)]} for n in (1, 2)),
    *({"id": f"clocks_held_{n}", "when": {"signal": {"name": "held:clocks"}}, "if": [{"phase": 10 + n}], "do": [
        {"phase": {"n": 7 + n}}, {"leave": {}, "on": f"marks_{n}"}, {"signal": {"name": "lost_count"}, "on": "actor:boss"}, rest("rest_marks"),
        tell("It's shut again! Get him now!", "actor:sprout", wait=500)]} for n in (1, 2)),
    # Said again until the marks are held: he can't be hurt before that.
    *({"id": f"counting_still_{n}", "when": {"every": {"ms": 25000}}, "if": [{"phase": 10 + n}], "do": [
        tell("The marks! Stand on them, all together!", "actor:sprout")]} for n in (1, 2)),
    {"id": "backwards", "when": {"every": {"ms": 16000, "first_ms": 8000}}, "if": [{"phase": 8}], "max": 5, "do": [
        {"spawn_wave": {"id": "backwards"}}]},
    {"id": "won", "when": {"objective_done": {"id": "council"}}, "once": True, "do": [
        {"phase": {"n": 0}},
        tell("The seal is holding. Cross the bridge. Something there isn't the Overlord's.", "actor:sprout", wait=2000)]},
    {"id": "opened", "when": {"objective_done": {"id": "treasure"}}, "once": True, "do": [
        tell("A green shoot, right through solid stone. Its roots still reach us, somewhere.", "actor:sprout")]},
]
for when, least, more in [
    (after("hall_1", 1), 4, "hall_4"), (after("hall_2", 3), 7, "hall_7"),
    (after("walk_1", 1), 4, "walk_2_4"), (after("walk_2", 1), 7, "walk_3_7"),
]:
    walking = [{"phase": 1}] if more.startswith("walk") else []
    script.append({"id": f"more_{more}", "when": when, "if": [*walking, {"players": {"min": least, "max": 10}}], "once": True,
                   "do": [{"spawn_wave": {"id": more}}]})
for goal, gone in [("hand", ("heights", "heights_4")), ("seed", ("seed_south", "seed_west", "seed_4", "seed_7")),
                   ("council", ("copies", "copies_4", "copies_7", "backwards")), ("posts", ("winding", "hall_4", "hall_7")), ("pim", [f"walk_{n}" for n in ("1", "2", "3", "4", "2_4", "3_7")])]:
    script.append({"id": f"rest_{goal}", "when": {"objective_done": {"id": goal}}, "once": True,
                   "do": [{"leave": {}, "on": f"wave:{wave_id}"} for wave_id in gone]})
for least in (4, 7):
    for n in (1, 2):
        script.append({"id": f"more_copies_{least}_{n}", "when": {"signal": {"name": f"counting_{n}"}},
                       "if": [{"players": {"min": least, "max": 10}}],
                       "do": [{"spawn_wave": {"id": f"copies_{least}"}, "wait_ms": 3000 * (least // 3)}]})
    script.append({"id": f"more_seed_{least}", "when": {"every": {"ms": 23000, "first_ms": 9000}},
                   "if": [{"phase": 4}, {"players": {"min": least, "max": 10}}], "max": 4,
                   "do": [{"spawn_wave": {"id": f"seed_{least}"}}]})
# (R) What the hardest original dungeon of this cave gives (14003): nothing here is better than the original.
original = json.loads((PACKS.parent / "prototype/osfr-tools/data/content/fights/14003.json").read_text())["rewards"]
# Item 10482 of it is in no item table of ours.
wheel = [prize for prize in original["wheel"] if prize["item_id"] != 10482]
door_at = [-38, -2.4, 2888]
needs = [1, 2, 2, 2, 3, 3, 4, 4, 4, 4]
fight = {
    "schema_version": 1, "id": FIGHT, "kind": "dungeon",
    "title_id": t("The Seal Under Briarheart"),
    "description_id": t("Level 18 combat job needed. "
                        "For one to ten players, best with friends. The Gloam Overlord is sealed away at Briarheart, and someone is picking "
                        "the locks from outside. Stand at the stones and the marks together, keep Darkthorne safe, and get out of "
                        "the way when you're warned. If everyone falls, you only start that room over."),
    # The client's card has its own words for difficulty 3 to 5: "level 5", "level 9" and "level 13". This dungeon
    # needs 18, so it takes 2, which has none, and our own text names the level.
    # Its coin piles and power-ups stay those of the hardest battles.
    "icon_id": 674, "difficulty": 2, "loot_tier": 5,
    "entry": {"min_combat_level": 18, "starter": {"definition": "door", "at": door_at, "roam": 0}},
    "place": {"zone": 1215, "arena": "bw_briarheart_caverns", "arrive": [-24.54, 25.02, -78.74], "heading": [0.64, 0, -0.77], "fall_below": 0,
              "exit_door": [-214, 18.82, -160]},
    "rules": {"grow_with_level": True, "group_max": 10, "time_limit_s": 0, "retry": True, "recover_s": 8,
              "score": {"per_enemy": 300, "per_knockout_left": 0, "knockout_penalty": 0, "quick_value": 100000, "quick_loss_per_s": 100},
              "team": {"health_per_player": 95, "damage_per_player": 10, "lives_per_player": 2, "restarts": 10,
                       "least_share": 25, "full_rewards_per_day": 1, "repeat_percent": 25, "keep_s": 180}},
    "kinds": {**kinds, "door": {"definition_id": 3540130, "name": "The Seal Under Briarheart", "name_id": t("The Seal Under Briarheart"), "model_id": 251, "rank": "object"}},
    "actors": {
        "pim": {"definition": "pim", "at": [14, 17.15, -122], "heading": 0},
        "corner": {"definition": "corner", "at": [-16, 9.93, -244]},
        "not_asked": {"definition": "corner", "at": [-16, 9.93, -244], "dormant": True},
        "clerk": {"definition": "clerk", "at": [-20, 20.84, -125], "heading": 0.4, "boss": True, "dormant": True},
        "boss": {"definition": "boss", "at": [-150, 19.59, -213], "heading": 1.6, "boss": True, "dormant": True},
        "hand": {"definition": "hand", "at": [-38, 7.38, -212], "heading": 1.6, "boss": True, "dormant": True},
        "sprout": {"definition": "sprout", "at": [-88, 15.67, -198]},
        "shoot": {"definition": "shoot", "at": [-226, 18.16, -154]},
        "treasure": {"definition": "chest", "at": [-223, 18.16, -152], "heading": 0.8, "guarded_by": "actor:boss",
                     "guarded_text_id": t("It won't open until you beat Latchwick.")},
        **{f"minute_{i + 1}": {"definition": "minute", "at": at, "dormant": True} for i, at in enumerate(minutes)},
        **{f"lever_{i + 1}": {"definition": "lever", "at": at} for i, at in enumerate(levers)},
        # One set of marks for each of the two locks that count.
        **{f"clock_{n}{i + 1}": {"definition": "clock", "at": at, "dormant": True, "tags": [f"marks_{n}"]}
           for n in (1, 2) for i, at in enumerate(clocks)},
    },
    "points": points,
    "holds": {"posts": {"points": "levers", "radius": 4, "needs": needs, "ms": 5000},
              "clocks": {"points": "clocks", "radius": 4, "needs": needs, "ms": 4000}},
    "waves": waves, "objectives": objectives, "script": script,
    # 400: what difficulty 5 pays at least.
    "rewards": {"coins": 30, "job_xp": 400, "wheel": wheel, "wheel_coins": original["wheel_coins"]},
    "source": SOURCE,
}

# ---------------------------------------------------------------- the world: the door
# Beside the original door of the caverns, which keeps its own dungeon. It appears after the quest that
# STORY's thread 7 builds on; that thread's quests count FIGHT.
AFTER_QUEST = 3000050
entrance = {"id": "plus_dungeon_remembers", "kind": "starter", "title": "The Seal Under Briarheart", "guid": KEEPER,
            "encounter_id": DOOR, "name": "The Seal Under Briarheart", "name_id": t("The Seal Under Briarheart"),
            "model_id": 251, "scale": 1.0, "at": door_at, "heading": 1.6, "roam": 0, "fight": FIGHT,
            "scene": "bw_briarheart_caverns", "quest_gate": {"after_completed": AFTER_QUEST}, "source": SOURCE}

MANIFEST = {
    "format": 4, "id": "plus-dungeon-remembers", "name": "The Seal Under Briarheart", "version": "0.1.0",
    "author": "Free Realms Revival",
    "description": "A team dungeon for one to ten players in Briarwood, from level 18: five rooms, tasks that need several "
                   "players at once, and Latchwick, who picks the locks of a seal. If everyone falls, only the room starts "
                   "over. Needs server version 0.8.0 or newer. Not part of the original game.",
}

write("plus-dungeon-remembers", {
    "mod.json": MANIFEST,
    f"server/fights/{FIGHT}.json": fight,
    "server/attacks.json": {"attacks": attacks},
    "server/entrances.json": {"entrances": [entrance]},
    "text/en_us.json": t,
})
print(len(t), "lines of text")
