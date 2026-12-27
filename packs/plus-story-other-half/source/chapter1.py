"""Chapter 1, Nobody's Statue: Sanctuary. The old story in a minute, a small thief, and every clock ticks the same tick."""
from pack import *

PENNY, NOBODY, TALLY = "Penny Inkwell", "Nobody", "Tally"
QUILLS = 9500000520  # stands in the original game, east of the palace gate

pickup("page", "Loose Page", 584, 0, [
    [-1412, -28.9, 362], [-1396, -27.9, 350], [-1388, -26.1, 362], [-1420, -27.9, 351]])
thing(800, "The Heroes' Stone", 1695, "sg_pedestal_01.adr", [-1300, -14.9, 340])

penny = person(1, PENNY, 1292, [-1403, -27.75, 358], 0.6, "My pages! They are all over the plaza!",
               gate={"until_completed": 2})
penny_up = person(2, PENNY, 1292, [-1304, -14.9, 340], 1.6, "I stand up here now. Fewer winds, more mystery.",
                  gate={"after_completed": 2})
nobody = person(3, NOBODY, 490, [-1300, -14.9, 343], 3.1, "Mind the statue. No, you did not miss it.")
tally_garden = person(4, TALLY, 4201, [-1190, 4.5, 400], 0, "Four hundred and six. Four hundred and seven.",
                      gate={"quest": 3, "objectives": [3]}, scale=0.7)
tally = [person(5 + i, TALLY, 4201, at, 0, "Ha! You are fast. I am faster.", gate={"quest": 4, "objectives": [i + 1]}, scale=0.7)
         for i, at in enumerate([[-1094, 5.5, 419], [-1115, 4.12, 299], [-1209, -14.6, 445], [-1298, -15.0, 336.5]])]
mumble = person(9, "Corporal Mumble", 65, [42, -31.3, 2808], 2.5, "Shhh. We whisper here.", ("Briarwood", 2))

quest(1, "The Runaway Pages", penny,
      "The wind tore four pages out of the Queen's Big Book. They are on the plaza in Sanctuary.",
      "Stop that page! And that one! I am Penny Inkwell, and I look after the Queen's Big Book. The wind just helped itself.<br><br>"
      "Please pick up <b>four loose pages</b>. They lie all around this plaza.",
      [collect("page", 4, "Pick up the loose pages on the plaza"),
       talk(penny, "Bring the pages to Penny Inkwell", [
           ("All four! This is the whole story of Sacred Grove. It takes one minute. Ready?", "Ready!"),
           ("Page one. Long ago, clever druids built a machine to keep the world tidy. It counted everybody. Then it told everybody what to do.",
            "That sounds bad."),
           ("No songs! No silly hats! No second breakfast! Then five heroes came and broke it. BOOM. We call that the Unbinding.",
            "Who were they?"),
           ("Page three says: Nobody knows.",
            [("Nobody?", [("That is what it says. N, o, b, o, d, y. With a big N. How odd!", "Go on.")]),
             ("Somebody must know!", [("You would think so. But look, it even has a big N. How odd!", "Go on.")])]),
           ("Page four. A tree grew there, with a glowing seed below it: the Heartseed. Two royal sisters each took one half.", "Which sisters?"),
           ("Queen Valerian lives here. Darkthorne lives far away in Briarwood. And her half was stolen! The end. So far.", "What a story!")])],
      "It has a hole in it, and I cannot stand holes. Who were those five heroes?<br><br>"
      "They have an old stone here in town. <b>Talk to me again</b>, and I will tell you where.", coins=10)

