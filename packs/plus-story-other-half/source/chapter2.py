"""Chapter 2, The Quiet Castle: Briarwood. Why Darkthorne never leaves her place, and who was at the shrine that night."""
from pack import *
from chapter1 import mumble, nobody

CHUGUG, DARKTHORNE = 9000000268, 9000000067  # both stand in the castle for everybody, whatever their other stories say
BRIAR = ("Briarwood", 2)

voice = person(10, "Voice Behind the Seal", 3965, [-30, -3.3, 2892], 0.8, "WHO KNOCKS? NOBODY EVER KNOCKS.", BRIAR,
               gate={"after_completed": 9})
pickup("clue-print", "Paper With a Tiny Footprint", 584, 10, [[70, -30.0, 2806]])
pickup("clue-hand", "Stopped Little Clock", 4611, 11, [[60, -30.0, 2845]], scale=0.35)
pickup("clue-biscuit", "Biscuit With Sixty Bites", 4752, 12, [[29, -34.02, 2801]])

quest(8, "Please Whisper", mumble,
      "Find out why everybody in Briarheart whispers, and why Darkthorne does not answer letters.",
      "(whispering) She stands there and counts. Day and night! And nobody may ask.<br><br>"
      "(whispering) Ask <b>Captain Chugug</b>. He will say that nothing is wrong. Then you know that something is wrong.",
      [talk(CHUGUG, "Ask Captain Chugug why the castle whispers", [
          ("(whispering) Nothing is wrong! Who says that something is wrong?",
           [("Nobody.", [("(whispering) Nobody knows? Then the secret is out!", "What secret?")]),
            ("You did, just now.", [("(whispering) Argh. I am a soldier, not a liar.", "What secret?")])]),
          ("(whispering) Go to her. But do not say a number! If she loses her place, we are all in trouble.", "I will be careful.")]),
       talk(DARKTHORNE, "Speak to Darkthorne. Do not say a number!", [
           ("Nine thousand and four. Nine thousand and five. Nine thousand and...",
            [("Seven!", [("SEVEN? No! Six. SIX. Do not do that again, my friend.", "Sorry!")]),
             ("(Say nothing.)", [("Six. Thank you. Most people shout seven. It is terrible.", "You are welcome.")])]),
           ("Behind the seal something counts down. So I count up. As long as we disagree, the seal stays shut.", "And if you stop?"),
           ("Then it gets to zero. I cannot leave this spot. Not for a letter, not for a sandwich.", "I will help you!"),
           ("Then find my half of the Heartseed. The counting began the night it was stolen. Nine thousand and seven...", "I will find it.")]),
       talk(mumble, "Go back to Corporal Mumble", [
           ("(whispering) You look pale. Did she say it? She said it. I stood guard at the shrine that night.", "What did you see?")])],
      "(whispering) The insides of my eyelids.<br><br>(whispering) But I want to make it good again! <b>Talk to me again.</b> We will look for clues.", coins=20)

quest(9, "Three Small Clues", mumble,
      "Look for clues around the castle: who stole Darkthorne's half of the Heartseed?",
      "(whispering) I did not sleep that night! I rested my eyes. Loudly.<br><br>"
      "(whispering) The thief left things behind, but the captain told me to touch nothing. <b>Look around the castle</b>: in the north, in the north-east and in the south.",
      [collect("clue-print", 1, "Find the clue on the north side of the castle"),
       collect("clue-hand", 1, "Find the clue behind the castle, north-east"),
       collect("clue-biscuit", 1, "Find the clue on the south side of the castle"),
       talk(mumble, "Tell Corporal Mumble who the thief was", [
           ("(whispering) A tiny footprint, a stopped clock, and a biscuit with exactly sixty bites. So, who was it?",
            [("The Gloam Overlord!", None), ("Tally!", None), ("The cook!", None)]),
           ("(whispering) Think of the feet. Tiny! And who counts his bites?", "Tally counts everything."),
           ("(whispering) So the seed was already gone when the Gloam Overlord came! He never had it!", "But he shouted it!")])],
      "(whispering) Then he does not know it himself! Somebody should ask him.<br><br>"
      "(whispering) He is behind the seal, near the Briarheart Caverns. The seal has a crack you can shout through. <b>I</b> have to stay here. Talk to me again, brave one!",
      coins=20)

