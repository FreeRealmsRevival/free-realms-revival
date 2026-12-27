"""Chapter 3, Five Nobodies: five families in five towns, in any order. Each kept one button of the same coat."""
from pack import *
from chapter1 import NOBODY, PENNY, nobody, penny_up

AT_HOME = {"until_completed": 25}  # then they come to Briarheart
cook = person(11, "Grandma Ladle", 24, [59, 24.0, 350], 1.2, "Sit down! You are too thin. Everybody is too thin.", ("Snowhill", 13), gate=AT_HOME)
carrier = person(12, "Peck Quickstamp", 442, [-1120, -39.9, -420], 0.6, "Letters! Cards! One very angry parcel!", ("Merry Vale", 9), gate=AT_HOME)
goats = person(13, "Hedda Hayward", 826, [-70, 11.0, 225], 2.4, "Do not look at the goats. They take it as a promise.", ("Snowhill", 13), gate=AT_HOME)
sailor = person(14, "Captain Barnacle Bess", 2116, [-560, 5.4, -1130], 1.0, "Ahoy! Mind the bucket. The bucket bites.", ("Seaside", 11), gate=AT_HOME)
drummer = person(15, "Dumdum Drubbawug", 221, [54, 24.8, -414], 0.4, "Boom! That means hello. Boom boom! That means hello, friend.", ("Wugachug", 15), gate=AT_HOME)
FAMILIES = [14, 15, 16, 17, 18]

pickup("spice", "Snow Pepper", 541, 20, [[60, 23.55, 346], [66, 23.9, 352], [52, 24.2, 346], [55, 24.2, 356]])
houses = [person(16 + i, name, model, at, 0, hello, ("Merry Vale", 9), gate={"quest": 15, "objectives": [i + 1]}) for i, (name, model, at, hello) in enumerate([
    ("Mister Nap", 32, [-1133, -40.0, -409], "Zzz. What? Who?"),
    ("Miss Fidget", 41, [-1150, -37.5, -430], "Is it for me? Is it? Is it?"),
    ("The Angry Parcel's Owner", 443, [-1179, -34.95, -434], "I ordered a quiet one!")])]
PASTURE = [-60, 11.0, 239]

quest(14, "A Spoon for a Hero", cook,
      "Grandma Ladle in Snowhill comes from a family of heroes. Help her with the soup, and she will talk.",
      "A hero in my family? Nonsense! We are cooks. But talking makes me hungry, and the soup has no pepper.<br><br>"
      "<b>Pick three snow peppers</b>, they grow around this square. Do not sneeze on them. They sneeze back.",
      [collect("spice", 3, "Pick snow peppers on the square in Snowhill"),
       talk(cook, "Bring the snow peppers to Grandma Ladle", [
           ("Ah! Now it bites. Well, my great-great-grandmother did leave for a day. She said: I must go and spoil somebody's soup.", "Whose soup?"),
           ("A machine's! She poured cold porridge into it. It never ran the same again. She was very proud of that porridge.",
            [("That is heroic!", [("It was also a waste of porridge. But yes.", "What did she keep?")]),
             ("That is disgusting!", [("You should have tasted it. Even the goats said no.", "What did she keep?")])]),
           ("Only this button. It is from the coat they all wore in turns. It was a cold night, and they had one coat.", "One coat for five?")])],
      "One coat for five. That is what friends are.<br><br>Take the button. <b>And take a scarf!</b> The other families live in Merry Vale, "
      "at Perry's Pasture, in Seaside and in Wugachug. When you have all five buttons, bring them to <b>Penny</b> in Sanctuary.", after=[13], coins=20)

quest(15, "The Last Letter", carrier,
      "Peck Quickstamp in Merry Vale has three letters too many. Deliver them, and hear about the letter carrier who was a hero.",
      "The hero letter carrier? My family tells that one at every birthday! But I am late, late, late!<br><br>"
      "<b>Take these three letters</b> to the houses west of here. Then I have a minute. One!",
      [talk(houses[0], "Bring the first letter to Mister Nap, south-east", [
          ("A letter? It says: WAKE UP. How rude. How true.", "Good morning!")]),
       talk(houses[1], "Bring the second letter to Miss Fidget, south-west", [
           ("Is it good news? Do not tell me! Tell me! No, do not!",
            [("It is good news.", [("I KNEW it! I had no idea!", "Goodbye!")]),
             ("I did not read it.", [("How polite! How terrible!", "Goodbye!")])])]),
       talk(houses[2], "Bring the angry parcel to its owner, south", [
           ("Is it still growling? Good. It is a cushion. For my brother. We do not get along.", "I see.")]),
       talk(carrier, "Go back to Peck Quickstamp, north", [
           ("Three out of three! So: the machine wanted to send everybody an order. Every single person, on one morning.", "And the carrier?"),
           ("He had the bag with all the orders. He sat down on it and had lunch. For three days!", "A hero's lunch!"),
           ("And he left us this button. It smells of cheese. Take it, please take it.", "Thank you... I think.")])],
      "The machine waited and waited. It could not understand anybody who is late on purpose!<br><br>"
      "The other families live <b>in Snowhill, at Perry's Pasture, in Seaside and in Wugachug</b>. When you have all five buttons, bring them to <b>Penny</b> in Sanctuary.", after=[13], coins=20)

