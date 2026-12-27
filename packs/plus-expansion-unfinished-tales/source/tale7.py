"""Tale 7, The Other Half: Sanctuary and Briarwood. It carries on after "The Queen's Last Hope" (3000050).

What the original left open: the Gloam Overlord is sealed away, but he has Darkthorne's half of the Heartseed (4420116,
5100071, 5100598). Darkthorne is Princess Lavender, exiled on Geoffrey's word (91604), and the Queen says that she let
him destroy her family (3000050); the sisters never meet. They are twins (93596).
Nobody knows who the heroes of the Unbinding were, but a few members of the Gloam Council sent coded messages to warn the
others (37885, 37889). Feldman wants a story (3000310). Lorna whittles in the quiet below the caverns, and Spinnerette has lost a sister to corruption (3957335).

Ours (R): the heroes were those same council members, and they asked not to be named. The seal stays shut at the end:
the dungeon under Briarheart (another pack) plays behind it, before or after this tale. The chugawugs' exile is not
settled here; another tale does that."""
from pack import *

tale(7)
QUEENS_LAST_HOPE = 3000050
VALERIAN, DARKTHORNE, CHUGUG, SPINNERETTE = 9500000519, 9000000067, 9000000268, 9500000218
TORI, LORNA, FELDMAN, FLITTER = 9500000541, 9500000505, 9500000476, 9000000091
HOLE, MIDDLE = [35.5, -30.79, 2825], [-674.5, -67.87, 2018.5]

pickup("note", "Old Folded Note", 584, 60, [  # one behind each of the first five murals of the Memorial Caverns
    [-970.8, -35.26, 365.7], [-1017.1, -34.09, 375.2], [-1059.1, -32.14, 357.0], [-1081.7, -31.86, 316.6], [-1076.4, -30.31, 269.5]])
pickup("shoot", "Green Shoot", 3562, 70, [
    [70, -30.0, 2806], [60, -30.0, 2845], [38.8, -30.0, 2839.7], [28.5, -30.56, 2825], [56.5, -30.65, 2804], [35.8, -30.0, 2842.7]], scale=1.4)

crown = item(90, "Third Paper Crown", "Two princesses made three crowns: one for each of them, and one for whoever comes to play. It shines like a real one.", 2610)

quest(1, "The Letter in the Drawer", VALERIAN,
      "Queen Valerian has a letter from her sister and hasn't answered it. Find out what's wrong with the Heartseed.",
      "This letter is from Briarheart. <b>\"I was able to seal him away, but I lost my half of the Heartseed.\"</b> My sister wrote that. I put it in a drawer.<br><br>"
      "Since then, our own half has been humming at night. Please go down into the <b>Memorial Caverns</b> and ask <b>Lorna</b>. She sits right below it.",
      [talk(LORNA, "Ask Lorna, deep in the Memorial Caverns", [
          ("Humming? You hear it too? I come down here for the quiet! First the rambling upstairs, and now the ceiling sings.", "When does it hum?"),
          ("Every night. And listen to this. I put my chess pieces on the floor, and in the morning they've all moved a little. Always the same way.",
           [("Which way?", [("Toward Briarwood. Every single pawn. Even the king, and he never goes anywhere.", "I'll tell the Queen.")]),
            ("Is it a ghost?", [("I asked. No answer. So it isn't a ghost, or it's a rude one. They all slide toward Briarwood.", "I'll tell the Queen.")])])]),
       talk(VALERIAN, "Tell Queen Valerian what Lorna said", [
           ("Toward Briarwood. So our half is looking for the other one. It can't do anything but lean.", "Did you answer her?"),
           ("I've started nine times. \"Dear Lavender\" is as far as I get. What do you write to a sister whom you sent away?",
            [("Write \"I'm sorry\".", [("That's the shortest letter I've never written.", "What about the Overlord?")]),
             ("Write about the weather.", [("That was number four. It was a very long letter about rain.", "What about the Overlord?")])]),
           ("He has her half, behind her seal. And yet, somebody beat the Gloam once before. How? Nobody remembers.", "Somebody must know!")])],
      "Then let's look where we keep what we do remember.<br><br><b>Talk to me again</b>, and I'll send you to the murals.",
      follows=[QUEENS_LAST_HOPE], coins=10, stars=125)

