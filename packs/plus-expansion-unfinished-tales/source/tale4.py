"""Tale 4, Come Back Later: Blackspore. It carries on after "Dead Ends" (3958535).

What the original left open: Iliya has to look into the Isle of Tears and asks the player to come back later (385062).
Lukov dug up a relic that drains life (384208), and wanted Iliya brought to him (385590). The biggest crystal the dwarves
ever found is gone, and ninjas took it to feed a device (385053, 385453). Mucklewhump used to row crazy folks to the Isle
and doesn't anymore (91659). Anata's husband Brenden went to the Haunted Mines with her best sword and never came back
(95145, 100308). The team dungeon "Under the Isle of Tears" tells the same end for a group."""
from pack import *

tale(4)
DEAD_ENDS = 3958535
ILIYA, CHLOE, MUCKLEWHUMP, ANATA = 9000000108, 9000000047, 9500000048, 9500002016
SMITH = 4491  # human_m_merchant_blacksmith_caucasian.agr

LANDING = [-1932, -29.5, 1338]
SOUTH, HILL, NORTH = [-1986, -30.0, 1366], [-1905, -26.82, 1351], [-1876, -28.0, 1290]  # below the Isle's own blue torches
RUIN, HOME = [-1984, -29.5, 1374], [-1448.5, -60.7, 892.5]
BEDSIDE = [-2033.1, -32.7, 1178.7]  # where Lukov stood before all this (9500000042)

pickup("crystal", "Piece of Crystal", 3081, 60, [
    [-1945, -30.35, 1352], [-1968, -29.4, 1360], [-1910, -28.6, 1332], [-1868, -23.4, 1318], [-1948, -27.3, 1392]], scale=0.4)

nameless = person(1, "Man Without a Name", SMITH, RUIN, 1.571, "Is it suppertime yet?",
                  gate={"after_completed": 1, "until_completed": 3})
brenden = person(2, "Brenden Caliburn", SMITH, RUIN, 1.571, "Brenden. Brenden Caliburn. I like saying it.",
                 gate=[{"after_completed": 3, "until_completed": 5}, {"unless_quest": 5, "objectives": [4]}])
brenden_back = person(3, "Brenden Caliburn", SMITH, HOME, 1.571, "Have you eaten?", gate={"quest": 5, "objectives": [4]})
person(4, "Brenden Caliburn", SMITH, HOME, 1.571, "Have you eaten?", gate={"after_completed": 5})
lukov = person(5, "Lukov", 404, BEDSIDE, 1.571, "I slept for nine hours. It was wonderful.", gate={"quest": 5, "objectives": [2, 3, 4]})
person(6, "Lukov", 404, BEDSIDE, 1.571, "I slept for nine hours. It was wonderful.", gate={"after_completed": 5})

lantern = item(90, "Lantern of the Isle", "It stayed lit under the Isle of Tears for years. Nobody knows what it burns.", 55198)

quest(1, "Come Back Later", ILIYA,
      "Iliya finally has a plan. Ask the old ferryman Mucklewhump about the Isle of Tears.",
      "You came back! I've read every page I own, and most of Lukov's. The relic he dug up is only one part of something bigger. "
      "The rest of it lies under the <b>Isle of Tears</b>.<br><br>"
      "Nobody goes there anymore. Ask <b>Mucklewhump</b>, the old ferryman, why not. His hut is on the shore, <b>north-west of here</b>.",
      [talk(MUCKLEWHUMP, "Ask Mucklewhump about the Isle of Tears", [
          ("The Isle? I used to row crazy folks over there. I stopped when one of them never called for the boat.", "Who was it?"),
          ("A big fellow with an empty sheath on his belt. That was years ago. He said he'd be back for supper.",
           [("Did you look for him?", [("Every night for a month. I heard him, too. You can't find a man by the sound of crying.", "And then?")]),
            ("Poor man!", [("I kept some soup warm for him. The dog got it in the end.", "And then?")])]),
          ("Then nobody wanted to go, until last week. A man in a pointy hat took my good boat. He didn't row it. It just went.", "That's Lukov!")]),
       talk(ILIYA, "Tell Iliya what the ferryman saw", [
           ("It just went? Then the thing on the island is calling the relic home. And it's bringing Lukov along.", "What can we do?"),
           ("My books say that crystal is the only thing it ever listened to. And I know where the biggest crystal ended up.", "On the Isle?")])],
      "It has to be. The ninjas stole it to wake something up, and that something is there.<br><br>"
      "<b>Talk to me again</b> when you don't mind getting your feet wet.", follows=[DEAD_ENDS], coins=10, stars=100)

