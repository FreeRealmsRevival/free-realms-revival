"""Tale 6, The Dojo Opens: Seaside, Lakeshore and the Pixie Nursery. It carries on after "Ninja: Restoring Honor" (3958713)
and "Defeat the Kraken" (3958736).

What the original left open: Kai hopes to rebuild the dojo and to face Mari Duskblade "when that day comes" (78919), and
"maybe one day even the Flying Dragon Dojo will open again" (5100951). He calls himself a failure as a teacher: his
students rose up, destroyed the dojo and founded the Shadow Talon (92147). Mari led them (417009), and she uses the
forbidden Withering Touch (417000). Sarah and Taka are hers. Nobody says why she did it.

Ours (R): the question that she asked and nobody answered, the first new pupil, and one evening in front of the dojo.
Mari isn't caught and doesn't come back: she goes on leading her clan in the original's quests. But she gets her answer."""
from pack import *

tale(6)
RESTORING_HONOR, DEFEAT_THE_KRAKEN = 3958713, 3958736
KAI, TY, SAKKA = 9500000592, 9000000223, 9500000766
# The original's Ghost Ninjas stand all over the front yard; ours stand at least 11 m from each of them.
AT_THE_GATE = [-1048, 16.05, -1165]
AT_THE_POND = [-1048, 16.2, -1180.5]

pickup("sword", "Wooden Practice Sword", 2037, 60, [
    [-1042, 16.65, -1209], [-1034, 16.6, -1188], [-1074, 15.95, -1167], [-1088, 16.7, -1201], [-1050, 16.6, -1202], [-1084, 16.35, -1181]])
pickup("lantern", "Dusty Lantern", 1867, 70, [
    [-1050, 16.7, -1209], [-1074, 17.0, -1216], [-1070, 16.05, -1171], [-1061, 16.35, -1183], [-1090, 16.35, -1181]], scale=1.3)

pim = person(1, "Pim Quickbroom", 241, AT_THE_POND, 0.0, "I'm going to be the first student of the Flying Dragon Dojo. I've already got a broom!")

cowl = item(90, "First Student's Cowl", "Kai kept it in a box for years, for the day the dojo opened again. It still smells a little of cedar.", 19522)

quest(1, "The First Broom", KAI,
      "Kai has the key to the old Flying Dragon Dojo, but not the courage to use it. Go and see who's sweeping up there.",
      "I said that the dojo might open again one day. It's an easy thing to say. \"One day\" never asks you to get up.<br><br>"
      "But since this morning, I hear sweeping. Up there, at <b>the old dojo on the cliff</b>. Ghosts don't sweep. Would you go and look? I'd go myself, but... would you go?",
      [talk(pim, "See who's sweeping at the old dojo", [
          ("Are you the teacher? You look like a teacher! I'm Pim. I've come for my first lesson.", "The dojo's closed, Pim."),
          ("The old man on the beach said \"one day\". So I'm waiting here until it's one day.",
           [("That can take a while.", [("I brought two sandwiches. And while I'm waiting, I can sweep.", "What have you found?")]),
            ("I like that plan.", [("Me too! Mom says that I'm stubborn. I think she means it nicely.", "What have you found?")])]),
          ("Swords! Wooden ones, all over the grass. Somebody just dropped them and left. That's very messy for ninjas.", "I'll pick them up!")]),
       collect("sword", 5, "Pick up wooden practice swords around the dojo"),
       talk(pim, "Bring Pim the practice swords", [
           ("They've got names on them! Ty. Sakka. Sarah. And this one's had its name scratched out.", "Let me see that one."),
           ("There's an M left. Who's M? And why would anybody scratch out their own name?", "I'll ask Kai.")]),
       talk(KAI, "Show Kai the sword without a name", [
           ("So it's a child with a broom. Not a ghost. I'm almost disappointed. What do you have there?", "A sword without a name.")])],
      "An M. Yes. I carved that letter myself, for the best student I ever had.<br><br>"
      "<b>Mari Duskblade.</b> Give me a moment, please. And then <b>talk to me again</b>.", follows=[RESTORING_HONOR, DEFEAT_THE_KRAKEN], coins=10, stars=125)

