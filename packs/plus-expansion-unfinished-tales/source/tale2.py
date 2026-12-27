"""Tale 2, Me Not Know Why: the Forest Troll Village and Lakeshore. It carries on after "Hungry Wolves" (3955186) and
"Flower BAD" (3953153).

What the original left open: Queen Verda gives the village no food anymore, takes the pigs (20984, 24956) and kidnaps
pixies, "her pretty collection of living trophies", and "maybe if someone gives her a stamp or two, she'll decide to
collect those instead" (24254). She sits in the fort and never comes out (20996). Nobody ever asks her why.

Ours (R): the stamps, and the answer. She stays a mean Queen in her fort for everybody who goes there, as in the
original; the village only finds a basket at the door now and then, and nobody is supposed to talk about it. The
trolls speak as they do in the original's texts."""
from pack import *

tale(2)
HUNGRY_WOLVES, FLOWER_BAD = 3955186, 3953153
LAGGOSH, VOGGUN, TROGGERS, HOGOSH, BLUEROSE = 9500003821, 9500000958, 9500000954, 9500000909, 9000000027
IN_THE_VILLAGE = [-440, 0.4, 1290]

pickup("stamp", "Letter with a Stamp", 585, 60, [
    [-540, 1.2, 1300], [-520, 0.3, 1290], [-530, 0.4, 1320], [-560, 0.4, 1310], [-460, 0.8, 1290], [-470, -0.1, 1320]])

shirt = item(90, "Laggosh's Wolf Shirt", "Laggosh made it from an old blanket. It smells of wolf. The wolves think that this is a compliment.", 56412)

quest(1, "Nobody Asked", LAGGOSH,
      "Queen Verda gives the village no food anymore. Everybody complains about it, but nobody knows why. Ask around.",
      "Wolves eat fish now. Wolves happy. But tomorrow, wolves hungry again! And day after tomorrow! Dat's how it is with wolves.<br><br>"
      "Queen always give food before. Den one day, no food. <b>Me not know why.</b> You ask Troggers. Him know all about food. Him have pigs. Him HAD pigs.",
      [talk(TROGGERS, "Ask Troggers why, west of Laggosh", [
          ("Queen take pigs. One pig, two pigs, all pigs! Why? Because she Queen. Dat's why.", "Did you ask her?"),
          ("Ask? Ask QUEEN? (He laughs. Then he stops laughing.) Huh. No. Nobody do dat.",
           [("Why not?", [("Because she big. And loud. And has big stick. You ask Voggun, him talk to spirits. Spirits not have stick.", "I'll ask Voggun.")]),
            ("What happens to the pigs?", [("Me think she eat dem. But Queen not get fatter. Dat strange. You ask Voggun, him know strange things.", "I'll ask Voggun.")])])]),
       talk(VOGGUN, "Ask Voggun, south of Laggosh", [
           ("Voggun remember Queen when she so small. Little Verda. Always carry a spoon, just in case.", "In case of what?"),
           ("In case of food! Dat was the Long Winter. No fish. No pigs. One turnip for whole village, and little Verda got the end piece.",
            [("That's sad.", [("Yes. She look at dat end piece all day. Den she say: \"When me big, me never have no food again.\"", "And now she's big.")]),
             ("Just the end piece?", [("And she share it with her brudder! Den she say: \"When me big, me never have no food again.\"", "And now she's big.")])]),
           ("Now she big. Whole cellar full, up in fort. And she still afraid. Fear not go away when belly is full. Fear not live in belly.", "Does Laggosh know that?")]),
       talk(LAGGOSH, "Tell Laggosh", [
           ("Queen AFRAID? Queen not afraid of anything! Queen once shout at thunder, and thunder go away!", "She's afraid of winter.")])],
      "Huh. Laggosh afraid of winter, too. Everybody is.<br><br>"
      "But why she take pixies, den? Nobody eat pixies! <b>Talk to me again.</b> Me know somebody who was up dere.", follows=[HUNGRY_WOLVES, FLOWER_BAD], coins=5, stars=75)

