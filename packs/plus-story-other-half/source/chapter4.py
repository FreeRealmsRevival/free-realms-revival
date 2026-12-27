"""Chapter 4, The Thief Who Counted: Tally is sorry, gets a name in a book, and gives it away again."""
from pack import *
from chapter1 import TALLY, mumble, nobody, penny_up

CAVE = [-921, 4.4, 400]
pickup("crumb", "Biscuit Crumb", 3562, 30, [[-1100, 3.65, 423], [-1047, 5.6, 449], [-961, 4.67, 425]])
tally_cave = person(25, TALLY, 4201, CAVE, 4.7, "Go away. I am hiding. You cannot see me.", ("Wilds", 16),
                    gate={"quest": 21, "objectives": [2, 3]}, scale=0.7)
tally_home = person(26, TALLY, 4201, [-1306, -14.9, 342], 1.6, "I stay near the stone now. Nobody looks after me.",
                    gate={"after_completed": 21, "until_completed": 23}, scale=0.7)

quest(21, "Sixty Bites", penny_up,
      "Follow the biscuit crumbs from Sanctuary to Tally's hiding place.",
      "He bites every biscuit sixty times. So he leaves crumbs! I am a genius. A tired one.<br><br>"
      "<b>Follow the crumbs</b>. They start at the chess tables in the north and go on and on, up into the Wilds. And do not shout at him. He is very small.",
      [collect("crumb", 3, "Follow the crumbs, from the chess tables in the north"),
       talk(tally_cave, "Talk to Tally at the end of the trail, north", [
           ("Twelve! It says twelve! But I do not run any more. My legs are finished.", "Why did you take it?"),
           ("The voice said: bring it to me, and I will write you into my book. I was never in any book. Not even in a small one.",
            [("I am sorry, Tally.", [("You are sorry? But I am the bad one! I looked it up. In no book, of course.", "You can help us.")]),
             ("It lied to you!", [("Yes. It gave me a number. Twelve and a half. A HALF! I am a whole one!", "You can help us.")])]),
           ("If I help, the seed stops crying? It cried all the way. It hummed, and then it cried.", "I promise.")]),
       talk(tally_cave, "Ask Tally to come with you", [
           ("With you? To the pen lady? She will be angry.", "She has a biscuit."),
           ("How many?", "Twelve and a half."),
           ("...That is a very good number. I go ahead. I am quick. Tell her I am bringing the pen back. And the other pen. And the spoon.", "See you there!")]),
       talk(penny_up, "Tell Penny that Tally is coming", [
           ("He is here already! He put the spoon into my hand, said sorry to it, and hid behind the stone.", "He only wanted a page."),
           ("A page? In a book? He took the heart of a whole kingdom, because he wanted to be in a book?", "Yes. That is all.")])],
      "Oh. Oh dear. That is the saddest thing I have heard this week. And I read the news.<br><br>"
      "<b>Talk to me again.</b> I have a pen now. Two pens, even.",
      coins=20)

quest(22, "A Name in the Book", penny_up,
      "Tally wants to stand in a book. Help Penny to write him in.",
      "He gave back everything! Even things I had not missed yet. Is that my ladder?<br><br>"
      "I want to write him into the Queen's Big Book, on a page of his own. But <b>ask him</b> what I should write.",
      [talk(tally_home, "Ask Tally what his page should say", [
          ("My own page? With my name on it? Is this a trick?",
           [("No. Tally the Quick!", [("Quick! Yes! That is me! I was already there before you said it!", "Good.")]),
            ("No. Tally the Sorry.", [("Yes. That is true. But write it small. And then write: he brought it back.", "Good.")]),
            ("No. Tally the Whole One!", [("Not a half! A WHOLE one! Oh. Oh, my eyes are wet. How many drops is that?", "Good.")])]),
          ("Now I am somebody. I feel taller. Am I taller?", "A little bit.")]),
       talk(penny_up, "Tell Penny what to write", [
           ("There. Written, dried, finished. Welcome to the Book, small one. Wait. Why does the ink tick?", "Tick, tick, tick!"),
           ("Oh no. Whoever stands in the Book, the machine can count. Now it knows where he is!", "We have to warn him!")]),
       talk(tally_home, "Warn Tally!", [
           ("I heard. It counts me. It says: Tally, one piece, please return. It says please. It always says please.", "What do we do?"),
           ("I had a page. For a whole minute. It was the best minute I ever had. Give me the page.",
            [("Are you sure?", [("Nobody is on that list. And Nobody is my friend. So.", "Brave Tally!")]),
             ("We can wait a little.", [("No. I count things. I know how much time we have. It is little.", "Brave Tally!")])]),
           ("(Rrrrip!) There. Now it cannot see me. It was a lovely page.", "We will not forget it.")])],
      "You know my name. That is a book too, in a way. A small warm one.<br><br><b>Penny</b> is blowing her nose. When she is done, I will show you where I took the seed.",
      coins=25)