quest(2, "The Question", KAI,
      "Mari Duskblade was Kai's best student, and she tore the dojo down. Find out why.",
      "She leads the Shadow Talon now. For years I've told people that her power turned her head. That's how a teacher says: \"It wasn't my fault.\"<br><br>"
      "<b>Ty</b> and <b>Sakka</b> were there. Ask them what I never dared to ask. <b>Ty is in Lakeshore, far to the east.</b>",
      [talk(TY, "Ask Ty in Lakeshore about Mari", [
          ("Mari. She was better than all of us, and she worked harder than all of us. That's an annoying mix.", "What went wrong?"),
          ("She asked a question. There's a technique called the Withering Touch, and it's forbidden. She asked: \"Why?\"",
           [("What did you say?", [("I said: \"Because it is.\" I was the master of the dojo by then. I thought that was an answer.", "It isn't one.")]),
            ("That's a fair question.", [("It was. And I said: \"Because it is.\" I've thought about those three words a lot, here by the lake.", "What did she do?")])]),
          ("She asked every day for a month. And then she stopped asking. I was relieved! I should have been scared.", "I'll ask Sakka, too.")]),
       talk(SAKKA, "Ask Sakka at the Pixie Nursery, west", [
           ("Mari taught me how to fall! I was the smallest, and everybody else just dropped me. She put pillows down.", "That was kind of her."),
           ("People leave that part out. They tell it as if she'd been born with a mask on.",
            [("Did she ask you, too?", [("She asked me why nobody would tell her. I said that I didn't know. I really didn't! But I never went and asked for her.", "Who does know?")]),
             ("Do you miss her?", [("Every time I fall down. I'm a ninja, so that's not very often. But still.", "Who knows the answer?")])]),
           ("Kai. He made it up, that technique. It was a long time ago. He never talks about it. Go on, ask him why!", "I will!")]),
       talk(KAI, "Ask Kai why it was forbidden", [
           ("So. It's taken all these years, and somebody walks up to me and asks.", "Why is it forbidden?"),
           ("Because I made it, and I was proud of it for one whole day. I tried it on a cherry tree, the one behind the dojo.",
            [("What happened?", [("It never bloomed again. I watered it for eleven years. I'd wanted to be strong, and I had only made something smaller.", "You should have told her.")]),
             ("And the tree?", [("I watered it for eleven years. Not one flower. It takes, and it can't give back. That's all it does.", "You should have told her.")])])])],
      "I was ashamed. So I said that it was forbidden. And I let her think that I was hiding something wonderful.<br><br>"
      "She left to look for the answer, and she found only the technique. <b>Talk to me again.</b> I'm done with \"one day\".", coins=20, stars=175)

quest(3, "Lights On", KAI,
      "Kai wants to open the dojo tonight. Take down the old lanterns so Pim can clean them and light them again.",
      "In a proper dojo, the lanterns burn on the first evening. Everybody who sees them may come in. That was our rule. <b>Everybody.</b><br><br>"
      "They're still hanging around up there, full of dust. Would you bring them to <b>Pim</b>? I'm going to write something down.",
      [collect("lantern", 4, "Collect dusty lanterns around the old dojo"),
       talk(pim, "Bring Pim the lanterns", [
           ("Achoo! They're full of spiders. I've put the spiders in the garden. They can be students, too.", "Light them up!"),
           ("There! You can see them from the beach. You can see them from the SEA! (Something hisses past and sticks in the door.) What was that?",
            [("Get behind me!", [("I'm not scared. I've got a broom. But all right.", "There's a note on it.")]),
             ("A throwing star.", [("Cool! Can I keep it? There's a note on it. I can't read it, the letters are so angry.", "Let me read it.")])]),
           ("What does it say?", "\"Lights out. Tonight. M.\"")]),
       talk(KAI, "Show Kai the note", [
           ("Her handwriting hasn't changed. She always pressed too hard.", "She's coming here!"),
           ("Good. The lanterns are for everybody. I didn't say \"everybody except one\".",
            [("She wants to fight.", [("She'll fight first. She was always like that. She'd kick the door, and then she'd ask whether it was open.", "And then?")]),
             ("Are you coming, too?", [("Yes. I've sat on this beach long enough. My knees will complain, but nobody has to listen to them.", "And then?")])])])],
      "And then I'll tell her about a cherry tree.<br><br>"
      "I'm not strong enough to stand against her. You are. I only need you to make her stop long enough to listen. <b>Talk to me when you're ready.</b>", coins=20, stars=175)