quest(2, "Two Days on a Shelf", LAGGOSH,
      "Queen Verda once kidnapped Bluerose of Lakeshore. Find out what the Queen wants with pixies.",
      "Fish lady with the shiny metal! <b>Bluerose, in Lakeshore, south-west of here.</b> Queen took her once. Den Queen gave her back.<br><br>"
      "Nobody ever give back a pig. So pixies are not food. So what are dey? You ask. Me stay with wolves.",
      [talk(BLUEROSE, "Ask Bluerose in Lakeshore", [
          ("Oh, that! Two days on a shelf. Between a blue teapot and a gnome. I had a little pillow, and a sign: \"PRETTY. NOT TOUCH.\"", "Were you scared?"),
          ("For the first hour. Then she came and just looked at me. And she asked what it's like when people wave at you.",
           [("What did you say?", [("I said that it's nice. She said: \"Nobody wave at troll.\" And then she dusted the teapot for a very long time.", "She's lonely!")]),
            ("Nobody waves at her?", [("She lives in a fort with spikes on it. I told her so. She said that the spikes were there first.", "She's lonely!")])]),
          ("She collects pretty things because nobody pretty comes to visit. But people belong on a street, not on a shelf. I told her that, too.", "Did she listen?"),
          ("She let me go, didn't she? She only needs something else to collect. Something that doesn't mind the shelf. Stamps! They like it there.", "Stamps?")]),
       collect("stamp", 5, "Pick up lost letters with stamps in the troll village"),
       talk(LAGGOSH, "Show Laggosh the stamps", [
           ("Delivery troll drop dese! Him drop everything. Ooh, look. Dis one has a boat on it. Dis one has a tiny Queen!", "That's Queen Valerian."),
           ("Tiny Queen on a letter goes everywhere. And everybody is happy when she comes. Verda will like dat one.",
            [("Let's make an album.", [("Laggosh has old blanket. Laggosh has glue. Laggosh has glue on wolf now. Wait.", "Take your time.")]),
             ("How do we give it to her?", [("First we make book. Laggosh has glue. Laggosh has glue on wolf now. Wait.", "Take your time.")])])])],
      "Dere! Stamp book. Only little bit of wolf in it.<br><br>And we leave most pages empty. Den she wants more. <b>Talk to me again.</b> Somebody must carry it up to her.",
      coins=10, stars=75)

quest(3, "A Book for the Queen", LAGGOSH,
      "Somebody has to take the stamp book to Queen Verda. Hogosh is the only one in the village who goes up to the fort.",
      "<b>Hogosh</b> goes up to fort every week with toll money. Him strong. Him not afraid of anything. You give him the book!<br><br>"
      "And we write something in it. Laggosh not good at writing. You write: <b>\"Dear Queen. Why?\"</b>",
      [talk(HOGOSH, "Ask Hogosh to take the book to the Queen, north", [
          ("What dat? Book? Hogosh carry money. Hogosh carry rocks. Hogosh not carry BOOK.", "It's for the Queen."),
          ("(He opens it. He looks at the boat for a long time.) Who write dis? \"Why?\" Nobody ask Queen why! You want Hogosh to be stew?",
           [("Are you afraid?", [("Hogosh not afraid! Hogosh is only... careful. In the knees.", "You can do it!")]),
            ("Just leave it at the door.", [("Put down, knock, run. Hogosh is good at two of dose. Which two is a secret.", "You can do it!")])]),
          ("Hogosh go NOW. Before knees change mind. (He stomps off. After a while, he comes running back.) QUEEN READ IT! QUEEN COME DOWN!", "She's coming here?")]),
       talk(VOGGUN, "Ask Voggun what that means, south", [
           ("Queen come out of fort? Out of FORT? She not do dat since fort was built! Spirits all awake now. Spirits bring snacks.", "Is she angry?"),
           ("You know how trolls talk about hard things? First we bonk. Den we talk. If no bonk, nobody believes it is important.",
            [("Can't we just talk?", [("Voggun tried dat once. Two days later, dey still ask when the bonk comes.", "Then I'll be ready.")]),
             ("I can do bonk.", [("Good! But watch her feet. When Queen jumps, you go away from where Queen lands. Voggun learned dat with his toe.", "I'll be ready.")])])]),
       talk(LAGGOSH, "Tell Laggosh to get ready", [
           ("Laggosh hear it! Whole ground shakes. Wolves are under the bed. All of dem. Laggosh wants to be under the bed, too.", "Stay with me.")])],
      "All right. Laggosh stays. Laggosh is the one who wanted to know.<br><br>"
      "But you stand in front. <b>Talk to me again</b> when you are ready for bonk.", coins=10, stars=75)

