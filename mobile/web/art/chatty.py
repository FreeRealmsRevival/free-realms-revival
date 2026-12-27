"""Chatty the treeble, who shows visitors around: python chatty.py OUT. Needs Node 22.

His shape is the website's (`site/assets/island/chatty.js`, drawn by us from looking at him); here he gets joints and movement."""
import base64, json, subprocess, sys, tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "tools/fr-models"))
from shapes import *

HIDE, SHUT = .02, .007         # How far behind the eye a lid waits, and how far before it he blinks.


def make():
    with tempfile.TemporaryDirectory() as made:
        file = Path(made) / "parts.json"
        subprocess.run(["node", Path(__file__).parent / "chatty_parts.mjs", file], check=True)
        got = json.loads(file.read_text())
    m, at = Model(1), got["joints"]
    eyes = {side: (tuple(eye["at"]), tuple(eye["out"])) for side, eye in at["eyes"].items()}
    m.joint("ROOT")
    m.joint("HIPS", "ROOT", (0, .22, 0))
    m.joint("HEAD", "HIPS", tuple(at["head"]))
    for s, side in ((1, "L"), (-1, "R")):
        there = lambda name: (s * at[name][0], *at[name][1:])
        m.joint(f"{side}_ARM", "HIPS", there("arm"))
        m.joint(f"{side}_LEG", "ROOT", there("leg"))
        m.joint(f"{side}_EAR", "HEAD", add(at["head"], there("ear")))
        m.joint(f"{side}_LID", "HEAD", eyes[side][0])
    for i, place in enumerate(at["tails"]):
        m.joint(f"TAIL{i}", f"TAIL{i - 1}" if i else "HIPS", tuple(place))
    for heap, face in got["faces"]:
        m.faces.append((heap, [(tuple(p), tuple(n), tuple(uv), 1.0, {j: w for j, w in holds.items() if w > .004}) for p, n, uv, holds in face]))
    side = got["side"]
    move(m, eyes)
    return m, (side, side, base64.b64decode(got["texels"]))


