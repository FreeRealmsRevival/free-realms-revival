"""What stands on Snooze Isle: python island.py OUT. One picture for all of it but the leaves."""
import random, sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "tools/fr-models"))
from shapes import *

BARK, WALL, LEAF, ROCK, MOSS, PLANK, STONE, DOOR, IRON, DARK, SIGN, STEP, WOOD, ROPE, WINDOW, SHINE = range(16)
grain = lambda c, seed, k=.35, n=6: lambda u, v: mul(c, 1 - k / 2 + k * noise(u * n, v * n * 5, seed))
spots = lambda c, seed, k=.3, n=14: lambda u, v: mul(c, 1 - k / 2 + k * (.6 * noise(u * n, v * n, seed) + .4 * noise(u * n * 2.7, v * n * 2.7, seed + 1)))


def planks(u, v):
    n = int(u * 4)
    edge = min(u * 4 % 1, 1 - u * 4 % 1)
    return mul((.66, .51, .36), (.55 if edge < .05 else .88 + .09 * (n % 2)) * (.85 + .3 * noise(u * 26, v * 3, 31)))


def door(u, v):
    if v < .04 or abs(u - .5) > .46: return (.25, .15, .10)
    if math.hypot(u - .78, (v - .45) * 1.6) < .05: return (.95, .78, .35)
    return mul((.18, .46, .50), (.62 if u * 5 % 1 < .07 else 1) * (.85 + .3 * noise(u * 30, v * 4, 32)))


def sign(u, v):
    c = planks(v, u)
    x = u if v > .5 else 1 - u
    y = abs(v % .5 - .25)
    if (.25 < x < .62 and y < .035) or (.60 < x < .80 and y < (.80 - x) * .6): c = (.97, .90, .72)
    return c


def leaf_skin(u, v):
    """A leaf from its stalk (v 0) to its tip, with a rib and veins."""
    x = abs(u - .5) * 2
    vein = abs((v * 7 + x * 2.2) % 1 - .5) * 2
    c = mix((.27, .55, .20), (.55, .76, .28), clamp(.25 + .75 * v - .25 * x))
    c = mul(c, .90 + .20 * noise(u * 18, v * 18, 41) + .10 * vein)
    return mul(c, .72) if x < .045 else mix(c, (.72, .80, .36), .6) if x > .90 else c


def window(u, v):
    x, y = (u - .5) * 2, (v - .5) * 2
    if abs(x) > .80 or abs(y) > .84: return mul((.50, .32, .20), .8 + .4 * noise(u * 9, v * 30, 42))
    if abs(x + .25 * math.sin(y * 2.4)) < .07 or abs(y - .25 * math.sin(x * 2.4)) < .06: return .42, .27, .17
    return mix((1, .74, .32), (1, .93, .62), clamp(1 - math.hypot(x, y) * .8))


TILES = {
    BARK: grain((.47, .33, .23), 1), WALL: lambda u, v: mul(mix((.72, .56, .36), (.93, .82, .58), clamp(v * 1.5)), .84 + .26 * noise(u * 9, v * 9, 2) + .08 * noise(u * 40, v * 40, 3)),
    LEAF: leaf_skin, ROCK: lambda u, v: mul(mix((.34, .52, .62), (.60, .76, .78), noise(u * 5, v * 5, 4)), .78 + .30 * noise(u * 16, v * 16, 5) + .10 * noise(u * 50, v * 50, 6)),
    MOSS: spots((.42, .58, .28), 5, .4), PLANK: planks, STONE: lambda u, v: mul(mix((.55, .36, .22), (.74, .52, .33), noise(u * 6, v * 6, 7)), .78 + .36 * noise(u * 24, v * 24, 8)),
    DOOR: door, IRON: spots((.24, .27, .32), 7), DARK: spots((.20, .25, .27), 9, .2), SIGN: sign, STEP: lambda u, v: mul(mix((.52, .62, .62), (.78, .76, .68), noise(u * 7, v * 7, 10)), .82 + .3 * noise(u * 22, v * 22, 11)),
    WOOD: grain((.58, .36, .24), 12, .4, 5), ROPE: lambda u, v: mul((.80, .70, .48), .7 + .4 * abs(math.sin((u + v * 3) * TAU * 3))),
    WINDOW: window, SHINE: lambda u, v: mix((.42, .94, 1), (.85, 1, 1), noise(u * 8, v * 8, 13)),
}


