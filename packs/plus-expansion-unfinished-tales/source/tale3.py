"""Tale 3, The Snow That Melts: Snowhill. It carries on after "Key to the City" (3958503).

What the original left open: Silversnow has stood at the Crystal Barrier for hundreds of years with a fruitcake for the
Elves (6511) and tells the children something else about them every day (45076 to 45141). Were they cherries? He's nearly
sure (45127, 45129). Brandywine sits by the Barrier and freezes (93126, 93153), and a dwarf with a deck of cards, Baron von
Darkcheat, keeps a Gloamstone up there and can't make it obey (436553).

Ours (R): the splinters of that stone in the snow, the snowman who found one, and an answer from the other side. Nobody
ever sees an Elf here, and the Barrier stays shut: it opens from their side, when they want it to."""
from pack import *

tale(3)
KEY_TO_THE_CITY = 3958503
CRYSTALLINE, SMITTY, CARRIE, YAREN = 9000000143, 9000000206, 9500000734, 9000000234
SILVERSNOW, BRANDYWINE = 9500000768, 9500005980
SNOWMAN, BARRIER = [584, 44.6, 432], [634, 40.3, 436]

pickup("splinter", "Black Splinter", 4735, 60, [
    [336, 27.0, 446], [328, 25.95, 449], [352, 27.7, 444], [341.3, 27.5, 451.3], [402.3, 42.1, 422.3], [411.5, 42.95, 431.5]], scale=1.5)
pickup("letter", "Note in the Ice", 584, 70, [[631.4, 39.76, 438.4]])

hat = item(90, "Hat from the Other Side", "It fits you perfectly. Nobody ever asked how big your head is. The label says: \"Thank you for the cake.\"", 76592,
           model="freestyle_<race>_<gender>_head_knitcap.adr", texture="freestyle-snowflake-M", icon=8140, icon_tint=228, tint="dyetint", gender=0)  # 76592 is for girls only

quest(1, "Drip", CRYSTALLINE,
      "Snowhill has started to drip. Find out what's melting the snow.",
      "Do you hear that? <b>Drip. Drip. Drip.</b> The icicle over my desk has lived there for eleven winters. This morning it fell into my tea!<br><br>"
      "Something's melting our snow, and it isn't the sun. The puddles have something black in them. Please collect a few pieces, and mind your fingers!",
      [collect("splinter", 5, "Pick up black splinters in and around Snowhill"),
       talk(SMITTY, "Show the splinters to Smitty at the forge, west", [
           ("Ow! That's hotter than my forge, and it's been lying in the snow! And it talks. Did you hear that? It said \"be king\".", "It whispers!"),
           ("No thanks, little stone. I have a forge. That's better than a kingdom, and it's warm.", "Where does it come from?"),
           ("A dwarf came in and borrowed my biggest hammer. He had a deck of cards up his sleeve. He said: \"One stone's good. A hundred are better.\"",
            [("Did he bring it back?", [("In three pieces! Whatever he hit, it hit back. The splinters must've flown for miles.", "Which way did he go?")]),
             ("That was silly.", [("I've seen people do sillier things with a hammer. But never on purpose.", "Which way did he go?")])]),
           ("Up the hill, to the Crystal Barrier. If it's dripping here, I don't want to know what it looks like up there.", "I'll go and look!")]),
       talk(BRANDYWINE, "Ask Brandywine at the Crystal Barrier, north", [
           ("Cold? No! For once I'm not cold! I've taken off one glove. That's how I know that something's wrong.", "Is the Barrier melting?"),
           ("It's getting thinner. You can't see it, but you can hear it. It used to hum. Now it gurgles.",
            [("Are you scared?", [("I'm paid to watch a wall. Nobody ever told me what to do if the wall leaves.", "Who knows more about it?")]),
             ("Does Silversnow know?", [("He's been standing beside it for hundreds of years. I didn't want to be the one to tell him.", "I'll tell him.")])])]),
       talk(SILVERSNOW, "Tell Silversnow beside the Barrier", [
           ("Ah, a visitor! If you've come about the Elves, any day now. They're very tall. Or was it very small?", "The Barrier is dripping!")])],
      "Dripping? Oh. I thought that was me. At my age, you don't always know.<br><br>"
      "But then it isn't only the snow. Look there, in the Barrier! There's something white in the ice! <b>Talk to me again</b>, quickly!",
      follows=[KEY_TO_THE_CITY], coins=5, stars=75)