quest(2, "Nobody's Statue", penny,
      "Find the heroes' stone on the upper square of Sanctuary and see whose statue it is.",
      "The heroes' stone stands on <b>the upper square, north of here</b>. Go up the stairs, to the shops of Sunrise Street.<br><br>"
      "Have a look at the statue. Then we will know who they were!",
      [visit([-1300, -14.9, 340], "Find the heroes' stone on the upper square, north"),
       talk(nobody, "Talk to the old sweeper beside the stone", [
           ("Careful! You nearly bumped into the statue.", "What statue? It is empty."),
           ("It is a statue of Nobody. I sweep it every day. Very quick work.", "And who are you?"),
           ("Nobody.",
            [("That is not a name!", [("It is the best name there is. It never gets on any list.", "Hm!")]),
             ("Hello, Nobody!", [("Hello, Somebody! See? Easy.", "Hm!")])]),
           ("Shh! Do you hear that? Tick. Tick. Tick. There is no clock on this square.", "I hear it!")])],
      "It began this week. It comes from the upper town, and it makes my knees itch.<br><br>"
      "<b>Talk to me again</b> if you have good ears.", coins=10)

quest(3, "Tick, Tick, Tick", nobody,
      "Something is ticking in the upper town of Sanctuary. Follow the sound.",
      "Follow the ticking. First listen <b>beside the palace guards</b>, up the stairs in the north. Then listen <b>in Camellia's garden</b>, further north.<br><br>"
      "If it bites, shout.",
      [visit([-1230, 3.7, 320], "Listen beside the palace guards, north of the square", 10),
       visit([-1150, 6.0, 330], "Louder! Listen in Camellia's garden, further north", 10),
       talk(tally_garden, "Very loud! Talk to the ticking one, south-east of here", [
           ("Four hundred and eight! You have eleven buttons. Did you know?", "Who are you?"),
           ("I am Tally. I count things. That is not stealing. Stealing comes afterwards.", "Why do you tick?"),
           ("Not me! My clock ticks. A voice in a door lent it to me. When it says twelve, I run.", "What does it say now?")])],
      "Twelve! Bye!<br><br>And he is gone. Something fell out of his pocket: a gold pen. It says <b>Property of Penny Inkwell</b>.<br><br>"
      "Penny is on the upper square now, beside the heroes' stone.", coins=10)

quest(4, "Stop That Thief!", penny_up,
      "Tally has a page of the Queen's Big Book. Run after him!",
      "My gold pen! Then he has been at my Book! Yes, look: a page is cut out. The oldest one!<br><br>"
      "<b>Catch him!</b> Somebody just saw him at the chess tables in the north of the upper town.",
      [talk(tally[0], "Catch Tally at the chess tables, north", [
          ("One! You found me. That was the easy one. Now try the lake!", "Stop!")]),
       talk(tally[1], "Catch Tally at the lake, west of the tables", [
           ("Two! Your left shoe squeaks. That is how I know. Now down the hill!", "Stand still!")]),
       talk(tally[2], "Catch Tally at Jili's, down the hill in the south-east", [
           ("Three! You breathe very loud. Nine breaths. Last one, back at the empty stone!", "I have you now!")]),
       talk(tally[3], "Catch Tally at the heroes' stone, west", [
           ("Four! Ha! Nobody can catch... OW! My foot!", "What was that?"),
           ("A broom! And who held it? Nobody!", "So Nobody caught you!"),
           ("That is not funny. Take the page. It itches. Every name on it is crossed out.", "Thank you.")])],
      "I only do what the voice in the door says. It gives me minutes. I never had minutes of my own.<br><br>"
      "Show the page to <b>Penny</b>. She can read. I can only count.", coins=20)