LISTENER, TEACHER, PUPIL = {"on": "actor:listener"}, {"on": "actor:kai"}, {"on": "actor:pim"}
attacks["tales_wither"] = {
    "kind": "burst", "at": "self", "radius": 6, "hit": 1.6, "windup_ms": 500, "animation": 1011, "land_effect": 15194, "riders": [{"status": "slow", "ms": 3000}],
    "note": "(R) The Unfinished Tales: Mari's Withering Touch around her. Timing, size and the slow step after it are chosen by us; the animation and "
            "the effect are the client's."}
mari = {
    "definition_id": foe(20), "name": "Mari Duskblade", "name_id": label("Mari Duskblade"), "model_id": 354, "rank": "dungeon_boss", "boss": True, "max_health": 75000,
    "tags": ["mari_stands"],
    "behaviour": {"notice": 60, "chase_limit": 90, "move_speed": 5.0, "stance": {"move": "chase", "attack": "melee"}, "rules": [
        {"id": "wither", "when": {"every": {"ms": 12000, "first_ms": 9000}}, "if": [{"target_within": 9}], "do": [
            {"telegraph": {**say("The Withering Touch! Step back from her!", "notice_red"), "ms": 2000, "attack": "tales_wither"}}]},
        {"id": "ask", "when": {"health_below": {"pct": 66}}, "once": True, "do": [say("You don't even know why it's forbidden! Nobody does!"), {"signal": {"name": "ask"}}]},
        {"id": "ask_again", "when": {"health_below": {"pct": 33}}, "once": True, "do": [say("I asked! Every single day, I asked!"), {"signal": {"name": "ask_again"}}]}]}}
# Her body fades 2 s after the last hit and the line lasts 3.4 s, so the Mari who stands up again says it.
dare = say("Fine. Fine! Then say it. Say \"because it is\". I dare you.")
talon = {"definition_id": foe(21), "name": "Shadow Talon Ninja", "name_id": label("Shadow Talon Ninja"), "model_id": 395, "rank": "minion",
         "behaviour": {"notice": 40, "chase_limit": 90, "move_speed": 5.2, "stance": {"move": "chase", "attack": "melee"}}}
teacher = {"definition_id": foe(22), "name": "Kai", "name_id": label("Kai"), "model_id": 23, "rank": "object", "side": "ally",
           "nameplate": "normal", "interact": {"goal": "answer", "cursor": 5, "single_use": True}}
