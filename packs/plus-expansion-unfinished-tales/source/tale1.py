"""Tale 1, The Exiles' Letter: Sanctuary, Wugachug and Briarwood. It carries on after "The Queen's Last Hope" (3000050),
"The Search for Snorg" (3950425) and "Fond Memories" (3950173).

What the original left open: the chugawugs of the royal guard were exiled for failing to protect the King and Queen
(46202, 70936, 385981). It was Geoffrey who poisoned them (3000049), and Chapter 1 ends without a word about the guards.
Snapdragon misses Snorg, Virtalot misses the guard, and Fizzi, her friend, still serves.

Ours (R): the order that sent the guards to the wrong door that night, who kept it, and the pardon. Many come to visit
and few move back: most have a home by now."""
from pack import *

tale(1)
QUEENS_LAST_HOPE, SEARCH_FOR_SNORG, FOND_MEMORIES = 3000050, 3950425, 3950173
SNAPDRAGON, FIZZI, VALERIAN = 9500000490, 9500000518, 9500000519
VIRTALOT, TUGABOOM, SNORG = 9500001004, 9500001001, 9000000470
BY_THE_TRUNK = [100.3, 32.26, -465.0]

for number, name, model, at, heading, hello in [
        (1, "Moggalug", 221, [-1296.0, -14.95, 335.0], 5.4, "I guarded the east gate for ten years. It has a new color. I don't like it. I'll come back next week and not like it again."),
        (2, "Pipperwug", 222, [-1295.0, -15.0, 338.5], 4.9, "I live by the sea now. I have a crab named Gary. But I'd forgotten how good the pancakes are here!"),
        (3, "Old Barrumbug", 338, [-1305.0, -14.8, 334.0], 0.8, "A little pixie saluted me this morning. I had to look at the fountain for a while.")]:
    person(number, name, model, at, heading, hello, gate={"after_completed": 5})

apron = item(90, "Pancake Breakfast Apron", "Snapdragon sewed one for every guest. There's a pocket for syrup. Don't ask why.", 34052)

quest(1, "A Letter with Syrup on It", SNAPDRAGON,
      "Guard Snapdragon's friend Snorg has written from exile. Find out why the chugawugs still can't come home.",
      "He wrote! Snorg wrote to me! There's syrup on it. <b>\"Weather good. Pancakes here bad. Is my locker still there?\"</b><br><br>"
      "It is. Nobody dared to open it. But it was Geoffrey who poisoned the King and Queen, not the guards! So why are they still exiled? Please ask <b>Quartermaster Fizzi</b> at the palace.",
      [talk(FIZZI, "Ask Quartermaster Fizzi at the palace", [
          ("Why are they still exiled? Because nobody has ended it. I've looked. There's a law for exiling people, and none for calling them back.", "Then somebody forgot!"),
          ("I keep thirty-one pairs of boots in the storeroom. Chugawug size. I polish them once a month. Nobody ever asked me why.",
           [("For when they come back.", [("Yes. You're the first one to guess. Please go to the Queen, before I start crying on the boots.", "I'm going!")]),
            ("Thirty-one?", [("Virtalot's are the ones with the flowers. Please go to the Queen, before I start crying on the boots.", "I'm going!")])])]),
       talk(VALERIAN, "Ask Queen Valerian to call them back", [
           ("The guards. Oh. I've thought about my parents, and my sister, and Geoffrey. I never once thought about the guards.", "They were blamed for it."),
           ("I signed that paper myself. Geoffrey put it in front of me, and I was so sad that I didn't read it.", "Can you undo it?"),
           ("I can. But the city believes that they were asleep that night. If I only say \"come home\", people will whisper behind them forever.", "So we need the truth."),
           ("Yes. What really happened that night? Fizzi knew them all. Please ask her who was on watch.", "I'll ask her.")]),
       talk(FIZZI, "Ask Quartermaster Fizzi who was on watch", [
           ("On watch, that night? Virtalot was. She was the best guard I ever knew. She never fell asleep, not even at concerts.", "Where is she now?")])],
      "She lives in Wugachug now. She laughs a lot there. She laughs a bit too loudly, if you ask me.<br><br><b>Talk to me again</b>, and I'll tell you the way.", follows=[QUEENS_LAST_HOPE, SEARCH_FOR_SNORG, FOND_MEMORIES], coins=5, stars=75)

