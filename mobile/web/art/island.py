"""What stands on Snooze Isle: python island.py OUT. One picture for all of it but the leaves."""
import random, sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "tools/fr-models"))
from shapes import *

BARK, WALL, BAND, ROCK, MOSS, PLANK, ROOF, DOOR, IRON, GLASS, SIGN, STEP, PINE, ROPE, WINDOW, CREAM = range(16)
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


TILES = {
    BARK: grain((.47, .33, .23), 1), WALL: spots((.95, .93, .88), 2, .14), BAND: spots((.84, .30, .25), 3, .16), ROCK: spots((.60, .60, .62), 4, .4, 7),
    MOSS: spots((.42, .58, .28), 5, .4), PLANK: planks, ROOF: lambda u, v: mul((.30, .38, .52), (.7 if (v * 6) % 1 < .12 or (u * 8 + int(v * 6) * .5) % 1 < .06 else 1) * (.85 + .3 * noise(u * 20, v * 20, 6))),
    DOOR: door, IRON: spots((.24, .27, .32), 7), GLASS: lambda u, v: mix((.60, .78, .82), (.86, .95, .95), v), SIGN: sign, STEP: spots((.72, .69, .64), 8),
    PINE: lambda u, v: mul((.20, .43, .31), .62 + .45 * v + .25 * noise(u * 26, v * 9, 9)), ROPE: lambda u, v: mul((.80, .70, .48), .7 + .4 * abs(math.sin((u + v * 3) * TAU * 3))),
    WINDOW: lambda u, v: (.93, .91, .85) if min(u, 1 - u, v, 1 - v) < .10 or abs(u - .5) < .04 or abs(v - .5) < .04 else mix((1, .78, .36), (1, .92, .62), v), CREAM: spots((.98, .95, .86), 10, .1),
}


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
    m.add(pipe([(0, -.3, 0), (.05, .7, .02), (-.08, 1.6, .05), (.02, 2.6, 0)], [.34, .20, .16, .10], 10, 4, 2), "", BARK, shade=lambda p: .7 + .25 * clamp(p[1] / 2))
    for a, up in ((20, 1.5), (150, 1.75), (265, 1.6)):
        d = (math.sin(math.radians(a)), 0, math.cos(math.radians(a)))
        m.add(pipe([(-.05, up, .04), add(mul(d, .45), (0, up + .45, 0)), add(mul(d, .8), (0, up + 1.1, 0))], [.10, .07, .03], 7, 3), "", BARK, shade=.8)
    for a in range(0, 360, 72):
        d = (math.sin(math.radians(a)), 0, math.cos(math.radians(a)))
        m.add(pipe([add(mul(d, .10), (0, .35, 0)), add(mul(d, .32), (0, .08, 0)), add(mul(d, .55), (0, -.15, 0))], [.13, .10, .04], 6, 3), "", BARK, shade=.66)


def pine():
    m = Model(4)
    m.add(pipe([(0, -.3, 0), (0, 1.4, 0)], [.24, .15], 9), "", BARK, shade=.75)
    r = random.Random(4)
    for k in range(5):
        y, wide, high = .85 + k * .72, 1.45 - k * .27, 1.25 - k * .08
        jag = [r.uniform(.84, 1.12) for _ in range(9)]
        def f(p, y=y, jag=jag, wide=wide):
            a = (math.atan2(p[0], p[2]) / TAU % 1) * 9
            i = int(a) % 9
            k = 1 + (mix((jag[i],), (jag[(i + 1) % 9],), a % 1)[0] - 1) * clamp(math.hypot(p[0], p[2]) / wide)
            return p[0] * k, p[1] - .10 * abs(math.sin(a * math.pi)) * clamp(math.hypot(p[0], p[2]) / wide), p[2] * k
        m.add(bend(lathe([(.05, y + .12), (wide * .96, y - .04), (wide, y), (wide * .52, y + high * .42), (0, y + high)], 18, 3), f), "", PINE, turn_at(k), shade=lambda p, y=y, wide=wide: .62 + .5 * clamp(math.hypot(p[0], p[2]) / wide) * (1 if p[1] > y - .06 else .5))
    return m


turn_at = lambda k: (0.03 * math.sin(k * 2.1), 0, .03 * math.cos(k * 1.7))


def rock():
    m = Model(4)
    m.add(bend(lumpy(ball(1, 16, 11, 2), .55, 1.9, 7), lambda p: (p[0] * .95, p[1] * .68 + .18, p[2] * .80)), "", ROCK, shade=lambda p: .62 + .5 * clamp(p[1] + .2))
    m.add(bend(lumpy(ball(.42, 11, 8), .5, 2.2, 13), lambda p: (p[0], p[1] * .7, p[2])), "", ROCK, (.88, .06, .42), shade=.85)
    return m


