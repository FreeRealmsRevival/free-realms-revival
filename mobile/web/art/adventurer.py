"""The adventurer whom one plays: python adventurer.py OUT

Long legs, a red coat with gold on it, a hat for the job, and a broom that somebody handed over. All of it is
made here, out of simple shapes."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "tools/fr-models"))
from shapes import *

COAT, FRONT, SKIN, FACE, HAIR, TROUSERS, BOOT, GOLD, WOOD, STRAW, SHIRT, HAT, STRING, SOLE, LEATHER, BUCKLE = range(16)
red, gold, tan, hide = (.58, .13, .12), (.78, .60, .30), (.45, .38, .28), (.34, .22, .14)
skin = (.86, .67, .51)
# Painted, not dyed: light from above, folds, and a brush that one can see.
cloth = lambda c, seed=1: lambda u, v: mul(c, .66 + .44 * v + .20 * (noise(u * 7, v * 4, seed) - .5) + .12 * (noise(u * 26, v * 18, seed + 20) - .5))


def front(u, v):
    """The coat from ahead: open over a white shirt, a gold hem along the opening, two rows of buttons."""
    x = abs(u - .5) * 2
    gap = .06 + .30 * clamp((v - .50) / .5)
    if x < gap: return mul((.84, .80, .71), .72 + .20 * v + .14 * noise(u * 20, v * 20, 4) - (.25 if x < .012 and v > .5 else 0))
    if x < gap + .06: return mul(gold, .82 + .3 * v)
    c = cloth(red, 3)(u, v)
    for y in (.38, .52, .66):
        if math.hypot((x - gap - .16) * 1.2, (v - y) * 2) < .055: c = mul(gold, 1.05)
    return mul(c, .8) if abs(x - .62) < .012 else c


def face(u, v):
    """The front of the head, painted; u .5 is the nose. Quiet eyes under strong brows."""
    x, y = (u - .5) * 2, v
    c = mul(skin, .80 + .24 * v + .05 * (noise(u * 14, v * 14, 5) - .5))
    c = mix(c, mul(skin, .62), .55 * clamp((abs(x) - .34) / .22))                    # The cheeks turn away.
    c = mix(c, mul(skin, .70), .45 * clamp((.20 - y) / .12))
    for s in (-1, 1):
        c = mix(c, (.86, .46, .36), .38 * clamp(1 - math.hypot((x - s * .27) / .13, (y - .40) / .09)))
        c = mix(c, mul(skin, .68), .55 * clamp(1 - math.hypot((x - s * .165) / .130, (y - .560) / .062)))   # The hollow of the eye.
        ex, ey = (x - s * .165) / .078, (y - .540 - .006 * s * (x - s * .165) / .078) / .032
        lid = ex * ex + ey * ey
        if lid < 1: c = (.88, .86, .80) if ey < .55 else (.62, .58, .52)
        if lid < 1 and math.hypot(x - s * .162, (y - .541) * 1.1) < .034: c = mix((.30, .46, .44), (.14, .24, .26), clamp((y - .525) / .035))
        if lid < 1 and math.hypot(x - s * .162, (y - .541) * 1.1) < .016: c = (.07, .06, .06)
        if math.hypot(x - s * .162 - .012, y - .553) < .0065: c = (.92, .92, .88)
        if 1 <= lid < 1.7: c = (.27, .15, .10) if ey > .25 else mul(skin, .76)
        brow = .612 + .030 * (1 - ((x - s * .185) / .125) ** 2)
        thick = .015 * clamp((.305 - s * x) / .16) * clamp((s * x - .065) / .03)
        if thick > .002: c = mix(c, (.36, .16, .09), clamp((thick - abs(y - brow)) / .006 + .4))
        c = mix(c, mul(skin, .62), .7 * clamp(1 - math.hypot((x - s * .040) / .030, (y - .398) / .016)))    # Beside the nose.
    if .40 < y < .58: c = mix(c, mul(skin, 1.10), .55 * clamp(1 - abs(x) / .045))
    lip = .284 + 2.3 * x * x
    if abs(x) < .135 and abs(y - lip) < .0065: c = (.45, .21, .16)
    elif abs(x) < .110 and lip < y < lip + .017 * (1 - (x / .115) ** 2): c = mix(c, (.74, .40, .33), .8)
    elif abs(x) < .100 and lip - .026 * (1 - (x / .105) ** 2) < y < lip: c = mix(c, (.84, .50, .42), .8)
    c = mix(c, mul(skin, .74), .5 * clamp(1 - math.hypot(x / .07, (y - .232) / .012)))
    return c


def soft(f, step=1 / 768):
    """Four looks for each texel, so that a thin line has no steps."""
    return lambda u, v: mul(tuple(map(sum, zip(*(f(u + a * step, v + b * step) for a in (-1, 1) for b in (-1, 1))))), .25)


TILES = {
    COAT: cloth(red), FRONT: front, SKIN: cloth(skin, 5), FACE: soft(face),
    HAIR: lambda u, v: mul((.42, .15, .08), .62 + .55 * abs(math.sin(u * TAU * 4 + math.sin(v * 8)))),
    TROUSERS: lambda u, v: mul(cloth(tan, 7)(u, v), .92 + .10 * math.sin(v * 21 + 3 * math.sin(u * TAU))),
    BOOT: cloth((.38, .24, .15), 8), GOLD: lambda u, v: mul(gold, .78 + .35 * v), WOOD: lambda u, v: mul((.55, .38, .24), .8 + .35 * noise(u * 5, v * 40, 11)),
    STRAW: lambda u, v: mul((.76, .62, .34), .6 + .5 * abs(math.sin(u * TAU * 9 + 2 * noise(u * 6, v * 5, 12)))),
    SHIRT: cloth((.84, .80, .71), 2), HAT: cloth((.42, .28, .17), 4), STRING: cloth((.20, .36, .48), 6),
    SOLE: cloth((.24, .18, .17), 6), LEATHER: cloth(hide, 13), BUCKLE: lambda u, v: mul((.80, .64, .32), .8 + .4 * v),
}

HIP, CHEST, SHOULDER, NECK = 1.00, 1.14, 1.44, 1.54
KNEE, ANKLE, ELBOW, WRIST = .53, .10, 1.17, .93


def make():
    m = Model(4)
    m.joint("ROOT")
    m.joint("HIPS", "ROOT", (0, HIP, 0))
    m.joint("SPINE", "HIPS", (0, CHEST, 0))
    m.joint("HEAD", "SPINE", (0, NECK, 0))
    m.joint("TAIL", "HEAD", (0, 1.70, -.15))
    for s, side in ((1, "L"), (-1, "R")):
        m.joint(f"{side}_ARM", "SPINE", (s * .205, SHOULDER, 0))
        m.joint(f"{side}_ELBOW", f"{side}_ARM", (s * .262, ELBOW, 0))
        m.joint(f"{side}_HAND", f"{side}_ELBOW", (s * .280, WRIST, .01))
        m.joint(f"{side}_LEG", "HIPS", (s * .088, .95, 0))
        m.joint(f"{side}_KNEE", f"{side}_LEG", (s * .10, KNEE, 0))
        m.joint(f"{side}_FOOT", f"{side}_KNEE", (s * .105, ANKLE, 0))
    m.joint("BROOM", "R_HAND", (-.280, .87, .03))
    dim = lambda p: .70 + .32 * clamp(p[1] / 1.3)
    flat = lambda p: (p[0], p[1], p[2] * .68)

    # The coat: broad above, narrow at the belt, with skirts that go with the legs.
    def hem(p):
        k = .74 * clamp((1.0 - p[1]) / .22) * clamp(abs(p[0]) / .05)
        j = clamp((p[1] - 1.02) / .16)
        out = {"HIPS": (1 - k) * (1 - j), "SPINE": j, ("L_LEG" if p[0] > 0 else "R_LEG"): k}
        return {n: w for n, w in out.items() if w > .005}
    profile = [(.236, .74), (.218, .84), (.180, .98), (.148, 1.07), (.170, 1.20), (.206, 1.33), (.200, 1.42), (.130, 1.49), (.060, 1.53)]
    for f in bend(lathe(profile, 28), flat):
        ahead = all(p[2] > -.001 for p, _, _ in f)
        m.add([[(p, n, (.5 + p[0] / .48, (p[1] - .74) / .79)) for p, n, _ in f]] if ahead else [f], hem, FRONT if ahead else COAT, shade=dim)
    m.add(bend(lathe([(.09, .96), (.206, .88), (.229, .745)], 28), flat), hem, LEATHER, shade=.55)
    m.add(bend(ring(.236, .011, 28, 5), flat), hem, GOLD, (0, .742, 0))
    # A belt, a strap across the chest, a small pack, and a collar.
    m.add(bend(lathe([(.166, 1.025), (.158, 1.05), (.158, 1.09), (.162, 1.10)], 28), lambda p: (p[0], p[1], p[2] * .74)), "HIPS", LEATHER)
    m.add(box((.074, .070, .022), .010, 1), "HIPS", BUCKLE, (0, 1.062, .120))
    m.add(pipe([(.150, 1.475, .02), (.095, 1.37, .139), (-.02, 1.22, .128), (-.138, 1.09, .075)], .019, 6, 5), "SPINE", LEATHER)
    m.add(pipe([(.150, 1.475, .0), (.10, 1.38, -.135), (-.02, 1.22, -.130), (-.138, 1.09, -.07)], .019, 6, 5), "SPINE", LEATHER)
    m.add(box((.20, .22, .095), .03, 2), "SPINE", LEATHER, (-.01, 1.26, -.165), shade=1.15)
    m.add(box((.21, .085, .105), .025, 2), "SPINE", LEATHER, (-.01, 1.345, -.168), shade=1.35)
    m.add(box((.03, .045, .012), .005, 1), "SPINE", BUCKLE, (-.01, 1.305, -.222))
    m.add(put(lathe([(.056, 1.46), (.050, 1.60)], 12)), "HEAD", SKIN, (0, 0, .004), shade=.82)
    m.add(bend(lathe([(.115, 1.485), (.105, 1.54), (.088, 1.545), (.072, 1.49)], 18), lambda p: (p[0], p[1] + .05 * (-p[2]) - .06 * clamp(p[2] / .1), p[2] * .9)), "SPINE", COAT, shade=1.1)
    m.add(put(bend(ring(.074, .030, 16, 7, (2, 1)), lambda p: (p[0], p[1] - .35 * max(p[2], 0), p[2]))), "SPINE", STRING, (0, 1.525, .006))

    # Head: rather large, as they are in stories, with a chin.
    at = (0, 1.705, .006)
    def jaw(p):
        k = clamp(-p[1] / .15)
        return p[0] * (1 - .26 * k ** 2.2), p[1], p[2] * (1 - .10 * k) + .012 * k
    for f in bend(ball((.108, .148, .126), 26, 18), jaw):
        ahead = all(p[2] > -.001 for p, _, _ in f)
        m.add([[(p, n, (.5 + math.atan2(p[0], p[2]) / math.pi, (p[1] + .148) / .296)) for p, n, _ in f]] if ahead else [f], "HEAD", FACE if ahead else SKIN, at, shade=1.05)
    m.add(bend(ball((.0130, .027, .013), 12, 9), lambda p: (p[0] * (1 - .55 * clamp(p[1] / .03)), p[1], p[2] - .38 * max(p[1], 0))), "HEAD", SKIN, (0, 1.693, .1235), turn((1, 0, 0), -6), shade=1.0)
    for s in (1, -1):
        m.add(ball((.014, .034, .024), 9, 7), "HEAD", SKIN, (s * .108, 1.695, .0))
    crown = [f for f in ball((.118, .156, .140), 26, 18) if min(p[1] for p, _, _ in f) > (.050 if sum(p[2] for p, _, _ in f) > 0 else -.105)]
    m.add(crown, "HEAD", HAIR, at)
    for a, low in ((-68, 1.640), (-50, 1.708), (-30, 1.752), (-8, 1.764), (16, 1.756), (38, 1.730), (58, 1.695), (74, 1.640)):       # Hair over the brow.
        a = math.radians(a)
        top, tip = (.060 * math.sin(a), 1.782, .066 * math.cos(a)), (.128 * math.sin(a + .1), low, .148 * math.cos(a + .1))
        m.add(pipe([top, add(mix(top, tip, .55), (.016 * math.sin(a), -.004, .016 * math.cos(a))), tip], [.026, .022, .005], 7, 4), "HEAD", HAIR, shade=1.06)
    m.add(ring(.030, .013, 12, 6), "TAIL", STRING, (0, 1.70, -.165), turn((1, 0, 0), 62))
    m.add(pipe([(0, 1.71, -.14), (0, 1.71, -.22), (.01, 1.60, -.27), (.0, 1.44, -.24)], [.022, .044, .040, .005], 9, 5), "TAIL", HAIR)
    # The hat of the job: a broad brim, up at one side, and a feather.
    brim = lambda p: (p[0] * .96, p[1] + .9 * max(0, p[0] - .06) ** 1.35 - .10 * clamp(p[2] / .26) ** 2 * .3, p[2])
    tilt = both(turn((1, 0, 0), -7), turn((0, 0, 1), 4))
    m.add(bend(lathe([(.120, -.004), (.226, -.012), (.232, .0), (.225, .009), (.122, .013), (.114, .085), (.086, .125), (.0, .122)], 28, 2), brim), "HEAD", HAT, (0, 1.784, -.006), tilt)
    m.add(bend(lathe([(.125, .012), (.120, .042), (.114, .044)], 28, 2), brim), "HEAD", GOLD, (0, 1.784, -.006), tilt)
    m.add(put(bend(plate([(.0, 0), (.045, .06), (.050, .17), (.0, .30), (-.030, .17), (-.024, .06)], .012), lambda p: (p[0], p[1], p[2] - 1.6 * p[1] ** 2))), "HEAD", STRING, (.112, 1.814, -.02), both(turn((0, 0, 1), -20), turn((1, 0, 0), -30)), shade=1.1)

    for s, side in ((1, "L"), (-1, "R")):
        arm, elbow, hand = (s * .205, SHOULDER - .015, 0), (s * .262, ELBOW, 0), (s * .279, WRIST + .02, .008)
        m.add(ball((.072, .066, .066), 12, 8), f"{side}_ARM", COAT, arm)
        m.add(ball((.080, .030, .072), 12, 7), f"{side}_ARM", GOLD, (s * .216, SHOULDER + .036, 0), turn((0, 0, 1), -s * 24))
        m.add(pipe([arm, elbow], [.063, .050], 11), f"{side}_ARM", COAT, shade=dim)
        m.add(ball(.053, 12, 8), f"{side}_ELBOW", COAT, elbow, shade=.95)
        m.add(pipe([elbow, mix(elbow, hand, .7)], [.045, .040], 11), f"{side}_ELBOW", SHIRT, shade=dim)
        m.add(put(ring(.047, .013, 16, 6), add(elbow, (s * .002, -.035, 0))), f"{side}_ELBOW", GOLD)
        # A cuff that is wide at its rim and closes round the wrist, and a hand with fingers, a little bent.
        rim, wrist = mix(elbow, hand, .50), (s * .280, .925, .011)
        m.add(pipe([rim, mix(rim, wrist, .6), wrist], [.056, .046, .033], 12, 4), f"{side}_ELBOW", LEATHER, shade=1.2)
        m.add(put(ring(.051, .009, 16, 6), rim), f"{side}_ELBOW", LEATHER, shade=1.35)
        m.add(ball((.033, .030, .036), 11, 8), f"{side}_HAND", LEATHER, wrist, shade=1.2)
        m.add(ball((.028, .050, .043), 12, 9), f"{side}_HAND", SKIN, (s * .281, .882, .018))
        for k, long in enumerate((.052, .060, .057, .046)):
            z = .049 - .0205 * k
            m.add(pipe([(s * .283, .868, z), (s * .284, .868 - long * .55, z + .002), (s * .270, .868 - long, z + .003)], [.0135, .0130, .0085], 7, 4), f"{side}_HAND", SKIN)
            m.add(ball(.0088, 7, 5), f"{side}_HAND", SKIN, (s * .270, .868 - long, z + .003))
        m.add(pipe([(s * .276, .905, .046), (s * .264, .875, .066), (s * .256, .848, .068)], [.0150, .0140, .0095], 7, 4), f"{side}_HAND", SKIN)
        m.add(ball(.0098, 7, 5), f"{side}_HAND", SKIN, (s * .256, .848, .068))
        hip, knee, ankle = (s * .088, .95, 0), (s * .10, KNEE, 0), (s * .105, .14, 0)
        m.add(ball((.088, .085, .088), 12, 8), f"{side}_LEG", TROUSERS, (s * .080, .95, 0), shade=.75)
        m.add(pipe([hip, mix(hip, knee, .5), knee], [.094, .098, .086], 12, 3), f"{side}_LEG", TROUSERS, shade=.88)
        m.add(ball(.080, 11, 7), f"{side}_KNEE", TROUSERS, knee, shade=.92)
        m.add(pipe([knee, mix(knee, ankle, .35), mix(knee, ankle, .55)], [.084, .080, .062], 12, 3), f"{side}_KNEE", TROUSERS, shade=.92)
        m.add(put(lathe([(.050, .10), (.052, .18), (.068, .33), (.080, .39), (.080, .425), (.070, .43)], 14), (s * .104, 0, -.004)), f"{side}_KNEE", BOOT, shade=.95)
        m.add(put(ring(.080, .010, 16, 6), (s * .104, .42, -.004)), f"{side}_KNEE", GOLD)
        m.add(put(ring(.056, .010, 16, 5), (s * .104, .20, -.002)), f"{side}_KNEE", LEATHER)
        m.add(bend(ball((.062, .074, .150), 14, 10), lambda p: (p[0] * (1 + .5 * clamp(p[2] / .13) * .4), max(p[1], -.050) - .10 * max(p[2], 0) * (p[1] > 0), p[2])), f"{side}_FOOT", BOOT, (s * .109, .072, .056))
        m.add(ball((.070, .018, .158), 14, 5), f"{side}_FOOT", SOLE, (s * .109, .020, .058), shade=.9)

    # The broom, held at its middle, straws ahead and down.
    B, q = (-.280, .87, .03), turn((1, 0, 0), 62)
    m.add(put(lathe([(.017, -.72), (.019, -.70), (.019, .72), (.012, .73)], 9), q=q), "BROOM", WOOD, B)
    m.add(put(lathe([(.030, .66), (.050, .72), (.054, .77)], 14), q=q), "BROOM", STRING, B)
    m.add(put(bend(lathe([(.050, .76), (.085, .88), (.120, 1.08), (.112, 1.12), (.0, 1.09)], 18, 2), lambda p: (p[0] * 1.35, p[1], p[2] * .62)), q=q), "BROOM", STRAW, B)
    for k in range(16):
        a = k * TAU / 16
        root, tip = (.09 * math.sin(a), .96, .042 * math.cos(a)), ((.150 + .02 * (k % 3)) * math.sin(a + .1), 1.12 + .035 * (k * 7 % 4), .075 * math.cos(a + .1))
        m.add(put(pipe([root, tip], [.017, .003], 5), q=q), "BROOM", STRAW, B, shade=1.05)
    move(m)
    return m


LEGS = 1.42                    # How much longer the legs are than those that the bends below were measured on.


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
        out = {"ROOT": (None, turn(Y, whole)), "HIPS": ((sway, -down * LEGS, ahead), both(turn(X, roll), go(hips))), "SPINE": (None, go(spine)), "HEAD": (None, go(head)), "TAIL": (None, turn(X, tail))}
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
    one, skin = make(), atlas(TILES, 768, 4)
    one.write(out / "adventurer.gltf")
    png(out / "adventurer.png", skin)
    look = dict(at=(0, 1.0, 0), wide=2.5, back=(150, 190, 215))
    looks = dict(front=dict(eye=(.9, 1.3, 3), clip="stand"), back=dict(eye=(-2, 1.4, -2.2), clip="stand"), head=dict(eye=(.5, 1.75, 2), at=(0, 1.70, 0), wide=.75, clip="stand"),
                 run=dict(eye=(3, 1.1, .8), clip="run", time=.25), walk=dict(eye=(3, 1.1, .8), clip="walk", time=.25), fight=dict(eye=(1.6, 1.3, 2.6), clip="com_stand"),
                 sweep=dict(eye=(1.6, 1.8, 2.6), clip="sweep", time=.5), whirl=dict(eye=(1.6, 1.8, 2.6), clip="whirl", time=.4), down=dict(eye=(1.8, 1.2, 2.4), clip="down", time=.8), cheer=dict(eye=(.6, 1.1, 3), clip="cheer", time=.5))
    for name in sys.argv[2:]:
        png(out / f"look_{name}.png", one.picture(skin, 300, **(look | looks[name])))