quest(2, "The Wrong Door", FIZZI,
      "Virtalot stood guard on the night when the King and Queen were poisoned. Ask her what happened.",
      "<b>Virtalot</b> lives in <b>Wugachug</b>, <b>far to the north-west</b>. Look for the one who laughs loudest.<br><br>"
      "Ask her nicely. And tell her... No. I'll tell her that myself.",
      [talk(VIRTALOT, "Ask Virtalot in Wugachug", [
          ("That night? I've told everybody here that I don't remember it. I remember every minute.", "Were you asleep?"),
          ("Asleep? Never! We got an order. In writing. \"All guards to the pantry door. Somebody's stealing the jam.\"",
           [("So nobody was upstairs?", [("Nobody. Eleven guards, one pantry door, and not a single thief. We were so proud of ourselves.", "Who wrote the order?")]),
            ("Was there a jam thief?", [("No. We stood there all night. Eleven guards for eight jars of jam.", "Who wrote the order?")])]),
          ("Geoffrey. And in the morning he asked, in front of everybody: \"Where were the guards?\" We were too ashamed to say it. Jam!", "That was his plan!")]),
       talk(TUGABOOM, "Ask Tugaboom whether anybody else remembers", [
           ("Everybody here remembers. We just don't talk about it. Smiles all around, that's the rule in Wugachug.", "Why not?"),
           ("If you talk about it, somebody gets homesick. Then everybody does. And then nobody dances.",
            [("Homesick isn't bad.", [("No? Huh. I've had it for years. I thought it was my stomach.", "Is there any proof?")]),
             ("I need proof.", [("Proof! Virtalot never throws anything away. Ask her about the trunk.", "The trunk?")])])]),
       talk(VIRTALOT, "Ask Virtalot about the trunk", [
           ("(She stops laughing.) Who told you about the trunk? It was Tugaboom. It's always Tugaboom.", "What's in it?")])],
      "The order. I kept it. All these years, at the very bottom, under my old uniform.<br><br>"
      "I've never shown it to anybody. <b>Talk to me again</b>, and I'll get it out.", coins=10, stars=75)

attacks["tales_ink"] = {
    "kind": "burst", "at": "target", "range": 18, "radius": 3, "hit": 1.2, "windup_ms": 400, "land_effect": 15194,
    "note": "(R) The Unfinished Tales: the clerk's inkwell lands where the player stood. Timing and size chosen by us; the effect is the client's."}
clerk = {
    "definition_id": foe(20), "name": "Geoffrey's Clerk", "name_id": label("Geoffrey's Clerk"), "model_id": 877, "rank": "boss", "boss": True, "max_health": 22000,
    "behaviour": {"notice": 60, "chase_limit": 90, "move_speed": 4.5, "stance": {"move": "chase", "attack": "melee"}, "rules": [
        {"id": "hello", "when": {"spawned": {"after_ms": 900}}, "once": True, "do": [say("This paper is overdue! I have to file it. In the sea!")]},
        {"id": "ink", "when": {"every": {"ms": 11000, "first_ms": 7000}}, "if": [{"target_within": 18}], "do": [
            {"telegraph": {**say("He's throwing his inkwell! Move!", "red"), "ms": 2000, "attack": "tales_ink"}}]},
        {"id": "help", "when": {"health_below": {"pct": 50}}, "once": True, "do": [say("Assistants! Overtime!"), {"signal": {"name": "help"}}]}]}}
assistant = {"definition_id": foe(21), "name": "Clerk's Assistant", "name_id": label("Clerk's Assistant"), "model_id": 199, "rank": "minion",
             "behaviour": {"notice": 40, "chase_limit": 90, "move_speed": 5.0, "stance": {"move": "chase", "attack": "melee"}}}
BEACH = "ss_random_encounter_01"
paper = fight(
    1, "Overdue Paperwork", "Geoffrey's Clerk has run off to the beach with the old order. When he throws his inkwell, move away!", 39979,
    {"zone": 1248, "arena": BEACH, "arrive": [139.16, 0.29, 143.9], "exit_door": [141.35, 1.6, 152.88]},
    {"clerk": clerk, "assistant": assistant},
    {"boss": {"definition": "clerk", "at": [121.11, -0.71, 177.05], "heading": 2.6, "boss": True}},
    {"path": [[142.0, -0.6, 169.6], [140.0, -0.9, 178.3]]},
    [{"id": "first", "when": {"fight_started": {"after_ms": 2500}}, "spawn": [{"definition": "assistant", "count": 2, "at": "path"}]},
     {"id": "more", "when": {"signal": {"name": "help"}}, "spawn": [{"definition": "assistant", "count": 2, "at": "path"}]}],
    [{"id": "boss", "kind": "defeat", "text_id": battle("Get the old order back from the Clerk"), "target": {"actor": "boss"}, "primary": True}],
    [{"id": "over", "when": {"objective_done": {"id": "boss"}}, "once": True, "do": [say("You have the old order!", "notice_green")]}],
    {"definition": "clerk", "at": BY_THE_TRUNK, "roam": 0}, 3, level=5, difficulty=3, alone=22, prizes=14104)
door(20, "Overdue Paperwork", "Geoffrey's Clerk", 877, BY_THE_TRUNK, 1.571, paper, BEACH, (3, [2]))