quest(10, "The Loudest Prisoner", mumble,
      "Ask the Gloam Overlord through the crack in the seal whether he has the Heartseed.",
      "(whispering) Go <b>south-east, to the big stone that floats and glows</b> below the Briarheart Caverns. That is the seal. He cannot come out.<br><br>"
      "(whispering) But he can shout. My ears still hurt from last week.",
      [talk(voice, "Speak to the glowing stone near the caverns, south-east", [
          ("I AM THE GLOAM OVERLORD! WHO ARE YOU?",
           [("Nobody!", [("NOBODY? AGAIN? THE LAST TIME NOBODY CAME, I LOST EVERYTHING!", "Oh, really?")]),
            ("A friend of Darkthorne.", [("THE ONE WHO COUNTS? TELL HER SHE COUNTS TOO LOUD!", "You shout too loud.")])]),
          ("I HAVE THE HEARTSEED! IT IS HERE IN MY POCKET. IT IS... WAIT. IT IS IN MY OTHER POCKET.", "Is it?"),
          ("I HAVE BEEN ROBBED! ME! THAT IS NOT FAIR! I AM THE BAD ONE HERE!", "Do you count down?"),
          ("NO! I THOUGHT THAT WAS YOU. IT TICKS BELOW ME. IT IS OLDER THAN I AM. AND IT KNOWS MY NUMBER.", "Are you afraid?"),
          ("I AM NOT AFRAID! ... COULD YOU LEAVE A LIGHT ON?", "Good night.")]),
       talk(mumble, "Tell Corporal Mumble what the Overlord said", [
           ("(whispering) He has no seed, and something counts below him? Something that HE is afraid of?", "Yes. It is older.")])],
      "(whispering) Oh dear. Oh dear, oh dear.<br><br>(whispering) The captain knows more than he says. <b>Talk to me again</b>, and I will tell you how to make him talk.",
      coins=20)

quest(11, "The Captain's Bargain", mumble,
      "Captain Chugug saw something that night. He will tell you if you guard a garden for him.",
      "(whispering) The captain saw the thief run away, I am sure. But he wants a favour first. His soldiers are tired, and the plants need a guard.",
      [game(354, "Win Plants Alive! - Easy (Games window, Tower Defense)"),
       talk(CHUGUG, "Ask Captain Chugug what he saw that night", [
           ("(whispering) Every plant alive! You guard better than my whole army. Fine. I saw him.",
            [("Why did you say nothing?", [("(whispering) I was in my nightshirt. With ducks on it. Tell nobody!", "Nobody will know.")]),
             ("Thank you for telling me.", [("(whispering) It was heavy to carry. Heavier than my hat.", "I believe you.")])]),
           ("(whispering) A small one with a humming sack. He cried! He said: I am sorry, I am sorry, twelve! And he ran.", "He cried?"),
           ("(whispering) And something flew after him. White, with a finger on its lips. Since then it has been much too quiet here.", "What was it?")]),
       talk(mumble, "Ask Corporal Mumble about the white thing", [
           ("(whispering) He told you about the ducks? He never told me about the ducks!", "And the white thing?")])],
      "(whispering) That is <b>the Shush</b>. It eats every sound, and it listens for anybody who counts. We hide from it every evening.<br><br>"
      "(whispering) If somebody brave would <b>talk to me again</b>...", coins=25)

shush = {
    "definition_id": 3530201, "name": "The Shush", "name_id": label("The Shush"), "model_id": 5, "rank": "boss", "boss": True, "max_health": 9000,
    "behaviour": {"notice": 60, "chase_limit": 60, "move_speed": 4.5, "stance": {"move": "chase", "attack": "melee"}, "rules": [
        {"id": "hello", "when": {"spawned": {"after_ms": 600}}, "once": True, "do": [say("Shhh.")]},
        {"id": "shush", "when": {"every": {"ms": 12000, "first_ms": 7000}}, "if": [{"target_within": 14}], "do": [
            {"telegraph": {**say("SHHHHHH!", "red"), "ms": 1900, "attack": "half_shush"}}]},
        {"id": "echo", "when": {"health_below": {"pct": 60}}, "once": True, "do": [
            say("Who... said... that?"), {"signal": {"name": "echoes"}}]},
        {"id": "over", "when": {"died": {}}, "once": True, "do": [say("...oh. Is it allowed to be loud?"), {"yield": {}}]}]}}
echo = {"definition_id": 3530202, "name": "Stolen Echo", "name_id": label("Stolen Echo"), "model_id": 28, "rank": "normal",
        "behaviour": {"notice": 40, "chase_limit": 60, "move_speed": 5.0, "stance": {"move": "chase", "attack": "melee"}}}
