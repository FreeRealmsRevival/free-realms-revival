// The island and everything on it. All of it is our own: nothing here comes from the game's files.
import { M, Mesh, TAU, add, ball, blend, brick, clamp, cone, curve, dot, drum, hex, lathe, length, lumps, mix, reseed, rnd, scale, shade, smooth, star, sub, tube, unit } from "./shapes.js";

const { all, move, size, rx, ry, rz } = M;
const MATT = [0, 0, 1, .06], SHINY = [0, 0, .7, .8], WINDOW = [1, 0, 0, .3];

export const POND = [1.75, .95], POND_SIZE = 1, WATER = -.07;
const FALL = [4.02, 1.5];

const edge = (a) => 3.95 + .28 * Math.sin(a * 3 + .6) + .16 * Math.sin(a * 5 + 2) + .07 * Math.sin(a * 11);
function streamDistance(x, z) {
  const ax = POND[0], az = POND[1], bx = FALL[0], bz = FALL[1];
  const t = clamp(((x - ax) * (bx - ax) + (z - az) * (bz - az)) / ((bx - ax) ** 2 + (bz - az) ** 2));
  return Math.hypot(x - ax - t * (bx - ax), z - az - t * (bz - az));
}
export function ground(x, z) {
  let y = .05 + .07 * lumps(x * 1.2, 3, z * 1.2);
  y += .62 * Math.exp(-((x + 1.55) ** 2 + (z + 1.35) ** 2) / 2.3);
  y += .2 * Math.exp(-((x - 1.5) ** 2 + (z + 1.9) ** 2) / 1.6);
  const pond = Math.hypot(x - POND[0], z - POND[1]) + .08 * Math.sin(Math.atan2(z - POND[1], x - POND[0]) * 3);
  y = mix(-.42, y, smooth(POND_SIZE * .55, POND_SIZE * 1.18, pond));
  return mix(Math.min(y, -.2), y, smooth(.14, .4, streamDistance(x, z)));
}
const on = (x, z, lift = 0) => [x, ground(x, z) + lift, z];

const TREE = [-1.65, -1.35], HUT = [1.45, -1.75], STONE = [-.02, -1.32], CHEST = [-2.2, .55];
const CROWN = [[-1.75, 4.1, -1.35, 1.22], [-2.95, 3.35, -1.1, .92], [-.55, 3.45, -1.45, .95], [-1.45, 3.3, -.35, .82], [-2.1, 3.35, -2.35, .9], [-1.0, 4.45, -1.95, .8]];
const ROCKS = [[-3.0, .75, .42], [-2.62, 1.12, .24], [3.02, -.5, .36], [.28, -2.95, .4], [2.75, 2.05, .3], [.62, 1.55, .2], [2.72, -.15, .2]];

// How much open sky a point sees, from a few balls that stand for the big things
const SHADERS = [...CROWN.map(([x, y, z, r]) => [x, y, z, r * .8]), [TREE[0], .8, TREE[1], .5], [TREE[0], 1.6, TREE[1], .4], [HUT[0], .75, HUT[1], .85], [STONE[0], .7, STONE[1], .4], [CHEST[0], .15, CHEST[1], .22],
  ...ROCKS.map(([x, z, r]) => [x, ground(x, z) + r * .3, z, r])];
function open(p, n) {
  let light = 1;
  for (const [x, y, z, r] of SHADERS) {
    const d = sub([x, y, z], p), l = length(d);
    if (l < r * 1.001) continue;
    light *= 1 - clamp(dot(n, d) / l * .75 + .25) * clamp((r * r) / (l * l)) * .75;
  }
  return light;
}

function leafy(mesh, [x, y, z, r], amount, dark, lightColour, leaf = .17, kind = -1) {
  mesh.put(ball(2, (v) => .12 * lumps(v[0] * 3 + x, v[1] * 3, v[2] * 3)), all(move(x, y, z), size(r * .8)), shade(dark, .3), [0, .3, .5, kind]);
  for (let i = 0; i < amount; i++) {
    const d = unit([rnd(-1, 1), rnd(-.75, 1), rnd(-1, 1)]);
    const reach = r * (.8 + .26 * Math.abs(lumps(d[0] * 4 + x, d[1] * 4, d[2] * 4 + z)) + rnd(.12));
    const at = add([x, y, z], scale(d, reach));
    const out = unit(add(d, [rnd(-.6, .6), rnd(-.5, .3), rnd(-.6, .6)]));
    const side = unit([out[2] + rnd(-.3, .3), rnd(-.4, .4), -out[0] + rnd(-.3, .3)]);
    const l = leaf * rnd(.75, 1.35), w = l * .42;
    const tip = add(at, scale(unit(add(out, [0, -.5, 0])), l)), mid = add(at, scale(out, l * .45));
    const a = add(mid, scale(side, w)), b = add(mid, scale(side, -w));
    const c = scale(blend(dark, lightColour, clamp(.38 + d[1] * .42 + rnd(-.22, .22))), mix(.62, 1.05, clamp((reach / r - .78) * 3)));
    const m = [0, .55, .8, kind], n = unit(add(d, scale(out, .35)));
    for (const t of [[at, a, tip], [at, tip, b]]) for (const p of t) mesh.corner(p, n, c, m);
  }
}

function blade(mesh, x, z, h, w, c, sway = 1) {
  const y = ground(x, z) - .02, a = rnd(TAU), lean = [rnd(-.5, .5) * h, h, rnd(-.5, .5) * h];
  const s = [Math.cos(a) * w, 0, Math.sin(a) * w], up = unit([lean[0] * .4, 1, lean[2] * .4]);
  mesh.corner([x - s[0], y, z - s[2]], up, shade(c, .62), [0, 0, .5, -.5]);
  mesh.corner([x + s[0], y, z + s[2]], up, shade(c, .62), [0, 0, .5, -.5]);
  mesh.corner([x + lean[0], y + lean[1], z + lean[2]], up, shade(c, 1.15), [0, sway * .5, .5, -.5]);
}

function flower(mesh, x, z, petal, heart = "#ffd84a", h = .26) {
  const foot = on(x, z, -.02), top = add(foot, [rnd(-.05, .05), h * rnd(.8, 1.25), rnd(-.05, .05)]);
  mesh.put(tube([foot, add(scale(add(foot, top), .5), [.02, 0, 0]), top], .011, 5, 5), null, "#4d9c2f", [0, .25, 0, 0]);
  const turn = all(move(...top), rx(rnd(.1, .7)), ry(rnd(TAU)));
  for (let i = 0; i < 5; i++) mesh.put(ball(1), all(turn, ry(i / 5 * TAU), move(.052, 0, 0), size(.045, .016, .034)), petal, [0, .25, .3, .1]);
  mesh.put(ball(1), all(turn, move(0, .012, 0), size(.028)), heart, [.25, .25, 0, .2]);
}

function mushroom(mesh, x, z, r, cap) {
  const at = move(...on(x, z, -.03));
  mesh.put(lathe([[r * .34, 0], [r * .26, r * .5], [r * .3, r * 1.05]], 12), at, "#f7ead0", MATT);
  const roof = lathe([[r * .25, r * .95], [r * .9, r * .92], [r, r * 1.06], [r * .82, r * 1.45], [r * .42, r * 1.72], [.001, r * 1.8]], 20);
  mesh.put(roof, at, (p, n) => (n[1] < -.2 ? hex("#e9cfa8") : hex(cap)), [.12, 0, 1, .55]);
  for (let i = 0; i < 7; i++) {
    const a = i * 2.4, u = .25 + (i % 3) * .27, y = r * (1.8 - u * u * .72);
    mesh.put(ball(1), all(at, move(Math.cos(a) * u * r, y, Math.sin(a) * u * r), size(r * .11, r * .05, r * .11)), "#fff8e4", [.2, 0, 1, .3]);
  }
}

