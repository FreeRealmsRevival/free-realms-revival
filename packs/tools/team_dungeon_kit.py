"""What the programs that write our team dungeons share: numbered texts, and short words for the steps
of a fight file. docs/Modding.md, "Team dungeons", says what the pieces do."""
import json
from pathlib import Path

PACKS = Path(__file__).resolve().parent.parent


class Texts(dict):
    """The pack's lines of text. `t(words)` is the number of a line; the same words share one.
    `late` gives a line that came later a number of its own, so the others keep theirs (recorded voices go by it)."""

    def __init__(self, first, late=None):
        super().__init__()
        self.first, self.late = first, late or {}

    def __call__(self, words):
        for number, old in self.items():
            if old == words:
                return int(number)
        number = self.late.get(words) or self.first + sum(old not in self.late for old in self.values())
        assert str(number) not in self, f"two lines have the number {number}"
        self[str(number)] = words
        return number

    def say(self, *lines, how="bubble"):
        ids = [self(line) for line in lines]
        return {"say": {"text_id": ids[0], "how": how} if len(ids) == 1 else {"text_ids": ids, "how": how}}

    def tell(self, line, on, wait=0):
        """A step of the fight's script: somebody tells the whole team something."""
        return {**self.say(line, how="green"), "on": on, "wait_ms": wait}


def rule_steps(steps):
    """A creature's steps carry their wait inside the action, the fight's script beside it."""
    out = []
    for step in steps:
        step = dict(step)
        wait = step.pop("wait_ms", 0)
        (act, body), = step.items()
        out.append({act: {**body, "wait_ms": wait}} if wait else step)
    return out


def errand(route, *rules):
    """It has no eyes for players and goes to a place. In a dungeon the way a creature starts with ends as soon
    as it notices somebody; a way given by a rule holds until another rule replaces it."""
    way = {"stance": {"move": "route", "id": route}}
    return {**way, "rules": [{"id": "errand", "when": {"spawned": {"after_ms": 0}}, "once": True, "do": [way]}, *rules]}


def finish_kinds(kinds):
    for kind in kinds.values():
        for rule in kind.get("behaviour", {}).get("rules", []):
            rule["do"] = rule_steps(rule["do"])
    return kinds


def wave(id, when, rows, **more):
    return {"id": id, "when": when, **more,
            "spawn": [{"definition": kind, "count": count, "at": at} for kind, count, at in rows]}


def after(id, left, wait=0):
    return {"wave_left": {"wave": id, "left": left, "after_ms": wait}}


def leave(id, when, waves):
    return {"id": id, "when": when, "once": True, "do": [{"leave": {}, "on": f"wave:{w}"} for w in waves]}


def giver(npc, name, name_id, greeting_id, model, at, heading, zone, quests, pack, source):
    return {"npc_id": npc, "name": name, "name_string_id": name_id, "zone": zone, "zone_id": 13,
            "roles": ["quest_giver"], "model_id": model, "position": at, "heading": heading, "scale": 1.0,
            "placement": "reference_data", "placement_source": pack, "placement_confidence": "low",
            "position_reason": "(R) Chosen by us; on open ground by the server's own terrain files.",
            "greeting_string_id": greeting_id, "quest_ids_given": quests, "quests_given": [], "quests_accepted": [],
            "vendor_stock": None, "services": [], "source": source}


def write(pack, files):
    for path, value in files.items():
        path = PACKS / pack / path
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(json.dumps(value, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