quest(3, "Overdue Paperwork", VIRTALOT,
      "Virtalot kept the order that sent the guards to the wrong door. Somebody else wants it, too.",
      "Here's my trunk. Uniform, helmet, one dancing shoe, and... The order's gone! It was here this morning!<br><br>"
      "Somebody in a stiff collar asked for the way to my hut. He said that he was here about \"overdue paperwork\". Quick, ask <b>Tugaboom</b> whether he saw him!",
      [talk(TUGABOOM, "Ask Tugaboom about the man with the stiff collar", [
          ("Stiff collar? Smelled of ink? He's right behind Virtalot's back! He's been standing there and counting pages.", "Who is he?"),
          ("He said that he used to work for Geoffrey, and that every paper with that name on it has to go into the sea.", "Not this one!")]),
       win(3530101, "Stop Geoffrey's Clerk beside Virtalot"),
       talk(VIRTALOT, "Bring Virtalot the order", [
           ("You got it! It's a bit wet. But you can still read it: \"All guards to the pantry door. Signed, Geoffrey.\"", "That's the proof!"),
           ("So many years, and it's only one line long.",
            [("It wasn't your fault.", [("I know. I always knew. It's different when somebody else says it.", "The Queen should see it.")]),
             ("Keep it safe!", [("No. I've kept it long enough. Now somebody else should read it.", "The Queen should see it.")])])])],
      "Yes. She should. Give me a minute, I want to put it in an envelope. A nice one.<br><br><b>Talk to me again.</b>", coins=25, stars=100)

quest(4, "Read It Out Loud", VIRTALOT,
      "Take the old order to Queen Valerian, so that the whole city learns what happened that night.",
      "Here. I've drawn a flower on the envelope, so that she isn't scared of it.<br><br>"
      "Please give it to <b>Queen Valerian</b>, <b>far to the south-east</b>. And could you say hello to <b>Fizzi</b> for me?",
      [talk(VALERIAN, "Give Queen Valerian the old order", [
          ("\"To the pantry door.\" I remember that jam. I asked for some that morning, and nobody could look at me.", "They were too ashamed."),
          ("They were ashamed? THEY were? I'm going to read this out loud. From the balcony. And then I'll write a letter.",
           [("What will it say?", [("\"You did your duty. We didn't do ours. The gate is open.\" Is that too short?", "It's perfect.")]),
            ("Will you say sorry?", [("In the first line. And in the last one. In the middle, I'll ask how they are.", "It's perfect.")])])]),
       talk(FIZZI, "Say hello to Quartermaster Fizzi from Virtalot", [
           ("She said hello? Virtalot? What does she look like? Does she still have only one dancing shoe?", "She does!"),
           ("I have the other one! Don't tell anybody that I'm crying. It's the boot polish. All thirty-one pairs!", "I won't tell.")])],
      "I heard the Queen reading it out on the balcony. The whole square was quiet. And then somebody shouted: \"We want our guards back!\" I think it was me.<br><br>"
      "<b>Talk to me again.</b> The letter's ready.", coins=10, stars=100)

quest(5, "The Exiles' Letter", FIZZI,
      "Carry the Queen's letter to Snorg in Briarwood, and find out whether the chugawugs want to come home.",
      "A postman has taken the letter to Wugachug. But the one for the soldiers in <b>Briarwood</b> has to be carried by somebody they know. That's you!<br><br>"
      "<b>Snorg</b> will read it to the others. It's a long way to the <b>east</b>. Then tell Snapdragon what he said.",
      [talk(SNORG, "Take the Queen's letter to Snorg in Briarwood", [
          ("From the palace? Is it about my locker? (He reads it. He sits down.) It isn't about my locker.", "Read it out loud."),
          ("\"You did your duty. We didn't do ours. The gate is open.\" The others have stopped chopping wood. I've never heard them stop.", "Will you come home?"),
          ("That's a funny word. I was homesick for years. And while I was, I built a hut. And a stove. And I got a bad pancake recipe.",
           [("So you're staying?", [("I think I live here. But a gate that's open is something else than a gate that's shut. Even if you don't move.", "What do I tell her?")]),
            ("You can have two homes.", [("Two? Huh! Then I'd need a second stove. I like that.", "What do I tell her?")])]),
          ("Tell Snapdragon that I'm coming for breakfast. And that I'm bringing everybody.", "Everybody?")]),
       talk(SNAPDRAGON, "Tell Guard Snapdragon in Sanctuary", [
           ("For breakfast? EVERYBODY? How many is everybody? I have one pan!", "You'll need more pans."),
           ("But they're not moving back?",
            [("Some will. Most won't.", [("That's all right. That's fine. I didn't want his bed back. I wanted him to be able to knock.", "He'll knock.")]),
             ("They have homes now.", [("Good ones? With stoves? Then I'm glad. I only wanted him to be able to knock.", "He'll knock.")])])]),
       emote(145, [-1294.0, -14.9, 331.0], "Welcome the first guests: type /cheer"),
       talk(SNAPDRAGON, "Talk to Guard Snapdragon", [
           ("Did you hear that? They cheered back! And Moggalug says that he doesn't like the new color of the gate. He's been gone for years, and he complains!", "He feels at home."),
           ("I opened Snorg's locker. There was a pancake in it. It's very old now. We're going to frame it.", "Good idea!")])],
      "Here, this is for you. I sewed one for every guest. The pocket's for syrup.<br><br>"
      "The gate's open. That's all it ever needed. Now sit down and eat!<br><br><b>The End.</b>", coins=30, stars=175, things=[(apron, 1)])
