"""Chapter 5, The Room That Counts: Briarheart, the last battle, two sisters, and a birthday."""
from pack import *
from chapter1 import NOBODY, PENNY, TALLY, beetle, mumble, nobody, penny_up
from chapter2 import BRIAR, CHUGUG, DARKTHORNE, voice

TOGETHER = {"quest": 26, "objectives": [1, 2, 3, 4, 5]}
friends = [person(30 + i, name, model, at, heading, hello, BRIAR, gate={"after_completed": 25, "until_completed": 29})
           for i, (name, model, at, heading, hello) in enumerate([
               ("Grandma Ladle", 24, [62, -30.2, 2812], 0.6, "They have no soup here! None!"),
               ("Peck Quickstamp", 442, [60, -30.3, 2816], 0.6, "I am early. I do not know what to do with myself."),
               ("Hedda Hayward", 826, [44, -30.4, 2829], 2.0, "The goats wanted to come. I said one. They heard eleven."),
               ("Captain Barnacle Bess", 2116, [45, -30.0, 2832], 2.0, "I parked the ship. Do not ask where."),
               ("Dumdum Drubbawug", 221, [64, -30.0, 2820], 1.0, "Boom?")])]
tally_down = person(35, TALLY, 4201, [50, -30.15, 2829], 1.0, "I counted the stairs. There are too many.", BRIAR,
                    gate={"after_completed": 25, "until_completed": 29}, scale=0.7)
queen = person(36, "Queen Valerian", 400, [56, -30.4, 2822], 4.0, "I walked here. On my own feet. It is further than I thought.", BRIAR,
               gate={"quest": 29, "objectives": [2, 3]})
tally_up = person(37, TALLY, 4201, [-1306, -14.9, 342], 1.6, "Everybody came! I counted them, and then I stopped. It was nicer.",
                  gate={"after_completed": 29}, scale=0.7)
cake = person(38, "First Birthday Cake", 2090, [-1300, -14.88, 335.5], 0, "It has one candle. It would need three hundred, but they do not fit.",
              gate={"after_completed": 29})
for i, (name, model, at, heading, hello) in enumerate([
        ("Grandma Ladle", 24, [-1296, -14.95, 335], 5.4, "I made the cake. And soup. It is a soup cake. Eat!"),
        ("Peck Quickstamp", 442, [-1295, -15.0, 338.5], 4.9, "I was first! And second! I came back to be second!"),
        ("Hedda Hayward", 826, [-1295, -14.95, 332], 5.6, "The goats have eaten the invitation. They accept."),
        ("Captain Barnacle Bess", 2116, [-1305, -14.8, 334], 0.8, "I brought an anchor. As a present. It is a big present."),
        ("Dumdum Drubbawug", 221, [-1310, -14.9, 340], 1.6, "Boom boom boom! That means happy birthday, friend.")]):
    person(40 + i, name, model, at, heading, hello, gate={"after_completed": 29})  # they stay for the party

quest(26, "Friends of Nobody", mumble,
      "The families of the five heroes have come to Briarheart. Each of them brings something against the machine.",
      "HELLO! THEY ARE ALL HERE! Up at the castle, around the lady. Five families, one goat, and it is eating our flag.<br><br>"
      "<b>Talk to all five.</b> They brought you things!",
      [talk(friends[0], "Talk to Grandma Ladle at the castle", [
          ("Cold porridge. From my great-great-grandmother's recipe. Pour it into the wheels. NOT into yourself.", "Thank you!")]),
       talk(friends[1], "Talk to Peck Quickstamp beside her", [
           ("A letter for the machine. It says: we are late. It will hate that!", "Thank you!")]),
       talk(friends[2], "Talk to Hedda on the other side of the lady", [
           ("One goat bell. Ring it, and all numbers feel silly.", "Thank you!")]),
       talk(friends[3], "Talk to Captain Bess beside her", [
           ("My map. Hold it upside down. If you get lost, you are right.", "Thank you!")]),
       talk(friends[4], "Talk to Dumdum near the lady", [
           ("Boom! Drum for you. No, small one. Big one is mine. When machine goes tick, you go BOOM.", "BOOM!"),
           ("Boom boom boom! That means: come back, friend.", "I will!")]),
       talk(mumble, "Go back to Corporal Mumble", [
           ("Porridge, a letter, a bell, a map and a drum. In the army we have a word for that.", "Which word?"),
           ("LUNCH! But I think it will work.", "It worked once before.")])],
      "Five heroes, and not one sword. I am going to tell my sergeant. I am my sergeant.<br><br><b>Talk to me again.</b> The lady wants to see you.", after=[25], coins=20)