attacks["half_shush"] = {
    "kind": "burst", "at": "target", "range": 16, "radius": 3, "hit": 1.4, "windup_ms": 500, "animation": 1011, "land_effect": 5450,
    "riders": [{"status": "slow", "ms": 2500}],
    "note": "(R) The Other Half: a ring of silence where the player stood. Timing and size chosen by us; the animation and effect are the client's."}
LAIR = [28, -34.4, 2800]
quiet = fight(
    2, "The Shush", "The Shush eats every sound in Briarwood. It lands where you stand, so keep moving. And when it calls the stolen echoes, "
    "set them free first!", 311,
    {"zone": 1247, "arena": "bw_random_encounter_03", "arrive": [140.78, 0.74, 140.22], "exit_door": [139.73, 1.09, 148.3]},
    {"shush": shush, "echo": echo},
    {"boss": {"definition": "shush", "at": [135, 0.5, 162], "heading": 3.0, "boss": True}},
    {"near": [[130, 0.5, 158], [145, 0.5, 160]], "ring": [[128, 0.5, 156], [147, 0.5, 158], [136, 0.5, 170]]},
    [{"id": "first", "when": {"fight_started": {"after_ms": 1500}}, "spawn": [{"definition": "echo", "count": 2, "at": "near"}]},
     {"id": "second", "when": {"signal": {"name": "echoes"}}, "spawn": [{"definition": "echo", "count": 3, "at": "ring"}]}],
    [{"id": "boss", "kind": "defeat", "text_id": battle("Make the Shush give the sounds back"), "target": {"actor": "boss"}, "primary": True}],
    [{"id": "free", "when": {"signal": {"name": "echoes"}}, "once": True, "do": [say("The stolen echoes fly up!", "notice_yellow")]}],
    {"definition": "shush", "at": LAIR, "roam": 0}, 12, alone=22, prizes=14061)
door(21, "The Shush", "The Shush", 5, LAIR, 1.0, quiet, "bw_random_encounter_03", (12, [1]))

quest(12, "The Shush", mumble,
      "The Shush eats every sound in Briarwood. Make it give them back.",
      "(whispering) It sits just <b>south of here</b>, below the castle. I can see it from here. It can hear me from there.<br><br>"
      "(whispering) Go in a <b>fighting job</b>. And when you win: could you please shout something? I miss shouting.",
      [win(3530002, "Fight the Shush below the castle, south"),
       emote(145, [42, -31.3, 2808], "Cheer beside Corporal Mumble: type /cheer"),
       talk(mumble, "Talk to Corporal Mumble. Loudly!", [
           ("HELLO! HELLO! I AM A CORPORAL! Oh, that feels good.", "HELLO!"),
           ("It dropped a little bell. There is writing on it. Property of the Last Councillor. Who is that?", "I do not know."),
           ("It says more. Number four thousand and twelve, one Shush, good condition. Somebody numbers his servants!", "I must ask Darkthorne.")])],
      "She will know. And she can hear us all again, poor lady.<br><br>Go to <b>Lady Darkthorne</b>, and then <b>talk to me again</b>. I will be here. SHOUTING.",
      coins=30)

quest(13, "What Nobody Did", mumble,
      "Ask Darkthorne who the Last Councillor is, and how the heroes beat him.",
      "Show her the bell! She stands <b>north-east of here, where she always stands</b>. She will not run away.<br><br>That was a joke. My first loud one in weeks!",
      [talk(DARKTHORNE, "Show Darkthorne the bell of the Last Councillor", [
          ("The Last Councillor. So that is who I argue with! The old machine had many parts. One could not be broken.", "Why not?"),
          ("Because it had already counted who would come. But it never counted the five heroes. They are not in its book.", "They took out their names!"),
          ("Just as my family crossed out mine. That is why it cannot see me here. I thought that was the worst day of my life.", 
           [("It was mean of them.", [("Yes. And today it saves us all. Is that not funny?", "A little.")]),
            ("Now it helps us!", [("Yes. I must tell my sister. She will hate it.", "I am sure.")])]),
          ("With my half of the seed it can start the whole machine again. Find the heroes' secret. Each family kept something.", "Whose families?")]),
       talk(mumble, "Tell Corporal Mumble where you go next", [
           ("I wrote it down for you, very loudly. A cook in Snowhill. A letter carrier in Merry Vale. A goatherd at Perry's Pasture.", "That is three."),
           ("And a sailor in Seaside, and a drummer in Wugachug. You may visit them in any order.", "I will find them all!")])],
      "The families of heroes, and they do not even know it!<br><br>Start in <b>Snowhill</b>: ask <b>Grandma Ladle</b>. Or start anywhere you like. "
      "All five are on your map now, because I drew them there. With a crayon.", coins=25)