def wrap(f):
    """A picture that goes round: its right side runs into its left one."""
    return lambda u, v: mix(f(u, v), f(u - 1, v), clamp((u - .7) / .3)) if u > .7 else f(u, v)


for tile in (WALL, ROCK, STONE, STEP):
    TILES[tile] = wrap(TILES[tile])


def lumpy(faces, k, n, seed):
    def f(p):
        d = unit(p)
        return mul(p, 1 + k * (noise(d[0] * n + 9, d[1] * n + d[2] * n * 1.3 + 9, seed) - .5) + k * .4 * (noise(d[2] * n * 3 + 20, d[0] * n * 3 + d[1] * n * 2 + 20, seed + 1) - .5))
    return bend(faces, f)


def leafy(out, name, at, size, count, seed, trunk=None):
    """A crown of cards with leaves on them, all lit as if it were one ball."""
    m, r = Model(4), random.Random(seed)
    if trunk:
        trunk(m)
    for i in range(count):
        y = 1 - 2 * (i + .5) / count
        a, w = i * 2.399963, math.sqrt(1 - y * y)
        d = (w * math.cos(a), y, w * math.sin(a))
        if d[1] < -.72: continue
        k = r.uniform(.62, .98)
        p = add(at, tuple(x * s * k for x, s in zip(d, size)))
        side = r.uniform(.8, 1.15) * size[0] * .62
        q = both(turn((0, 1, 0), math.degrees(math.atan2(d[0], d[2])) + r.uniform(-35, 35)), both(turn((1, 0, 0), -math.degrees(math.asin(d[1])) * .7 + r.uniform(-25, 25)), turn((0, 0, 1), r.uniform(0, 360))))
        corner = lambda x, y_: add(p, rotate(q, (x * side, y_ * side, .18 * side * (1 - x * x - y_ * y_))))
        soft = lambda c: unit(add(sub(c, at), (0, .35 * size[1], 0)))
        cells = []
        for gx in (-1, 0):
            for gy in (-1, 0):
                cells.append([(corner(x, y_), soft(corner(x, y_)), (.5 + x / 2, .5 + y_ / 2)) for x, y_ in ((gx, gy), (gx + 1, gy), (gx + 1, gy + 1), (gx, gy + 1))])
        # The whole picture is one tile here, so it has no edge to keep from its neighbours.
        edge, m.edge, m.tiles = m.edge, 0, 1
        m.add(cells, None or "", 0, shade=1.0, material="leaf")
        m.edge, m.tiles = edge, 4
    m.write(out / f"{name}.gltf")


def trunk(m):
    """Bent, as if it had thought about it for a long time."""
    m.add(pipe([(.10, -.4, 0), (.16, .5, .05), (-.24, 1.4, .10), (.06, 2.3, -.05), (.02, 3.2, 0)], [.50, .30, .23, .20, .10], 11, 5, 2), "", BARK, shade=lambda p: .74 + .22 * clamp(p[1] / 2))
    for a, up, far, high in ((20, 2.0, 1.5, 1.3), (140, 2.2, 1.6, 1.2), (255, 1.8, 1.6, 1.5), (320, 2.5, 1.2, .9)):
        d = (math.sin(math.radians(a)), 0, math.cos(math.radians(a)))
        m.add(pipe([(-.02, up, .02), add(mul(d, far * .5), (0, up + .20, 0)), add(mul(d, far * .85), (0, up + high * .5, 0)), add(mul(d, far), (0, up + high, 0))], [.15, .12, .08, .03], 7, 4), "", BARK, shade=.82)
    for a in range(0, 360, 60):
        d = (math.sin(math.radians(a)), 0, math.cos(math.radians(a)))
        m.add(pipe([add(mul(d, .14), (.12, .42, 0)), add(mul(d, .48), (.10, .10, 0)), add(mul(d, .85), (.08, -.18, 0))], [.19, .14, .05], 6, 3), "", BARK, shade=.70)