function buildLand(mesh) {
  const rings = 46, sides = 150, p = [], f = [], w = sides + 1;
  const path = curve([[1.02, 0, -.82], [.55, 0, -.2], [-.1, 0, .35], [.02, 0, 1.2], [.1, 0, 2.2], [-.25, 0, 3.3]], 40);
  const toPath = (x, z) => Math.min(...path.map((q) => Math.hypot(q[0] - x, q[2] - z)));
  for (let j = 0; j <= rings; j++) for (let i = 0; i <= sides; i++) {
    const a = (i / sides) * TAU, t = j / rings, r = edge(a) * t ** .8;
    const x = Math.cos(a) * r, z = Math.sin(a) * r;
    p.push([x, ground(x, z) - .16 * smooth(.93, 1, t) ** 2, z]);
  }
  for (let j = 0; j < rings; j++) for (let i = 0; i < sides; i++) {
    const a = j * w + i, b = a + 1, c = a + w, d = c + 1;
    f.push([a, b, c], [b, d, c]);
  }
  const n = p.map(([x, , z]) => unit([(ground(x - .05, z) - ground(x + .05, z)) * 10, 1, (ground(x, z - .05) - ground(x, z + .05)) * 10]));
  mesh.put({ p, n, f }, null, (q, m) => {
    const [x, y, z] = q, wild = lumps(x * 1.9, 1, z * 1.9);
    let c = blend("#3f9a26", "#86c832", clamp(.5 + wild * .55 + y * .3));
    const wet = smooth(.0, -.2, y);
    c = blend(c, "#d9bd78", smooth(.03, -.04, y) * smooth(4.2, 3.6, Math.hypot(x, z)));
    c = blend(c, "#3d7f86", wet);
    const walk = smooth(.36, .2, toPath(x, z) + .07 * lumps(x * 6, 0, z * 6));
    c = blend(c, "#c99a5b", walk * .9);
    return scale(c, open(q, m));
  }, (q) => [0, 0, q[1] < WATER ? 0 : 1, 0]);

  // Rock below, cut into flat faces, in layers of colour
  const deep = 17, under = [], uf = [], us = 58, uw = us + 1;
  for (let j = 0; j <= deep; j++) for (let i = 0; i <= us; i++) {
    const t = j / deep, a = ((i % us) / us) * TAU + (j % 2) * .05;
    const belly = 1 + .05 * Math.sin(t * 9) - t ** 1.35 * .97;
    const x = Math.cos(a), z = Math.sin(a), l = lumps(x * 3.1, t * 6, z * 3.1);
    const r = edge(a) * Math.max(.015, belly) * (1 + (j ? .13 * l * (1 - t * .4) : -.005));
    under.push([x * r + t * t * .35, (j ? -.1 : -.1) - t * 3.9 - (j ? .22 * l * t : 0), z * r - t * t * .2]);
  }
  for (let j = 0; j < deep; j++) for (let i = 0; i < us; i++) {
    const a = j * uw + i, b = a + 1, c = a + uw, d = c + 1;
    uf.push([a, b, c], [b, d, c]);
  }
  mesh.put({ p: under, n: null, f: uf }, null, (q) => {
    const y = q[1] + .16 * lumps(q[0] * 2, 0, q[2] * 2);
    if (y > -.42) return blend("#8a5a30", "#a9713c", rnd());
    const band = .5 + .5 * Math.sin(y * 5.2);
    return scale(blend(blend("#7a6d9c", "#c08a72", band), "#5c6f9f", smooth(-1.4, -3.6, y)), rnd(.86, 1.08) * mix(.72, 1, smooth(-3.6, -.5, y)));
  }, [0, 0, .25, .05]);
  // Grass that hangs over the edge
  for (let i = 0; i < 1500; i++) {
    const a = rnd(TAU), r = edge(a) * rnd(.985, 1.012), x = Math.cos(a) * r, z = Math.sin(a) * r, l = rnd(.06, .3) + .16 * Math.max(0, Math.sin(a * 13 + Math.sin(a * 5) * 3)), s = rnd(.018, .04);
    const c = blend("#3f8f22", "#86c634", rnd()), out = [Math.cos(a), .45, Math.sin(a)], y = Math.min(ground(x, z), .3) - .12;
    if (streamDistance(x, z) < .36) continue;
    const t = [-Math.sin(a) * s, 0, Math.cos(a) * s];
    mesh.corner([x + t[0], y + .05, z + t[2]], out, c, [0, 0, .6, -.5]);
    mesh.corner([x - t[0], y + .05, z - t[2]], out, c, [0, 0, .6, -.5]);
    mesh.corner([x + out[0] * .1, y - l, z + out[2] * .1], out, shade(c, .8), [0, .35, .2, -.5]);
  }
  // Roots and crystals below
  for (let i = 0; i < 9; i++) {
    const a = i * 2.2 + .5, r = 2.2 + (i % 3) * .55, x = Math.cos(a) * r, z = Math.sin(a) * r, y = -.9 - (i % 4) * .22;
    mesh.put(tube([[x * .8, y + .4, z * .8], [x * 1.08, y - .2, z * 1.08], [x * 1.0, y - .8, z * 1.02], [x * 1.12, y - 1.35, z * 1.1]], (t) => .07 * (1 - t) + .008, 6, 14), null, "#7a4c2c", [0, .1, 0, 0]);
  }
  for (const [x, y, z, h, turn] of [[1.9, -1.9, 1.5, .75, .5], [2.15, -1.75, 1.2, .5, .9], [-1.7, -2.15, 1.65, .7, -.5], [-1.95, -1.9, 1.5, .42, -1], [.35, -3.15, 1.15, .6, .1]]) {
    mesh.put(lathe([[.001, 0], [.13, .18], [.1, h * .8], [.001, h]], 6), all(move(x, y, z), rz(turn), rx(.6), rz(Math.PI)), (q) => blend("#38d6e8", "#c9fbff", clamp((q[1] - y + h) / h)), [1.35, 0, 0, .9]);
  }
  // Stepping stones on the path
  path.forEach((q, i) => {
    if (i % 3 || i < 2) return;
    for (const s of [-.11, .12]) {
      const x = q[0] + s + rnd(-.05, .05), z = q[2] + rnd(-.06, .06), r = rnd(.1, .15);
      mesh.put(ball(2, (v) => .14 * lumps(v[0] * 3 + i, v[1] * 3, v[2] * 3)), all(move(...on(x, z, .0)), ry(rnd(3)), size(r, .045, r * .85)), blend("#b9b2a4", "#8f9fb0", rnd()), MATT);
    }
  });
  for (const [x, z, r] of ROCKS) {
    mesh.put(ball(2, (v) => .2 * lumps(v[0] * 2.4 + x * 5, v[1] * 2.4, v[2] * 2.4 + z)), all(move(...on(x, z, r * .25)), ry(x * 9), size(r * 1.15, r * .85, r)),
      (q, m) => scale(blend("#8c97b4", "#b7c3cf", clamp(m[1] * .6 + .4)), mix(.7, 1, smooth(-.1, r * .6, q[1] - ground(x, z)))), MATT);
  }
  return toPath;
}