# Whoever has lost a fight says nothing more in it, so she stands up again as somebody who listens.
listener = {"definition_id": foe(24), "name": "Mari Duskblade", "name_id": label("Mari Duskblade"), "model_id": 354, "rank": "object", "side": "ally", "nameplate": "normal"}
pupil = {"definition_id": foe(23), "name": "Pim Quickbroom", "name_id": label("Pim Quickbroom"), "model_id": 241, "rank": "object", "side": "ally", "nameplate": "normal"}
SHORE = "ss_random_encounter_01"
ASKED = ("ask", "ask_again")
lights = fight(
    1, "Lights Out", "Mari Duskblade wants the lanterns out. When she reaches for the Withering Touch, step back from her! Then let Kai give her his answer.", 9555,
    {"zone": 1248, "arena": SHORE, "arrive": [139.16, 0.29, 143.9], "exit_door": [143.29, 0.49, 156.34]},
    {"mari": mari, "talon": talon, "kai": teacher, "listener": listener, "pim": pupil},
    {"boss": {"definition": "mari", "at": [121.11, -0.71, 177.05], "heading": 2.6, "boss": True},
     "kai": {"definition": "kai", "at": [126, -0.7, 170], "heading": 5.7, "guarded_by": "mari_stands", "guarded_text_id": battle("Not yet. She isn't listening.")},
     "listener": {"definition": "listener", "at": [117.9, -0.21, 170], "heading": 1.571, "dormant": True},
     "pim": {"definition": "pim", "at": [141.35, 1.6, 152.88], "heading": 3.4}},
    {"shadows": [[141.96, -0.6, 169.56], [140.04, -0.87, 178.3], [108.15, -0.96, 166.32]]},
    [{"id": "first", "when": {"fight_started": {"after_ms": 2500}}, "spawn": [{"definition": "talon", "count": 2, "at": "shadows"}]},
     *({"id": name, "when": {"signal": {"name": name}}, "spawn": [{"definition": "talon", "count": 2, "at": "shadows"}]} for name in ASKED)],
    [{"id": "boss", "kind": "defeat", "text_id": battle("Make Mari Duskblade stop and listen"), "target": {"actor": "boss"}, "primary": True},
     {"id": "answer", "kind": "collect", "text_id": battle("Click Kai so he can answer her question"),
      "target": {"pickup": "answer", "actor": "kai"}, "count": 1, "primary": True}],
    [{"id": "cheer", "when": {"fight_started": {"after_ms": 4500}}, "once": True, "do": [{**PUPIL, **say("That's my teacher's teacher! You'd better be nice!")}]},
     {"id": "called", "when": {"signal": {"name": "ask"}}, "do": [{**TEACHER, **say("She's right. I never told anybody."), "wait_ms": 2500}]},
     {"id": "quiet", "when": {"objective_done": {"id": "boss"}}, "once": True, "do": [
         {"wake": {"tag": "actor:listener"}, "wait_ms": 1500}, {**LISTENER, "effect": {"id": 46}}, {**LISTENER, **dare, "wait_ms": 500},
         {**say("She's listening. Click Kai!", "notice_green"), "wait_ms": 3600}]},
     {"id": "answer", "when": {"talked": {"tag": "actor:kai"}}, "once": True, "do": [
         {**TEACHER, **say("I made it. It killed a cherry tree, and I was ashamed.")},
         {**TEACHER, **say("You asked the right question, Mari. I gave you no answer."), "wait_ms": 4000},
         {**LISTENER, **say("That's all? A tree? You could have told me that at breakfast!"), "wait_ms": 4000},
         {"credit": {"id": "answer"}, "wait_ms": 4000}]}],
    {"definition": "mari", "at": AT_THE_GATE, "roam": 0}, 4, level=16, difficulty=5, alone=40, prizes=14105)
door(20, "Lights Out", "Mari Duskblade", 354, AT_THE_GATE, 3.142, lights, SHORE, (4, [1]))

quest(4, "The Dojo Opens", KAI,
      "Mari Duskblade has come to put out the lanterns. Make her listen, and open the Flying Dragon Dojo again.",
      "She's standing <b>in front of the dojo</b> and looking at the lanterns. She hasn't touched one of them yet. That's a good sign. I think.<br><br>"
      "Go in a <b>fighting job</b>, and bring your best weapon. I'll be right behind you.",
      [win(3530601, "Face Mari Duskblade in front of the old dojo"),
       talk(pim, "See how Pim is", [
           ("She just walked away! She put her hand on the door first. Only for a moment, like when you say hello to a dog.", "Did she say anything?"),
           ("She said that I hold my broom wrong. And then she showed me how to hold it right!",
            [("Is she coming back?", [("I asked. She said: \"Don't wait up.\" But she didn't tell me to put the lights out!", "Leave them on.")]),
             ("Was it better?", [("Much better! I got the whole step in one go. Don't tell anybody that she's good at it.", "It's our secret.")])]),
           ("There's a boy at the gate now, and two pixies. They saw the lanterns, and they want to know when it starts.", "Tell them: now!")]),
       emote(145, AT_THE_POND, "Welcome the new students: type /cheer"),
       talk(KAI, "Tell Kai that the dojo is open", [
           ("Four students. I started with three, back then. Did they ask you anything yet?", "Why the sky is up."),
           ("Then I'll need a better answer than \"because\". (He laughs. It sounds a little rusty.) Do you know what I'll teach them first?",
            [("How to fall?", [("With pillows, yes! That was always her idea. I'll tell them whose idea it was.", "She'd like that.")]),
             ("How to ask?", [("Yes. And then how to fall. She put pillows down for the little ones. I'll tell them whose idea that was.", "She'd like that.")])]),
           ("I'm planting a new cherry tree, too. It'll be years before it blooms. That's all right. I have something to do until then.", "One day!")])],
      "No. <b>Today.</b><br><br>Here, this was meant for the first student through the door. That's you. It was you before there was a door.<br><br><b>The End.</b>",
      coins=30, stars=225, things=[(cowl, 1)])