quest(27, "Cross It Out", mumble,
      "Darkthorne cannot hold the count much longer. Ask her how you can walk past the machine.",
      "The lady's voice is getting quiet. She is at ten thousand and something, and she yawned! TWICE!<br><br>"
      "<b>Go to her</b>, quickly. And then to the glowing stone below the caverns, where the way down begins.",
      [talk(DARKTHORNE, "Speak to Darkthorne", [
          ("Ten thousand and ninety. It pulls, my friend. I can hold the wheel until evening. Not longer.", "I am going down."),
          ("Then it must not see you. The Book is open on my knees. Penny sent it. Your name stands there, near the bottom.", "Mine?"),
          ("Since the day you came. Cross it out, and the machine sees Nobody. But then no book will tell what you do tonight.",
           [("Cross it out.", [("Done. How do you do, Nobody?", "Lighter!")]),
            ("Will you remember it?", [("I will. That is the only book that counts. How do you do, Nobody?", "Lighter!")])])]),
       talk(voice, "Speak to the glowing stone near the caverns, south-east", [
           ("WHO IS THERE? I HEAR STEPS, BUT I SEE NOBODY!", "Correct."),
           ("AGAIN? OH NO. ALL RIGHT. LISTEN, NOBODY. BELOW ME IS THE ROOM THAT COUNTS. IT COUNTS ME TOO.", "Do you want us to win?"),
           ("I DID NOT SAY THAT! ... THE CRACK IS ON THE LEFT. MIND YOUR HEAD.", "Thank you, Overlord."),
           ("NOBODY EVER SAID THANK YOU TO ME BEFORE. ... HA. THAT WAS A JOKE. TELL NOBODY.", "I will!")]),
       talk(mumble, "Report to Corporal Mumble", [
           ("WHO GOES THERE? I can see nobody!", "It works!"),
           ("You are INVISIBLE? No? Only for machines? Oh. I would have liked invisible.", "Next time.")])],
      "Then it is time. Drink some water. Tie your shoes. That is all they taught me about battles.<br><br>"
      "<b>Talk to me again</b> when you are ready.", coins=20)

councillor = {
    "definition_id": 3530501, "name": "The Last Councillor", "name_id": label("The Last Councillor"), "model_id": 3933, "rank": "boss", "boss": True,
    "max_health": 12000, "scale": 1.6,
    "behaviour": {"notice": 60, "chase_limit": 60, "move_speed": 3.4, "stance": {"move": "chase", "attack": "melee"}, "rules": [
        {"id": "hello", "when": {"spawned": {"after_ms": 600}}, "once": True, "do": [
            {"set": {"invulnerable": True}}, say("One. Two. Three. I hear a visitor. I see nobody.")]},
        {"id": "sweep", "when": {"every": {"ms": 12000, "first_ms": 7000}}, "if": [{"target_within": 10}], "do": [
            {"telegraph": {**say("Four. Five. Six. Please stand still.", "red"), "ms": 2000, "attack": "half_stamp"}}]},
        {"id": "wheels", "when": {"health_below": {"pct": 66}}, "once": True, "do": [{"signal": {"name": "wheels"}}]},
        {"id": "wheels_again", "when": {"health_below": {"pct": 33}}, "once": True, "do": [{"signal": {"name": "wheels_again"}}]},
        {"id": "over", "when": {"died": {}}, "once": True, "do": [say("Zero? No. Nobody... wins. How... tidy."), {"yield": {}}]}]}}