quest(2, "Five Walls and No Names", VALERIAN,
      "The murals tell of heroes who broke the Gloam's machine, but not who they were. Ask Tori why.",
      "There are eight murals in the Memorial Caverns. The fifth one shows the heroes who broke the Gloam's great machine. I've walked past it all my life.<br><br>"
      "I never asked who they were. Please ask <b>Tori</b>. She knows every stone down there.",
      [talk(TORI, "Ask Tori in the Memorial Caverns", [
          ("Who the heroes were? That's the question that every child on the tour asks. And I have to say: we don't know.", "Not even one name?"),
          ("Not one. The painter put down every leaf and every cloud. But the heroes have no names, and he painted them from behind.", "On purpose?"),
          ("I've always thought so! And there's a draft behind the first five murals. As if somebody had left a gap there.", "I'll take a look.")]),
       collect("note", 5, "Find the old notes at the first five murals"),
       talk(TORI, "Show Tori the notes", [
           ("They were behind the murals? All this time? I've dusted those frames every single Tuesday!", "What do they say?"),
           ("That's just it. These are letters, but no words. Wait. The tour! \"A few brave Gloam members sent coded messages to warn the others.\"", "These are the messages!"),
           ("The real ones! Oh, I need to sit down. We only get free coffee every third Thursday, and I need it now.",
            [("Can you read them?", [("No. The letters are all the wrong way around. But I know somebody who works like that all day long.", "Who?")]),
             ("Breathe, Tori.", [("I'm breathing! The letters are all the wrong way around. And I know who works like that all day long!", "Who?")])])])],
      "<b>Feldman</b>, who wants to be a famous journalist. If you set a newspaper, you set every line backward.<br><br><b>Talk to me again</b>, and take the notes with you. Carefully!",
      coins=10, stars=125)

quest(3, "Read It Backward", TORI,
      "Bring the coded messages to Feldman. He can read backward writing.",
      "Feldman stands out in the city, <b>south of here</b>. Don't let him eat over the notes.<br><br>"
      "And whatever they say, the Queen should hear it first. Before he prints it!",
      [talk(FELDMAN, "Let Feldman read the notes", [
          ("Backward writing? I read that faster than forward. Give them here. Is it juicy? Please say it's juicy.", "It's very old."),
          ("\"We are of the Council, and we helped to build it. We were wrong. It must be broken, and we know where it will break.\"", "They were Gloam?"),
          ("Hold on. The next one. \"Those who build a thing know its weakest place. So it has to be us. Get everybody else to safety.\"",
           [("They were the heroes!", [("The heroes were from the Gloam Council? That's the biggest story I've ever held!", "Read the last one.")]),
            ("Why did nobody say so?", [("Because of the last note, I'd bet. Oh. Oh, it's a sad one.", "Read the last one.")])]),
          ("\"Don't put our names on a wall. We don't want thanks for mending what we broke. Write only this: it can be mended.\"", "It can be mended."),
          ("You know what? I won't print it. I can't sell a story that asks me not to. My nose itches. That's all.", "Thank you, Feldman.")]),
       talk(VALERIAN, "Tell Queen Valerian what the notes say", [
           ("They built it. And then they stood up and said: we were wrong. In front of everybody.", "And they mended it."),
           ("My sister tried to warn me about Geoffrey. I believed him, because it was easier. I built that wall myself.",
            [("It can be mended.", [("Those five knew where their work would break. I know it, too. It breaks at \"I'm sorry\".", "Letter number ten?")]),
             ("He fooled everybody.", [("He did. But only one of us could send her away, and I did it with my own pen.", "Letter number ten?")])])])],
      "Letter number ten. It's four words long, and it took me years.<br><br><b>Talk to me again.</b> I don't trust anybody else with it.",
      coins=15, stars=150)

