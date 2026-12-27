"""Tale 5, Wake Up, Dorn: Sunstone Valley and Shrouded Glade. It carries on after "Saving a Friend" (3958684) and
"Feel Better Flowers" (3954876).

What the original left open: Dorn lies in a coma in the house. Merk's spell keeps him alive (440197), and Merk goes on
looking for stronger magic (438898). Golmie's own machine blew up (440193). Arch Druid Camellia is fading, Ceard hides it
with potions, and the druids need somebody new (385480, 385489, 385492). Lavender was the first choice and was chased
away; Daphne looks after her things (385554) and Suni Sorrowsmile was her friend (390855). Gus gave his life in the Glade
(438742), and his statue stands beside Camellia. Who comes after her stays open here."""
from pack import *

tale(5)
SAVING_A_FRIEND, FEEL_BETTER_FLOWERS = 3958684, 3954876
MERK, GOLMIE, CAMELLIA, CEARD = 9500000690, 9500000821, 9500000650, 9500000658
DAPHNE, EDVARD, PERCI, SUNI = 9500000666, 9500000674, 9500000708, 9500000715
STATUE = [100.6, 69.2, 1235.1]  # the client's own gl_gus_statue_01.adr
BEDSIDE, BEFORE_THE_HOUSE = [476, 65.3, 1748], [472, 65.3, 1749]  # between Golmie and Tommy, on open ground

pickup("part", "Shiny Motorcycle Part", 1628, 60, [
    [470, 66.6, 1762], [455, 65.47, 1755], [440, 66.7, 1735], [488, 69.35, 1795], [462, 69.5, 1800], [500, 70.0, 1790]], scale=0.6)

dorn = person(1, "Dorn Geargrinder", 1640, BEDSIDE, -1.136, "That idle's still too high.", gate={"quest": 5, "objectives": [2, 3, 4]})
person(2, "Dorn Geargrinder", 1640, BEDSIDE, -1.136, "That idle's still too high.", gate={"after_completed": 5})

goggles = item(90, "Gus's Goggles", "Gus Geargrinder never rode without them. There's still a little Sunstone sand in the strap.", 79346)

quest(1, "Something I Found", MERK,
      "Headmaster Merk knows why Dorn won't wake up. See how Dorn is, and then ask Arch Druid Camellia for help.",
      "I said I'd let you know if I found something. I did, and I don't like it.<br><br>"
      "It isn't the explosion that keeps Dorn asleep anymore. <b>It's my own spell.</b> I told it to hold on to him, and it won't let go.<br><br>"
      "Please ask <b>Golmie</b> how he is. Golmie hasn't left that door for days. Then come back to me.",
      [talk(GOLMIE, "Ask Golmie how Dorn is", [
          ("Shh! He's sleeping. I know that's the whole problem. I still can't bring myself to be loud.", "How is he?"),
          ("He mumbles. \"Hurry up, hurry up.\" And his feet move, like he's running. I read to him. We're on page 200 of the chopper manual.",
           [("Does he like it?", [("It's the part about carburetors. He used to cry at that part. For joy!", "Hang in there, Golmie.")]),
            ("You should rest.", [("It was my machine that blew up. I can sit on a crate for him.", "Hang in there, Golmie.")])])]),
       talk(MERK, "Tell Headmaster Merk what Golmie said", [
           ("He's running? Then he's dreaming, and my spell has locked him in with the dream. That's clumsy work, and it's mine.", "Can you undo it?"),
           ("What a druid ties, only the Arch Druid can untie. Camellia could do it with one hand. At least, she could last year.", "And now?"),
           ("Something's wrong with her, and nobody will tell me what. I only run the school. Please ask her yourself.", "On my way!")]),
       talk(CAMELLIA, "Ask Camellia in Shrouded Glade, south-west", [
           ("Gus's brother? Of course I'll help! After everything Gus did for us. I'll try it right from here. Give me your hand.", "(Give her your hand.)"),
           ("(Her staff glows. Then it goes dark, and she has to hold on to Gus's statue.) Oh. That was supposed to work.",
            [("Are you all right?", [("I'm perfectly fine. I'm the Arch Druid. We're always fine.", "Are you sure?")]),
             ("You should sit down.", [("An Arch Druid doesn't sit down. Somebody might see it.", "Nobody's looking.")])])])],
      "I'll try again tomorrow. Or the day after.<br><br>Please don't tell anybody about this. And <b>talk to me again</b> before you go. "
      "There's something you could bring me.", follows=[SAVING_A_FRIEND, FEEL_BETTER_FLOWERS], coins=10, stars=100)