GATE = [-2160, -33.65, 1003]
answers = [("Two.", None), ("Five.", None), ("Nobody.", None)]
door_voice = person(27, "Polite Door", 3934, GATE, 2.0, "Good day. One visitor. Please wait. Next.", ("Blackspore", 1), gate={"after_completed": 22})

quest(23, "The Polite Door", penny_up,
      "Tally brought the seed to a talking door in Blackspore. Find it, and find out how to open it.",
      "Sniff. I am fine. It is the dust.<br><br>Tally says he pushed the seed through <b>a talking door in Blackspore, far in the south-east</b>. Your map shows the way. "
      "The door stands a little behind the village. It is polite. <b>Do not trust it.</b>",
      [talk(door_voice, "Talk to the door in Blackspore", [
          ("Good day. You are visitor number one million and three. Please answer one question. How many people have broken me?", answers),
          ("One moment. I look it up in my book. It says: Nobody has broken me. Nobody. Correct! What a strange feeling.", "Then open, please."),
          ("Of course. The lock is on the inside. Number Eleven has the key. Number Eleven eats visitors. Have a pleasant day.", "Thank you... I think."),
          ])],
      "You said thank you. I will remember that. I remember everything. That is my trouble.<br><br>"
      "Please send <b>Nobody</b>. I would like to see him. My book says that he cannot exist.", coins=25)

copy = {"definition_id": 3530402, "name": "Number Eleven", "name_id": label("Number Eleven"), "model_id": 3970, "rank": "minion", "tags": ["copies"],
        "behaviour": {"notice": 60, "chase_limit": 60, "move_speed": 3.8, "stance": {"move": "chase", "attack": "melee"}}}
eleven = {
    "definition_id": 3530401, "name": "Number Eleven", "name_id": label("Number Eleven"), "model_id": 3933, "rank": "boss", "boss": True,
    "max_health": 12000, "scale": 1.2,
    "behaviour": {"notice": 60, "chase_limit": 60, "move_speed": 4.0, "stance": {"move": "chase", "attack": "melee"}, "rules": [
        {"id": "hello", "when": {"spawned": {"after_ms": 600}}, "once": True, "do": [say("Number Eleven. Present.")]},
        {"id": "slam", "when": {"every": {"ms": 12000, "first_ms": 6000}}, "if": [{"target_within": 9}], "do": [
            {"telegraph": {**say("Next, please!", "red"), "ms": 1900, "attack": "half_stamp"}}]},
        {"id": "copies", "when": {"health_below": {"pct": 70}}, "once": True, "do": [say("Eleven. Eleven. Eleven. All present."), {"signal": {"name": "copies"}}]},
        {"id": "copies_again", "when": {"health_below": {"pct": 35}}, "once": True, "do": [say("Eleven! Eleven! Who is the first one?"), {"signal": {"name": "copies_again"}}]},
        {"id": "over", "when": {"died": {}}, "once": True, "do": [say("Eleven... absent."), {"yield": {}}]}]}}