quest(4, "Letter Number Ten", VALERIAN,
      "Take the Queen's letter to her sister Darkthorne in Briarheart. Ask Spinnerette in Briarwood for the way.",
      "Nobody has carried a letter from this palace to Briarheart for years. <b>Flitter</b> at the Post Office has to stamp it, or it doesn't count.<br><br>"
      "Then go into the Briarwood. It's a long way, so stop at <b>Spinnerette's</b>. She's a big spider with very good manners.",
      [talk(FLITTER, "Let Flitter at the Post Office stamp the letter", [
          ("To Briarheart? I don't have a stamp for Briarheart! I only have \"Return to sender\".", "Who wanted that?"),
          ("Geoffrey. Every letter from the Queen's sister had to go back. There were a lot of them. I thought the Queen knew!",
           [("She didn't know.", [("Oh no. Oh no! Then she thinks that her sister never wrote.", "Stamp this one, please.")]),
            ("How many letters?", [("One every birthday. They're twins, so it's the same day! I always thought that was sweet. Oh, I feel terrible.", "Stamp this one, please.")])]),
          ("Look, I've cut the stamp in half. Now it only says \"To sender\". No, wait. Now it's a heart. That'll do!", "That'll do!")]),
       talk(SPINNERETTE, "Stop at Spinnerette's in Briarwood, far north-east", [
           ("Walk softly, please. The ground has been pulling at my threads for days. Something is growing under Briarwood.", "What is it?"),
           ("Roots. They come from Briarheart, and they pull toward Sanctuary. What do you have there? It smells of ink and worry.", "A letter to a sister."),
           ("I had a sister. We stopped talking, and then it was too late to start again. Walk quickly, little one.", "I'll hurry.")]),
       talk(DARKTHORNE, "Give Darkthorne the letter in Briarheart, north-east", [
           ("From my sister? She never answered. Not once, in all these years.", "Geoffrey sent them back."),
           ("(She opens the letter and reads it. Then she reads it again.) \"I'm sorry. Come home.\" That's all?",
            [("It took her ten tries.", [("Ten? She always did her homework at the last minute. And then she cried on it. Look, here.", "That's a tear.")]),
             ("Isn't it enough?", [("It's rather a lot, for four words.", "She means it.")])])])],
      "I can't come home. If I walk away, nobody watches the seal, and he still has my half of the Heartseed in there.<br><br>"
      "But something has changed since yesterday. <b>Talk to me again</b>, and look at the ground.", coins=20, stars=175)

pulse = {"kind": "burst", "at": "target", "range": 16, "radius": 3.5, "hit": 1.4, "windup_ms": 400, "land_effect": 15626,
         "note": "(R) The Unfinished Tales: Rootfang breaks out of the ground where the player stood. Timing and size chosen by us; the effect is the client's."}
attacks["tales_rootfang"] = pulse
rootfang = {
    "definition_id": foe(20), "name": "Rootfang", "name_id": label("Rootfang"), "model_id": 3958, "rank": "boss", "boss": True, "max_health": 95000, "scale": 1.6,
    "behaviour": {"notice": 60, "chase_limit": 90, "move_speed": 5.0, "stance": {"move": "chase", "attack": "melee"}, "rules": [
        {"id": "below", "when": {"every": {"ms": 11000, "first_ms": 8000}}, "if": [{"target_within": 16}], "do": [
            {"telegraph": {**say("The ground is shaking under you! Move!", "notice_red"), "ms": 2000, "attack": "tales_rootfang"}}]},
        {"id": "dig", "when": {"health_below": {"pct": 66}}, "once": True, "do": [
            {"relocate": {"to": "away", "min": 10, "max": 16, "effect": "smoke"}}, {"signal": {"name": "dig"}}]},
        {"id": "dig_again", "when": {"health_below": {"pct": 33}}, "once": True, "do": [
            {"relocate": {"to": "away", "min": 10, "max": 16, "effect": "smoke"}}, {"signal": {"name": "dig_again"}}]}]}}
young = {"definition_id": foe(21), "name": "Little Rootfang", "name_id": label("Little Rootfang"), "model_id": 3958, "rank": "minion", "scale": 0.6,
         "behaviour": {"notice": 40, "chase_limit": 90, "move_speed": 5.0, "stance": {"move": "chase", "attack": "melee"}}}
BITER = "bw_random_encounter_03"
biter = fight(
    1, "Something's Eating the Roots", "Rootfang came through the seal to eat the roots of the Heartseed. When the ground shakes under you, move away. "
    "It digs itself away twice, and then its young come out. Go after it!", 39979,
    {"zone": 1247, "arena": BITER, "arrive": [140.78, 0.74, 140.22], "exit_door": [139.73, 1.09, 148.3]},
    {"rootfang": rootfang, "young": young},
    {"boss": {"definition": "rootfang", "at": [118.46, 0.73, 153.0], "heading": 1.571, "boss": True}},
    {"holes": [[129.78, 0.79, 154.93], [114.92, 0.07, 172.05], [108.84, 0.84, 145.34]]},
    [{"id": name, "when": {"signal": {"name": name}}, "spawn": [{"definition": "young", "count": 3, "at": "holes"}]} for name in ("dig", "dig_again")],
    [{"id": "boss", "kind": "defeat", "text_id": battle("Defeat Rootfang"), "target": {"actor": "boss"}, "primary": True}],
    [{"id": name, "when": {"signal": {"name": name}}, "do": [say("It dug itself away! Go after it!", "notice_yellow")]} for name in ("dig", "dig_again")],
    {"definition": "rootfang", "at": HOLE, "roam": 0}, 5, level=18, difficulty=5, alone=36, prizes=14104)