def rock():
    """The blue boulders of these parts: large, smooth, one leaning on another."""
    m = Model(4)
    m.add(bend(lumpy(ball(1, 22, 15, 2), .26, 1.5, 7), lambda p: (p[0] * .95, p[1] * .86 + .30, p[2] * .82)), "", ROCK, shade=lambda p: .66 + .42 * clamp(p[1]))
    m.add(bend(lumpy(ball(.55, 16, 10), .22, 1.7, 13), lambda p: (p[0], p[1] * .72, p[2])), "", ROCK, (.92, .12, .46), shade=lambda p: .70 + .5 * clamp(p[1]))
    return m


def petal(long, wide, drop, curl, thick=.05):
    """A leaf that lies from the origin along +Z, falls by `drop` and turns up at its tip. Both its sides."""
    def f(u, v, off=0.0):
        t, x = v, (u - .5) * 2
        t = max(t, 0.0)
        w = wide * max(0.0, math.sin(math.pi * min(1, .12 + .88 * t ** .75))) ** .8 * (1 - .15 * t)
        y = -drop * t ** 1.7 + curl * clamp((t - .72) / .28) ** 2 + .16 * wide * (abs(x) ** 1.5) * (1 if t < .8 else .4) + .03 * math.sin(t * 16) * abs(x)
        return x * w, y + off, long * t
    return grid(lambda u, v: f(u, v), 6, 11, flip=True) + grid(lambda u, v: f(u, v, -thick), 6, 11)