quest(2, "Something in the Ice", SILVERSNOW,
      "The Crystal Barrier has become so thin that a piece of paper is sticking out of it. Find out what it says.",
      "It's paper! It's been frozen in there, and now the corner's sticking out. It's <b>on their side of the ice</b>. Do you know what that means?<br><br>"
      "My hands are shaking too much. Please get it out for me. Gently!",
      [collect("letter", 1, "Take the note out of the ice beside Silversnow"),
       talk(BRANDYWINE, "Ask Brandywine to thaw the note", [
           ("It's frozen stiff. Hold it over my hot chocolate, that's what it's for. Well, that and drinking.", "(Hold it in the steam.)"),
           ("It's opening! I can see letters. They're either very small, or very far away.",
            [("What does it say?", [("\"We can smell cake. We have smelled it for a long time.\" And below that: \"Is it with cherries?\"", "That's from the Elves!")]),
             ("You read it!", [("Me? All right. \"We can smell cake. We have smelled it for a long time. Is it with cherries?\"", "That's from the Elves!")])]),
           ("I've sat here every day and written \"nothing happened\" in my report. Every single day! Go and tell him!", "Right away!")]),
       talk(SILVERSNOW, "Read the note to Silversnow", [
           ("They can smell it? They've smelled it all this time? (He has to sit down in the snow.) What do they want to know?", "Is it with cherries?"),
           ("With cherries? Of course it's... It was apricots. No. Pineapple! Oh dear. Oh dear, oh dear.",
            [("You always said cherries!", [("I tell the children a lot of things. I've told them that Elves are ten feet tall, and that they fit into a pocket.", "Let's look at the cake.")]),
             ("Just try a piece!", [("I did, two hundred years ago. I broke a tooth on it. It could have been anything.", "Let's look at the cake.")])]),
           ("(You knock on the cake. It sounds like a door.) I can't give them that. We'll have to bake a new one!", "But the ice is melting!")])],
      "You're right. The Barrier first. If it breaks, that's no way to meet anybody. You don't kick in a door and shout: \"I brought cake!\"<br><br>"
      "They'll open it when they want to. <b>Talk to me again.</b> I've seen where the heat comes from.", coins=10, stars=75)

attacks["tales_slush"] = {
    "kind": "burst", "at": "target", "range": 18, "radius": 3, "hit": 1.2, "windup_ms": 400, "land_effect": 16116,
    "note": "(R) The Unfinished Tales: a load of slush lands where the player stood. Timing and size chosen by us; the effect is the client's."}
KING = {"on": "actor:boss"}
king = {
    "definition_id": foe(20), "name": "King of Slush", "name_id": label("King of Slush"), "model_id": 1944, "rank": "boss", "boss": True, "max_health": 32000,
    "behaviour": {"notice": 60, "chase_limit": 90, "move_speed": 4.0, "stance": {"move": "chase", "attack": "melee"}, "rules": [
        {"id": "hello", "when": {"spawned": {"after_ms": 900}}, "once": True, "do": [say("Bow to me! And don't look at the puddle! Kings don't drip!")]},
        {"id": "slush", "when": {"every": {"ms": 11000, "first_ms": 7000}}, "if": [{"target_within": 18}], "do": [
            {"telegraph": {**say("He's scooping up slush! Move!", "notice_red"), "ms": 2000, "attack": "tales_slush"}}]},
        {"id": "help", "when": {"health_below": {"pct": 50}}, "once": True, "do": [say("Royal guards! Somebody stole my nose!"), {"signal": {"name": "help"}}]},
        {"id": "over", "when": {"died": {}}, "once": True, "do": [say("Oh! That's much cooler. I was so hot in there. Is it over?"), {"yield": {}}]}]}}