door(20, "Something's Eating the Roots", "Rootfang", 3958, HOLE, 0.0, biter, BITER, (5, [3]))

quest(5, "What Grows in the Dark", DARKTHORNE,
      "Green shoots are coming up around Briarheart. Find out where they come from, and defeat what's eating them.",
      "Do you see the green shoots? Yesterday there weren't any. Nothing ever grows this close to the seal.<br><br>"
      "Please <b>pick five of them</b> around the castle. I'd do it myself, but if I move, the guards panic.",
      [collect("shoot", 5, "Pick green shoots around the castle"),
       talk(DARKTHORNE, "Bring Darkthorne the green shoots", [
           ("They're warm. And they hum! I know this hum. I slept beside it for years.", "It's your Heartseed!"),
           ("The Overlord put it in the dark and thought that it was his. But it's a seed. He gave it earth, and it did what seeds do.",
            [("It's growing!", [("Right under his nose! I wish I could see his face.", "Look, this one's bitten.")]),
             ("He planted it himself?", [("The greatest villain of Sacred Grove, and he's a gardener. I'll never let him forget that.", "Look, this one's bitten.")])]),
           ("You're right. Something's eating them. It must've slipped through while I read the letter. I hope you brought your best weapon. It's right behind you, by the way.", "WHAT?")]),
       win(3530701, "Defeat Rootfang near the castle"),
       talk(DARKTHORNE, "Go back to Darkthorne", [
           ("That was loud. The guards want to know if you do birthdays. Now listen to the roots!", "They all lean one way."),
           ("Toward Sanctuary. And you say that the other half leans this way? Then they're calling each other.", "They want to meet!")])],
      "If both halves are called at the same time, mine could come up by itself. The seal could stay shut!<br><br>"
      "But it takes two to call. One from each half. <b>Talk to me again.</b> I need a minute. Or a year.", coins=25, stars=175)

quest(6, "You Go First", DARKTHORNE,
      "The sisters have to meet, and neither of them wants to go first. Find a place that suits them both.",
      "I can't go to the palace. Half the city would run away from me, and the other half would throw things.<br><br>"
      "And she can't come here. My soldiers have practiced for years to keep her out. Ask <b>Captain Chugug</b>. He's sensible.",
      [talk(CHUGUG, "Ask Captain Chugug what to do", [
          ("Lady Darkthorne asks ME? She must be very nervous. She polished the same window three times this morning.", "Where could they meet?"),
          ("When two of my soldiers quarrel, I put one stool between them. Not at his tent, and not at the other's. In the middle.", "In the middle!"),
          ("Then each one walks half the way. Nobody has won, and nobody has lost. And I get my stool back.", "Thank you, Captain!")]),
       talk(SPINNERETTE, "Ask Spinnerette, who lives halfway, south-west", [
           ("Two sisters, here at my tree? It would be an honor. I'd even sweep the web.", "You don't mind?"),
           ("I mind the ones who never came. Tell them it's easy to find. The big roots meet beside my tree. Even the ground wants it.", "I'll tell the Queen!")]),
       talk(VALERIAN, "Tell Queen Valerian in Sanctuary, far south-west", [
           ("She read it? What did she say? How did she look? Did she laugh at my handwriting?",
            [("She found the tear.", [("Oh dear. I'd hoped it would pass for rain.", "She wants to meet you.")]),
             ("She kept the letter.", [("She kept it. She kept it! I sent hers all back, and she kept mine.", "She wants to meet you.")])]),
           ("At a spider's tree, exactly in the middle? That's either very wise or very strange.", "It was a captain's idea."),
           ("A queen doesn't walk into the Briarwood alone. But a sister does.", "Shall we practice?")])],
      "Yes! Yes, please. I've given a hundred speeches, and I don't know how to say hello.<br><br><b>Talk to me again.</b>", coins=20, stars=150)