def house():
    """A round house under leaves, with a crest on its top. Its door looks along +Z."""
    m = Model(4)
    def bulge(p):
        a = math.atan2(p[0], p[2])
        k = 1 + .035 * abs(math.sin(a * 4)) * clamp((2.6 - p[1]) / 2)
        return p[0] * k * 1.12, p[1], p[2] * k
    m.add(lathe([(4.0, -.7), (4.0, .12), (3.85, .22), (0, .24)], 24, 6), "", PLANK, shade=.80)
    m.add(bend(lathe([(2.65, .1), (2.98, .6), (3.10, 1.2), (2.92, 1.75), (2.4, 2.25), (1.5, 2.55), (0, 2.65)], 32, 4), bulge), "", WALL, shade=lambda p: .72 + .34 * clamp(p[1] / 2.4))
    for k in range(16):                                     # Stones round its foot.
        a = (k + .3) * TAU / 16
        if abs(math.sin(a)) < .22 and math.cos(a) > 0: continue
        m.add(ball((.36, .26, .26), 8, 6), "", ROCK, (3.12 * math.sin(a) * 1.12, .28, 3.0 * math.cos(a)), turn((0, 1, 0), math.degrees(a)), shade=.72 + .1 * (k % 3))
    for row, (count, long, wide, drop, curl, y, back) in enumerate(((9, 3.85, 1.45, 1.30, .45, 3.05, 0), (7, 2.7, 1.2, .62, .34, 3.22, 26))):
        for k in range(count):
            q = turn((0, 1, 0), k * 360 / count + back)
            m.add(bend(put(petal(long, wide, drop, curl), q=q), lambda p: (p[0] * 1.10, p[1], p[2])), "", LEAF, (0, y + .03 * (k % 2), 0), shade=(.80 if row == 0 else 1.02) + .06 * (k % 2))
    # The crest: a wooden hoop between two horns, two leaves over it, and a carved sprout inside.
    m.add(put(ring(.62, .13, 22, 8), q=turn((1, 0, 0), 90)), "", WOOD, (0, 4.35, 0))
    m.add(put(disc(.52, .06, 18), (0, 4.35, .02)), "", DARK, shade=1.3)
    m.add(put(disc(.52, .06, 18), q=turn((0, 1, 0), 180)), "", DARK, (0, 4.35, -.02), shade=1.3)
    for z in (.12, -.12):
        m.add(pipe([(0, 4.02, z), (.02, 4.30, z), (0, 4.45, z)], [.05, .05, .03], 6, 3), "", SHINE, shade=.85)
        for s in (-1, 1):
            m.add(ball((.15, .10, .04), 9, 6), "", LEAF, (s * .13, 4.52, z), turn((0, 0, 1), s * 32), shade=1.25)
    for s in (-1, 1):
        m.add(pipe([(s * .35, 3.2, 0), (s * .82, 3.75, 0), (s * .92, 4.4, 0), (s * .55, 5.05, 0), (0, 5.45, 0)], [.17, .15, .13, .11, .07], 9, 5), "", WOOD, shade=.95)
        m.add(pipe([(s * .92, 4.3, 0), (s * 1.28, 4.35, 0), (s * 1.38, 4.66, 0), (s * 1.18, 4.74, 0)], [.10, .08, .06, .03], 7, 4), "", WOOD)
        side = both(turn((0, 1, 0), 90 * s), turn((1, 0, 0), 16))
        m.add(put(petal(1.75, .55, .95, .40), q=side), "", LEAF, (0, 5.52, 0), shade=1.05)
    # The door with its frame, steps, and round windows that somebody has a lamp behind.
    for k in range(3):
        m.add(box((2.0 - .22 * k, .20, .62), .05, 2), "", PLANK, (0, -.18 + .18 * k, 4.35 - .36 * k), shade=.9)
    m.add(put(bend(disc(.76, .05, 20), lambda p: (p[0], p[1] * 1.42, p[2])), (0, 1.18, 3.10)), "", DOOR, shade=1.05)
    m.add(pipe([(.80, .2, 3.02), (.88, 1.1, 3.08), (.62, 2.02, 3.0), (0, 2.34, 2.95), (-.62, 2.02, 3.0), (-.88, 1.1, 3.08), (-.80, .2, 3.02)], .13, 8, 5, 3), "", WOOD)
    for a in (42, -42, 90, -90, 150, 210):
        s, c = math.sin(math.radians(a)), math.cos(math.radians(a))
        q = both(turn((0, 1, 0), math.degrees(math.atan2(s / 1.12, c))), turn((1, 0, 0), -4))
        at = (3.17 * s * 1.12, 1.50, 3.17 * c)
        m.add(put(bend(disc(.42, .03, 16), lambda p: (p[0], p[1] * 1.3, p[2]))), "", WINDOW, at, q, shade=1.25)
        m.add(put(bend(ring(.44, .075, 18, 6), lambda p: (p[0], p[1], p[2] * 1.3)), q=turn((1, 0, 0), 90)), "", WOOD, at, q)
    for x, z, k in ((2.0, 3.0, 1), (-2.1, 3.1, 1.15), (-2.65, 2.55, .8)):       # Baskets.
        m.add(put(lathe([(.22 * k, 0), (.32 * k, .22 * k), (.27 * k, .46 * k), (.20 * k, .47 * k), (0, .40 * k)], 12, 3), (x, .22, z)), "", ROPE, shade=.9)
    return m


SLAB = [(1.02, -.6), (1.06, .4), (1.10, 1.4), (1.05, 2.5), (.90, 3.5), (.62, 4.3), (.30, 4.75), (.0, 4.9)]