guard = {"definition_id": foe(21), "name": "Royal Snowguard", "name_id": label("Royal Snowguard"), "model_id": 140, "rank": "minion",
         "behaviour": {"notice": 40, "chase_limit": 90, "move_speed": 4.5, "stance": {"move": "chase", "attack": "melee"}}}
pile = {"definition_id": foe(22), "name": "Fresh Snow", "name_id": label("Fresh Snow"), "model_id": 1757, "rank": "object", "side": "ally",
        "nameplate": "normal", "interact": {"cursor": 17, "single_use": True}}
FIELD = "sh_random_encounter_01"
PILES = {"pile_1": [120.46, -0.73, 179.87], "pile_2": [142.39, -0.3, 173.95], "pile_3": [147.49, -0.14, 164.54]}
slush = fight(
    1, "The King of Slush", "The biggest splinter sits on his head and makes him hot and cranky. Click the piles of fresh snow and throw it at him!", 316,
    {"zone": 1240, "arena": FIELD, "arrive": [127.55, 0.31, 142.14], "exit_door": [131.53, 1.63, 151.78]},
    {"king": king, "guard": guard, "pile": pile},
    {"boss": {"definition": "king", "at": [132.58, -1.22, 180.28], "heading": 3.142, "boss": True},
     **{key: {"definition": "pile", "at": at} for key, at in PILES.items()}},
    {"field": [[116.21, 0.07, 174.44], [149.51, -0.89, 178.75]]},
    [{"id": "first", "when": {"fight_started": {"after_ms": 2500}}, "spawn": [{"definition": "guard", "count": 2, "at": "field"}]},
     {"id": "more", "when": {"signal": {"name": "help"}}, "spawn": [{"definition": "guard", "count": 2, "at": "field"}]}],
    [{"id": "boss", "kind": "defeat", "text_id": battle("Cool down the King of Slush"), "target": {"actor": "boss"}, "primary": True}],
    [{"id": "tip", "when": {"fight_started": {"after_ms": 6000}}, "once": True, "do": [say("Click a pile of fresh snow to throw it at him!", "notice_yellow")]},
     *({"id": f"throw_{key}", "when": {"talked": {"tag": f"actor:{key}"}}, "once": True, "if": [{"tag_alive": {"tag": "actor:boss", "min": 1}}], "do": [
         {**KING, "effect": {"id": 5236}}, {**KING, "status": {"id": "stun", "to": "self", "ms": 5000}},
         say("Right on the crown! He can't move!", "notice_green"), {"on": f"actor:{key}", "leave": {}}]} for key in PILES),
     {"id": "over", "when": {"objective_done": {"id": "boss"}}, "once": True, "do": [say("The splinter fell off! He's just a snowman again.", "notice_green")]}],
    {"definition": "king", "at": SNOWMAN, "roam": 0}, 3, level=8, difficulty=3, alone=25, prizes=14104)
door(20, "The King of Slush", "King of Slush", 140, SNOWMAN, 1.1, slush, FIELD, (3, [2]))