def move(m, eyes):
    X, Y, Z = (1, 0, 0), (0, 1, 0), (0, 0, 1)
    ease = lambda t: (lambda t: t * t * (3 - 2 * t))(clamp(t))
    bump = lambda t, a, b: math.sin(math.pi * clamp((t - a) / (b - a)))
    hold = lambda t, a, b, c, d: ease((t - a) / (b - a)) * (1 - ease((t - c) / (d - c)))
    wave = lambda t, n=1, shift=0.0: math.sin((t * n + shift) * TAU)

    def pose(t=0.0, up=0.0, lean=(0, 0, 0), head=(0, 0, 0), la=(0, 0, 0), ra=(0, 0, 0), ears=0.0, shut=0.0, wag=1.0, whole=0.0, ll=0.0, rl=0.0):
        """An arm is (up from his side, ahead, round itself) in degrees; `head` and `lean` are (down, to his left, tilted)."""
        go = lambda a: both(turn(Y, a[1]), both(turn(X, a[0]), turn(Z, a[2])))
        out = {"ROOT": ((0, up, 0), turn(Y, whole)), "HIPS": (None, go(lean)), "HEAD": (None, go(head))}
        for s, side, a, leg in ((1, "L", la, ll), (-1, "R", ra, rl)):
            out[f"{side}_ARM"] = (None, both(turn(Y, -s * a[1]), both(turn(Z, s * a[0]), turn(X, a[2]))))
            out[f"{side}_LEG"] = (None, turn(X, -leg))
            out[f"{side}_EAR"] = (None, both(turn(Z, s * ears), turn(X, .3 * ears)))
            out[f"{side}_LID"] = (mul(eyes[side][1], -HIDE + (HIDE + SHUT) * ease(2 * shut)), None)
        for i in range(6):
            out[f"TAIL{i}"] = (None, both(turn(Y, wag * (1.7 + i) * wave(t, 1, -i * .09)), turn(X, -wag * .9 * wave(t, 2, -i * .08))))
        return out
    blink = lambda t, *at: max(bump(t, a, a + .05) for a in at)

    m.clip("stand", 4.2, lambda t: pose(t, up=.004 * wave(t, 2), lean=(.8 * wave(t, 2), 0, 1.2 * wave(t)), head=(1.5 * wave(t, 2, .1), 7 * wave(t, 1, .2), 3 * wave(t, 1)), la=(3 * wave(t, 2), 8, 0), ra=(3 * wave(t, 2, .1), 8, 0), ears=3 * wave(t, 2, .3) + 9 * bump(t, .60, .66), shut=blink(t, .22, .70, .765)))

    def talk(t):
        """With both hands, for there is a lot to say."""
        a, b = .5 + .5 * wave(t, 2), .5 + .5 * wave(t, 3, .25)
        return pose(t, up=.012 * abs(wave(t, 3)), lean=(3 + 2 * wave(t, 3), 5 * wave(t), 0), head=(3 * wave(t, 6), 9 * wave(t, 1, .1), 7 * wave(t, 2)), la=(22 + 42 * a, 34 + 12 * b, 0), ra=(16 + 48 * b, 30 + 16 * a, 0), ears=6 * wave(t, 3), shut=blink(t, .30, .80), wag=1.8)
    m.clip("talk", 3.2, talk)

    def hello(t):
        k = hold(t, 0, .14, .84, 1)
        return pose(t, up=.03 * abs(wave(t, 2)) * k, lean=(-3 * k, 0, 4 * k), head=(-4 * k, 0, 9 * k), la=(6 * k, 8, 0), ra=((106 + 20 * wave(t, 5)) * k, 8 + 14 * k, 0), ears=10 * k, shut=blink(t, .5), wag=1 + k)
    m.clip("hello", 2.2, hello)

    def scratch(t):
        """One can hear him think."""
        k = hold(t, 0, .18, .8, 1)
        return pose(t, lean=(2 * k, 0, 0), head=(-9 * k, -16 * k, 11 * k + 2 * wave(t, 6) * k), la=(0, 8, 0), ra=(96 * k + 7 * wave(t, 8) * k, 8 + 62 * k, 0), ears=-9 * k, shut=blink(t, .35, .42))
    m.clip("scratch", 2.8, scratch)

    def cheer(t):
        k, hop = hold(t, 0, .12, .88, 1), abs(wave(t, 1.5))
        return pose(t, up=.24 * hop * k, lean=(-4 * k, 0, 6 * wave(t, 1.5) * k), head=(-10 * k, 0, 0), la=(92 * k, 8, 0), ra=(92 * k, 8, 0), ears=14 * hop * k, shut=.75 * k * hop, wag=2.2, whole=360 * ease((t - .34) / .32), ll=22 * hop * k, rl=22 * hop * k)
    m.clip("cheer", 2.4, cheer)


if __name__ == "__main__":
    out = Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    one, skin = make()
    one.write(out / "chatty.gltf")
    png(out / "chatty.png", skin)
    look = dict(at=(0, .58, 0), wide=1.45, back=(150, 190, 215))
    looks = dict(front=dict(eye=(.5, .9, 3)), side=dict(eye=(3, .9, .6)), back=dict(eye=(-1.6, 1.0, -2.6)), face=dict(eye=(.4, .9, 2), at=(0, .78, 0), wide=.7), blink=dict(eye=(.4, .9, 2), at=(0, .78, 0), wide=.7, time=.245),
                 talk=dict(eye=(.7, .9, 3), clip="talk", time=.15), hello=dict(eye=(.3, .9, 3), clip="hello", time=.4), cheer=dict(eye=(.3, .9, 3), clip="cheer", time=.2))
    for name in sys.argv[2:]:
        png(out / f"chatty_{name}.png", one.picture(skin, 300, **(look | dict(clip="stand") | looks[name])))