quest(2, "Perfectly Fine", CAMELLIA,
      "Camellia has no strength left, and she hides it. Find out what Ceard and Daphne know about it.",
      "I just need a little rest. And a potion. <b>Ceard Bauchlog</b> gets them for me, and he never asks questions.<br><br>"
      "He's <b>south of here</b>. Could you ask him for one more?",
      [talk(CEARD, "Ask Ceard Bauchlog for a potion, south of Camellia", [
          ("One more? There aren't any more. Perci has sold me everything he had, and Daphne gave me her last one.", "What's wrong with her?"),
          ("The Glade lives on the Arch Druid's strength. Since the invasion, it takes more than she has. She's fading, and I've kept it a secret.",
           [("Why a secret?", [("Druids aren't supposed to panic. We're very good at it, though.", "Can't somebody help?")]),
            ("That was wrong.", [("Yes. I know that now. I knew it then, too.", "Can't somebody help?")])]),
          ("Lavender was our first choice for this job. She had ideas about it, and nobody listened. Daphne looks after her things.", "I'll ask Daphne.")]),
       talk(DAPHNE, "Ask Daphne about Lavender's ideas", [
           ("You want to know about Lavender? Good. Nobody ever asks. They only whisper.", "What were her ideas?"),
           ("She kept a notebook under her pillow. The thieves never found it, but I did. Look at page 30. She drew a tree.",
            [("What does it say?", [("\"A tree doesn't stand on one root. Why should a forest?\" She was twelve when she wrote that.", "That's clever!")]),
             ("It's all roots!", [("Exactly. And next to it she wrote: \"Why does only ONE of us have to hold up the forest?\"", "That's clever!")])]),
           ("I promised to look after her things. I never promised to hide them. Show it to Camellia. She'll say that she's fine.", "I won't believe her.")]),
       talk(CAMELLIA, "Bring Camellia the notebook", [
           ("That isn't a potion. That's Lavender's handwriting! I'd know those crooked letters anywhere.", "Read page 30."),
           ("(She reads it twice.) A little from everybody, instead of everything from one. It's so simple that I'm embarrassed.", "Will it work?"),
           ("It might. But then I'd have to tell them. All of them. That their Arch Druid can't do it alone.",
            [("They'll understand.", [("You really think so? Then you're braver than I am.", "Let's do it together.")]),
             ("Dorn needs you.", [("Yes. He can't stop running, and I can't stop hiding. We'd make a fine pair.", "Let's do it together.")])])])],
      "All right. No more secrets. My knees are shaking, but they've been doing that for months.<br><br><b>Talk to me again</b>, before I change my mind.",
      coins=15, stars=125)