LISTENER = {"on": "actor:listener"}
verda = {
    "definition_id": foe(20), "name": "Queen Verda", "name_id": label("Queen Verda"), "model_id": 408, "rank": "boss", "boss": True, "max_health": 22000,
    "tags": ["queen_stands"],
    "behaviour": {"notice": 60, "chase_limit": 90, "move_speed": 4.0, "stance": {"move": "chase", "attack": "melee"}, "rules": [
        {"id": "hello", "when": {"spawned": {"after_ms": 900}}, "once": True, "do": [say("WHO WRITE \"WHY\" IN QUEEN'S BOOK?")]},
        {"id": "jump", "when": {"every": {"ms": 12000, "first_ms": 8000}}, "if": [{"target_within": 9}], "do": [
            {"telegraph": {**say("She's going to jump! Step back!", "notice_red"), "ms": 2000, "attack": "tales_queen_jump"}}]},
        {"id": "help", "when": {"health_below": {"pct": 50}}, "once": True, "do": [say("Guards! Hold Queen's stamp book! Not bend the pages!"), {"signal": {"name": "help"}}]},
        {"id": "over", "when": {"died": {}}, "once": True, "do": [say("Oof! Dat was good bonk.")]}]}}
attacks["tales_queen_jump"] = {
    "kind": "burst", "at": "self", "radius": 5, "hit": 1.2, "windup_ms": 500, "land_effect": 5336,
    "note": "(R) The Unfinished Tales: Queen Verda lands with both feet. Timing and size chosen by us; the effect is the client's, as verda_fall has it."}
trolls = {"definition_id": foe(21), "name": "Queen's Guard", "name_id": label("Queen's Guard"), "model_id": 77, "rank": "minion",
          "behaviour": {"notice": 40, "chase_limit": 90, "move_speed": 4.5, "stance": {"move": "chase", "attack": "melee"}}}
# Whoever has lost a fight says nothing more in it, so she stands up again as somebody who can be asked.
listener = {"definition_id": foe(22), "name": "Queen Verda", "name_id": label("Queen Verda"), "model_id": 408, "rank": "object", "side": "ally",
            "nameplate": "normal", "interact": {"goal": "ask", "cursor": 5, "single_use": True}}