hall = fight(
    4, "Number Eleven", "Number Eleven guards the key. It counts itself, to be sure, and then there are more of it. Break the copies first: while they stand, "
    "nothing can hurt the real one!", 39242,
    {"zone": 1249, "arena": "bs_random_encounter_01", "arrive": [161, 4.1, 131], "heading": [-0.64, 0, 0.77], "exit_door": [140, 3.62, 153]},
    {"eleven": eleven, "copy": copy},
    {"boss": {"definition": "eleven", "at": [118, 3.2, 160], "heading": 2.2, "boss": True, "protection": {"tag": "copies", "damage_percent": 0, "effect": 15523}}},
    {"round": [[122, 3.0, 165], [113, 2.9, 157], [124, 3.2, 156]]},
    [{"id": "one", "when": {"signal": {"name": "copies"}}, "spawn": [{"definition": "copy", "count": 2, "at": "round"}]},
     {"id": "two", "when": {"signal": {"name": "copies_again"}}, "spawn": [{"definition": "copy", "count": 3, "at": "round"}]}],
    [{"id": "boss", "kind": "defeat", "text_id": battle("Take the key from Number Eleven"), "target": {"actor": "boss"}, "primary": True}],
    [{"id": "which", "when": {"signal": {"name": "copies"}}, "once": True, "do": [say("Break the copies first!", "notice_yellow")]}],
    {"definition": "eleven", "at": GATE, "roam": 0}, 24, alone=48, prizes=14086)
door(23, "Number Eleven", "Number Eleven", 3933, [-2149, -33.5, 992], 2.0, hall, "bs_random_encounter_01", (24, [2]), scale=1.2)
hall["entry"]["starter"]["at"] = [-2149, -33.5, 992]

quest(24, "Number Eleven", nobody,
      "Go with Nobody's coat to the door in Blackspore and take the key from Number Eleven.",
      "It asked for me? Nobody was asked for! I have not been so nervous in three hundred years.<br><br>"
      "I am too old for the walk. But take <b>my coat</b>. Show it to the door in Blackspore. And go in a <b>fighting job</b>. Your map knows the way.",
      [talk(door_voice, "Show Nobody's coat to the door in Blackspore", [
          ("Five buttons. One coat. No name in it. So it is true. Please step aside, I will call Number Eleven. I am so sorry.", "I am ready!")]),
       win(3530004, "Fight Number Eleven beside the door, west"),
       talk(door_voice, "Go back to the polite door", [
           ("Number Eleven is absent. That has never happened. There is a gap in my list. It is... quiet. It is nice.", "Where does the key fit?"),
           ("Not here. I am only a letter box. The room that counts lies deep under Briarheart, below the seal.",
            [("Why do you help me?", [("You said thank you. In a thousand years, that was visitor number one.", "Thank you, door.")]),
             ("Is this a trap?", [("Everything is a trap. But this one is open.", "Thank you, door.")])])]),
       talk(nobody, "Tell Nobody in Sanctuary about the key", [
           ("You beat Number Eleven? In my coat? Look, it has a new hole. I like it. Now show me the key!", "Tally is carrying it."),
           ("Tally? Our Tally? Who drops everything?", "He asked so nicely.")])],
      "Then we have a key and a Tally. Let us hope that we still have both.<br><br>"
      "Do you hear that? Somebody is running up here, and he is <b>dripping</b>. Talk to me again in a moment.", coins=35)

quest(25, "The Key That Swam", nobody,
      "Tally only wanted to carry the key. Now a fish has it. Fish in Brambleback's Bayou.",
      "It was Tally. He held the key over the water, to look at it from below. A fish looked at it, too. From closer.<br><br>"
      "<b>Catch the fish that swallowed it</b>. It swims in Brambleback's Bayou. After that we go to Briarheart. Your map knows the way.",
      [game(597, "Fish in Brambleback's Bayou (Games window, Fishing)"),
       talk(nobody, "Tell Nobody that you have the key", [
           ("You caught it! Is that a bite in the key?", "The fish liked it."),
           ("Good. That is what we did, too. Nothing worked, everything was wet, and somebody had lunch on the orders.", "And you won."),
           ("And we won. It never understood us. You cannot count on people like us.", "Nobody can!"),
           ("Ha! You are getting good at this. Now go to Briarheart. I wrote some letters, and you will meet old friends.", "I am on my way!")]),
       talk(mumble, "Find Corporal Mumble at the castle of Briarheart", [
           ("YOU HAVE THE KEY! I mean: you have the key. Why does it smell of fish?", "Long story.")])],
      "I like long stories! But the lady is counting, and she is getting tired.<br><br><b>Talk to me again.</b> There are some people here for you. And a goat.",
      coins=25)