def slab(y, a, out=0.0):
    """A place on the warpstone: at the height `y`, `a` degrees round from the front."""
    for (r0, y0), (r1, y1) in zip(SLAB, SLAB[1:]):
        if y <= y1 or y1 == SLAB[-1][1]:
            r = r0 + (r1 - r0) * clamp((y - y0) / (y1 - y0))
            break
    s, c = math.sin(math.radians(a)), math.cos(math.radians(a))
    return lean(((r + out) * s, y, (r + out) * c))


def lean(p):
    """Flat, broad, and a little bent, like a thumb."""
    return p[0] * .98 + .30 * math.sin(p[1] * .55) - .1, p[1], p[2] * .56 + .10 * p[1] - .012 * p[1] ** 2


def warpstone():
    m = Model(4)
    m.add(bend(lathe(SLAB, 26, 2), lambda p: lean((p[0] * (1 + .06 * math.sin(p[1] * 3.1 + 1)), p[1], p[2] * (1 + .06 * math.sin(p[1] * 2.3))))), "", STONE, shade=lambda p: .72 + .34 * clamp(p[1] / 4))
    for s in (1, -1):                                       # Wood that has grown round its foot.
        m.add(pipe([(s * 1.5, -.3, .5), (s * 1.12, .45, .72), (s * .45, .85, .90), (-s * .35, 1.22, .92), (-s * 1.02, 1.62, .42)], [.22, .19, .15, .11, .04], 8, 5), "", BARK, shade=.9)
    m.add(pipe([(1.3, -.3, -.6), (.9, .7, -.62), (.0, 1.1, -.66), (-.9, .8, -.55), (-1.4, -.3, -.5)], [.2, .17, .14, .16, .2], 8, 5), "", BARK, shade=.8)
    r = random.Random(12)
    m.add(lathe([(3.0, -.5), (2.95, .10), (2.75, .17), (0, .18)], 30, 6), "", STEP, shade=.95)
    for k in range(11):
        a = k * TAU / 11 + .2
        if math.cos(a) > .84: continue
        m.add(bend(lumpy(ball(.42, 10, 7), .3, 2, 20 + k), lambda p: (p[0], p[1] * r_high[k % 4], p[2])), "", ROCK, (2.95 * math.sin(a), .12, 2.95 * math.cos(a)), shade=.84)
    return m


r_high = (.7, 1.1, .85, 1.35)
RUNES = [[(3.9, 8), (3.2, -26), (2.5, -20), (2.2, 10), (2.6, 34), (3.2, 22), (3.0, 0)], [(2.2, 10), (1.9, 30), (1.75, 60), (2.4, 82), (3.1, 80)],
         [(2.5, -20), (2.0, -48), (2.4, -80), (3.2, -84), (3.7, -50)], [(3.9, 8), (4.3, 20), (4.55, 60)], [(3.0, 172), (2.3, 200), (1.9, 172), (2.3, 145), (3.0, 172), (3.8, 176)]]


def runes(tile, shade):
    """The lines on the stone: a file of their own, for at first they are dark."""
    m = Model(4)
    for line in RUNES:
        m.add(pipe([slab(y, a, .035) for y, a in line], .075, 6, 5), "", tile, shade=shade)
    m.add(ball((.20, .20, .10), 12, 8), "", tile, slab(3.0, 0, .02), shade=shade)
    return m


def rings():
    """What turns round a warpstone that is awake."""
    m = Model(4)
    for big, y, tilt in ((2.35, 1.5, 12), (2.6, 2.6, -16), (2.15, 3.6, 24)):
        m.add(put(ring(big, .028, 40, 5), q=turn((1, 0, .4), tilt)), "", SHINE, (0, y, 0), shade=2)
    m.add(ball(.17, 10, 7), "", SHINE, (2.35, 2.2, 0), shade=2)
    m.add(ball(.12, 10, 7), "", SHINE, (-2.0, 3.1, .9), shade=2)
    return m