function buildTree(mesh) {
  const [x, z] = TREE, y = ground(x, z), bark = (q, n) => blend("#6d4326", "#a8703c", clamp(.45 + .5 * Math.sin(Math.atan2(q[2] - z, q[0] - x) * 9 + q[1] * 2.5) * .6 + n[1] * .2));
  mesh.put(tube([[x + .1, y - .3, z], [x, y + .45, z + .05], [x - .25, y + 1.25, z + .05], [x - .05, y + 2.1, z], [x - .1, y + 3.1, z]], (t) => .62 * (1 - t) ** 2.2 + .24 * (1 - t) + .07, 18, 30), null,
    (q, n) => scale(bark(q, n), mix(.65, 1, smooth(0, .8, q[1] - y))), MATT);
  for (let i = 0; i < 7; i++) {
    const a = i / 7 * TAU + .35, r = .9 + (i % 3) * .22;
    const far = [x + Math.cos(a) * r, 0, z + Math.sin(a) * r];
    mesh.put(tube([[x, y + .5, z], [x + Math.cos(a) * .48, y + .2, z + Math.sin(a) * .48], [far[0], ground(far[0], far[2]) - .02, far[2]], [far[0] + Math.cos(a + .5) * .25, ground(far[0], far[2]) - .12, far[2] + Math.sin(a + .5) * .25]], (t) => .2 * (1 - t) + .03, 9, 14), null, bark, MATT);
  }
  const limbs = [
    [[x - .2, y + 1.5, z], [x - .75, y + 2.0, z + .2], [x - 1.3, y + 2.6, z + .25]], [[x, y + 1.8, z], [x + .5, y + 2.2, z], [x + 1.05, y + 2.6, z - .1]],
    [[x - .15, y + 1.6, z + .1], [x + .1, y + 2.1, z + .6], [x + .2, y + 2.55, z + 1]], [[x - .1, y + 1.9, z], [x - .4, y + 2.3, z - .6], [x - .45, y + 2.7, z - 1]],
  ];
  for (const l of limbs) mesh.put(tube(l, (t) => .15 * (1 - t) + .05, 9, 12), null, bark, MATT);
  // One long branch ends in a curl, for a lantern
  mesh.put(tube([[x + .02, y + 1.25, z + .1], [x + .7, y + 1.72, z + .45], [x + 1.35, y + 1.78, z + .75], [x + 1.68, y + 1.5, z + .85], [x + 1.5, y + 1.26, z + .82], [x + 1.36, y + 1.42, z + .8]], (t) => .13 * (1 - t) + .028, 9, 34), null, bark, MATT);
  // Door and round window in the trunk
  const face = all(move(x - .02, y, z), ry(.42));
  mesh.put(brick(.5, .86, .16, .45), all(face, move(0, .42, .58), rx(-.16)), "#e8b45e", MATT);
  mesh.put(brick(.38, .72, .16, .45), all(face, move(0, .4, .61), rx(-.16)), (q) => blend("#2c8f9b", "#1d6b86", .5 + .5 * Math.sin(q[0] * 60)), [0, 0, 0, .4]);
  mesh.put(ball(2), all(face, move(.12, .4, .71), size(.028)), "#ffd24a", SHINY);
  mesh.put(lathe([[.13, 0], [.19, .03], [.19, .07], [.13, .1]], 22), all(face, move(-.18, 1.3, .3), rx(Math.PI / 2)), "#e8b45e", MATT);
  mesh.put(ball(2), all(face, move(-.18, 1.3, .35), size(.145, .145, .03)), "#ffdf7a", WINDOW);
  for (const c of CROWN) leafy(mesh, c, Math.round(1150 * c[3] ** 1.6), "#1f8a5a", "#c5e84a");
}

// Large leaves laid in a ring, tip outwards, as a roof
function leafRoof(mesh, at, { count, long, wide, top, drop, turn = 0, dark, light }) {
  const along = 12, across = 8;
  for (let i = 0; i < count; i++) {
    const p = [], f = [], n = [];
    for (let j = 0; j <= along; j++) for (let k = 0; k <= across; k++) {
      const u = j / along, v = (k / across) * 2 - 1, w = wide * Math.sin(Math.PI * (.1 + .9 * u)) ** .75 + .002;
      p.push([v * w, top - drop * u ** 1.7 - .16 * w * v * v + .045 * wide * Math.cos(v * 9) * (1 - Math.abs(v)) + (i % 2) * .025, u * long]);
      n.push([v * .45 - Math.sin(v * 9) * .12, 1, .35 + u * .75]);
    }
    for (let j = 0; j < along; j++) for (let k = 0; k < across; k++) { const a = j * (across + 1) + k, b = a + across + 1; f.push([a, b, a + 1], [a + 1, b, b + 1]); }
    mesh.put({ p, n: n.map(unit), f }, all(at, ry(turn + i / count * TAU)), (q, m, o) => {
      const u = o[2] / long, w = wide * Math.sin(Math.PI * (.1 + .9 * u)) ** .75 + .002, v = Math.abs(o[0]) / w;
      const vein = Math.abs(((u * 7 + v * 1.6) % 1) - .5) < .07 ? .35 : 0;
      return blend(blend(dark, light, clamp(.3 + u * .45 - v * .25 + vein)), "#e6f58a", smooth(.1, .03, v) * .7);
    }, [.04, 0, 1, .3]);
  }
}

// A round house under a roof of leaves, with a small tower, as people build them in Sanctuary
const HUT_AT = all(move(HUT[0], ground(...HUT) - .05, HUT[1]), ry(-.3), size(1.08));
function buildHut(mesh) {
  const at = HUT_AT, wood = (q) => blend("#7a4c2c", "#a8703c", .5 + .5 * Math.sin(q[0] * 40 + q[1] * 6)), y0 = at[13];
  mesh.put(lathe([[.84, 0], [.86, .1], [.8, .16]], 40), at, (q) => blend("#8d8a96", "#b9b2a4", .5 + .5 * Math.sin(Math.atan2(q[2] - HUT[1], q[0] - HUT[0]) * 17)), MATT);
  mesh.put(lathe([[.79, .1], [.76, .5], [.8, 1.0]], 40), at, (q) => blend("#f0c479", "#ffe6b4", smooth(0, .8, q[1] - y0)), [.05, 0, 1, .06]);
  for (let i = 0; i < 8; i++) { const a = i / 8 * TAU + .39, c = Math.cos(a), s = Math.sin(a); mesh.put(tube([[c * .83, .05, s * .83], [c * .78, .5, s * .78], [c * .86, 1.02, s * .86]], .045, 7, 10), at, wood, MATT); }
  leafRoof(mesh, at, { count: 9, long: 1.3, wide: .47, top: 1.4, drop: .62, turn: .35, dark: "#1f7a34", light: "#7fc83a" });
  leafRoof(mesh, at, { count: 7, long: .92, wide: .38, top: 1.52, drop: .4, dark: "#2a8c3a", light: "#97d844" });
  mesh.put(lathe([[.33, 1.2], [.3, 1.5], [.33, 1.86]], 26), at, "#fff0cd", MATT);
  leafRoof(mesh, at, { count: 7, long: .66, wide: .26, top: 2.14, drop: .4, turn: .2, dark: "#1f7a34", light: "#8fd23f" });
  mesh.put(tube([[0, 2.08, 0], [.01, 2.24, 0], [.1, 2.36, 0], [.17, 2.3, 0], [.12, 2.25, 0]], (t) => .05 * (1 - t) + .014, 8, 20), at, "#7a4c2c", MATT);
  // The round sign on the tower: a golden sun in a ring
  const sun = all(at, move(0, 1.7, .31));
  mesh.put(lathe([[.0, 0], [.145, 0], [.15, .03], [.12, .04], [.0, .035]], 28), all(sun, rx(Math.PI / 2)), "#2c8f9b", MATT);
  mesh.put(star(8, .105, .055, .03), all(sun, move(0, 0, .04)), "#ffd24a", [.5, 0, 0, .7]);
  const door = all(at, ry(-.12));
  mesh.put(brick(.52, .86, .12, .45), all(door, move(0, .44, .77)), wood, MATT);
  mesh.put(brick(.39, .73, .12, .45), all(door, move(0, .41, .8)), (q) => blend("#2c8f9b", "#1d6b86", .5 + .5 * Math.sin(q[0] * 60)), [0, 0, 0, .4]);
  mesh.put(ball(2), all(door, move(.12, .4, .87), size(.028)), "#ffd24a", SHINY);
  for (const a of [.75, -.85]) {
    const w = all(at, ry(a), move(0, .6, .76));
    mesh.put(lathe([[.12, 0], [.18, .03], [.17, .07], [.12, .08]], 24), all(w, rx(Math.PI / 2)), "#8a5a30", MATT);
    mesh.put(ball(2), all(w, move(0, 0, .04), size(.13, .13, .02)), "#ffe28a", WINDOW);
    for (const turn of [0, Math.PI / 2]) mesh.put(brick(.25, .018, .02, .5), all(w, move(0, 0, .064), rz(turn)), "#8a5a30", MATT);
  }
  mesh.put(tube([[-.42, .95, -.42], [-.42, 1.4, -.42], [-.45, 1.6, -.44], [-.42, 1.8, -.42]], (t) => .095 + (t > .9 ? .03 : 0), 9, 20), at, "#8f879a", MATT);
}