quest(3, "A Little from Everybody", CAMELLIA,
      "Tell the druids the truth about Camellia, and ask three of them to lend her a little of their strength.",
      "This is <b>Edvard's flower</b>, the one you carried up here for me. Everything else wilts when I'm weak. This doesn't. I think it can carry strength, too.<br><br>"
      "Ask <b>Edvard</b>, <b>Perci</b> and <b>Suni Sorrowsmile</b> for a little of theirs. And tell them why. The whole truth, please.",
      [talk(EDVARD, "Tell Edvard Leafsnipper the truth", [
          ("My flower! Did she like it? She's weak, isn't she? I said too much the last time.", "You said just enough."),
          ("So she stood up there all alone, just so that we wouldn't worry? I'd have brought her ten flowers!", "Can you lend a little?"),
          ("A little? Take a lot! (One petal opens and starts to glow.) Huh. I don't even feel tired.", "Thank you, Edvard!")]),
       talk(PERCI, "Tell Perci Perriweather the truth", [
           ("If it's about the potion, I'm still sold out. Ceard bought every bottle, and he thinks I don't know why.", "It's for Camellia."),
           ("Of course it is! I notice it when a customer buys that many potions and only looks at his shoes.",
            [("Why didn't you say so?", [("Nobody asked me. That's the trouble here. Everybody knows, and nobody asks.", "I'm asking you now.")]),
             ("What does it cost?", [("For her? Put that purse away before I'm insulted!", "Thank you, Perci!")])]),
           ("Here you go. (The second petal opens.) No charge. Let's keep that a secret from my other customers.", "No more secrets!")]),
       talk(SUNI, "Tell Suni Sorrowsmile the truth", [
           ("Is that Lavender's notebook? She drew a mustache on our teacher in there. I was in her class, you know.", "It was her idea."),
           ("People say terrible things about her. But she's the only one who ever asked who takes care of the Arch Druid.", "She'd want to help."),
           ("Then I'll give two shares, one for me and one for her. (The flower is so bright now that you have to squint.)", "That's beautiful!")]),
       emote(142, STATUE, "Thank Gus at his statue beside Camellia: type /thanks"),
       talk(CAMELLIA, "Bring Camellia the glowing flower", [
           ("You told them! Somebody cheered so loudly that I heard it up here. Was that Edvard?", "It was Edvard."),
           ("I never once asked them for anything. And they were just waiting for me to ask!", "How do you feel?"),
           ("Light. As if somebody had taken a piano off my back. Lots of somebodies. Look at them all!", "Look at the flower!")])],
      "That isn't my strength in there. It's everybody's. It can open any knot that a druid ever tied, even Merk's.<br><br>"
      "But an open door isn't enough. Dorn has to want to come out. <b>Talk to me again.</b> I have an idea.", coins=20, stars=150)

quest(4, "Louder!", CAMELLIA,
      "Dorn has to want to wake up. Help Golmie put Dorn's motorcycle back together so Dorn can hear it in his dream.",
      "People who run in a dream are looking for something. So call him with something that he loves even more.<br><br>"
      "I'm told that it's very loud and that it drips oil. Go back to <b>Golmie in Sunstone Valley</b>, <b>north-east of here</b>. And take the flower with you!",
      [talk(GOLMIE, "Talk to Golmie in Sunstone Valley", [
          ("His bike! Of course! I've been whispering for days, and Dorn has never listened to a whisper in his life.", "Does it still run?"),
          ("It did. Then the gang took it apart, to polish it for him. Now the parts lie all over the camp. They're very shiny.", "I'll find them!")]),
       collect("part", 5, "Pick up shiny motorcycle parts around the camp"),
       talk(GOLMIE, "Bring Golmie the parts", [
           ("That's all of it! And one bolt left over. There's always one bolt left over. Don't tell Dorn.", "Start it up!"),
           ("(The engine coughs, spits and roars. Every window in the camp rattles.) THERE SHE IS!", "WHAT?"),
           ("I SAID, THERE SHE... wait. He's mumbling again, and it isn't \"hurry up\" this time. Tell Merk, quick!", "Right away!")]),
       talk(MERK, "Tell Headmaster Merk", [
           ("I heard it. I think they heard it in Snowhill. And I heard him say a name, too. He said \"Gus\".", "He's looking for Gus?"),
           ("He's back in the Glade, in the battle where we lost his brother. He runs and runs, and every time he comes too late.", "That's terrible!"),
           ("And then it starts all over again. A dream like that doesn't stop by itself. Something in there won't let it.", "The Gloam?")])],
      "Only a memory of it. But it's been locked in with him all this time, and it bites.<br><br>"
      "I'll put the flower down in front of the house. <b>Talk to me again</b> when you're ready to go in there.", coins=20, stars=150)