quest(2, "The Isle of Tears", ILIYA,
      "Swim to the Isle of Tears, find what is left of the big crystal, and find out who is crying there.",
      "You can see it from here: the island with the ruins, <b>east of here, across the water</b>. Without a ferry, you'll have to swim.<br><br>"
      "Look for <b>pieces of the big crystal</b>. And if somebody really is crying over there, please find out who it is.",
      [visit(LANDING, "Swim east to the Isle of Tears", 14),
       collect("crystal", 5, "Pick up pieces of crystal among the ruins"),
       talk(nameless, "Find out who is crying, in the south of the island", [
           ("Don't come any closer! It takes things. It took my name, and I liked that name.", "Who took it?"),
           ("The thing under these stones. Men in black masks fed it a crystal as big as a cart. It woke up, and they ran.", "And you?"),
           ("I ran after them. That was the wrong way to run. Is it suppertime yet?",
            [("It's been years.", [("Years? Then the soup's cold, and she's going to be furious.", "Who is?")]),
             ("Almost.", [("Good. She doesn't like it when I'm late.", "Who doesn't?")])]),
           ("I don't know! She hits iron harder than I do. And there are roses by the door. That's all I've got left.", "I'll find her."),
           ("Your crystals are humming. Do you hear that? When they hum, the thing down there holds its breath, and I can think.", "Good to know!")]),
       talk(ILIYA, "Swim back to Iliya with the crystals", [
           ("They are beautiful! And every one of them is empty. Something drank them dry, right down to the last spark.", "I met a man."),
           ("He's alive? After all those years? Then it doesn't want to finish people. It wants to keep them.", "He forgot his name.")])],
      "Then we'll find it for him. He has a hammer, and roses, and somebody who doesn't like it when he's late. That's a start!<br><br>"
      "Dry your boots, and then <b>talk to me again</b>. I think I know who she is.", coins=15, stars=125)

quest(3, "Roses by the Door", ILIYA,
      "A man on the Isle of Tears has lost his name. Find the woman with the roses and the hammer.",
      "There was a famous smith once, <b>Anata Caliburn</b>. She was the best, and she loved her roses. "
      "Her husband went to the Haunted Mines and never came home.<br><br>"
      "She moved away from everybody. People say she lives <b>far to the north, past the swamp, by the water at Stillwater</b>. Please ask her, "
      "and then go and tell him.",
      [talk(ANATA, "Talk to Anata Caliburn, north of the swamp", [
          ("Visitors? I was only watering the roses. You look like you've seen a ghost.", "Maybe I have."),
          ("My husband took my best sword to the Haunted Mines, to fight the spirits. He said he'd be home for supper.", "I met a man..."),
          ("What did he ask you for? Think! It matters.",
           [("If it was suppertime.", [("(She puts the hammer down.) Supper. Of course. Of course he did.", "Is it him?")]),
            ("His name.", [("He would lose his own head if I didn't hang it on a nail for him.", "Is it him?")])]),
          ("Brenden. His name is Brenden Caliburn. Tell him the soup's on. And tell him I'm not angry.", "I will!"),
          ("No, don't tell him that. He won't believe it came from me.", "Just the soup, then.")]),
       talk(nameless, "Bring the man on the Isle his name", [
           ("You again! Did you find the woman with the roses?", "Your name is Brenden."),
           ("Brenden. Brenden Caliburn! I'm married! To HER! I'm the luckiest man in this whole swamp!", "She says the soup's on."),
           ("Then listen, quickly, while I still have my head. It's a machine down there, an old one. It drinks life, one sip at a time.", "Can you leave?"),
           ("It won't let go of me. And it won't let go of your friend with the pointy hat. He went past me with something in his hands.", "Lukov is here!"),
           ("One humming crystal makes it loosen its grip a little. All of them together might make it let go of everybody!", "I'll tell Iliya!")]),
       talk(ILIYA, "Swim back and tell Iliya about the machine", [
           ("Brenden Caliburn! So that's one name back. And Lukov is really there? Did he look all right?",
            [("He was talking to it.", [("He talks to everything when he's thinking. But it isn't supposed to answer.", "We'll get him.")]),
             ("I didn't see him.", [("Then I'm going to hope. I'm good at that. I've had a lot of practice this week.", "We'll get him.")])])])],
      "So it's a machine, and it doesn't like it when crystals hum. That I can use!<br><br>"
      "Give me a moment to think, and then <b>talk to me again</b>.", coins=20, stars=150)