// The warpstone: a standing stone with a hole, a light in it, and lines that glow
function buildWarpstone(mesh) {
  const at = all(move(...on(STONE[0], STONE[1], -.04)), ry(.06)), glow = [1.55, 0, 0, .4], blue = "#2fb4ff";
  const rock = (q) => blend("#7d4a22", "#c98f45", clamp(.5 + .55 * lumps(q[0] * 7, q[1] * 6, q[2] * 7)));
  mesh.put(lathe([[.0, 0], [.54, 0], [.57, .07], [.5, .13], [.42, .14], [.4, .21], [.0, .22]], 34, (v) => [v[0], v[1] * (1 + .1 * Math.sin(v[0] * 9)), v[2] * .86]), at, rock, MATT);
  for (let i = 0; i < 9; i++) { const a = i / 8 * Math.PI; mesh.put(ball(1), all(at, move(Math.cos(a) * .53, .1, Math.sin(a) * .46), size(.028, .028, .02)), blue, glow); }
  // Its outline goes once round, and a second one round the hole; the stone is what lies between them
  const hole = [.0, 1.06], shape = [[-.13, .16], [.12, .16], [.2, .42], [.3, .8], [.29, 1.1], [.16, 1.42], [.02, 1.58], [-.12, 1.44], [-.27, 1.14], [-.3, .82], [-.2, .42]];
  const line = curve([...shape, shape[0]].map(([x, y]) => [x, y, 0]), 66), sides = line.length, p = [], f = [];
  const rows = [[0, .0], [.1, .1], [.55, .13], [.92, .1], [1, .0], [.92, -.1], [.55, -.13], [.1, -.1], [0, 0]];
  for (const [u, z] of rows) for (const q of line) {
    const d = [q[0] - hole[0], q[1] - hole[1]], l = Math.hypot(...d), e = [hole[0] + d[0] / l * .125, hole[1] + d[1] / l * .125];
    p.push([mix(e[0], q[0], u), mix(e[1], q[1], u), z + .012 * lumps(q[0] * 14, q[1] * 9 + u * 4, z * 9)]);
  }
  for (let j = 0; j < rows.length - 1; j++) for (let i = 0; i < sides - 1; i++) { const a = j * sides + i, b = a + sides; f.push([a, b, a + 1], [a + 1, b, b + 1]); }
  mesh.put({ p, n: null, f }, at, rock, MATT);
  mesh.put(ball(3), all(at, move(hole[0], hole[1], 0), size(.085)), "#5fd8ff", [1.9, 0, 0, .8]);
  const lines = [[[-.09, .94], [-.15, .84], [-.17, .66], [-.1, .52], [.0, .5], [.09, .56], [.12, .7], [.07, .82]], [[.1, .98], [.19, .86], [.21, .66], [.14, .42]], [[.07, 1.18], [.12, 1.3], [.08, 1.42]], [[-.1, 1.16], [-.2, 1.2]]];
  for (const l of lines) for (const s of [1, -1]) mesh.put(tube(l.map(([x, y]) => [x, y, s * .128]), .013, 6, l.length * 5), at, blue, glow);
  for (const s of [1, -1]) mesh.put(tube([0, 1, 2, 3, 4, 5, 6].map((i) => [-.06 + Math.cos(i / 6 * TAU) * .045, .38 + Math.sin(i / 6 * TAU) * .045, s * .118]), .012, 6, 20), at, blue, glow);
}

function buildChest(mesh) {
  const at = all(move(...on(CHEST[0], CHEST[1], -.02)), ry(.5), size(1.05)), red = "#a8322a", gold = [.1, 0, .4, .9];
  mesh.put(brick(.5, .27, .32, .16), all(at, move(0, .14, 0)), (q) => blend("#8f2622", "#c2473a", .5 + .5 * Math.sin(q[1] * 60)), MATT);
  for (const x of [-.19, .19]) mesh.put(brick(.055, .285, .335, .2), all(at, move(x, .14, 0)), "#ffcf4a", gold);
  mesh.put(brick(.52, .05, .34, .3), all(at, move(0, .265, 0)), "#ffcf4a", gold);
  // The lid stands open
  const lid = all(at, move(0, .28, -.15), rx(-1.15));
  const arch = [], f = [], n = 14;
  for (const x of [-.25, .25]) for (let i = 0; i <= n; i++) { const a = i / n * Math.PI; arch.push([x, Math.sin(a) * .13, .16 + Math.cos(a) * -.16]); }
  for (let i = 0; i < n; i++) f.push([i, i + 1, n + 1 + i], [i + 1, n + 2 + i, n + 1 + i]);
  arch.push([-.25, 0, .16], [.25, 0, .16]);
  for (let i = 0; i < n; i++) f.push([2 * n + 2, i, i + 1], [2 * n + 3, n + 1 + i, n + 2 + i]);
  mesh.put({ p: arch, n: null, f }, lid, red, MATT);
  for (const x of [-.19, .19]) mesh.put(tube([0, 1, 2, 3, 4, 5, 6].map((i) => { const a = i / 6 * Math.PI; return [x, Math.sin(a) * .135, .16 - Math.cos(a) * .165]; }), .022, 6, 18), lid, "#ffcf4a", gold);
  mesh.put(brick(.09, .1, .03, .3), all(at, move(0, .23, .175)), "#ffcf4a", gold);
  for (let i = 0; i < 26; i++) mesh.put(drum(.038, .012, 10), all(at, move(rnd(-.19, .19), .275 + rnd(.05), rnd(-.11, .11)), rx(rnd(-.7, .7)), rz(rnd(-.7, .7))), "#ffd24a", [.5, 0, 0, 1]);
  for (const [x, z, c] of [[-.1, .04, "#38d6e8"], [.12, -.03, "#ff5d8a"], [.02, .08, "#7be04a"]]) mesh.put(ball(0), all(at, move(x, .34, z), rx(.5), size(.042)), c, [.9, 0, 0, 1]);
}