quest(16, "Goats Do Not Count", goats,
      "Hedda's goats at Perry's Pasture only trust people who dance. Win them over.",
      "The goatherd who was a hero? Ask the goats. They were there. Well, their grandmothers were.<br><br>"
      "But they only trust a <b>dancer</b>. Go to the meadow <b>east of here</b> and dance. Do not be shy. They are not.",
      [emote(184, PASTURE, "Dance on the goats' meadow, east: type /dance"),
       talk(goats, "Ask Hedda what the goats think of you", [
           ("They say you dance like a chair. That is high praise. Listen, then.", "What did the hero do?"),
           ("The machine tried to count his goats. But goats do not stand still. One, two, one, three, one again!", "It lost count!"),
           ("It counted for a whole night. It got to minus four! And while it counted, the others walked in.",
            [("Clever goats!", [("They know. Do not tell them, they get worse.", "And the button?")]),
             ("Clever goatherd!", [("He was asleep. It was all the goats.", "And the button?")])]),
           ("One of the goats ate it, long ago. Then it came back. We washed it.", "Oh.")])],
      "Remember that: <b>if it loses count, it has to stop and start again</b>. That is its weak place.<br><br>"
      "The other families live in Snowhill, in Merry Vale, in Seaside and in Wugachug. When you have all five buttons, bring them to <b>Penny</b> in Sanctuary.", after=[13], coins=20)

quest(17, "The Sailor Who Steered Wrong", sailor,
      "Captain Bess in Seaside tells her story only to people who can think ahead. Win a game of checkers.",
      "A hero? Aye! But I tell that tale only to somebody who thinks before they jump.<br><br>"
      "<b>Win a game of checkers</b>, against anybody. Then come back, and wipe your feet.",
      [game(21, "Win a game of Checkers (Games window, Micro-Games)"),
       talk(sailor, "Tell Captain Bess that you won", [
           ("Ha! I knew it. You have a face like a won game. Now, the tale!", "I am listening."),
           ("The machine stood on an island that moved. Only one ship ever found it, because she always steered wrong.", "On purpose?"),
           ("Nobody knows! Her map was upside down. She said: if everybody goes left and finds nothing, I go right.",
            [("I do that too!", [("Then stay away from my ship.", "What did she keep?")]),
             ("That is risky.", [("Risky? She once parked a ship in a tree.", "What did she keep?")])]),
           ("This button. And half a compass, but that points at lunch.", "Thank you, Captain!")])],
      "Fair winds, friend!<br><br>"
      "The other families live in Snowhill, in Merry Vale, at Perry's Pasture and in Wugachug. When you have all five buttons, bring them to <b>Penny</b> in Sanctuary.", after=[13], coins=20)

quest(18, "Boom Means Hello", drummer,
      "Dumdum Drubbawug in Wugachug speaks with his drum. Play one song, and he will understand you.",
      "Boom? Boom boom. Oh, you talk with your mouth! How slow. <b>Play one song</b>, then we understand each other.<br><br>"
      "Any place with a music stand is good. The easy one is good too.",
      [game(201, "Win Feeling the Beat, Very Easy (Games window, Micro-Games)"),
       talk(drummer, "Tell Dumdum that you can play", [
           ("BOOM! Now we are friends. Grandfather of grandfather of grandfather was the one with the drum.", "What did he do?"),
           ("Machine goes tick, tick, tick. All people walk tick, tick, tick. Then he plays: tick, BOOM, tick, BOOM BOOM.", "And then?"),
           ("Then feet want to dance! Head says no. Feet say yes. Feet win. Feet always win!",
            [("My feet too!", [("I see it. Left one is better.", "Do you have a button?")]),
             ("(Tap your foot.)", [("Boom! You see? It is true.", "Do you have a button?")])]),
           ("Button is on the drum. Now drum is naked. But for friend, okay.", "BOOM! Thank you!")])],
      "Boom boom boom! That means: be careful, friend. Something looks for buttons. Yesterday a big iron one was here. It asked nicely. I did not like it.<br><br>"
      "The other families live in Snowhill, in Merry Vale, at Perry's Pasture and in Seaside. When you have all five buttons, bring them to <b>Penny</b> in Sanctuary.", after=[13], coins=20)