def fence():
    """Three metres of it, along X."""
    m = Model(4)
    r = random.Random(9)
    for x in (-1.5, 0, 1.5):
        m.add(pipe([(x, -.3, 0), (x + .03, .4, 0), (x - .02, .98 + r.uniform(0, .1), 0)], [.10, .085, .07], 7, 3), "", WOOD, shade=.8)
    for y in (.38, .76):
        m.add(pipe([(-1.6, y, .07), (-.6, y + .06, .08), (.5, y - .05, .07), (1.6, y + .02, .08)], .05, 6, 4), "", WOOD, shade=.95)
    return m


def stage():
    """The landing stage. Its deck is at 0.35 m here and it goes along Z."""
    m = Model(4)
    r = random.Random(3)
    for k in range(20):
        m.add(box((2.5 + r.uniform(-.08, .08), .09, .43), .02, 1), "", PLANK, (r.uniform(-.03, .03), .30, -4.75 + k * .5), turn((0, 1, 0), r.uniform(-1.2, 1.2)), shade=r.uniform(.85, 1.08))
    for z in (-4.4, -1.4, 1.6, 4.6):
        for s in (-1, 1):
            m.add(lathe([(.13, -3.2), (.13, .72), (.10, .76), (0, .77)], 9), "", BARK, (s * 1.22, 0, z), shade=.85)
            m.add(put(ring(.15, .03, 10, 5), (s * 1.22, .52, z)), "", ROPE)
    for s in (-1, 1):
        for a, b in ((-4.4, -1.4), (-1.4, 1.6), (1.6, 4.6)):
            m.add(pipe([(s * 1.22, .60, a), (s * 1.24, .38, (a + b) / 2), (s * 1.22, .60, b)], .025, 6, 5, 1), "", ROPE)
    # A small boat that brought one here.
    hull = lambda k: bend(ball((.72, .55, 1.75), 18, 12), lambda p: (p[0] * k * (1 - .25 * abs(p[2]) / 1.75), min(p[1], .10 + .16 * (p[2] / 1.75) ** 2) * k, p[2] * k))
    B = (2.45, -.10, 2.2)
    m.add([f for f in hull(1.0) if min(n[1] for _, n, _ in f) < .6], "", DOOR, B, shade=1.0)
    m.add([[(p, mul(n, -1), t) for p, n, t in f][::-1] for f in hull(.94) if min(n[1] for _, n, _ in f) < .6], "", PLANK, B, shade=.8)
    for z in (-.6, .5):
        m.add(box((1.16, .06, .28), .015, 1), "", PLANK, add(B, (0, .02, z)))
    return m


def bench():
    m = Model(4)
    for y, z in ((.46, .0), (.46, .17), (.74, -.17), (.93, -.22)):
        m.add(box((1.7, .05 if z >= 0 else .14, .15 if z >= 0 else .05), .015, 1), "", PLANK, (0, y, z))
    for s in (-.7, .7):
        m.add(pipe([(s, 0, .2), (s, .43, .18), (s, .45, -.10), (s, 1.02, -.25)], .035, 7, 3), "", IRON)
        m.add(pipe([(s, .44, -.10), (s, 0, -.24)], .035, 7), "", IRON)
    return m


def signpost():
    m = Model(4)
    m.add(lathe([(.10, -.4), (.085, 1.95), (.10, 1.98), (0, 2.08)], 9), "", BARK)
    m.add(box((1.05, .28, .07), .02, 1), "", SIGN, (.32, 1.68, .08), turn((0, 1, 0), -14))
    m.add(box((1.0, .26, .07), .02, 1), "", SIGN, (-.30, 1.34, .08), both(turn((0, 1, 0), 200), turn((0, 0, 1), 0)))
    return m