// A few letters in single strokes, for the signpost
const STROKES = {
  A: [[[0, 0], [.35, 1], [.7, 0]], [[.13, .35], [.57, .35]]], C: [[[.65, .85], [.35, 1], [.05, .75], [.05, .25], [.35, 0], [.65, .15]]], H: [[[0, 0], [0, 1]], [[.6, 0], [.6, 1]], [[0, .5], [.6, .5]]],
  I: [[[.1, 0], [.1, 1]]], L: [[[0, 1], [0, 0], [.5, 0]]], N: [[[0, 0], [0, 1], [.6, 0], [.6, 1]]], O: [[[.35, 1], [.03, .72], [.03, .28], [.35, 0], [.67, .28], [.67, .72], [.35, 1]]],
  R: [[[0, 0], [0, 1], [.5, .95], [.5, .55], [0, .5]], [[.25, .5], [.6, 0]]], S: [[[.6, .85], [.3, 1], [.03, .76], [.57, .27], [.3, 0], [0, .15]]], T: [[[0, 1], [.7, 1]], [[.35, 1], [.35, 0]]],
  U: [[[0, 1], [.03, .25], [.32, 0], [.6, .25], [.63, 1]]], W: [[[0, 1], [.22, 0], [.45, .75], [.68, 0], [.9, 1]]], Y: [[[0, 1], [.33, .5], [.66, 1]], [[.33, .5], [.33, 0]]],
};
function write(mesh, text, at, high, colour) {
  const wide = (c) => Math.max(...STROKES[c].flat().map((q) => q[0])) + .3, all_ = [...text].reduce((sum, c) => sum + wide(c), -.3), s = high * .8;
  let x = -all_ / 2;
  for (const c of text) {
    for (const stroke of STROKES[c]) for (let i = 1; i < stroke.length; i++) {
      const [a, b] = [stroke[i - 1], stroke[i]], d = [(b[0] - a[0]) * s, (b[1] - a[1]) * high], l = Math.hypot(...d);
      mesh.put(brick(l + .012, .0155, .012, .3), all(at, move((x + (a[0] + b[0]) / 2) * s, ((a[1] + b[1]) / 2 - .5) * high, 0), rz(Math.atan2(d[1], d[0]))), colour, MATT);
    }
    x += wide(c);
  }
}

function lamp(mesh, x, z, h = 1.05) {
  const at = move(...on(x, z, -.05));
  mesh.put(tube([[0, 0, 0], [.02, h * .5, 0], [0, h, 0], [.1, h + .16, 0], [.2, h + .08, 0]], (t) => .035 - t * .014, 8, 20), at, "#7a4c2c", SHINY);
  mesh.put(ball(2), all(at, move(.2, h - .06, 0), size(.095, .115, .095)), "#ffd873", [1, 0, 0, .3]);
  mesh.put(cone(.13, .1, 14), all(at, move(.2, h + .02, 0)), "#7a4c2c", SHINY);
  return M.point(at, [.2, h - .06, 0]);
}

export function buildWorld() {
  reseed(20081);
  const mesh = new Mesh(), toPath = buildLand(mesh);
  buildTree(mesh);
  buildHut(mesh);
  buildWarpstone(mesh);
  buildChest(mesh);
  const lamps = [lamp(mesh, .62, .3), lamp(mesh, -1.95, 2.5, .95)];
  const hang = [TREE[0] + 1.37, ground(...TREE) + 1.12, TREE[1] + .8];
  mesh.put(tube([add(hang, [0, .3, 0]), add(hang, [0, .1, 0])], .012, 5, 3), null, "#33506e", MATT);
  mesh.put(ball(2), all(move(...hang), size(.12, .14, .12)), "#ffd873", [1, 0, 0, .3]);
  mesh.put(cone(.14, .1, 14), move(hang[0], hang[1] + .09, hang[2]), "#c8452f", SHINY);
  lamps.push(hang, [HUT[0] - .1, .55, HUT[1] + 1.25]);

  const free = (x, z, room) => Math.hypot(x, z) < edge(Math.atan2(z, x)) - .12 && toPath(x, z) > room && Math.hypot(x - POND[0], z - POND[1]) > 1.14 && streamDistance(x, z) > .42 &&
    Math.hypot(x - HUT[0], z - HUT[1]) > 1 && Math.hypot(x - TREE[0], z - TREE[1]) > .62 && Math.hypot(x - STONE[0], z - STONE[1]) > .62 && Math.hypot(x - CHEST[0], z - CHEST[1]) > .36;
  const spots = (amount, room, make) => { for (let i = 0, t = 0; i < amount && t < amount * 9; t++) { const x = rnd(-4.2, 4.2), z = rnd(-4.2, 4.2); if (free(x, z, room)) { make(x, z, i); i++; } } };
  spots(5200, .3, (x, z) => { if (lumps(x * 1.3, 5, z * 1.3) > -.42) { const c = blend("#4da627", "#c4e64c", clamp(.45 + lumps(x * 1.9, 1, z * 1.9) * .5 + rnd(-.25, .25))); blade(mesh, x, z, rnd(.06, .17), rnd(.012, .022), scale(c, open([x, ground(x, z), z], [0, 1, 0])), .4); } });
  spots(64, .42, (x, z, i) => flower(mesh, x, z, ["#ff6fa8", "#ffffff", "#ffb02e", "#9b7bff", "#ff5d4a"][i % 5], i % 5 === 2 ? "#a3491f" : "#ffd84a"));
  for (const [x, z, r, c] of [[-2.75, 1.75, .2, "#ff4f5e"], [-2.45, 1.95, .12, "#ff7a3d"], [-3.02, 2.02, .1, "#ff4f5e"], [3.1, -1.3, .17, "#8a62e8"], [3.3, -1.02, .1, "#b07bff"], [-.55, -2.6, .16, "#ff4f5e"], [2.3, 2.45, .13, "#8a62e8"]]) mushroom(mesh, x, z, r, c);
  // Reeds and lily pads
  for (let i = 0; i < 16; i++) {
    const a = 1.9 + i * .13, r = 1.02 + (i % 3) * .07, x = POND[0] + Math.cos(a) * r, z = POND[1] + Math.sin(a) * r, h = rnd(.35, .62), foot = on(x, z, -.05);
    mesh.put(tube([foot, add(foot, [rnd(-.04, .04), h * .6, 0]), add(foot, [rnd(-.1, .1), h, rnd(-.05, .05)])], .012, 5, 6), null, "#5d9b35", [0, .5, 0, 0]);
    if (i % 2) mesh.put(ball(1), all(move(foot[0], foot[1] + h, foot[2]), size(.026, .085, .026)), "#8a4b2a", [0, .5, .4, 0]);
  }
  for (const [x, z, r] of [[1.3, 1.4, .16], [2.2, .45, .13], [1.15, .72, .11], [2.05, 1.5, .1]]) {
    mesh.put(lathe([[.001, 0], [r * .7, .004], [r, .022]], 20), move(x, WATER + .012, z), "#4fb246", [0, 0, .6, .5]);
    if (r > .12) for (let i = 0; i < 7; i++) mesh.put(ball(1), all(move(x + .02, WATER + .045, z), ry(i / 7 * TAU), rz(.6), move(.045, 0, 0), size(.045, .014, .022)), "#ffd3ea", [.2, 0, 0, .3]);
  }
  // A short fence and a signpost
  const posts = [[-3.42, .15], [-3.5, -.42], [-3.42, -1.0], [-3.2, -1.55]];
  posts.forEach(([x, z], i) => {
    mesh.put(drum(.05, .46, 9), all(move(...on(x, z, -.06)), rz(rnd(-.08, .08))), "#b98046", MATT);
    if (i) for (const h of [.18, .32]) { const q = posts[i - 1]; mesh.put(tube([on(q[0], q[1], h), on((q[0] + x) / 2, (q[1] + z) / 2, h + .02), on(x, z, h)], .026, 7, 6), null, "#cf9656", MATT); }
  });
  const sign = move(...on(.72, 2.56, -.05));
  mesh.put(tube([[0, 0, 0], [.015, .5, 0], [-.01, 1.0, 0], [.03, 1.12, 0], [.09, 1.1, 0], [.08, 1.04, 0]], (t) => .05 - .03 * t, 9, 26), sign, "#7a4c2c", MATT);
  for (const [h, turn, c, name] of [[.86, .2, "#ffd24a", "SANCTUARY"], [.61, -.22, "#8fdcff", "SNOWHILL"]]) {
    const way = turn > 0 ? 1 : -1, board = all(sign, move(way * .1, h, .06), ry(turn), rz(way * .04));
    mesh.put(brick(.74, .2, .05, .3), board, c, MATT);
    mesh.put(brick(.142, .142, .049, .2), all(board, move(way * .37, 0, 0), rz(Math.PI / 4)), c, MATT);
    write(mesh, name, all(board, move(-way * .01, 0, .028)), .105, "#4a2c14");
  }
  return { mesh, lamps };
}