collector = {
    "definition_id": 3530301, "name": "Number Ten", "name_id": label("Number Ten"), "model_id": 3967, "rank": "boss", "boss": True, "max_health": 11000,
    "behaviour": {"notice": 60, "chase_limit": 60, "move_speed": 3.6, "stance": {"move": "chase", "attack": "melee"}, "rules": [
        {"id": "hello", "when": {"spawned": {"after_ms": 600}}, "once": True, "do": [say("Five buttons are missing. Please hand them in.")]},
        {"id": "stamp", "when": {"every": {"ms": 11000, "first_ms": 6000}}, "if": [{"target_within": 9}], "do": [
            {"telegraph": {**say("Please hold still. Thank you.", "red"), "ms": 2000, "attack": "half_stamp"}}]},
        {"id": "help", "when": {"health_below": {"pct": 66}}, "once": True, "do": [say("Small wheels, please!"), {"signal": {"name": "wheels"}}]},
        {"id": "help_again", "when": {"health_below": {"pct": 33}}, "once": True, "do": [say("More small wheels, please!"), {"signal": {"name": "wheels_again"}}]},
        {"id": "over", "when": {"died": {}}, "once": True, "do": [say("I would like... to speak... to nobody."), {"yield": {}}]}]}}
from chapter1 import beetle
attacks["half_stamp"] = {
    "kind": "burst", "at": "self", "radius": 6, "hit": 1.5, "windup_ms": 600, "animation": 1011, "land_effect": 5450,
    "note": "(R) The Other Half: the big stamp. Timing and size chosen by us; the animation and effect are the client's."}
SQUARE = [-1230, 3.7, 320]
ten = fight(
    3, "Number Ten", "Number Ten is made of iron and very polite. It wants the five buttons. When it asks you to hold still, run away from it!", 310,
    {"zone": 1242, "arena": "sg_random_encounter_02", "arrive": [139.68, 1.12, 147.24], "exit_door": [143.59, 0.31, 157.32]},
    {"collector": collector, "beetle": beetle},
    {"boss": {"definition": "collector", "at": [130, 0.5, 168], "heading": 2.6, "boss": True}},
    {"wheels": [[122, 0.5, 160], [138, 0.5, 172], [128, 0.5, 176]]},
    [{"id": "one", "when": {"signal": {"name": "wheels"}}, "spawn": [{"definition": "beetle", "count": 3, "at": "wheels"}]},
     {"id": "two", "when": {"signal": {"name": "wheels_again"}}, "spawn": [{"definition": "beetle", "count": 3, "at": "wheels"}]}],
    [{"id": "boss", "kind": "defeat", "text_id": battle("Keep the buttons away from Number Ten"), "target": {"actor": "boss"}, "primary": True}],
    [], {"definition": "collector", "at": SQUARE, "roam": 0}, 19, alone=23, prizes=14094)
door(22, "Number Ten", "Number Ten", 3967, SQUARE, 1.6, ten, "sg_random_encounter_02", (19, [2]))

quest(19, "Number Ten", penny_up,
      "Bring the five buttons to Penny in Sanctuary. Something made of iron wants them too.",
      "Five buttons! And I found out what they are for. Quick, lay them on the stone. <b>Ask Nobody</b> what he thinks of them. "
      "He has gone very pale.<br><br>What is that noise? Clank. Clank. Clank.",
      [talk(nobody, "Show the five buttons to Nobody", [
          ("Where did you... I have not seen those for a very long time.", "You know them?"),
          ("Later! Do you hear that? Something iron is coming up the stairs, and it says please.", "I will stop it!")]),
       win(3530003, "Fight Number Ten beside the palace guards, north"),
       talk(nobody, "Go back to Nobody", [
           ("You held on to all five. Nobody could have done that better. And I should know.", "Should you?")])],
      "Come here. Sit on the empty stone. There is always room.<br><br><b>Talk to me again.</b> I have to tell you something. I have waited very long to say it.",
      after=FAMILIES, coins=35)

quest(20, "Nobody's Coat", nobody,
      "Nobody has something to tell you.",
      "A cook, a carrier, a goatherd, a sailor and a drummer. That is five.<br><br>But you only asked who had the <b>buttons</b>. You never asked <b>whose coat it was</b>.",
      [talk(nobody, "Ask Nobody whose coat it was", [
          ("Mine.", "YOURS?"),
          ("I was the boy who held the door open. That is all I did. Five heroes went in, and one boy held the door.", "Then there were six!"),
          ("Penny counted five names and a princess. But look at the edge of the page. There is a hole. That was mine. I tore it out.", "And you never got older?"),
          ("The machine counts the birthdays. If you are not in the book, no birthday finds you.",
           [("That sounds lonely.", [("It was. Until somebody asked me about the statue.", "I am glad I asked.")]),
            ("No birthday cake?", [("Not one! In all those years! Think of it!", "That is terrible.")])]),
          ("The others are gone now. They had long lives, and good soup. And I have their buttons again. Look! It fits.", "It suits you.")]),
       emote(142, [-1300, -14.9, 343], "Thank Nobody for holding the door: type /thanks"),
       talk(nobody, "Ask Nobody what to do now", [
           ("We do it again. But first we need the seed, and only one person knows where it is.", "Tally!")])],
      "He is small, he is sorry, and he runs when it says twelve.<br><br><b>Penny</b> has a plan. It has a biscuit in it.", coins=30)