quest(5, "The Sixth Name", penny_up,
      "Five names on the oldest page are crossed out, and a sixth. Ask Quills about the royal ink.",
      "Look! Five names, all crossed out. The heroes! They did it themselves. It is five different hands.<br><br>"
      "But below them is a sixth name, crossed out in royal ink. <b>Quills</b> keeps the lists at the palace gate, <b>north of here</b>. Ask there!",
      [talk(QUILLS, "Ask Quills about the sixth name, at the palace gate", [
          ("Royal ink? Then the royal family did that. They crossed out one of their own.", "Who was it?"),
          ("A princess, very long ago. They sent her away and tidied the Book. Her name was Lavender.",
           [("That is sad.", [("It is. Paper is patient, but it never forgets.", "Where is she now?")]),
            ("That is mean!", [("It is. And in such neat handwriting, too.", "Where is she now?")])]),
          ("In Briarwood. She calls herself Darkthorne.", "Darkthorne!")]),
       talk(penny_up, "Tell Penny whose name it is", [
           ("Darkthorne is a princess? Oh! OH! Now I understand the list!", "What list?"),
           ("The old machine could only count people who stand in this Book. The heroes crossed out their own names.", "So it could not see them!"),
           ("They walked right past it. Who broke the machine? Nobody! It is not a hole in the story. It is the trick!", "Nobody did it!")])],
      "But listen. Now every clock in town ticks the same tick. Somebody is counting again.<br><br>"
      "Tally spoke of a door with a voice. The old sweeper beside the stone knows every door in town. <b>Ask Nobody!</b>", coins=15)

clock = {"definition_id": 3530102, "name": "Overwound Clock", "name_id": label("Overwound Clock"), "model_id": 4611,
         "rank": "object", "max_health": 1000, "nameplate": "normal", "tags": ["clocks"]}
beetle = {"definition_id": 3530103, "name": "Small Wheel", "name_id": label("Small Wheel"), "model_id": 3885, "rank": "minion",
          "behaviour": {"notice": 40, "chase_limit": 60, "move_speed": 4.5, "stance": {"move": "chase", "attack": "melee"}}}
overwind = {
    "definition_id": 3530101, "name": "Overwind", "name_id": label("Overwind"), "model_id": 1681, "rank": "boss", "boss": True,
    "max_health": 6000,
    "behaviour": {"notice": 60, "chase_limit": 60, "move_speed": 4.0, "stance": {"move": "chase", "attack": "melee"}, "rules": [
        {"id": "hello", "when": {"spawned": {"after_ms": 600}}, "once": True, "do": [say("No visitors! I am winding!")]},
        {"id": "wind_up", "when": {"every": {"ms": 11000, "first_ms": 7000}}, "if": [{"target_within": 8}], "do": [
            {"telegraph": {**say("Three, two, one...", "red"), "ms": 1800, "attack": "half_alarm"}}]},
        {"id": "tired", "when": {"health_below": {"pct": 50}}, "once": True, "do": [say("My spring! You bent my spring!")]},
        {"id": "over", "when": {"died": {}}, "once": True, "do": [say("Fine! It is break time!"), {"yield": {}}]}]}}
attacks["half_alarm"] = {
    "kind": "burst", "at": "self", "radius": 5, "hit": 1.3, "windup_ms": 600, "animation": 1011, "land_effect": 5450,
    "note": "(R) The Other Half: every alarm rings at once. Timing and size chosen by us; the animation and effect are the client's."}