export function buildIslet(kind) {
  reseed(40 + kind);
  const mesh = new Mesh();
  mesh.put(ball(3, (v) => .13 * lumps(v[0] * 3 + kind, v[1] * 3, v[2] * 3) + (v[1] < 0 ? -v[1] * .55 * (1 - Math.hypot(v[0], v[2])) : 0)), size(.8, .42, .8),
    (q, n) => (n[1] > .35 ? blend("#6cbf30", "#a4d83c", rnd()) : blend("#7a6d9c", "#c08a72", .5 + .5 * Math.sin(q[1] * 14))), (q, n) => [0, 0, n[1] > .2 ? 1 : 0, 0]);
  if (kind) {
    mesh.put(tube([[0, .25, 0], [.06, .7, 0], [0, 1.1, 0]], (t) => .09 * (1 - t) + .03, 9, 12), null, "#8a5a30", MATT);
    leafy(mesh, [0, 1.25, 0, .48], 420, "#d94f8c", "#ffd0e2", .12, -2);
  } else {
    mushroom(mesh, 0, 0, 0, "#ff4f5e");
    const at = move(0, .4, 0);
    mesh.put(lathe([[.13, 0], [.09, .25], [.1, .5]], 14), at, "#f7ead0", MATT);
    mesh.put(lathe([[.1, .46], [.36, .44], [.4, .52], [.33, .7], [.16, .82], [.001, .85]], 26), at, (q, n) => (n[1] < -.2 ? hex("#e9cfa8") : hex("#3fa9e0")), [.1, 0, 1, .6]);
    for (let i = 0; i < 8; i++) { const a = i * 2.4, u = .1 + (i % 3) * .09; mesh.put(ball(1), all(at, move(Math.cos(a) * u, .86 - u * u * 2.2, Math.sin(a) * u), size(.045, .02, .045)), "#fff8e4", [.2, 0, 1, .3]); }
  }
  return mesh;
}

export function buildCloud(which) {
  reseed(90 + which);
  const mesh = new Mesh(), count = 6 + which * 2;
  for (let i = 0; i < count; i++) {
    const u = (i / (count - 1)) * 2 - 1, r = (1 - u * u * .62) * rnd(.38, .52);
    mesh.put(ball(3, (v) => .07 * lumps(v[0] * 4 + i, v[1] * 4, v[2] * 4)), all(move(u * 1.25, r * .4 + rnd(-.06, .06), rnd(-.25, .25)), size(r, r * .82, r)), (q) => blend("#cfe6fb", "#ffffff", smooth(-.25, .3, q[1])), [.12, 0, 0, 0]);
  }
  return mesh;
}