quest(4, "Everything Backwards", ILIYA,
      "Chloe can read the signs on the broken blade from the mine. They say how to put the old machine to sleep.",
      "I can make crystals hum. But first the machine has to be half asleep, or it'll just drink the hum too.<br><br>"
      "Remember the broken ninja blade from the mine? There were signs all over it. Take it to <b>Chloe</b> once more. She's <b>west of here, in the camp</b>.",
      [talk(CHLOE, "Ask Chloe about the signs on the blade", [
          ("This again? Let me see the other side. Oh, that's sloppy. Somebody scratched his orders into his own sword.", "What do they say?"),
          ("How to wake it. Hold a crystal to three blue torches: first the one by the water, then the hill, then the ruins.", "And to stop it?"),
          ("The Shadow Talon never thinks about stopping.",
           [("Then I'll do it backwards.", [("Backwards! Ruins, hill, water. You'd have made a good ninja.", "Thank you!")]),
            ("That's silly of them.", [("Very. So do it backwards: ruins, hill, water. That undoes most of what they do.", "Thank you!")])])]),
       visit(SOUTH, "Hold a crystal to the blue torch in the Isle's ruins", 6),
       visit(HILL, "Now to the blue torch on the hill, north", 6),
       visit(NORTH, "And last to the blue torch by the water, north-west", 6),
       talk(ILIYA, "Swim back and tell Iliya", [
           ("I heard it from here! The crying stopped for a moment. Then somebody shouted for soup.", "That was Brenden."),
           ("It's half asleep, then. We won't get a better chance than this.", "We?")])],
      "He told you to bring me, didn't he? He was very rude about it. Well, this time I'm coming.<br><br>"
      "Mucklewhump has found his other boat. He's still scared, but he says he owes somebody a supper. <b>Talk to me when you're ready to fight.</b>",
      coins=20, stars=150)

BOSS, HELP = {"on": "actor:boss"}, {"on": "actor:iliya"}
hum = [  # it lets go of him: he stands still for six seconds and can be hurt again
    {"phase": {"n": 0}}, {**HELP, **say("Hum! Louder! All of you!")}, {**HELP, "effect": {"id": 15972}, "wait_ms": 700},
    {**BOSS, "set": {"invulnerable": False}}, {**BOSS, "status": {"id": "stun", "to": "self", "ms": 6000}},
    say("It let go! Now, while he's dizzy!", "notice_green")]
gripped = {
    "definition_id": foe(20), "name": "Lukov", "name_id": label("Lukov"), "model_id": 404, "rank": "boss", "boss": True, "max_health": 60000,
    "behaviour": {"notice": 60, "chase_limit": 90, "move_speed": 4.0, "stance": {"move": "chase", "attack": "melee"}, "rules": [
        {"id": "hello", "when": {"spawned": {"after_ms": 900}}, "once": True, "do": [say("You brought her. It'll be so pleased.")]},
        {"id": "reach", "when": {"every": {"ms": 11000, "first_ms": 8000}}, "if": [{"target_within": 16}], "do": [
            {"telegraph": {**say("It wants you to sit down and rest.", "notice_red"), "ms": 1800, "attack": "tales_grave"}}]},
        {"id": "grip", "when": {"health_below": {"pct": 66}}, "once": True, "do": [
            say("It won't let me fall! I can't even fall!"), {"signal": {"name": "grip"}}]},
        {"id": "grip_again", "when": {"health_below": {"pct": 33}}, "once": True, "do": [
            say("Iliya? Why are you so far away?"), {"signal": {"name": "grip_again"}}]},
        {"id": "over", "when": {"died": {}}, "once": True, "do": [say("Oh. I'm tired. I'm really tired. How nice."), {"yield": {}}]}]}}
wraith = {"definition_id": foe(21), "name": "Hungry Wraith", "name_id": label("Hungry Wraith"), "model_id": 751, "rank": "minion",
          "behaviour": {"notice": 40, "chase_limit": 90, "move_speed": 4.5, "stance": {"move": "chase", "attack": "melee"}}}
iliya = {"definition_id": foe(22), "name": "Iliya", "name_id": label("Iliya"), "model_id": 662, "rank": "object", "side": "ally",
         "nameplate": "normal", "interact": {"cursor": 5}}
attacks["tales_grave"] = {
    "kind": "burst", "at": "target", "range": 18, "radius": 3, "hit": 1.6, "windup_ms": 500, "animation": 1111, "land_effect": 15194,
    "note": "(R) The Unfinished Tales: the thing in the ground reaches for the spot where the player stood. Timing and size chosen by us; "
            "the animation and the effect are the client's."}
DOOR = [-1880, -19.1, 1325]
GRIPS = ("grip", "grip_again")