quest(7, "How to Say Hello", VALERIAN,
      "Practice with Queen Valerian, and then see to it that both sisters really come.",
      "Good. You're Lavender. Stand up straight. No, not like that, she always slouched.<br><br>"
      "Now <b>wave at me</b>, as if you hadn't seen me for years. <b>Then we'll talk.</b> I mean, then she and I will talk. Oh, I'm so nervous!",
      [emote(143, [-1054.1, 4.63, 305.7], "Wave at Queen Valerian: type /wave"),
       talk(VALERIAN, "Practice with Queen Valerian", [
           ("\"Dear sister, on behalf of the crown and the city...\" No. That's a speech for a new bridge.",
            [("Just say hello.", [("Hello. Hello? HELLO! It gets worse every time I say it.", "What do you want to say?")]),
             ("Try it with a joke.", [("\"Knock, knock.\" \"Who's there?\" \"The one who sent you away.\" No. Not that one.", "What do you want to say?")])]),
           ("That I've kept her room just as it was. That I've eaten breakfast across from an empty chair, every day.", "Say exactly that."),
           ("Look, I still have this. It's a paper crown. We made three of them when we were little.", "Three?"),
           ("One for her, one for me, and one for whoever comes to play. She's lost hers by now, I'm sure. Go ahead. I'm right behind you. Almost.", "See you there!")]),
       talk(SPINNERETTE, "Go to Spinnerette in Briarwood, far north-east", [
           ("Psst. Quietly! They're both here already.", "Both? Where?"),
           ("One's behind the left tree, and one's behind the right tree. Each of them is waiting for the other to go first.", "Oh no."),
           ("It's been an hour. I have eight eyes, and I don't know which way to look.",
            [("I'll go first, then.", [("That's how it always works. Somebody has to be the third.", "All right, let's go!")]),
             ("Can't you push them?", [("With all eight legs. But I'd rather they came by themselves.", "All right, let's go!")])])])],
      "They're where the roots meet, and it's humming so loudly there that my web is singing. That's the seed. It knows that they've come.<br><br>"
      "But I feel something else down there, too. Something cold. <b>Talk to me again</b>, and hurry!", coins=15, stars=150)

VAL, DARK, BOSS, SEED = ({"on": f"actor:{name}"} for name in ("valerian", "darkthorne", "boss", "seed"))
attacks["tales_overlord"] = {
    "kind": "burst", "at": "self", "radius": 6.5, "hit": 1.6, "windup_ms": 500, "animation": 1133, "effect": 5622, "land_effect": 15626,
    "note": "(R) The Unfinished Tales: the shadow lets go of all its cold at once. Timing and size chosen by us; the animation and the "
            "effects are the client's, as geoffrey_dark_burst has them."}
shadow = {
    "definition_id": foe(30), "name": "The Overlord's Shadow", "name_id": label("The Overlord's Shadow"), "model_id": 3972, "rank": "dungeon_boss", "boss": True,
    "max_health": 110000, "tags": ["shadow"], "behaviour": {"notice": 60, "chase_limit": 90, "move_speed": 4.5, "stance": {"move": "chase", "attack": "melee"}, "rules": [
        {"id": "hello", "when": {"spawned": {"after_ms": 900}}, "once": True, "do": [say("The seed is MINE. I planted it. I even watered it!")]},
        {"id": "cold", "when": {"every": {"ms": 12000, "first_ms": 9000}}, "if": [{"target_within": 10}], "do": [
            {"telegraph": {**say("It's getting cold around him! Step back!", "notice_red"), "ms": 2000, "attack": "tales_overlord"}}]},
        {"id": "first", "when": {"health_below": {"pct": 66}}, "once": True, "do": [
            say("She sent you away, Lavender. Have you forgotten?"), {"signal": {"name": "doubt_one"}}]},
        {"id": "second", "when": {"health_below": {"pct": 33}}, "once": True, "do": [
            say("She'll do it again, Valerian. They always do."), {"signal": {"name": "doubt_two"}}]}]}}
hound = {"definition_id": foe(31), "name": "Gloam Hound", "name_id": label("Gloam Hound"), "model_id": 177, "rank": "minion",
         "behaviour": {"notice": 40, "chase_limit": 90, "move_speed": 5.2, "stance": {"move": "chase", "attack": "melee"}}}