// A hat for each job, made for a head whose top is at (0, .77, 0); chatty.js seats them on his.
// A lathe with the corners of its outline rounded off
const spun = (outline, sides, bend) => lathe(curve(outline.map(([r, y]) => [r, y, 0]), (outline.length - 1) * 5).map(([r, y]) => [Math.max(0, r), y]), sides, bend);
const HATS = {
  adventurer(m) {
    m.put(spun([[.0, .74], [.42, .69], [.44, .7], [.24, .77], [.235, .9], [.17, .98], [0, .96]], 32), null, "#c99250", MATT);
    m.put(spun([[.247, .77], [.25, .79], [.244, .83]], 32), null, "#7a3f22", MATT);
    m.put(star(5, .06, .028, .02), move(0, .81, .25), "#ffd24a", SHINY);
  },
  archer(m) {
    m.put(spun([[.0, .74], [.33, .7], [.36, .74], [.25, .8], [.17, .98], [.0, 1.06]], 28, (v) => [v[0], v[1] + (v[2] < 0 ? v[2] * .18 : v[2] * -.12), v[2] * 1.15]), null, "#2f9b57", MATT);
    m.put(ball(3), all(move(.24, .98, -.1), rz(-.45), rx(-.5), size(.035, .24, .012)), (q) => blend("#ff5d4a", "#ffd24a", clamp((q[1] - .8) * 2.5)), [.05, .2, 0, .2]);
  },
  blacksmith(m) {
    m.put(spun([[.33, .62], [.345, .66], [.33, .7]], 32), null, "#5b3a24", MATT);
    for (const s of [-1, 1]) { m.put(spun([[.085, 0], [.1, .03], [.095, .07], [.07, .07]], 20), all(move(s * .115, .69, .285), rx(1.25)), "#c98a3a", SHINY); m.put(ball(2), all(move(s * .115, .705, .335), size(.07, .07, .025)), "#66d6f2", [.3, 0, 0, 1]); }
    m.put(ball(3), all(move(0, .7, -.03), size(.27, .13, .25)), "#d2452f", MATT);
  },
  brawler(m) {
    m.put(spun([[.325, .59], [.35, .63], [.33, .69]], 32), null, "#e23b30", MATT);
    for (const s of [-1, 1]) m.put(ball(2), all(move(.06 * s, .58, -.42), rz(s * .5), rx(.5), size(.035, .15, .015)), "#e23b30", [0, .3, 0, 0]);
    for (let i = -2; i < 3; i++) m.put(cone(.05, .24 - Math.abs(i) * .03, 8), all(move(0, .73 - i * i * .012, i * -.1), rx(i * -.25)), "#ffb02e", MATT);
  },
  card_duelist(m) {
    m.put(spun([[.32, .62], [.345, .65], [.33, .69]], 32), null, "#2b3a63", MATT);
    m.put(ball(3), all(move(0, .665, .24), rx(.22), size(.29, .02, .24)), "#33c98a", [.2, 0, 0, 1]);
    for (const [s, c] of [[-1, "#ffffff"], [0, "#ffd24a"], [1, "#ff7aa8"]]) m.put(brick(.15, .22, .012, .25), all(move(s * .1, .84 - Math.abs(s) * .02, -.05 - s * .02), rz(s * -.35)), c, MATT);
  },
  chef(m) {
    m.put(spun([[.2, .7], [.225, .72], [.215, .9], [.0, .9]], 28), null, "#ffffff", MATT);
    for (let i = 0; i < 7; i++) m.put(ball(2), all(move(Math.cos(i / 6 * TAU) * (i < 6 ? .15 : 0), .97 + (i === 6 ? .06 : 0), Math.sin(i / 6 * TAU) * (i < 6 ? .15 : 0)), size(.135, .12, .135)), "#ffffff", MATT);
  },
  demo_derby_driver(m) {
    m.put(ball(3), all(move(0, .66, -.02), size(.34, .24, .34)), (q) => (Math.abs(q[0]) < .05 ? hex("#ffd24a") : hex("#3a4152")), [0, 0, 0, .8]);
    for (let i = 0; i < 6; i++) m.put(cone(.05, .17, 8), all(move(0, .66, -.02), rz((i % 3 - 1) * .75), rx((i < 3 ? .5 : -.5)), move(0, .22, 0)), "#dfe7ee", SHINY);
  },
  fisherman(m) {
    m.put(spun([[.0, .74], [.4, .62], [.42, .64], [.25, .77], [.21, .92], [0, .95]], 32), null, "#e9c25a", MATT);
    m.put(tube([[.2, .8, .16], [.27, .72, .2], [.22, .66, .24], [.17, .7, .23]], .012, 6, 12), null, "#dfe7ee", SHINY);
    m.put(ball(2), all(move(-.05, .84, .23), rz(.2), size(.1, .045, .025)), "#ff7a3d", SHINY);
    m.put(cone(.05, .07, 3), all(move(-.13, .825, .235), rz(-1.4)), "#ff7a3d", SHINY);
  },
  kart_driver(m) {
    m.put(ball(3), all(move(0, .665, -.025), size(.345, .25, .345)), (q) => (Math.abs(Math.abs(q[0]) - .08) < .035 ? hex("#ffffff") : hex("#e23b30")), [0, 0, 0, 1]);
    m.put(ball(3), all(move(0, .7, .1), rx(-.2), size(.3, .095, .245)), "#4fd2ff", [.25, 0, 0, 1]);
  },
  medic(m) {
    m.put(spun([[.0, .73], [.25, .7], [.27, .74], [.26, .86], [.0, .89]], 30), null, "#ffffff", MATT);
    for (const s of [-1, 1]) m.put(ball(2), all(move(s * .028, .815, .287), rz(s * .75), size(.032, .056, .018)), "#38c172", [.3, 0, 0, .4]);
  },
  miner(m) {
    m.put(spun([[.0, .7], [.36, .66], [.38, .68], [.29, .72], [.26, .86], [.15, .96], [.0, .985]], 30), null, "#ffc21f", [0, 0, .5, .8]);
    m.put(spun([[.0, 0], [.07, 0], [.085, .06], [.0, .06]], 18), all(move(0, .82, .24), rx(1.3)), "#5b6270", SHINY);
    m.put(ball(2), all(move(0, .835, .305), size(.055, .055, .02)), "#fff6c2", [1.6, 0, 0, 0]);
  },
  ninja(m) {
    m.put(ball(3), all(move(0, .655, -.025), size(.33, .215, .335)), "#2b3358", [0, 0, 0, .1]);
    m.put(spun([[.322, .6], [.35, .635], [.325, .69]], 32), null, "#d53c4c", MATT);
    m.put(brick(.2, .075, .02, .3), move(0, .64, .345), "#dfe7ee", SHINY);
    for (const s of [-1, 1]) m.put(ball(2), all(move(.07 * s + .02, .56, -.41), rz(s * .6), rx(.6), size(.035, .19, .012)), "#d53c4c", [0, .3, 0, 0]);
  },
  postman(m) {
    m.put(spun([[.0, .72], [.255, .69], [.265, .76], [.33, .86], [.3, .91], [.0, .93]], 32), null, "#2f6fd0", MATT);
    m.put(ball(3), all(move(0, .7, .22), rx(.25), size(.22, .02, .19)), "#23304f", [0, 0, 0, .9]);
    m.put(brick(.15, .1, .02, .3), all(move(0, .8, .3), rx(.3)), "#fff8e4", MATT);
    m.put(tube([[-.065, .835, .325], [0, .795, .318], [.065, .835, .325]], .007, 5, 6), null, "#d2452f", MATT);
  },
  soccer_star(m) {
    const spots = [[0, 1, 0], [.894, .447, 0], [.276, .447, .851], [-.724, .447, .526], [-.724, .447, -.526], [.276, .447, -.851], [.724, -.447, .526], [-.276, -.447, .851], [-.894, -.447, 0], [-.276, -.447, -.851], [.724, -.447, -.526]];
    m.put(ball(4), all(move(0, .94, 0), size(.19)), (q) => { const v = unit(sub(q, [0, .94, 0])); return hex(spots.some((s) => dot(s, v) > .93) ? "#2a3140" : "#ffffff"); }, [0, 0, 0, .7]);
  },
  warrior(m) {
    m.put(spun([[.33, .63], [.345, .66], [.335, .74], [.25, .88], [.11, .96], [.0, .985]], 30), null, "#aeb9c9", [0, 0, .3, 1]);
    m.put(spun([[.335, .63], [.362, .655], [.345, .7]], 30), null, "#e0a63a", SHINY);
    for (const s of [-1, 1]) m.put(tube([[s * .3, .74, 0], [s * .47, .8, 0], [s * .5, .99, .02]], (t) => .065 * (1 - t) + .008, 9, 14), null, "#fff3d2", SHINY);
  },
  wizard(m) {
    m.put(spun([[.0, .74], [.41, .69], [.43, .71], [.25, .76], [.16, 1.0], [.075, 1.24], [.0, 1.4]], 30, (v) => [v[0] + Math.max(0, v[1] - 1) ** 1.6 * .8, v[1], v[2]]), null, "#5b4bd6", MATT);
    m.put(spun([[.258, .755], [.262, .78], [.245, .81]], 30), null, "#ffd24a", SHINY);
    for (const [x, y, z, r] of [[.05, .9, .205, .055], [-.12, 1.0, .11, .038], [.1, 1.12, .1, .03]]) m.put(star(5, r, r * .45, .015), all(move(x, y, z), rx(-.35)), "#ffe27a", [1.2, 0, 0, 0]);
  },
};
export function buildHat(job) {
  const mesh = new Mesh();
  (HATS[job] || HATS.adventurer)(mesh);
  return mesh;
}
// A kart that waits at the edge for somebody to say go. It drives towards +x.
export function buildKart() {
  const m = new Mesh(), paint = [.03, 0, .5, .9], tyre = [0, 0, .3, .25];
  m.put(brick(.74, .1, .3, .3), move(0, .13, 0), "#2a3a7a", paint);
  m.put(ball(3), all(move(.25, .2, 0), size(.25, .11, .16)), (q) => hex(Math.abs(q[2]) < .035 ? "#fff3d2" : "#ff8420"), paint);
  for (const s of [-1, 1]) {
    m.put(ball(3), all(move(-.08, .2, s * .17), size(.3, .085, .06)), "#ff8420", paint);
    for (const [x, r, w] of [[.3, .105, .09], [-.26, .14, .12]]) {
      const hub = all(move(x, r, s * .23), rx(Math.PI / 2));
      m.put(lathe([[0, -w / 2], [r * .8, -w / 2], [r, -w * .3], [r, w * .3], [r * .8, w / 2], [0, w / 2]], 22), hub, "#2b2f3f", tyre);
      m.put(drum(r * .52, w + .02, 14), all(hub, move(0, -w / 2 - .01, 0)), "#ffd24a", paint);
    }
    // Pipes, with blue fire behind
    m.put(tube([[-.2, .22, s * .09], [-.36, .27, s * .1], [-.47, .33, s * .1]], .035, 8, 10), null, "#c5ced8", [0, 0, 0, 1]);
    m.put(cone(.035, .15, 8), all(move(-.47, .33, s * .1), rz(1.05)), (q) => blend("#8fdcff", "#1f62ff", clamp((-.47 - q[0]) * 9)), [1.25, 0, 0, 0]);
  }
  m.put(brick(.1, .26, .25, .35), all(move(-.2, .32, 0), rz(.2)), "#2f6fd0", paint);
  m.put(brick(.2, .06, .24, .35), move(-.1, .21, 0), "#2f6fd0", paint);
  m.put(tube([[.12, .24, 0], [.05, .34, 0]], .014, 6, 5), null, "#2b2f3f", tyre);
  m.put(tube([0, 1, 2, 3, 4, 5, 6].map((i) => [.04 - Math.sin(i / 6 * TAU) * .025, .35 + Math.sin(i / 6 * TAU) * .055, Math.cos(i / 6 * TAU) * .075]), .014, 6, 20), null, "#2b2f3f", tyre);
  m.put(brick(.03, .06, .42, .3), move(.47, .12, 0), "#ffd24a", paint);
  return m;
}