def hold(name, phase, words):
    """Each hold has a phase and a signal of its own: the wait that began in the first one can't end the second."""
    held = [{"phase": phase}, {"tag_alive": {"tag": "actor:boss", "min": 1}}]
    return [
        {"id": f"held_{name}", "when": {"signal": {"name": name}}, "do": [
            {**BOSS, "set": {"invulnerable": True}}, {"phase": {"n": phase}},
            words, {"signal": {"name": f"late_{name}"}, "wait_ms": 14000}]},
        {"id": f"asked_{name}", "when": {"talked": {"tag": "actor:iliya"}}, "cooldown_ms": 1000, "if": held, "do": hum},
        {"id": f"by_herself_{name}", "when": {"signal": {"name": f"late_{name}"}}, "if": held, "do": hum}]


isle = fight(
    1, "Bring Iliya", "Lukov can't let go of the relic, and it won't let go of him. When it holds him tight, nothing can hurt him. "
    "Click Iliya: her crystals make it let go!", 11413,
    {"zone": 1249, "arena": "bs_random_encounter_01", "arrive": [105, 4.2, 160], "exit_door": [140, 3.62, 153], "heading": [1, 0, 0]},
    {"lukov": gripped, "wraith": wraith, "iliya": iliya},
    {"boss": {"definition": "lukov", "at": [150, 3.12, 166], "heading": -1.571, "boss": True},
     "iliya": {"definition": "iliya", "at": [130, 3.73, 177], "heading": 1.571}},
    {"graves": [[138, 3.53, 177], [163, 2.75, 189], [154, 4.37, 154]]},
    [{"id": "first", "when": {"fight_started": {"after_ms": 2500}}, "spawn": [{"definition": "wraith", "count": 2, "at": "graves"}]},
     *({"id": name, "when": {"signal": {"name": name}}, "spawn": [{"definition": "wraith", "count": 2, "at": "graves"}]} for name in GRIPS)],
    [{"id": "boss", "kind": "defeat", "text_id": battle("Free Lukov from the relic"), "target": {"actor": "boss"}, "primary": True}],
    [{"id": "she_came", "when": {"fight_started": {"after_ms": 4500}}, "once": True, "do": [
        {**HELP, **say("Lukov! It's me. I'm taking you home, and you're not going to argue.")}]},
     *hold("grip", 1, tight := say("Nothing can hurt him now! Click Iliya!", "notice_yellow")), *hold("grip_again", 2, tight)],
    {"definition": "lukov", "at": DOOR, "roam": 0}, 5, level=13, difficulty=5, alone=45, prizes=14105)
door(20, "Bring Iliya", "Lukov", 404, DOOR, 1.571, isle, "bs_random_encounter_01", (5, [1]))

quest(5, "Bring Iliya", ILIYA,
      "Go to the Isle of Tears with Iliya and free Lukov from the relic.",
      "Lukov is on <b>the hill in the north of the island</b>. You swim ahead, and Mucklewhump rows me over with the crystals.<br><br>"
      "Go in a <b>fighting job</b>, and bring your best weapon. But don't hurt him more than you have to. Please. He's still Lukov.",
      [win(3530401, "Free Lukov on the hill of the Isle of Tears"),
       talk(ILIYA, "Go back to Iliya in Blackspore", [
           ("He walked out of there on his own feet. He even complained about my rowing. I almost cried.", "Is he all right?"),
           ("He's tired! He hasn't been tired in weeks. It's the best news I've had all year.", "And the machine?"),
           ("Asleep for good. The big crystal is only dust now, and nobody can wake it up with dust. Listen: the island's quiet.", "It is!")]),
       talk(lukov, "Talk to Lukov beside her", [
           ("I'm told I was rude to you.",
            [("A little.", [("I'm also told that I threw a grave at you. That's more than a little.", "It's all right.")]),
             ("You tried to drain me!", [("Yes. I'm sorry. I don't have a good way to say that, but I mean it.", "It's all right.")])]),
           ("I wanted more time, so that our work would never have to end. It gave me time. It just took everything else.", "What now?"),
           ("Now I sleep. Then breakfast. Then we write it all down, and Iliya holds the pen.", "Sleep well!")]),
       talk(brenden_back, "Visit the Caliburns, far to the north", [
           ("There you are! Sit down. She's made enough soup for a whole mine.", "What did she say?"),
           ("Not a word. She hit the anvil eleven times, as hard as she could. Then she hugged me. I think that was a speech.", "A good one."),
           ("Here, take my lantern. It stayed lit the whole time down there. I think that's why I didn't forget everything.", "Thank you, Brenden!")])],
      "Come by whenever you're hungry. And if you ever lose your name, ask Anata. She never lets go of one.<br><br><b>The End.</b>",
      coins=30, stars=225, things=[(lantern, 1)])