FORT = "sg_random_encounter_treefort"
bonk = fight(
    1, "First We Bonk", "Queen Verda has come down to the village, and trolls bonk before they talk. When she jumps, step back! Then ask her why.", 669,
    {"zone": 1244, "arena": FORT, "arrive": [139.11, 1.17, 136.02], "exit_door": [133.87, 1.05, 147.05]},
    {"verda": verda, "guard": trolls, "listener": listener},
    {"boss": {"definition": "verda", "at": [136.26, -0.77, 169.22], "heading": 3.142, "boss": True},
     "listener": {"definition": "listener", "at": [144.41, -0.48, 173.58], "heading": 3.8, "dormant": True}},
    {"trees": [[119.22, 0.04, 167.48], [118.04, 0.35, 160.06]]},
    [{"id": "first", "when": {"fight_started": {"after_ms": 2500}}, "spawn": [{"definition": "guard", "count": 2, "at": "trees"}]},
     {"id": "more", "when": {"signal": {"name": "help"}}, "spawn": [{"definition": "guard", "count": 2, "at": "trees"}]}],
    [{"id": "boss", "kind": "defeat", "text_id": battle("Bonk with Queen Verda"), "target": {"actor": "boss"}, "primary": True},
     {"id": "ask", "kind": "collect", "text_id": battle("Click Queen Verda and ask her why"),
      "target": {"pickup": "ask", "actor": "listener"}, "count": 1, "primary": True}],
    [{"id": "bonk_done", "when": {"objective_done": {"id": "boss"}}, "once": True, "do": [
         {"wake": {"tag": "actor:listener"}, "wait_ms": 1500}, {**LISTENER, **say("Now we talk. Ask.")}, say("Click Queen Verda and ask her why!", "notice_green")]},
     {"id": "ask", "when": {"talked": {"tag": "actor:listener"}}, "once": True, "do": [
         {**LISTENER, **say("Why? Nobody ever ask Queen why.")},
         {**LISTENER, **say("Queen remember Long Winter. Queen count turnips every night. Is never enough."), "wait_ms": 4000},
         {**LISTENER, **say("How much is enough? Queen not know. You know?"), "wait_ms": 4500},
         {"credit": {"id": "ask"}, "wait_ms": 3500}]}],
    {"definition": "verda", "at": IN_THE_VILLAGE, "roam": 0}, 4, level=5, difficulty=3, alone=25, prizes=14104)
door(20, "First We Bonk", "Queen Verda", 408, IN_THE_VILLAGE, 0.0, bonk, FORT, (4, [1]))

quest(4, "Me Not Know Why", LAGGOSH,
      "Queen Verda has left her fort for the first time in years. Bonk first, as trolls do. And then ask her why.",
      "She is here. She stands <b>on the path</b> and holds the stamp book. She holds it very carefully.<br><br>"
      "Laggosh thinks dat is a good sign. Laggosh hopes dat is a good sign. You go in a <b>fighting job</b>. And den you ASK!",
      [win(3530201, "Bonk with Queen Verda and ask her why"),
       talk(TROGGERS, "See what Troggers has found at the door, west", [
           ("Basket! At Troggers' door! Bread, and cheese, and a turnip. Whole turnip! Not end piece! Who put dat dere?", "Who do you think?"),
           ("Dere is a note. \"IS ENOUGH FOR TWO. QUEEN COUNTED. NOT TELL ANYBODY.\" Troggers not know who wrote dat. Is a riddle.",
            [("A very hard one.", [("Troggers will think about it all winter. With cheese.", "Enjoy it!")]),
             ("Is there a stamp on it?", [("Yes! Boat! No, wait, somebody took it off again. You can see the glue. Very strange.", "Enjoy it!")])])]),
       talk(LAGGOSH, "Go back to Laggosh", [
           ("Whole village has baskets! Every door! And big boot prints in the mud. But nobody saw anything. Everybody promised.", "How are the wolves?"),
           ("Full! Dey sleep. All of dem on Laggosh. (He can't move, and he looks very happy.) Is Queen nice now?",
            [("Not very.", [("Good. Dat would be scary. She still shouts, and fort still has spikes. But she counted, and it was enough.", "It was enough.")]),
             ("She's still learning.", [("Dat's fair. Laggosh still learns, too. But she counted, and it was enough.", "It was enough.")])])])],
      "Everybody say \"Queen is mean\", and nobody ask. Is much easier dat way. Laggosh did it, too.<br><br>"
      "Here! Laggosh made it for you. Wolves helped. When you see Queen, wave. She pretends she not see it. But she counts dat, too.<br><br><b>The End.</b>",
      coins=25, stars=150, things=[(shirt, 1)])