def sister(number, name, model):
    return {"definition_id": foe(number), "name": name, "name_id": label(name), "model_id": model, "rank": "object", "side": "ally",
            "nameplate": "normal", "interact": {"cursor": 5}}


half = {"definition_id": foe(34), "name": "The Other Half", "name_id": label("The Other Half"), "model_id": 3562, "rank": "object", "side": "ally",
        "scale": 2.5, "nameplate": "normal", "interact": {"goal": "seed", "cursor": 5, "single_use": True}}
ALIVE = {"tag_alive": {"tag": "actor:boss", "min": 1}}


def doubt(name, phase, queen, princess, pause):
    """He makes them doubt, and nothing can hurt him until first one and then the other has said what was never said.
    When nobody clicks, Darkthorne answers `pause` ms after the seed, so that Valerian can finish. That waits for a
    signal and in a phase of its own (`slow`): once he's down or doubts again, the answer isn't said anymore."""
    together = [{"phase": {"n": 0}}, {**DARK, **say(princess)}, {**SEED, "effect": {"id": 5386}, "wait_ms": 700},
                {**BOSS, "set": {"invulnerable": False}}, {**BOSS, "status": {"id": "stun", "to": "self", "ms": 6000}},
                say("The seed answers them! Now!", "notice_green")]
    _, answer, *seed = together
    signal, late, last, slow = f"doubt_{name}", f"late_{name}", f"answer_{name}", phase + 4
    return [
        {"id": signal, "when": {"signal": {"name": signal}}, "do": [
            {**BOSS, "set": {"invulnerable": True}}, {"phase": {"n": phase}},
            say("Nothing can hurt him now! Click Valerian first, then Darkthorne!", "notice_yellow"),
            {"signal": {"name": late}, "wait_ms": 16000}]},
        {"id": f"queen_{name}", "when": {"talked": {"tag": "actor:valerian"}}, "if": [{"phase": phase}, ALIVE], "do": [
            {"phase": {"n": phase + 1}}, {**VAL, **say(queen)}, say("Now Darkthorne!", "notice_yellow")]},
        {"id": f"princess_{name}", "when": {"talked": {"tag": "actor:darkthorne"}}, "if": [{"phase": phase + 1}, ALIVE], "do": together},
        {"id": f"slow_{name}", "when": {"signal": {"name": late}}, "if": [{"phase": phase}, ALIVE], "do": [
            {**VAL, **say(queen)}, {"phase": {"n": slow}}, *seed, {"signal": {"name": last}, "wait_ms": pause}]},
        {"id": last, "when": {"signal": {"name": last}}, "if": [{"phase": slow}, ALIVE], "do": [answer]},
        {"id": f"half_{name}", "when": {"signal": {"name": late}}, "if": [{"phase": phase + 1}, ALIVE], "do": together}]