BOSS, GUS, DORN = {"on": "actor:boss"}, {"on": "actor:gus"}, {"on": "actor:dorn"}
attacks["tales_crack"] = {
    "kind": "burst", "at": "self", "radius": 6, "hit": 1.6, "windup_ms": 500, "animation": 1133, "effect": 5622, "land_effect": 15626,
    "note": "(R) The Unfinished Tales: the dream cracks around the General. Timing and size chosen by us; the animation and the "
            "effects are the client's, as geoffrey_dark_burst has them."}
general = {
    "definition_id": foe(20), "name": "Nightmare Drahk", "name_id": label("Nightmare Drahk"), "model_id": 3956, "rank": "dungeon_boss", "boss": True,
    "max_health": 60000, "tags": ["general"], "behaviour": {"notice": 60, "chase_limit": 90, "move_speed": 4.5, "stance": {"move": "chase", "attack": "melee"}, "rules": [
        {"id": "crack", "when": {"every": {"ms": 12000, "first_ms": 9000}}, "if": [{"target_within": 9}], "do": [
            {"telegraph": {**say("The dream is cracking! Step back from him!", "notice_red"), "ms": 2000, "attack": "tales_crack"}}]},
        {"id": "again", "when": {"health_below": {"pct": 66}}, "once": True, "do": [say("Again. From the beginning."), {"signal": {"name": "again"}}]},
        {"id": "once_more", "when": {"health_below": {"pct": 33}}, "once": True, "do": [say("Again. And again. And again."), {"signal": {"name": "once_more"}}]}]}}
memory = {"definition_id": foe(21), "name": "Bad Memory", "name_id": label("Bad Memory"), "model_id": 177, "rank": "minion", "tags": ["memories"],
          "behaviour": {"notice": 40, "chase_limit": 90, "move_speed": 5.2, "stance": {"move": "chase", "attack": "melee"}}}
brother = {"definition_id": foe(22), "name": "Gus Geargrinder", "name_id": label("Gus Geargrinder"), "model_id": 1639, "rank": "object", "side": "ally",
           "nameplate": "normal", "interact": {"goal": "goodbye", "cursor": 5, "single_use": True}}
dreamer = {"definition_id": foe(23), "name": "Dorn Geargrinder", "name_id": label("Dorn Geargrinder"), "model_id": 1640, "rank": "object", "side": "ally",
           "nameplate": "normal"}