def leaf(light, dark, size=256):
    """A spray of round leaves."""
    r = random.Random(8)
    blobs = []
    for i in range(46):
        a, k = i * 2.399963, math.sqrt((i + .5) / 46) * .40
        blobs.append((.5 + k * math.cos(a), .5 + k * math.sin(a), r.uniform(.055, .085), r.uniform(0, TAU), r.uniform(.72, 1.12), r.random()))
    def f(u, v):
        for x, y, s, a, k, warm in reversed(blobs):
            dx, dy = u - x, v - y
            p, q = dx * math.cos(a) + dy * math.sin(a), -dx * math.sin(a) + dy * math.cos(a)
            d = math.hypot(p / s, q / (s * .68))
            if d < 1:
                c = mix(dark, light, warm)
                return (*mul(c, k * (.80 + .28 * clamp(1 - d) + (.10 if q > 0 else -.05) - (.12 if abs(q) < s * .06 else 0))), 1.0)
        return *mix(dark, light, .4), 0.0
    return atlas({0: f}, size, 1)


def tufts():
    """Four pictures side by side for the grass: blades, and three flowers."""
    r = random.Random(5)
    kinds = []
    for k in range(4):
        blades = [(r.uniform(.12, .88), r.uniform(-.25, .25), r.uniform(.55, .98) * (1 if k == 0 else .62), r.uniform(.022, .036), r.uniform(.75, 1.15)) for _ in range(26)]
        heads = [(.5 + (j - 1) * .26 + r.uniform(-.04, .04), r.uniform(.66, .84), r.uniform(.10, .13)) for j in range(3)] if k else []
        kinds.append((blades, heads, ((1, 1, 1), (.98, .97, .92), (.80, .56, .90), (.98, .62, .42))[k]))
    def tile(k):
        blades, heads, color = kinds[k]
        def f(u, v):
            for x, y, s in heads:
                d, a = math.hypot(u - x, v - y), math.atan2(v - y, u - x)
                if d < s * .32: return .98, .80, .28, 1.0
                if d < s * (.72 + .28 * math.cos(a * 6)): return (*mul(color, .82 + .2 * d / s), 1.0)
                if v < y and abs(u - x - .03 * math.sin(v * 9)) < .011: return .36, .55, .22, 1.0
            for x, lean, high, wide, light in blades:
                k = v / high
                if k < 1 and abs(u - x - lean * k * k) < wide * (1 - k ** 1.6):
                    return (*mul(mix((.27, .47, .17), (.60, .76, .30), k), light), 1.0)
            return .42, .60, .24, 0.0
        return f
    return atlas({k: tile(k) for k in range(4)}, 256, 2)


if __name__ == "__main__":
    out = Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    skin = atlas(TILES, 512, 4)
    png(out / "island.png", skin)
    png(out / "leaf.png", leaf((.58, .76, .26), (.30, .58, .22)))
    png(out / "blossom.png", leaf((1, .74, .86), (.92, .46, .68), 128))
    png(out / "tufts.png", tufts())
    leafy(out, "tree", (0, 3.75, 0), (2.5, 1.15, 2.5), 74, 2, trunk)
    leafy(out, "bush", (0, .42, 0), (.72, .52, .72), 22, 6)
    models = dict(rock=rock(), house=house(), warpstone=warpstone(), runes_out=runes(DARK, .8), runes_lit=runes(SHINE, 2), rings=rings(), stage=stage(), bench=bench(), signpost=signpost(), fence=fence())
    for name, m in models.items():
        m.write(out / f"{name}.gltf")
    views = dict(rock=((0, .3, 0), 2.6), house=((0, 2.3, 0), 10), warpstone=((0, 2.2, 0), 7), rings=((0, 2.2, 0), 7), stage=((0, 0, 0), 11), bench=((0, .5, 0), 2.2), signpost=((0, 1, 0), 2.6), fence=((0, .5, 0), 3.6))
    for name in sys.argv[2:]:
        at, wide = views[name]
        more = [runes(SHINE, 1.6), rings()] if name == "warpstone" else []
        for one in more:
            models[name].faces += one.faces
        png(out / f"look_{name}.png", models[name].picture(skin, 420, eye=add(at, (wide * .5, wide * .28, wide)), at=at, wide=wide, back=(150, 190, 215)))