def lighthouse():
    """Ten metres of it. The lamp itself is a file of its own, for it is out."""
    m = Model(4)
    m.add(lathe([(3.1, -1.2), (3.0, .0), (2.85, .32), (2.45, .36), (1.8, .37)], 28, 6), "", STEP, shade=.88)
    wall = lambda y: 1.95 - .085 * y
    heights = [.3, 1.9, 3.5, 5.1, 6.7, 8.0]
    for k, (a, b) in enumerate(zip(heights, heights[1:])):
        m.add(lathe([(wall(a), a), (wall((a + b) / 2), (a + b) / 2), (wall(b), b)], 28, 4), "", BAND if k % 2 else WALL, shade=lambda p: .80 + .26 * clamp(p[1] / 8))
    m.add(lathe([(1.25, 7.9), (1.85, 8.15), (1.90, 8.30), (0, 8.31)], 28, 4), "", IRON, shade=1.1)
    m.add(ring(1.80, .045, 28, 6), "", IRON, (0, 9.05, 0))
    for k in range(12):
        a = k * TAU / 12
        m.add(pipe([(1.80 * math.sin(a), 8.3, 1.80 * math.cos(a)), (1.80 * math.sin(a), 9.05, 1.80 * math.cos(a))], .03, 5), "", IRON)
    for k in range(8):
        a = k * TAU / 8
        m.add(pipe([(1.05 * math.sin(a), 8.3, 1.05 * math.cos(a)), (1.05 * math.sin(a), 9.95, 1.05 * math.cos(a))], .045, 6), "", IRON)
    m.add(lathe([(1.15, 8.3), (1.15, 8.62), (1.05, 8.64)], 24, 4), "", BAND)
    m.add(lathe([(.30, 8.3), (.34, 8.9), (.0, 8.92)], 12), "", IRON)
    m.add(lathe([(1.30, 9.88), (1.34, 9.98), (.70, 10.62), (.16, 10.95), (.12, 11.15), (0, 11.18)], 24, 2), "", ROOF)
    m.add(ball(.16, 10, 7), "", IRON, (0, 11.28, 0))
    # Its door towards the path, with steps, and windows round the tower.
    for k in range(3):
        m.add(box((1.7 - .2 * k, .16, .5), .03, 1), "", STEP, (0, .10 + .14 * k, 3.05 - .38 * k), shade=.95)
    m.add(box((1.24, 2.16, .30), .05, 1), "", CREAM, (0, 1.42, 1.80))
    m.add(box((.98, 1.92, .12), .02, 1), "", DOOR, (0, 1.34, 1.95))
    m.add(bend(lathe([(.86, 2.46), (.90, 2.52), (0, 2.86)], 16), lambda p: (p[0], p[1], p[2] * .55)), "", ROOF, (0, 0, 1.95))
    for a, y in ((0, 4.2), (125, 3.0), (240, 5.2), (20, 6.4)):
        q = turn((0, 1, 0), a)
        m.add(put(box((.62, .86, .22), .05, 1), (0, y, wall(y) - .02)), "", CREAM, q=q)
        m.add(put(plate([(-.24, -.36), (.24, -.36), (.24, .36), (-.24, .36)], .04), (0, y, wall(y) + .10)), "", WINDOW, q=q, shade=1.1)
    return m


def lamp(tile):
    """What is inside the glass: grey when it is out, a fire when it is not."""
    m = Model(4)
    m.add(ball((.62, .56, .62), 16, 10), "", tile, (0, 9.28, 0), shade=1.6 if tile == WINDOW else .55)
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
    m.add([f for f in hull(1.0) if min(n[1] for _, n, _ in f) < .6], "", BAND, B, shade=.9)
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


def leaf(size=256):
    """A spray of round leaves."""
    r = random.Random(8)
    blobs = []
    for i in range(46):
        a, k = i * 2.399963, math.sqrt((i + .5) / 46) * .40
        blobs.append((.5 + k * math.cos(a), .5 + k * math.sin(a), r.uniform(.055, .085), r.uniform(0, TAU), r.uniform(.72, 1.12), r.random()))
    def f(u, v):
        for x, y, s, a, light, warm in reversed(blobs):
            dx, dy = u - x, v - y
            p, q = dx * math.cos(a) + dy * math.sin(a), -dx * math.sin(a) + dy * math.cos(a)
            d = math.hypot(p / s, q / (s * .68))
            if d < 1:
                c = mix((.36, .60, .22), (.62, .74, .26), warm)
                return (*mul(c, light * (.80 + .28 * clamp(1 - d) + (.10 if q > 0 else -.05) - (.12 if abs(q) < s * .06 else 0))), 1.0)
        return .42, .60, .24, 0.0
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
    png(out / "leaf.png", leaf())
    png(out / "tufts.png", tufts())
    leafy(out, "tree", (0, 3.25, 0), (1.75, 1.35, 1.75), 60, 2, trunk)
    leafy(out, "bush", (0, .42, 0), (.72, .52, .72), 22, 6)
    models = dict(pine=pine(), rock=rock(), lighthouse=lighthouse(), lamp_out=lamp(GLASS), lamp_lit=lamp(WINDOW), stage=stage(), bench=bench(), signpost=signpost())
    for name, m in models.items():
        m.write(out / f"{name}.gltf")
    views = dict(pine=((0, 2.2, 0), 5), rock=((0, .3, 0), 2.6), lighthouse=((0, 5.4, 0), 13), stage=((0, 0, 0), 11), bench=((0, .5, 0), 2.2), signpost=((0, 1, 0), 2.6))
    for name in sys.argv[2:]:
        at, wide = views[name]
        png(out / f"look_{name}.png", models[name].picture(skin, 260, eye=add(at, (wide * .5, wide * .35, wide)), at=at, wide=wide, back=(150, 190, 215)))