SCENE = "gl_gloam_invasion"
AGAIN = ("again", "once_more")
dream = fight(
    1, "The Dream That Won't End", "Dorn's dream starts over again and again. As long as a Bad Memory is there, nothing can hurt the General. "
    "Defeat the Bad Memories first!", 39979,
    {"zone": 1290, "arena": SCENE, "arrive": [618, 69.25, 481], "exit_door": [624, 69.05, 484], "heading": [-0.53, 0, -0.85]},
    {"general": general, "memory": memory, "gus": brother, "dorn": dreamer},
    {"boss": {"definition": "general", "at": [606, 69.05, 462], "heading": 0.56, "boss": True,
              "protection": {"tag": "memories", "damage_percent": 0, "effect": 15523}},
     "gus": {"definition": "gus", "at": [612, 69.05, 454], "heading": 0.3, "guarded_by": "general", "guarded_text_id": battle("Not yet! Get rid of him first!")},
     "dorn": {"definition": "dorn", "at": [612, 69.05, 486], "heading": 3.142}},
    {"dark": [[598, 69.05, 458], [596, 69.05, 470], [622, 69.05, 458]]},
    [{"id": "first", "when": {"fight_started": {"after_ms": 2500}}, "spawn": [{"definition": "memory", "count": 2, "at": "dark"}]},
     *({"id": name, "when": {"signal": {"name": name}}, "spawn": [{"definition": "memory", "count": 3, "at": "dark"}]} for name in AGAIN)],
    [{"id": "boss", "kind": "defeat", "text_id": battle("Defeat Nightmare Drahk"), "target": {"actor": "boss"}, "primary": True},
     {"id": "goodbye", "kind": "collect", "text_id": battle("Click Gus so the brothers can talk"),
      "target": {"pickup": "goodbye", "actor": "gus"}, "count": 1, "primary": True}],
    [{"id": "running", "when": {"fight_started": {"after_ms": 3500}}, "once": True, "do": [{**DORN, **say("I'm almost there! Hold on, Gus! Hold on!")}]},
     {"id": "over_again", "when": {"signal": {"name": "again"}}, "do": (over := [
         say("It starts over! Defeat the Bad Memories!", "notice_yellow"), {**DORN, **say("Not again! I'm always too late!"), "wait_ms": 2500}])},
     {"id": "over_once_more", "when": {"signal": {"name": "once_more"}}, "do": over},
     {"id": "enough", "when": {"objective_done": {"id": "boss"}}, "once": True, "do": [
         {**GUS, **say("Quit running, you big lug. I'm right here.")}, {**say("It's quiet now. Click Gus!", "notice_green"), "wait_ms": 1500}]},
     {"id": "goodbye", "when": {"talked": {"tag": "actor:gus"}}, "once": True, "do": [
         {**DORN, **say("I should've been faster, Gus.")},
         {**GUS, **say("I'd have done it anyway. Every time."), "wait_ms": 3500},
         {**GUS, **say("Now wake up. The gang needs you. And fix that idle!"), "wait_ms": 3500},
         {"credit": {"id": "goodbye"}, "wait_ms": 3500}]}],
    {"definition": "dorn", "at": BEFORE_THE_HOUSE, "roam": 0}, 5, level=14, difficulty=5, alone=60, prizes=14104)
door(20, "Wake Up, Dorn", "Camellia's Flower", 670, BEFORE_THE_HOUSE, 0.0, dream, SCENE, (5, [1]), scale=1.5)

quest(5, "Wake Up, Dorn", MERK,
      "Walk into Dorn's dream, put an end to it, and let the brothers say goodbye.",
      "The flower is <b>in front of the house, near Golmie</b>. Touch it, and you'll walk straight into his dream. Go in a <b>fighting job</b>, and bring your best weapon.<br><br>"
      "And listen. You can't change how that battle ended. Nobody can. But this time, Dorn won't be alone in there.",
      [win(3530501, "Touch the flower in front of the house and end the dream"),
       talk(dorn, "Talk to Dorn", [
           ("Who started my bike? That idle's way too high. I could hear it all the way from... Huh. Where was I?", "With Gus."),
           ("Yeah. With Gus. I was always too late. And then somebody stopped the whole mess, and I just got to talk to him.", "What did he say?"),
           ("That he'd do it again. And that I should quit running.",
            [("He's proud of you.", [("He told me to fix my idle. That's how a Geargrinder says it.", "Welcome back, Dorn!")]),
             ("Are you all right?", [("No. But I'm awake. You can't fix anything while you're asleep.", "Welcome back, Dorn!")])])]),
       talk(GOLMIE, "Talk to Golmie", [
           ("He yelled at me! He yelled at me about the idle! This is the best day of my life!", "Did he find the bolt?"),
           ("In four seconds. (He wipes his eyes with an oily rag.) Don't look at me like that. It's the sand.", "There's a lot of sand.")]),
       talk(dorn, "Talk to Dorn once more", [
           ("Golmie told me everything. A whole forest helped me, and they don't even like engines!", "They like you."),
           ("I'm riding over to say thank you. And then I'll sit with Gus's statue for a while. Just sit. No running.", "Say hi to Camellia!")])],
      "Here, take these. They were his, and he never rode without them. He'd want them on somebody who shows up.<br><br>"
      "If you ever hear an engine behind you, don't worry. It's only us, saying hi.<br><br><b>The End.</b>",
      coins=30, stars=225, things=[(goggles, 1)])