AT = [-1079, 4.92, 321]
ring = fight(
    1, "Overwind", "Overwind winds up every clock in Sanctuary, and they all count down together. While his clocks run, nothing can hurt him. "
    "So break the clocks first!", 4542,
    {"zone": 9600, "arena": "sg_random_encounter_clearing", "sky": "sky_wilds24.xml", "geometry_id": 214,
     "arrive": [134, 0.6, 134], "exit_door": [145, -0.08, 175]},
    {"overwind": overwind, "clock": clock, "beetle": beetle},
    {"clock_1": {"definition": "clock", "at": [128, 0.2, 150], "heading": 3.0, "tags": ["clocks"]},
     "clock_2": {"definition": "clock", "at": [147, 0, 152], "heading": 3.0, "tags": ["clocks"]},
     "clock_3": {"definition": "clock", "at": [137, 0.1, 168], "heading": 3.0, "tags": ["clocks"]},
     "boss": {"definition": "overwind", "at": [137, 0.15, 158], "heading": 3.0, "boss": True,
              "protection": {"tag": "clocks", "damage_percent": 0, "effect": 15523}}},
    {"wheels": [[120, 0.3, 150], [152, 0, 152], [122, 0.3, 160]]},
    [{"id": "first", "when": {"fight_started": {"after_ms": 2500}}, "spawn": [{"definition": "beetle", "count": 2, "at": "wheels"}]},
     {"id": "second", "when": {"tag_dead": {"tag": "clocks", "left": 1}}, "spawn": [{"definition": "beetle", "count": 2, "at": "wheels"}]}],
    [{"id": "clocks", "kind": "defeat", "text_id": battle("Break the three clocks"), "target": {"tag": "clocks"}, "primary": True},
     {"id": "boss", "kind": "defeat", "text_id": battle("Stop Overwind"), "target": {"actor": "boss"}, "primary": True}],
    [{"id": "shield", "when": {"fight_started": {"after_ms": 1500}}, "once": True, "do": [say("Break the clocks first! They protect him.", "notice_yellow")]},
     {"id": "open", "when": {"tag_dead": {"tag": "clocks"}}, "once": True, "do": [say("The clocks have stopped. Now get Overwind!", "notice_green")]}],
    {"definition": "overwind", "at": AT, "roam": 0}, 6, alone=25, prizes=14021)
door(20, "Overwind", "Overwind", 1681, AT, 1.6, ring, "sg_random_encounter_clearing", (6, [1]))

quest(6, "Overwind", nobody,
      "Overwind the robgoblin winds up all the clocks of Sanctuary. Break his clocks and stop him.",
      "A door with a voice? At the lake below the palace, <b>north of here</b>. A robgoblin called <b>Overwind</b> stands on the bank. He winds up every clock in town.<br><br>"
      "Go in a <b>fighting job</b>, and break his clocks first. My broom is with you.",
      [win(3530001, "Fight Overwind at the lake below the palace, north"),
       talk(nobody, "Tell Nobody that the clocks have stopped", [
           ("Listen! No ticking. I had forgotten how nice that is.", "Who told him to do it?"),
           ("A voice behind the clock. It paid him in seconds. He has four hundred, and he is very proud.", "What kind of voice?"),
           ("A polite one. One, two, three, thank you, next please. I know that voice.",
            [("From where?", [("From a long time ago. Never mind me. Nobody worries.", "Hm.")]),
             ("You look scared.", [("Me? No. Nobody is scared.", "Hm.")])])])],
      "It counts down. And when a count comes to the end, something always happens.<br><br>"
      "<b>Penny</b> is writing a letter to Darkthorne. Go and see her.", coins=25)

quest(7, "A Letter for the Quiet Castle", penny_up,
      "Carry Penny's letter to Corporal Mumble at Briarheart, the castle in Briarwood.",
      "I wrote to Darkthorne three times. No answer. Not even a rude one!<br><br>"
      "Please carry this letter to <b>Briarheart, her castle in Briarwood, far in the east</b>. Your map shows the way. "
      "Give it to <b>Corporal Mumble</b> near the warpstone there.",
      [talk(mumble, "Give the letter to Corporal Mumble in Briarheart", [
          ("Shhh! Password?",
           [("Nobody sent me.", [("(whispering) Nobody? Then it is urgent!", "It is!")]),
            ("I have a letter!", [("(whispering) Wrong. But it is a very nice letter.", "Thank you.")])]),
          ("(whispering) Keep your voice down. The whole castle whispers. Captain's orders.", "(whispering) Why?"),
          ("(whispering) Lady Darkthorne must not lose her place. She has not moved a foot for weeks!", "What is she doing?")])],
      "(whispering) She is counting.<br><br>Nobody told me why. I mean: no person told me. "
      "<b>Talk to me again</b>. But quietly!", coins=20)