quest(3, "The King of Slush", SILVERSNOW,
      "The biggest splinter has found itself a head. Cool down the snowman who wears it, before the Barrier melts.",
      "The children built a <b>snowman</b> down the path. Yesterday it had a carrot. Today it has a black crown and gives orders!<br><br>"
      "That's the biggest splinter of them all, and it wants the Barrier open. Ask <b>Yaren Sunstare</b> what to do. That pixie knows more about ice than anybody would like to.",
      [talk(YAREN, "Ask Yaren Sunstare, south of Silversnow", [
          ("Ice? I'm the best there is with ice. My student made sure of that. You learn a lot about ice from the inside.", "A snowman wears a crown!"),
          ("A splinter that whispers and burns? Somebody hit a Gloamstone. It wants to be on somebody's head. Anybody's! It isn't picky.",
           [("How do I take it off?", [("Not with your fingers! Cool it down first. Fresh snow, right on the crown, as much as you can throw.", "A snowball fight!")]),
            ("Can you do it?", [("I'd love to. But my student wants to help me, and then we'd have two problems. Use fresh snow, right on the crown.", "A snowball fight!")])]),
          ("Exactly. And be nice to the snowman. It isn't his fault. He's only been alive since yesterday.", "I'll be careful!")]),
       win(3530301, "Cool down the King of Slush, up the path"),
       talk(YAREN, "Bring Yaren the crown", [
           ("Put it down! Quick! (Yaren waves a hand, and the splinter sits in a block of ice.) There. That's the best box in the world.", "Will it stay in there?"),
           ("I got out of mine only because somebody came to help. Nobody's going to help that thing.",
            [("What about the others?", [("Bring them here, one by one. I'll have the prettiest shelf in Snowhill, and nobody's allowed to touch it.", "I'll tell Silversnow.")]),
             ("It's still whispering.", [("It's saying \"please\" now. That's new. I'm not falling for it.", "I'll tell Silversnow.")])])]),
       talk(SILVERSNOW, "Tell Silversnow", [
           ("Listen! It's humming again! Oh, I've missed that. You don't notice a hum until it's gone.", "And the snowman?"),
           ("He's back to being a snowman. He asked for his carrot, very politely, and he hasn't said a word since.", "Poor fellow!")])],
      "The Barrier's as thick as ever. Nobody comes through that by accident.<br><br>"
      "Good. Now we can do it properly. <b>Talk to me again.</b> We have a cake to bake!", coins=25, stars=125)

quest(4, "With Cherries", SILVERSNOW,
      "The Elves have asked a question, and Silversnow has waited for hundreds of years to answer it. Bring them a cake with cherries.",
      "They wrote to me. TO ME! And I'm not going to answer with a cake that sounds like a door.<br><br>"
      "<b>Carrie</b> at the Hot Springs can bake. She's <b>far to the south-west</b>. Tell her that it's for... Tell her that it's important. And with cherries!",
      [talk(CARRIE, "Ask Carrie at the Snowhill Hot Springs", [
          ("A fruitcake? In my oven? Who in the world still eats fruitcake?", "It's for the Elves."),
          ("(She stops wiping the counter.) My grandma told me about them. She said that they'd only come if somebody cared about the cherries.",
           [("Somebody does.", [("Then I'm using the good ones. All of them! I was saving those for a special day, and I think that's today.", "How long will it take?")]),
            ("Do you believe that?", [("I sell cold drinks in the snow. I believe in all kinds of things.", "How long will it take?")])]),
          ("It's done! The hot springs are a wonderful oven. Carry it flat, don't run, and don't you dare try the corner.", "(Don't try the corner.)")]),
       visit(BARRIER, "Put the cake down at the Crystal Barrier, north", 6),
       emote(143, BARRIER, "Wave to the other side: type /wave"),
       talk(BRANDYWINE, "Ask Brandywine if somebody took the cake", [
           ("I watched it the whole time. I didn't take my eyes off it. Well, once. I had to blink.", "And?"),
           ("And then the plate was empty! There were no footprints. Not one crumb! And that hat was lying there.",
            [("You blinked?", [("ONCE! In nine years! Do you know what I'm going to write in my report today? \"I blinked.\"", "Can I see the hat?")]),
             ("What did you hear?", [("Humming. But it wasn't the Barrier. It was more like somebody with a full mouth.", "Can I see the hat?")])]),
           ("There's a label in it: \"Thank you for the cake.\" And on the back: \"Next time with a spoon, please.\"", "Next time!")]),
       talk(SILVERSNOW, "Tell Silversnow what happened", [
           ("Next time? They wrote NEXT TIME? (He laughs until the snow falls off his shoulders.) How big is the hat?", "Try it on!"),
           ("It's too big for me. No, too small. Wait. You put it on.",
            [("It fits me!", [("Then they're exactly as big as you! Or they knew who carried the cake. I like that one better.", "Me too!")]),
             ("How big are Elves, then?", [("I've told the children a hundred different things. Now I'll tell them the truth: I don't know. Isn't that wonderful?", "It is!")])])])],
      "Keep it. It's yours. They looked, you know. They must have looked, or it wouldn't fit.<br><br>"
      "I'll stay here a little longer. Not because I have to wait. Because I have to bring a spoon.<br><br><b>The End.</b>", coins=30, stars=175, things=[(hat, 1)])