ROOTS = "bw_random_encounter_02"
meeting = fight(
    2, "Where the Roots Meet", "The Overlord's Shadow makes the sisters doubt each other, and then nothing can hurt him. "
    "Click Valerian first, then Darkthorne: when both have spoken, he can be hurt again!", 39979,
    {"zone": 1246, "arena": ROOTS, "arrive": [120, 2.96, 120], "exit_door": [116.34, 2.29, 123.92], "heading": [0.4191, 0, 0.908]},
    {"shadow": shadow, "hound": hound, "valerian": sister(32, "Queen Valerian", 400), "darkthorne": sister(33, "Darkthorne", 353), "half": half},
    {"boss": {"definition": "shadow", "at": [130, 0.57, 141], "heading": -2.7, "boss": True},
     "valerian": {"definition": "valerian", "at": [119.71, 1.2, 141.03], "heading": 1.571},
     "darkthorne": {"definition": "darkthorne", "at": [138.48, 1.35, 138.04], "heading": -1.571},
     "seed": {"definition": "half", "at": [134, 0.6, 145], "heading": 0.0, "guarded_by": "shadow", "guarded_text_id": battle("Not yet! Get rid of the Shadow first!")}},
    {"dark": [[147.7, -0.86, 176.8], [156.35, 0.4, 146.09]]},
    [{"id": "first", "when": {"signal": {"name": "doubt_one"}}, "spawn": [{"definition": "hound", "count": 2, "at": "dark"}]},
     {"id": "second", "when": {"signal": {"name": "doubt_two"}}, "spawn": [{"definition": "hound", "count": 2, "at": "dark"}]}],
    [{"id": "boss", "kind": "defeat", "text_id": battle("Defeat the Overlord's Shadow"), "target": {"actor": "boss"}, "primary": True},
     {"id": "seed", "kind": "collect", "text_id": battle("Click the Other Half and free it from the ground"),
      "target": {"pickup": "seed", "actor": "seed"}, "count": 1, "primary": True}],
    [{"id": "met", "when": {"fight_started": {"after_ms": 3500}}, "once": True, "do": [
        {**VAL, **say("Lavender! Behind you!")}, {**DARK, **say("Hello to you, too!"), "wait_ms": 2500}]},
     *doubt("one", 1, "I kept your room. I should've asked you. I only asked HIM.", "I wrote every birthday. I should've come and knocked.", 3300),
     *doubt("two", 3, "I'm sorry, Lavender. I'll say it every day.", "I heard you the first time. I'm sorry, too!", 2400),
     {"id": "gone", "when": {"objective_done": {"id": "boss"}}, "once": True, "do": [
         {**DARK, **say("He's only a shadow. The rest of him stays behind my seal.")},
         {**say("The Other Half is coming up! Click it!", "notice_green"), "wait_ms": 1500}]},
     {"id": "seed", "when": {"talked": {"tag": "actor:seed"}}, "once": True, "do": [
         {**DARK, **say("It's coming loose! Pull, Valerian!")}, {**VAL, **say("I AM pulling!"), "wait_ms": 3000},
         {**DARK, **say("You were always bad at gardening."), "wait_ms": 3000}, {**VAL, **say("I missed you so much."), "wait_ms": 3000},
         {"credit": {"id": "seed"}, "wait_ms": 3500}]}],
    {"definition": "half", "at": MIDDLE, "roam": 0}, 8, level=18, difficulty=5, alone=55, prizes=14104)
door(21, "Where the Roots Meet", "Where the Roots Meet", 3562, MIDDLE, 0.0, meeting, ROOTS, (8, [1]), scale=3.0)

quest(8, "The Other Half", SPINNERETTE,
      "Go to the place where the roots meet. Help the two sisters call the other half of the Heartseed.",
      "Go to <b>the great green shoot beside my tree</b> and touch it. That's where the roots meet, and that's where they are. Go in a <b>fighting job</b>, and bring your best weapon.<br><br>"
      "Whatever's down there wants them to keep quiet. Don't let it! <b>Make them talk to each other.</b>",
      [win(3530702, "Touch the great green shoot beside Spinnerette's tree"),
       talk(SPINNERETTE, "Tell Spinnerette how it went", [
           ("I felt it! Every thread rang like a bell. And then I heard somebody laugh. Two somebodies.", "They pulled it out."),
           ("Then they did what my sister and I never did. I'll keep that spot swept. For anybody who needs a middle.", "That's a good idea.")]),
       talk(DARKTHORNE, "Visit Darkthorne in Briarheart, north-east", [
           ("Listen. My half is back where it belongs. It hums, and it's a little out of tune. I like it.", "And the seal?"),
           ("Shut tight. He's shouting that somebody stole his plant.",
            [("Will you go home?", [("I am home. But there's a chair at a breakfast table that isn't empty on Sundays anymore.", "That's wonderful!")]),
             ("Do I call you Lavender?", [("She does. Everybody else may ask me again in a year. I'm still getting used to it.", "That's wonderful!")])]),
           ("Take this to my sister. It's the second crown. I've had it on me the whole time. Under the hood.", "I knew it!")]),
       talk(SPINNERETTE, "Rest at Spinnerette's on the way, south-west", [
           ("Look at the ground, little one. Where they stood, there's grass. And one flower. It's a crooked one.", "It's perfect."),
           ("Off you go. It's still a long way, and a queen's waiting at the window. She thinks nobody can see her.", "Goodbye, Spinnerette!")]),
       talk(VALERIAN, "Bring Queen Valerian the second crown, far south-west", [
           ("She had it under the hood? All these years? Then she was never really gone.", "Neither were you."),
           ("I asked Tori to write one more line under the fifth mural. No names. They didn't want any.", "What does it say?"),
           ("\"They broke it. Then they said so. Then they mended it.\" The children should know that it works in that order.", "It does.")])],
      "We made three of these. One for her, one for me, and one for whoever comes to play.<br><br>You came. This one's yours.<br><br><b>The End.</b>",
      coins=30, stars=225, things=[(crown, 1)])