// ---- The seven things that somebody lost ----
export const LOST = {
  sock: { at: [-2.86, 2.36, -.42], turn: .3, r: .3, swing: true, build(m) {
    m.put(tube([[0, 0, 0], [0, -.2, 0], [.03, -.3, 0], [.14, -.34, 0], [.2, -.33, 0]], (t) => (t < .5 ? .062 : .066), 12, 30), null, (q) => (q[1] > -.05 || q[0] > .15 ? hex("#ffffff") : hex(Math.floor((q[1] - q[0]) * 16) % 2 ? "#e23b30" : "#ffd24a")), [.08, 0, 0, 0]);
    m.put(tube([[0, .14, 0], [0, .05, 0], [0, 0, 0]], .009, 5, 3), null, "#6d4326", MATT);
  } },
  duck: { at: [1.98, WATER - .015, .98], turn: -.7, r: .28, float: true, build(m) {
    const y = [.12, 0, 0, .7];
    m.put(ball(3, (v) => (v[2] < -.4 && v[1] > 0 ? .22 : 0)), all(move(0, .08, 0), size(.12, .09, .16)), "#ffd021", y);
    m.put(ball(3), all(move(0, .22, .08), size(.085)), "#ffd021", y);
    m.put(ball(2), all(move(0, .205, .17), size(.045, .018, .045)), "#ff7a1f", y);
    for (const s of [-1, 1]) { m.put(ball(1), all(move(s * .038, .245, .148), size(.014)), "#25304a", SHINY); m.put(ball(2), all(move(s * .11, .1, -.02), ry(s * .15), size(.03, .05, .09)), "#ffbf10", y); }
  } },
  jar: { at: [2.62, 0, -1.72], turn: .4, r: .3, glow: "#ff9be0", build(m) {
    m.put(lathe([[.0, 0], [.1, 0], [.115, .03], [.115, .2], [.08, .25], [.085, .28]], 24), null, "#c6f3f2", [.35, 0, 0, 1]);
    m.put(lathe([[.0, .27], [.095, .27], [.095, .32], [.0, .325]], 20), null, "#d58b3f", MATT);
    m.put(tube([[-.055, .135, .11], [-.03, .108, .118], [0, .1, .121], [.03, .108, .118], [.055, .135, .11]], .009, 6, 8), null, "#e2478f", [1.2, 0, 0, 0]);
    for (const s of [-1, 1]) m.put(ball(1), all(move(s * .035, .17, .112), size(.013)), "#e2478f", [1.2, 0, 0, 0]);
  } },
  clock: { at: [-3.22, 0, 1.12], turn: .5, r: .3, build(m) {
    m.put(drum(.15, .08, 30), all(move(0, .24, -.04), rx(Math.PI / 2)), "#2fb5c9", SHINY);
    m.put(drum(.125, .01, 30), all(move(0, .24, .04), rx(Math.PI / 2)), "#ffffff", [.15, 0, 0, .3]);
    m.put(brick(.014, .09, .01, .4), move(0, .28, .056), "#25304a", MATT);
    m.put(brick(.07, .014, .01, .4), move(.03, .24, .056), "#e23b30", MATT);
    for (const s of [-1, 1]) {
      m.put(ball(2), all(move(s * .1, .4, 0), size(.055, .05, .055)), "#ffd24a", SHINY);
      m.put(tube([[s * .07, .12, 0], [s * .1, .06, 0], [s * .09, .02, 0]], .016, 6, 6), null, "#25304a", MATT);
      m.put(ball(2), all(move(s * .1, .02, .03), size(.04, .026, .065)), "#e23b30", MATT);
    }
  } },
  umbrella: { at: [-2.55, -1.18, 2.72], turn: .5, r: .45, swing: true, build(m) {
    const top = lathe([[.31, -.2], [.26, -.08], [.15, .01], [.0, .045]], 8);
    m.put(top, all(move(0, -.08, 0), rx(Math.PI)), (q) => hex(Math.round(Math.atan2(q[2], q[0]) / TAU * 8 + 8) % 2 ? "#e2478f" : "#ffffff"), [.1, 0, 0, .4]);
    m.put(lathe([[.3, -.19], [.25, -.075], [.14, .0], [.0, .035]].reverse(), 8), all(move(0, -.08, 0), rx(Math.PI)), "#b83672", [.1, 0, 0, 0]);
    m.put(tube([[0, -.16, 0], [0, .3, 0], [.0, .36, 0], [.05, .41, 0], [.1, .37, 0]], .014, 7, 20), null, "#8a5a30", MATT);
  } },
  button: { at: [.42, 0, 3.02], turn: 0, r: .2, build(m) {
    m.put(lathe([[.0, .02], [.075, .02], [.09, .045], [.12, .045], [.125, .02], [.12, .0]].reverse(), 26), all(move(0, .015, 0), rx(.12)), "#3f8cff", SHINY);
    for (const [x, z] of [[-1, -1], [1, -1], [-1, 1], [1, 1]]) m.put(ball(1), all(move(x * .027, .042, z * .027), size(.013, .006, .013)), "#1c3c80", MATT);
  } },
  biscuit: { at: [-1.75, 1.05, 2.5], turn: .9, r: .22, build(m) {
    m.put(drum(.1, .035, 22), all(move(0, .1, 0), rx(1.2)), "#dba55a", MATT);
    for (let i = 0; i < 6; i++) { const a = i * 2.3, r = .03 + (i % 3) * .022; m.put(ball(1), all(move(0, .1, 0), rx(1.2), move(Math.cos(a) * r, .037, Math.sin(a) * r), size(.014)), "#5b2f18", MATT); }
  } },
};
for (const thing of Object.values(LOST)) {
  if (thing.at[1] === 0) thing.at[1] = ground(thing.at[0], thing.at[2]);
}
export const HOST = [-.62, ground(-.62, 1.7) - .01, 1.7]; // where Chatty stands
export const SMOKE = M.point(HUT_AT, [-.42, 1.78, -.42]);
export const BLOCKS = SHADERS;

// Water: the pond as rings around its middle, then the stream, then the fall. uv = (across, along).
export function buildWater() {
  const pond = [], fall = [];
  const sides = 48;
  for (let i = 0; i < sides; i++) for (const [r1, r2] of [[0, .6], [.6, 1.2]]) {
    const v = (r, k) => { const a = (k / sides) * TAU; return [POND[0] + Math.cos(a) * r * POND_SIZE, WATER, POND[1] + Math.sin(a) * r * POND_SIZE, r / 1.2, 0]; };
    pond.push(...v(r1, i), ...v(r1, i + 1), ...v(r2, i), ...v(r1, i + 1), ...v(r2, i + 1), ...v(r2, i));
  }
  const dir = unit([FALL[0] - POND[0], 0, FALL[1] - POND[1]]), across = [-dir[2], 0, dir[0]], line = [];
  for (let i = 0; i <= 8; i++) line.push([mix(POND[0] + dir[0] * .8, FALL[0], i / 8), WATER + .004, mix(POND[1] + dir[2] * .8, FALL[1], i / 8), 0]);
  for (let i = 1; i <= 22; i++) { const t = i / 22; line.push([FALL[0] + dir[0] * .42 * Math.sqrt(t), WATER - t * t * 1.2 - t * 3.1, FALL[1] + dir[2] * .42 * Math.sqrt(t), t]); }
  for (let i = 0; i < line.length - 1; i++) for (let k = 0; k < 6; k++) {
    const v = (row, u) => { const [x, y, z, t] = line[row], w = mix(.27, .4, t), s = (u / 6) * 2 - 1; return [x + across[0] * s * w + dir[0] * .1 * (1 - s * s) * t, y, z + across[2] * s * w + dir[2] * .1 * (1 - s * s) * t, s, row <= 8 ? -1 + row / 8 : t]; };
    fall.push(...v(i, k), ...v(i, k + 1), ...v(i + 1, k), ...v(i, k + 1), ...v(i + 1, k + 1), ...v(i + 1, k));
  }
  return { pond: new Float32Array(pond), fall: new Float32Array(fall), foot: [FALL[0] + dir[0] * .45, WATER - 4.2, FALL[1] + dir[2] * .45] };
}
