"""The visitor whom one plays: python sweeper.py OUT

Somebody in a yellow raincoat and striped socks who only came to look at the lighthouse, and was handed a
broom. All of it is made here, out of simple shapes."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "tools/fr-models"))
from shapes import *

COAT, FRONT, SKIN, FACE, HAIR, SOCK, BOOT, SCARF, WOOD, STRAW, LINING, BUTTON, STRING, SOLE, PACK, BUCKLE = range(16)
yellow, teal = (.97, .74, .20), (.16, .52, .56)
cloth = lambda c, seed=1: lambda u, v: mul(c, .86 + .16 * v + .10 * (noise(u * 22, v * 22, seed) - .5))


def front(u, v):
    c = cloth(yellow, 3)(u, v)
    x = u - .5
    if abs(x) < .035: c = mul(yellow, .84)
    if abs(abs(x) - .037) < .005: c = mul(yellow, .62)
    for y in (.22, .46, .70):
        if math.hypot(x, (v - y) * 1.3) < .030: c = mul(teal, 1.2)
    for s in (-1, 1):
        if abs(x - s * .22) < .10 and abs(v - .20) < .010: c = mul(yellow, .62)
    return c


def face(u, v):
    """The front of the head; u .5 is the nose."""
    c = mul((.93, .70, .54), .95 + .08 * v)
    x, y = (u - .5) * 2, v
    for s in (-1, 1):
        c = mix(c, (.95, .48, .42), .5 * clamp(1 - math.hypot(x - s * .27, (y - .36) * 1.4) / .10))
        eye = math.hypot((x - s * .165) * 1.25, y - .50)
        if eye < .085: c = (1, 1, 1)
        if math.hypot((x - s * .155) * 1.2, y - .495) < .058: c = (.24, .42, .36)
        if math.hypot((x - s * .155) * 1.2, y - .495) < .034: c = (.06, .07, .09)
        if math.hypot((x - s * .155) - .018, y - .520) < .015: c = (1, 1, 1)
        if .085 <= eye < .100 and y > .50: c = (.28, .16, .12)
        if abs(y - (.665 - .9 * (x - s * .17) ** 2)) < .013 and abs(x - s * .17) < .085: c = (.42, .22, .14)
        if math.hypot(x - s * .10, y - .365) < .010 or math.hypot(x - s * .135, y - .385) < .009: c = (.80, .52, .38)
    if abs(x) < .095 and abs(y - (.235 + 3.0 * x * x)) < .012: c = (.62, .25, .22)
    return c


TILES = {
    COAT: cloth(yellow), FRONT: front, SKIN: cloth((.93, .70, .54), 5), FACE: face,
    HAIR: lambda u, v: mul((.55, .27, .15), .75 + .45 * abs(math.sin(u * TAU * 4 + math.sin(v * 8)))),
    SOCK: lambda u, v: mul((.93, .90, .82) if (v * 5) % 1 > .5 else teal, .9 + .15 * noise(u * 30, v * 30, 7)),
    BOOT: cloth((.80, .27, .22), 8), SCARF: lambda u, v: mul(teal if (u * 6) % 1 > .22 else (.93, .90, .82), .85 + .25 * noise(u * 40, v * 12, 9)),
    WOOD: lambda u, v: mul((.70, .47, .27), .8 + .35 * noise(u * 5, v * 40, 11)),
    STRAW: lambda u, v: mul((.92, .76, .40), .6 + .5 * abs(math.sin(u * TAU * 9 + 2 * noise(u * 6, v * 5, 12)))),
    LINING: cloth(mul(yellow, .72), 2), BUTTON: cloth(mul(teal, 1.2), 4), STRING: cloth((.78, .24, .20), 6),
    SOLE: cloth((.24, .18, .17), 6), PACK: cloth((.42, .46, .30), 13), BUCKLE: lambda u, v: mul((.90, .72, .35), .8 + .4 * v),
}

HIP, SHOULDER = .70, 1.10


def make():
    m = Model(4)
    m.joint("ROOT")
    m.joint("HIPS", "ROOT", (0, HIP, 0))
    m.joint("SPINE", "HIPS", (0, .80, 0))
    m.joint("HEAD", "SPINE", (0, 1.18, 0))
    m.joint("TAIL", "HEAD", (0, 1.42, -.17))
    for s, side in ((1, "L"), (-1, "R")):
        m.joint(f"{side}_ARM", "SPINE", (s * .165, SHOULDER, 0))
        m.joint(f"{side}_ELBOW", f"{side}_ARM", (s * .215, .90, 0))
        m.joint(f"{side}_HAND", f"{side}_ELBOW", (s * .225, .71, .01))
        m.joint(f"{side}_LEG", "HIPS", (s * .085, .66, 0))
        m.joint(f"{side}_KNEE", f"{side}_LEG", (s * .09, .38, 0))
        m.joint(f"{side}_FOOT", f"{side}_KNEE", (s * .09, .09, 0))
    m.joint("BROOM", "R_HAND", (-.225, .67, .03))
    dim = lambda p: .72 + .32 * clamp(p[1] / .8)
    flat = lambda p: (p[0], p[1], p[2] * .80)

    # The coat: a bell with its picture ahead. Its hem goes a little with the legs.
    def hem(p):
        k = .42 * clamp((.70 - p[1]) / .25) * clamp(abs(p[0]) / .06)
        j = clamp((p[1] - .70) / .16)
        out = {"HIPS": (1 - k) * (1 - j), "SPINE": j, ("L_LEG" if p[0] > 0 else "R_LEG"): k}
        return {n: w for n, w in out.items() if w > .005}
    profile = [(.262, .46), (.258, .50), (.225, .64), (.190, .80), (.186, .94), (.182, 1.05), (.140, 1.13), (.070, 1.17)]
    for f in bend(lathe(profile, 26), flat):
        ahead = all(p[2] > -.001 for p, _, _ in f)
        m.add([[(p, n, (.5 + p[0] / .53, (p[1] - .46) / .71)) for p, n, _ in f]] if ahead else [f], hem, FRONT if ahead else COAT, shade=dim)
    m.add(bend(lathe([(.10, .66), (.225, .60), (.255, .465)], 26), flat), hem, LINING, shade=.55)
    m.add(bend(ring(.260, .011, 26, 5), flat), hem, LINING, (0, .462, 0))
    # The scarf, with an end that hangs, and a hood that nobody has up.
    m.add(put(bend(ring(.100, .046, 20, 8, (2, 1)), lambda p: (p[0], p[1] + .02 * math.sin(p[0] * 20), p[2])), (0, 1.175, .005)), "SPINE", SCARF)
    m.add(put(box((.085, .24, .028), .012, 1), q=both(turn((1, 0, 0), -8), turn((0, 0, 1), 7))), "SPINE", SCARF, (.075, 1.03, .165))
    m.add(bend(ball((.150, .075, .090), 14, 9), lambda p: (p[0], p[1] - .5 * abs(p[0]) ** 2, p[2])), "SPINE", LINING, (0, 1.13, -.125), turn((1, 0, 0), 24), shade=.95)
    # A small pack, for sandwiches.
    m.add(box((.23, .25, .11), .035, 2), "SPINE", PACK, (0, .93, -.205))
    m.add(box((.21, .09, .115), .03, 2), "SPINE", PACK, (0, 1.025, -.212), shade=1.12)
    m.add(box((.035, .05, .012), .005, 1), "SPINE", BUCKLE, (0, .985, -.272))

    # Head: round, with a fringe, a tail of hair and big ears.
    at = (0, 1.385, 0)
    jaw = lambda p: (p[0] * (1 - .16 * clamp(-p[1] / .19) ** 2), p[1], p[2])
    for f in bend(ball((.182, .190, .172), 26, 18), jaw):
        ahead = all(p[2] > -.001 for p, _, _ in f)
        m.add([[(p, n, (.5 + math.atan2(p[0], p[2]) / math.pi, (p[1] + .19) / .38)) for p, n, _ in f]] if ahead else [f], "HEAD", FACE if ahead else SKIN, at, shade=1.05)
    m.add(ball((.024, .020, .022), 9, 7), "HEAD", SKIN, (0, 1.365, .178), shade=1.12)
    for s in (1, -1):
        m.add(ball((.020, .046, .034), 9, 7), "HEAD", SKIN, (s * .182, 1.375, 0))
    cap = lambda p: (p[0] * 1.02, p[1] + .05 * clamp((-p[2] - .02) / .15) * (-1 if p[1] < .03 else 0), p[2])
    crown = [f for f in ball((.193, .198, .186), 26, 18) if min(p[1] for p, _, _ in f) > (.075 if sum(p[2] for p, _, _ in f) > 0 else -.10)]
    m.add(bend(crown, cap), "HEAD", HAIR, at)
    for k in range(9):                                      # The fringe.
        a = math.radians(-64 + k * 16)
        top = (.10 * math.sin(a), 1.555, .10 * math.cos(a))
        tip = (.196 * math.sin(a + .08), 1.445 - .018 * (k % 3), .186 * math.cos(a + .08))
        m.add(pipe([top, add(mix(top, tip, .55), (.03 * math.sin(a), .030, .03 * math.cos(a))), tip], [.034, .032, .006], 7, 4), "HEAD", HAIR, shade=1.06)
    m.add(ring(.040, .018, 12, 6), "TAIL", STRING, (0, 1.455, -.195), turn((1, 0, 0), 62))
    m.add(pipe([(0, 1.46, -.18), (0, 1.47, -.27), (.01, 1.37, -.33), (.0, 1.26, -.30)], [.030, .060, .052, .006], 9, 5), "TAIL", HAIR)

    # Arms and legs.
    for s, side in ((1, "L"), (-1, "R")):
        arm, elbow, hand = (s * .165, SHOULDER - .02, 0), (s * .215, .90, 0), (s * .225, .745, .005)
        m.add(ball(.066, 12, 8), f"{side}_ARM", COAT, arm)
        m.add(pipe([arm, elbow], [.062, .056], 11), f"{side}_ARM", COAT, shade=dim)
        m.add(ball(.056, 11, 7), f"{side}_ELBOW", COAT, elbow, shade=.95)
        m.add(pipe([elbow, hand], [.056, .066], 11), f"{side}_ELBOW", COAT, shade=dim)
        m.add(put(ring(.056, .014, 14, 6), hand), f"{side}_ELBOW", LINING)
        m.add(ball((.042, .052, .046), 11, 8), f"{side}_HAND", SKIN, (s * .226, .700, .012))
        m.add(ball((.016, .034, .018), 7, 6), f"{side}_HAND", SKIN, (s * .200, .705, .048), turn((1, 0, 0), -24))
        m.add(ball(.070, 11, 7), f"{side}_LEG", PACK, (s * .085, .64, 0), shade=.6)
        m.add(pipe([(s * .085, .64, 0), (s * .09, .38, 0)], [.068, .052], 11), f"{side}_LEG", SOCK, shade=.80)
        m.add(ball(.052, 11, 7), f"{side}_KNEE", SOCK, (s * .09, .38, 0), shade=.85)
        m.add(pipe([(s * .09, .38, 0), (s * .09, .20, 0)], [.052, .050], 11), f"{side}_KNEE", SOCK, shade=.85)
        m.add(put(lathe([(.056, .10), (.064, .16), (.074, .265), (.066, .270)], 14), (s * .09, 0, 0)), f"{side}_KNEE", BOOT, shade=.9)
        m.add(put(ring(.070, .013, 14, 6), (s * .09, .266, 0)), f"{side}_KNEE", LINING)
        m.add(bend(ball((.072, .075, .135), 14, 10), lambda p: (p[0], max(p[1], -.052), p[2])), f"{side}_FOOT", BOOT, (s * .094, .074, .048), shade=.95)
        m.add(bend(ball((.077, .018, .140), 14, 5), lambda p: p), f"{side}_FOOT", SOLE, (s * .094, .022, .048), shade=.9)

    # The broom, held at its middle, straws ahead and down.
    B, q = (-.225, .67, .03), turn((1, 0, 0), 62)
    m.add(put(lathe([(.017, -.62), (.019, -.60), (.019, .62), (.012, .63)], 9), q=q), "BROOM", WOOD, B)
    m.add(put(lathe([(.030, .56), (.050, .62), (.054, .67)], 14), q=q), "BROOM", STRING, B)
    m.add(put(bend(lathe([(.050, .66), (.085, .78), (.120, .98), (.112, 1.02), (.0, .99)], 18, 2), lambda p: (p[0] * 1.35, p[1], p[2] * .62)), q=q), "BROOM", STRAW, B)
    for k in range(16):
        a = k * TAU / 16
        root, tip = (.09 * math.sin(a), .86, .042 * math.cos(a)), ((.150 + .02 * (k % 3)) * math.sin(a + .1), 1.02 + .035 * (k * 7 % 4), .075 * math.cos(a + .1))
        m.add(put(pipe([root, tip], [.017, .003], 5), q=q), "BROOM", STRAW, B, shade=1.05)
    move(m)
    return m


def move(m):
    X, Y, Z = (1, 0, 0), (0, 1, 0), (0, 0, 1)
    ease = lambda t: (lambda t: t * t * (3 - 2 * t))(clamp(t))
    bump = lambda t, a, b: math.sin(math.pi * clamp((t - a) / (b - a)))
    hold = lambda t, a, b, c, d: ease((t - a) / (b - a)) * (1 - ease((t - c) / (d - c)))
    wave = lambda t, n=1, shift=0.0: math.sin((t * n + shift) * TAU)
    CARRY = dict(ra=(14, 9, 0), re=34, broom=-4)

    def pose(down=0.0, ahead=0.0, sway=0.0, hips=(0, 0, 0), spine=(0, 0, 0), head=(0, 0, 0), la=(4, 8, 0), le=14.0, ra=(14, 9, 0), re=34.0, ll=(0, 3, 0), rl=(0, 3, 0), broom=-4.0, tail=0.0, whole=0.0, roll=0.0):
        """Angles are (forward, out, across the body) in degrees; a leg is (thigh forward, knee, foot up)."""
        go = lambda a: both(turn(Y, a[2]), both(turn(Z, a[1]), turn(X, a[0])))
        out = {"ROOT": (None, turn(Y, whole)), "HIPS": ((sway, -down, ahead), both(turn(X, roll), go(hips))), "SPINE": (None, go(spine)), "HEAD": (None, go(head)), "TAIL": (None, turn(X, tail))}
        for s, side, a, e, leg in ((1, "L", la, le, ll), (-1, "R", ra, re, rl)):
            out[f"{side}_ARM"] = (None, both(turn(Y, -s * a[2]), both(turn(Z, s * a[1]), turn(X, -a[0]))))
            out[f"{side}_ELBOW"] = (None, turn(X, -e))
            out[f"{side}_LEG"] = (None, turn(X, -leg[0]))
            out[f"{side}_KNEE"] = (None, turn(X, leg[1]))
            out[f"{side}_FOOT"] = (None, turn(X, -leg[2]))
        # The broom keeps its slant, whatever the arm does.
        out["BROOM"] = (None, turn(X, broom + ra[0] + re - spine[0] - hips[0]))
        return out

    m.clip("stand", 3.6, lambda t: pose(down=.004 + .005 * wave(t, 2), spine=(1 + 1.2 * wave(t, 2), 0, 0), head=(-1 + 1.5 * wave(t, 2, -.1), 3 * wave(t, 1), 7 * wave(t, 1, .2)), la=(4 + 2 * wave(t, 2), 9, 0), le=16, tail=4 * wave(t, 2, .2), **CARRY))

    def step(t, thigh, knee, lean, arm, bob, drop=.018):
        def leg(t):
            a, k = thigh * wave(t, 1, .25) + thigh * .15, 6 + knee * max(0, wave(t, 1, .02)) ** 1.25
            return a, k, k - a * .75 - lean * .3
        return dict(down=drop + bob * abs(wave(t, 1, .25)) - bob * .5, hips=(lean * .4, 2.5 * wave(t), 6 * wave(t, 1, .25)), spine=(lean * .6, -3 * wave(t), -13 * wave(t, 1, .25)), head=(-lean * .75, 1.5 * wave(t), 7 * wave(t, 1, .25)),
                    ll=leg(t), rl=leg(t + .5), la=(-arm * wave(t, 1, .25), 10, 6), le=22 + arm * .9, ra=(14 + arm * .35 * wave(t, 1, .25), 12, 0), re=38, broom=-4 + 3 * wave(t, 2), tail=-lean * 1.1 + 9 * wave(t, 2, .1))
    m.clip("walk", .84, lambda t: pose(**step(t, 27, 48, 4, 24, .022)))
    m.clip("run", .56, lambda t: pose(**step(t, 46, 88, 17, 46, .055, .03)))
    m.clip("jump", .42, lambda t: (lambda k: pose(down=.10 * bump(t, 0, .36), spine=(10 * bump(t, 0, .5), 0, 0), head=(-10 * k, 0, 0), ll=(48 * k, 70 * k, 10), rl=(4 * k, 34 * k, 24 * k), la=(80 * k, 34 * k, 0), le=20, ra=(30 * k + 14, 24, 0), re=34, broom=-10 * k, tail=-20 * k))(ease(t * 2)))
    m.clip("fall", .7, lambda t: pose(spine=(4, 0, 0), head=(12, 0, 0), ll=(36 + 5 * wave(t), 56, 10), rl=(8 - 5 * wave(t), 38, 20), la=(60, 62 + 8 * wave(t, 2), 0), le=16, ra=(44, 46 + 6 * wave(t, 2), 0), re=34, broom=-10, tail=30 + 6 * wave(t, 2)))
    m.clip("land", .36, lambda t: (lambda k: pose(down=.12 * k, spine=(18 * k, 0, 0), head=(-6 * k, 0, 0), ll=(44 * k, 82 * k, 38 * k), rl=(44 * k, 82 * k, 38 * k), la=(4 + 20 * k, 9 + 26 * k, 0), le=16, tail=-20 * k, **CARRY))(bump(t, 0, .95)))

    READY = dict(ll=(20, 26, 6), rl=(-14, 22, 36), down=.045)
    grip = dict(la=(52, -6, 26), le=48, ra=(26, 14, 0), re=46)
    m.clip("com_stand", 1.2, lambda t: pose(**(READY | dict(down=.045 + .010 * wave(t, 2))), spine=(9 + 1.5 * wave(t, 2), 0, -16), head=(-4, 0, 14), broom=16 + 2 * wave(t, 2), tail=5 * wave(t, 2), **grip))

    def sweep(t, side=1):
        """The broom goes round before one, straws first."""
        back, hit = bump(t, -.05, .42), hold(t, .20, .42, .60, 1.0)
        round_ = side * (-46 * back * (1 - hit) + 62 * hit)
        return pose(down=.045 + .05 * hit, ahead=.10 * hit, hips=(0, 0, round_ * .35), spine=(9 + 13 * hit, 0, -16 * (1 - hit) + round_ * .8), head=(-8, 0, 14 * (1 - hit) - round_ * .8), la=(52 + 10 * hit, -6, 26), le=48 - 20 * hit, ra=(26 + 34 * hit, 14 + 14 * back, 0), re=46 - 34 * hit,
                    ll=(20 + 22 * hit, 26 + 16 * hit, 6), rl=(-14 - 12 * hit, 22, 40), broom=16 + 14 * hit, tail=24 * hit)
    m.clip("sweep", .62, sweep)
    m.clip("back", .62, lambda t: sweep(t, -1))
    def whirl(t):
        """All the way round, and once more, with everything off the ground that is not tied down."""
        k = hold(t, .0, .16, .78, 1.0)
        return pose(down=.03 - .16 * bump(t, .14, .74), whole=720 * ease(clamp((t - .06) / .82)), spine=(6 * k, 0, 0), head=(-6, 0, 0), la=(70 * k, 62 * k, 0), le=12, ra=(14 + 66 * k, 9 + 52 * k, 0), re=34 - 28 * k, ll=(10 + 30 * k, 60 * k, 10), rl=(-8 * k, 26 * k, 30 * k), broom=-4 + 34 * k, tail=46 * k)
    m.clip("whirl", 1.0, whirl)
    m.clip("breath", 1.4, lambda t: (lambda k, o: pose(down=-.012 * k + .02 * o, spine=(1 - 13 * k + 9 * o, 0, 0), head=(-16 * k + 8 * o, 0, 0), la=(4 + 22 * k, 8 + 46 * k, 0), le=16, ra=(14 + 10 * k, 9 + 30 * k, 0), re=34, tail=14 * k))(hold(t, .02, .45, .50, .72), bump(t, .5, 1)))
    m.clip("recoil", .46, lambda t: (lambda k: pose(down=.045 + .02 * k, ahead=-.09 * k, spine=(9 - 28 * k, 0, -16 + 12 * k), head=(-4 - 16 * k, 0, 14), la=(52 + 30 * k, -6 + 50 * k, 20), le=48 - 20 * k, ra=(26, 14 + 30 * k, 0), re=46, ll=(20 + 12 * k, 26, 6), rl=(-14 - 8 * k, 22 + 12 * k, 36), broom=16 - 20 * k, tail=-30 * k))(bump(t, 0, 1)))
    def tumble(t):
        """Down one sits, and sees stars."""
        k, jolt = ease(t * 2.6), .05 * bump(t, .36, .52)
        return pose(down=.52 * k - jolt - .10 * bump(t, 0, .3), ahead=-.22 * k, hips=(-10 * k, 0, 0), spine=(18 * k, 6 * k * wave(t, 2), 0), head=(14 * k, 14 * k * wave(t, 2, .1), 0), la=(20 * k, 9 + 22 * k, 0), le=16, ra=(14 + 26 * k, 9 + 26 * k, 0), re=20, ll=(86 * k, 14 * k, 10 * k), rl=(82 * k, 8 * k, 14 * k), broom=-4 + 24 * k, tail=20 * bump(t, .1, .5))
    m.clip("down", 2.2, tumble)
    m.clip("talk", 2.6, lambda t: pose(down=.004, spine=(2, 0, 0), head=(3 * wave(t, 3), 3 * wave(t, 1), 5 * wave(t, 1, .2)), la=(26 + 9 * wave(t, 2), 14 + 6 * wave(t, 2, .2), 8), le=62 + 14 * wave(t, 2, .15), tail=5 * wave(t, 3), **CARRY))
    def cheer(t):
        k, hop = hold(t, .0, .14, .86, 1.0), abs(wave(t, 1.5)) * hold(t, .05, .15, .8, .95)
        return pose(down=.03 * k - .15 * hop, spine=(-6 * k, 5 * wave(t, 1.5) * k, 0), head=(-12 * k, 0, 0), la=(150 * k + 4, 18, 0), le=16 + 8 * wave(t, 3) * k, ra=(14 + 118 * k, 14, 0), re=34 - 20 * k, ll=(16 * hop, 34 * hop, 0), rl=(16 * hop, 34 * hop, 0), broom=-4 + 30 * k, tail=-24 * hop)
    m.clip("cheer", 2.2, cheer)
    m.clip("dance", 1.8, lambda t: pose(down=.03 * abs(wave(t, 2)), sway=.045 * wave(t), hips=(0, 7 * wave(t), 14 * wave(t)), spine=(3, -10 * wave(t), 0), head=(0, 10 * wave(t), 0), la=(60 + 40 * wave(t), 26, 0), le=60, ra=(60 - 40 * wave(t), 20, 0), re=60, ll=(16 * max(0, wave(t)), 40 * max(0, wave(t)), 0), rl=(16 * max(0, -wave(t)), 40 * max(0, -wave(t)), 0), broom=20 * wave(t, 2), tail=14 * wave(t, 2)))


if __name__ == "__main__":
    out = Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    one, skin = make(), atlas(TILES, 512, 4)
    one.write(out / "sweeper.gltf")
    png(out / "sweeper.png", skin)
    look = dict(at=(0, .85, 0), wide=2.1, back=(150, 190, 215))
    looks = dict(front=dict(eye=(.9, 1.3, 3), clip="stand"), back=dict(eye=(-2, 1.4, -2.2), clip="stand"), head=dict(eye=(.6, 1.6, 2), at=(0, 1.36, 0), wide=.8, clip="stand"),
                 run=dict(eye=(3, 1.1, .8), clip="run", time=.25), walk=dict(eye=(3, 1.1, .8), clip="walk", time=.25), fight=dict(eye=(1.6, 1.3, 2.6), clip="com_stand"),
                 sweep=dict(eye=(1.6, 1.8, 2.6), clip="sweep", time=.5), whirl=dict(eye=(1.6, 1.8, 2.6), clip="whirl", time=.4), down=dict(eye=(1.8, 1.2, 2.4), clip="down", time=.8), cheer=dict(eye=(.6, 1.1, 3), clip="cheer", time=.5))
    for name in sys.argv[2:]:
        png(out / f"look_{name}.png", one.picture(skin, 300, **(look | looks[name])))