helper = {"definition_id": 3530502, "name": TALLY, "name_id": label(TALLY), "model_id": 4201, "rank": "object", "side": "ally", "scale": 0.7,
          "nameplate": "normal", "interact": {"cursor": 5}}
SEAL = [-33.8, -2.38, 2895]
BOSS = {"on": "actor:boss"}
shout = [  # it loses count, stands still for eleven seconds and can be hurt; then it begins again
    {"phase": {"n": 1}}, {"on": "actor:tally", **say("SEVEN! FORTY! A HALF!")}, {**BOSS, **say("Eleven. Eleven. Ele... Where was I?"), "wait_ms": 700},
    {"signal": {"name": "lost_count"}}]
stands = [
    {**BOSS, "set": {"invulnerable": False}}, {**BOSS, "status": {"id": "stun", "to": "self", "ms": 11000}}, say("It has lost count. Now!", "notice_green"),
    {**BOSS, **say("Never mind. From the beginning. One."), "wait_ms": 11000}, {**BOSS, "set": {"invulnerable": True}}, {"phase": {"n": 0}}]
COUNTING = [{"phase": 0}, {"tag_alive": {"tag": "actor:boss", "min": 1}}]
last = fight(
    5, "The Room That Counts", "Nothing can hurt the Last Councillor while it counts. But Tally came with you! Click him, and he shouts a wrong number. "
    "Then it loses count. Hit it!", 39242,
    {"zone": 1252, "arena": "mv_necronomicus", "arrive": [220.0, -48.77, 254.5], "exit_door": [212.0, -48.77, 253.0]},
    {"councillor": councillor, "helper": helper, "beetle": beetle},
    {"boss": {"definition": "councillor", "at": [240, -48.7, 254], "heading": -1.571, "boss": True},
     "tally": {"definition": "helper", "at": [223, -48.77, 258], "heading": 1.571}},
    {"wheels": [[232, -48.7, 246], [232, -48.7, 262], [246, -48.7, 254]]},
    [{"id": "one", "when": {"signal": {"name": "wheels"}}, "spawn": [{"definition": "beetle", "count": 3, "at": "wheels"}]},
     {"id": "two", "when": {"signal": {"name": "wheels_again"}}, "spawn": [{"definition": "beetle", "count": 4, "at": "wheels"}]}],
    [{"id": "boss", "kind": "defeat", "text_id": battle("Stop the Last Councillor"), "target": {"actor": "boss"}, "primary": True}],
    [{"id": "how", "when": {"fight_started": {"after_ms": 3000}}, "once": True, "do": [say("Click Tally! He makes it lose count.", "notice_yellow")]},
     {"id": "shout", "when": {"talked": {"tag": "actor:tally"}}, "cooldown_ms": 1000, "if": COUNTING, "do": shout},
     {"id": "by_himself", "when": {"every": {"ms": 32000, "first_ms": 26000}}, "if": COUNTING, "do": shout},
     {"id": "stands", "when": {"signal": {"name": "lost_count"}}, "do": stands}],
    {"definition": "councillor", "at": SEAL, "roam": 0}, 28, difficulty=3, alone=32, prizes=14006)
door(24, "The Room That Counts", "The Crack in the Seal", 3965, SEAL, 0.8, last, "mv_necronomicus", (28, [1]))

quest(28, "The Room That Counts", mumble,
      "Go down below the seal with Tally, stop the Last Councillor and bring back the stolen half of the Heartseed.",
      "THIS IS IT! I am not crying. I am sweating, from the eyes.<br><br>The crack is <b>beside the glowing stone, below the caverns</b>. Go in a <b>fighting job</b>. "
      "Tally is coming with you. He knows a lot of wrong numbers.",
      [win(3530005, "Go through the crack beside the glowing stone, south-east"),
       talk(tally_down, "Go back up to Tally at the castle", [
           ("Did you hear me? I said FORTY! It did not know what to do with a forty!", "You were wonderful."),
           ("And the seed! It was the heart of the whole machine. I took it out. By myself. It hums again. Do you hear it?", "I hear it."),
           ("I am going to give it back now. I took it, so I must bring it. That is the rule. I made it up just now.", "It is a good rule.")]),
       talk(mumble, "Tell Corporal Mumble that it is over", [
           ("IT STOPPED? IT STOPPED! NOBODY WON! I mean, YOU! I mean, NOBODY!", "Exactly!")])],
      "And the lady? She said: ten thousand, one hundred and... and then nothing. She stopped counting. She is <b>walking about</b>!<br><br>"
      "<b>Talk to me again</b> when you have your breath back.", coins=50)

quest(29, "Two Halves", mumble,
      "Bring the stolen half of the Heartseed to Darkthorne. Somebody else is coming, too.",
      "There is a visitor at the castle. On foot! With mud on her crown. I saluted so hard that I hit myself.<br><br>"
      "Go up to <b>Lady Darkthorne</b>. You should be there for this. And after that, look at your map: they want you in Sanctuary!",
      [talk(DARKTHORNE, "Speak to Darkthorne. She is free!", [
          ("I can hear birds. I had forgotten that they do not count anything. They just go on.", "Tally has a present."),
          ("He gave it to me already. With a biscuit. Sixty-one bites, he said. One extra, for sorry.", "And your visitor?"),
          ("My sister. We are not good at this. Would you stay a moment?", "Of course.")]),
       talk(queen, "Speak to Queen Valerian beside her", [
           ("Our family crossed out a name once. I always knew. I never said it. That was the worst part.",
            [("It saved us, though.", [("So she told me. Twice. She enjoys it far too much.", "And now?")]),
             ("You came. That counts.", [("Does it? Then it was worth the mud.", "And now?")])]),
           ("Now I have written it in again, with my own hand. Lavender. Sister. In very neat letters.", "Beautiful."),
           ("We held the two halves together, only for a moment. Did you see it? Every flower in Briarwood opened.", "I saw it!")]),
       talk(DARKTHORNE, "Say goodbye to the two sisters", [
           ("We have had our quarrels, and we will have more. But each half goes home now, and so do we.", "And the seal?"),
           ("It holds. It does not count any more. It just holds. And I may leave my place whenever I like. I shall fetch a sandwich.", "Enjoy it!"),
           ("Go home, friend. They are putting something on that empty stone in Sanctuary. I was told not to tell you.", "I heard nothing.")]),
       talk(penny_up, "Go home to Penny in Sanctuary", [
           ("You are back! Do not look at the stone! Look at me! What a nice day! What a very normal day!", "What is behind you?"),
           ("Nothing! A normal, round, sweet nothing, with a candle!", "I see.")])],
      "You see nothing! Close your eyes. Now count to... no. No counting. Just wait a moment.<br><br><b>Now talk to me again!</b>", coins=40)

quest(30, "A Birthday for Nobody", penny_up,
      "There is a party at the heroes' stone in Sanctuary, and it is three hundred years late.",
      "Surprise! Oh, you knew. Mumble? Mumble. You could hear him from here.<br><br>Nobody never had a birthday. Three hundred, and not one cake! "
      "So I wrote one into the Book: <b>today</b>. Come to the stone, and bring your dancing feet!",
      [emote(184, [-1300, -14.9, 340], "Dance at the heroes' stone: type /dance"),
       talk(tally_up, "Ask Tally how many candles there are", [
           ("One. I wanted to count them all, but Penny said one is right. It is his first.", "Did he blow it out?"),
           ("He waited for you. He said: Nobody starts without a friend.", "Then let us go!")]),
       talk(nobody, "Wish Nobody a happy birthday", [
           ("A cake. With my name on it. Look: it says NOBODY. It is spelled right and everything.", "Happy birthday!"),
           ("They asked me who should stand on the stone. The five? You? Me?",
            [("Leave it empty.", [("That is what I said. Then everybody can stand on it for a while.", "Everybody counts.")]),
             ("Put everybody on it!", [("It is a small stone. But we could take turns.", "Everybody counts.")])]),
           ("I will tell you something. I do have a name. Come closer. (He whispers it to you.)", "That is a good name!")])],
      "It is. But keep it to yourself, please. Tell Nobody.<br><br>He knows it already.<br><br><b>The End.</b> Or as Tally says: one.", coins=60)
