// Chatty, the treeble who shows visitors around. He is a character from Free Realms; this drawing of him is ours,
// made here from numbers by looking at him. No model, texture or movement of the game is used.
//
// Measures: feet at y 0, face towards +z, top of the head near y 1 and the crest above it.
// buildChatty() gives his parts, each around its own joint; poseChatty() says where every part goes.
import { M, Mesh, TAU, add, ball, blend, clamp, cross, dot, hex, lathe, mix, scale, smooth, sub, tube, unit } from "./shapes.js";

const { all, move, size, rx, ry, rz } = M;

export const COAT = {
  fur: "#cf5f1a", furDark: "#93400f", furLight: "#e2782a", cream: "#ffeccb", creamDark: "#f0c496",
  crest: "#2f3a78", crestDark: "#1c2350", streak: "#35b8f0", paw: "#2a2f55", nose: "#262844", iris: "#12a89c", irisLight: "#6ff0d8", ear: "#ffc9ae", sail: "#ffb79c",
};
const FUR = [.03, 0, .25, .08], SOFT = [.05, 0, .25, .05], WET = [.05, 0, 0, 1], SPARK = [1.5, 0, 0, 0];

// Where the parts are joined
export const JOINTS = { head: [0, .59, .0], arm: [.115, .53, .01], leg: [.092, .2, .0], tail: [0, .2, -.11], ear: [.125, .275, -.03], eye: [.098, .165, .136] };
const ARM = .27, LEG = .2, TAIL = [.15, .17, .17, .16, .15, .15];

// One soft skin around several egg shapes: rays from `heart` stop where the joined shapes end.
function skin(detail, heart, eggs, join) {
  const far = (p) => {
    let d = 1e9;
    for (const [c, r] of eggs) {
      const q = sub(p, c), k0 = Math.hypot(q[0] / r[0], q[1] / r[1], q[2] / r[2]), k1 = Math.hypot(q[0] / r[0] ** 2, q[1] / r[1] ** 2, q[2] / r[2] ** 2) || 1;
      const e = k0 * (k0 - 1) / k1, h = clamp(.5 + .5 * (d - e) / join);
      d = d > 1e8 ? e : mix(d, e, h) - join * h * (1 - h);
    }
    return d;
  };
  const reach = (way) => {
    let near = 0, wide = .6;
    for (let i = 0; i < 16; i++) { const m = (near + wide) / 2; if (far(add(heart, scale(way, m))) < 0) near = m; else wide = m; }
    return near;
  };
  const shape = ball(detail, (v) => reach(v) - 1);
  // front(x, y): how far forward the skin is at that place, for things that lie on it
  const front = (x, y) => { let z = .4; for (let i = 0; i < 60; i++) z -= far([x, y, z]) * .6; return z; };
  return { p: shape.p.map((v) => add(heart, v)), n: shape.n, f: shape.f, front };
}

// A lock of hair: thick at the root, bent, pointed, and flat from the side
function lock(m, points, thick, flat, look, mat = FUR) {
  m.put(tube(points, (t) => thick * Math.max(.02, (1 - t) ** .8 * (.72 + .9 * t)), 8, 9), size(flat, 1, 1), look, mat);
}

const SKULL = [0, .175, 0];
function buildHead(head) {
  const C = COAT;
  const face = skin(5, SKULL, [[SKULL, [.205, .185, .18]], [[0, .1, .13], [.105, .075, .115]], [[.105, .1, .06], [.095, .085, .1]], [[-.105, .1, .06], [.095, .085, .1]]], .07);
  head.put(face, null, (p, n) => {
    const x = Math.abs(p[0]), y = p[1] - SKULL[1], z = p[2];
    let c = blend(C.furDark, C.fur, smooth(-.16, .02, y));
    c = blend(c, C.furLight, .55 * smooth(.02, .16, y) * smooth(-.05, .15, z));
    // The pale mask: around both eyes and down the cheeks, parted by the stripe on the nose
    const part = .021 + Math.max(0, y + .015) * .85 + Math.max(0, -y - .05) * .1;
    const mask = 1 - Math.hypot((x - .092) / .108, (y + .035) / (y > -.035 ? .108 : .15));
    const chin = smooth(-.065, -.12, y) * smooth(-.01, .08, z);
    const pale = Math.max(smooth(-.1, .1, mask) * smooth(part - .008, part + .008, x) * smooth(-.01, .05, z), chin);
    c = blend(c, blend(C.creamDark, C.cream, smooth(-.17, -.06, y)), pale);
    // The root of the crest: a point between the eyes, then a band over the head
    const band = .048 * smooth(.045, .13, y) * (z > 0 ? 1 : 1) + (z < 0 ? .012 : 0);
    const root = (y > .04 || z < -.05) ? smooth(band + .006, band - .006, x) * smooth(-.02, .0, band - .004) : 0;
    return blend(c, C.crest, y > .05 || z < -.05 ? root * smooth(.004, .02, band) : 0);
  }, SOFT);
  // Nose, smile and whiskers
  head.put(ball(3, (v) => v[1] < 0 ? -.18 * Math.abs(v[0]) : .05), all(move(0, .118, .243), size(.031, .024, .022)), C.nose, WET);
  head.put(ball(1), all(move(-.009, .13, .259), size(.007, .005, .004)), "#ffffff", SPARK);
  for (const s of [-1, 1]) {
    const smile = [[.002, .088], [.02, .069], [.046, .064], [.07, .075], [.086, .095]].map(([x, y]) => [s * x, y, face.front(x, y) + .001]);
    head.put(tube(smile, (t) => .006 - .0025 * t, 6, 18), null, "#5a2a14", SOFT);
    for (const [y, up, long] of [[.103, .035, .17], [.094, -.01, .185], [.085, -.05, .16]]) {
      head.put(tube([[s * .06, y, .218], [s * (.06 + long * .55), y + up * .8, .222], [s * (.06 + long), y + up * .7 - .014, .19]], (t) => .0026 * (1 - t) + .0008, 4, 8), null, C.nose, SOFT);
    }
  }
}

// An ear is a leaf, hollow in front, with a dark tip
function buildEar(ear) {
  const C = COAT, across = 12, along = 16, long = .27;
  const layer = (inner) => {
    const p = [], f = [];
    for (let i = 0; i <= along; i++) for (let k = 0; k <= across; k++) {
      const u = i / along, v = (k / across) * 2 - 1;
      const w = (.088 * Math.sin(Math.PI * Math.min(1, .17 + u * .83)) ** .72 * (1 - u * .25) + .001) * (inner ? .86 : 1);
      const hollow = inner ? -.03 * (1 - v * v) * Math.sin(Math.PI * clamp(u)) + .006 : -.05 * (1 - v ** 4) * Math.sin(Math.PI * Math.min(1, .3 + u * .7)) - .001;
      p.push([v * w, (inner ? .03 + u * .92 : u) * long, hollow - .05 * u * u]);
    }
    for (let i = 0; i < along; i++) for (let k = 0; k < across; k++) { const a = i * (across + 1) + k, b = a + across + 1; f.push([a, a + 1, b], [a + 1, b + 1, b]); }
    const n = p.map(() => [0, 0, 0]);
    for (const [a, b, c] of f) { const w = cross(sub(p[b], p[a]), sub(p[c], p[a])); for (const i of [a, b, c]) n[i] = add(n[i], w); }
    return { p, n: n.map((v) => scale(unit(v), inner ? 1 : -1)), f };
  };
  ear.put(layer(false), null, (q) => blend(C.fur, C.crest, smooth(.62, .74, q[1] / long + Math.abs(q[0]) * 1.2)), FUR);
  ear.put(layer(true), null, (q) => { const u = q[1] / long, v = Math.abs(q[0]); return blend(blend(C.ear, C.cream, smooth(.02, .06, v)), C.crest, smooth(.76, .86, u + v * 1.4)); }, SOFT);
  for (const [x, y] of [[-.02, .11], [.0, .13], [.02, .105]]) lock(ear, [[x, .01, .0], [x * 1.5, y * .6, .012], [x * 1.2, y, .004]], .014, 1, C.cream);
}

// The crest stands in a fan from the forehead to the nape. front: the light blue streak; top: hidden under a hat; nape: the rest.
function buildCrest(front, top, nape, fringe) {
  const C = COAT;
  // angle: where on the head, in the middle plane; tip: how far the point leans to the nape; side: how far it leans out
  const spike = (m, angle, long, thick, tip, side, colour, light) => {
    const out = [0, Math.sin(angle), Math.cos(angle)], back = [0, Math.cos(angle), -Math.sin(angle)], flat = .6;
    const at = (r, b, x) => add([x / flat, SKULL[1], 0], add(scale(out, r), scale(back, b)));
    const root = [at(.125, 0, side * .3), at(.17 + long * .3, long * tip * .02, side * .8), at(.17 + long * .62, long * tip * .4, side * 1.1), at(.17 + long * .86, long * tip, side)];
    m.put(tube(root, (t) => thick * Math.max(.01, t < .3 ? .75 + t * .85 : ((1 - t) / .7) ** .85), 8, 12), size(flat, 1, 1),
      (p) => { const d = Math.hypot(p[1] - SKULL[1], p[2]); return blend(blend(C.crestDark, colour, smooth(.15, .24, d)), light, .5 * smooth(.24, .42, d)); }, FUR);
  };
  const deg = Math.PI / 180;
  const both = (m, angle, long, thick, tip, side, colour, light) => { for (const s of [-1, 1]) spike(m, angle * deg, long, thick, tip, side * s, colour, light); };
  spike(front, 60 * deg, .19, .05, .35, 0, C.streak, "#a6e8ff");
  both(front, 51, .115, .036, .1, .034, C.streak, "#8fe0ff");
  both(front, 62, .135, .046, .4, .06, C.crest, "#4b58a4");
  // Under a hat only this much looks out: a light blue lock on the forehead
  for (const [x, long, c] of [[-.026, .07, C.crest], [.026, .07, C.crest], [0, .095, C.streak]]) lock(fringe, [[x, .325, .135], [x * 1.3, .325 - long * .35, .198], [x * .9, .325 - long, .204 - long * .02]], .036, .8, c);
  for (const [a, long, thick] of [[72, .22, .07], [88, .25, .078], [105, .25, .078], [122, .235, .074], [139, .22, .07]]) spike(top, a * deg, long, thick, .8, 0, C.crest, "#5a68b8");
  for (const [a, long, out] of [[70, .165, .072], [78, .22, .036], [80, .13, .096], [93, .17, .085], [111, .17, .08], [129, .16, .074]]) both(top, a, long, .056, .8, out, C.crest, "#4b58a4");
  for (const [a, long, thick] of [[155, .21, .068], [171, .19, .064], [187, .17, .06], [203, .15, .055], [217, .13, .05]]) { spike(nape, a * deg, long, thick, .6, 0, C.crest, "#5a68b8"); both(nape, a - 6, long * .75, .05, .5, .06, C.crest, "#4b58a4"); }
}

function buildBody(body) {
  const C = COAT;
  const trunk = skin(4, [0, .34, 0], [[[0, .325, .005], [.165, .19, .145]], [[0, .52, -.005], [.112, .13, .095]], [[.09, .19, .0], [.08, .1, .09]], [[-.09, .19, .0], [.08, .1, .09]]], .07);
  body.put(trunk, null, (p) => {
    const x = Math.abs(p[0]), y = p[1], z = p[2];
    const c = blend(C.furDark, C.fur, smooth(.1, .3, y));
    const wide = .1 * smooth(.1, .22, y) + .02 - .035 * smooth(.42, .6, y);
    const belly = smooth(wide + .014, wide - .014, x) * smooth(.02, .05, z);
    const spine = smooth(.045, .033, x) * smooth(-.03, -.05, z);
    return blend(blend(c, blend(C.creamDark, C.cream, smooth(.12, .36, y)), belly), C.crest, spine);
  }, SOFT);
  for (let i = 0; i < 9; i++) { // the blue hair goes on down his back
    const y = .6 - i * .043, z = -.075 - .055 * smooth(.62, .34, y);
    for (const x of i % 2 ? [-.022, .022] : [0]) lock(body, [[x, y, z + .02], [x * 1.2, y - .035, z - .034], [x * 1.3, y - .1, z - .036 - .03 * smooth(.6, .4, y)]], .045, .75, (q) => blend(C.crestDark, C.crest, smooth(.0, .05, y - q[1])));
  }
}

function buildArm(arm) {
  const C = COAT;
  arm.put(tube([[-.03, 0, 0], [ARM * .35, .004, 0], [ARM * .72, -.004, .006], [ARM, 0, .008]], (t) => mix(.05, .027, smooth(0, .8, t)), 12, 14), null, (p) => blend(C.fur, C.paw, smooth(ARM * .8, ARM * .88, p[0])), FUR);
  arm.put(ball(3), all(move(ARM + .012, 0, .01), size(.036, .024, .032)), C.paw, FUR);
  for (const k of [-1, 0, 1]) arm.put(tube([[ARM + .025, 0, .01 + k * .016], [ARM + .058, .004, .012 + k * .027], [ARM + .082, -.012, .014 + k * .033]], (t) => .0125 * (1 - t * .75), 7, 8), null, C.paw, FUR);
  arm.put(tube([[ARM - .005, .005, .035], [ARM + .012, .012, .058], [ARM + .03, .006, .072]], (t) => .012 * (1 - t * .7), 7, 7), null, C.paw, FUR);
}
function buildLeg(leg) {
  const C = COAT;
  leg.put(tube([[0, .03, 0], [.006, -.05, .012], [.008, -.12, -.004], [.008, -.17, .0]], (t) => mix(.072, .031, smooth(0, .8, t)), 12, 12), null, (p) => blend(C.fur, C.paw, smooth(-.12, -.138, p[1])), FUR);
  leg.put(ball(3), all(move(.01, -LEG + .024, .035), size(.045, .028, .068)), C.paw, FUR);
  for (const k of [-1, 0, 1]) leg.put(tube([[.01 + k * .022, -LEG + .026, .075], [.01 + k * .031, -LEG + .026, .11], [.01 + k * .034, -LEG + .01, .132]], (t) => .0165 * (1 - t * .75), 7, 8), null, C.paw, FUR);
}

// The gliding skin is a cloth with three corners: [1,0] at the wrist, [0,1] at the ankle, [0,0] at the shoulder.
function buildSail(sail) {
  const C = COAT, n = 12;
  const p = [], f = [], at = (i, k) => i * (n + 1) + k;
  for (let i = 0; i <= n; i++) for (let k = 0; k <= n; k++) {
    const a = i / n, r = k / n, bay = 1 - .13 * Math.sin(a * Math.PI) ** .9; // the free edge is cut in
    p.push([(1 - a) * r * bay, a * r * bay, 0]);
  }
  for (let i = 0; i < n; i++) for (let k = 0; k < n; k++) f.push([at(i, k), at(i, k + 1), at(i + 1, k + 1)], [at(i, k), at(i + 1, k + 1), at(i + 1, k)]);
  const rim = (q) => { const s = q[0] + q[1], a = s ? q[1] / s : 0; return s / (1 - .13 * Math.sin(a * Math.PI) ** .9); };
  sail.put({ p, n: p.map(() => [0, 0, 1]), f }, move(0, 0, .004), (q) => blend(blend(C.sail, C.cream, .45 * smooth(.75, .1, rim(q))), C.fur, smooth(.84, .92, rim(q))), [.08, 0, 0, .05]);
  sail.put({ p, n: p.map(() => [0, 0, -1]), f }, move(0, 0, -.004), C.fur, FUR);
}

// The tail: one tuft after the other, each with a ragged edge that covers the root of the next. +y along it, +z the blue upper side.
function buildTail(i) {
  const C = COAT, last = i === TAIL.length - 1, long = TAIL[i], r = [.062, .088, .1, .1, .092, .078][i], r0 = i ? [0, .058, .075, .08, .078, .068][i] : .035;
  const m = new Mesh();
  const rag = (v, a) => {
    const y = v[1] / long, zig = Math.abs(((a * 11 / TAU + 100) % 1) - .5) * 2;
    return [v[0] * 1.08, v[1] - (last ? 0 : zig * .06 * smooth(.6, 1.1, y)), v[2] * .9];
  };
  const outline = last
    ? [[.01, -.02], [r0, .0], [r, long * .35], [r * .82, long * .75], [r * .5, long * 1.15], [r * .2, long * 1.45], [.001, long * 1.62]]
    : [[.01, -.02], [r0, 0], [mix(r0, r, .7), long * .4], [r, long * .8], [r * 1.1, long * 1.12], [r * .9, long * 1.13], [.02, long * .95]];
  m.put(lathe(outline, last ? 33 : 44, rag), null, (q) => {
    const a = Math.atan2(q[2] / .9, Math.abs(q[0]) / 1.08), y = q[1] / long; // a: up is +, underside is -
    const zig = Math.abs(((Math.atan2(q[2], q[0]) * 11 / TAU + 100) % 1) - .5) * .16;
    const top = smooth(.0 + zig, .12 + zig, a - .12 - (last ? Math.max(0, y - .15) * 1.5 : 0)), under = smooth(-.5 - zig, -.62 - zig, a - (last ? 0 : 0));
    return blend(blend(C.fur, blend(C.crestDark, C.crest, smooth(.0, .9, y)), top), C.cream, under * (last ? 1 - smooth(.6, .9, y) : 1));
  }, FUR);
  return m;
}

export function buildChatty() {
  const C = COAT, parts = {};
  const make = (id, build) => { parts[id] = new Mesh(); build(parts[id]); };
  make("body", buildBody); make("head", buildHead); make("ear", buildEar);
  parts.front = new Mesh(); parts.top = new Mesh(); parts.nape = new Mesh(); parts.fringe = new Mesh();
  buildCrest(parts.front, parts.top, parts.nape, parts.fringe);
  make("arm", buildArm); make("leg", buildLeg); make("sail", buildSail);
  TAIL.forEach((_, i) => { parts["tail" + i] = buildTail(i); });
  make("eye", (m) => {
    m.put(ball(3), all(move(0, .001, -.004), size(.0595, .0695, .049)), C.nose, SOFT);
    m.put(ball(3), size(.056, .066, .05), "#ffffff", [.12, 0, 0, .9]);
  });
  make("pupil", (m) => {
    m.put(ball(3), size(.037, .044, .012), (p) => blend(C.iris, C.irisLight, smooth(.01, -.035, p[1])), [.15, 0, 0, 1]);
    m.put(ball(3), all(move(0, .001, .006), size(.022, .029, .009)), "#101428", WET);
    m.put(ball(2), all(move(-.014, .02, .012), size(.0095, .011, .004)), "#ffffff", SPARK);
    m.put(ball(1), all(move(.013, -.018, .011), size(.006, .006, .003)), "#ffffff", SPARK);
  });
  // The upper lid is half a ball that turns down over the eye; its edge carries the lashes
  make("lid", (m) => {
    const half = ball(4), p = half.p.map((v) => (v[1] < 0 ? unit([v[0], 0, v[2]]) : v));
    m.put({ p, n: p, f: half.f.filter((f) => f.some((i) => half.p[i][1] > 0)) }, null, C.fur, SOFT);
    m.put(tube([-1.5, -1, -.5, 0, .5, 1, 1.5].map((a) => [Math.sin(a) * 1.04, -.01, Math.cos(a) * 1.04]), (t) => .02 + .085 * Math.sin(t * Math.PI) ** .7, 7, 22), null, C.nose, SOFT);
  });
  return parts;
}

// how: t seconds, look [x, y] from -1 to 1, shut 0 to 1, arms [left, right] in radians (0 is straight out, + is up),
//      air 0 to 1 while he glides, hat true hides the top of the crest ("helmet": the lock on the forehead too), calm true keeps the tail still.
// Hats are made for a head whose top is at (0, .77, 0); this puts them on his.
export const hatSeat = (head, lift = 0, pop = 1) => all(head, move(0, .352 + lift, -.02), rx(-.1), size(.73 * pop), move(0, -.745, 0));

export function poseChatty(parts, root, how) {
  const { t = 0, look = [0, 0], shut = 0, arms = [-.75, -.75], air = 0, hat = false, calm = false } = how, list = [];
  const put = (id, matrix) => { list.push([parts[id], matrix]); return matrix; };
  const breeze = calm ? 0 : 1, flip = (s) => (s < 0 ? size(-1, 1, 1) : M.one());
  put("body", root);
  const head = put("head", all(root, move(...JOINTS.head), ry(look[0] * .5), rx(look[1] * .24 - air * .12), rz(look[0] * -.06)));
  list.head = head;
  put("nape", head);
  if (hat === "helmet") ; else if (hat) put("fringe", head); else { put("front", head); put("top", head); }
  for (const s of [-1, 1]) {
    const twitch = breeze * (Math.sin(t * 1.3 + s) * .03 + .22 * Math.max(0, Math.sin(t * .9 + s * 1.9) - .96) * Math.sin(t * 40) * 4);
    put("ear", all(head, move(s * JOINTS.ear[0], JOINTS.ear[1], JOINTS.ear[2]), flip(s), rz(-.86 + twitch - air * .15), ry(.18)));
    const eye = all(head, move(s * JOINTS.eye[0], JOINTS.eye[1], JOINTS.eye[2]), ry(s * .42), rx(-.06), size(1, 1, 1 - .1 * shut));
    put("eye", eye);
    const gx = look[0] * .02 - s * .008, gy = look[1] * -.02 - .003;
    if (shut < .4) put("pupil", all(eye, move(gx, gy, .05 * Math.sqrt(Math.max(.1, 1 - (gx / .056) ** 2 - (gy / .066) ** 2)) - .004), ry(gx * 12), rx(gy * -9)));
    put("lid", all(eye, size(.062, .072, .0605), rx(mix(-.74 + look[1] * .12, .42, shut)), rz(s * -.13)));

    const up = arms[s < 0 ? 0 : 1], shoulder = move(s * JOINTS.arm[0], JOINTS.arm[1], JOINTS.arm[2]);
    put("arm", all(root, shoulder, flip(s), rz(up), ry(-.12)));
    const kick = air * .8, leg = all(root, move(s * JOINTS.leg[0], JOINTS.leg[1], JOINTS.leg[2]), flip(s), rz(kick), rx(air * .25));
    put("leg", leg);
    const a = [s * JOINTS.arm[0], JOINTS.arm[1] - .01, JOINTS.arm[2] - .01];
    const wrist = [s * (JOINTS.arm[0] + Math.cos(up) * ARM * .97), JOINTS.arm[1] + Math.sin(up) * ARM * .97 - .012, JOINTS.arm[2] + .012];
    const ankle = [s * (JOINTS.leg[0] + .045 + Math.sin(kick) * LEG * .85), JOINTS.leg[1] - Math.cos(kick) * LEG * .72, JOINTS.leg[2] - air * .03];
    const x = sub(wrist, a), y = sub(ankle, a), n = unit(cross(x, y)), z = n[2] < 0 ? scale(n, -1) : n;
    put("sail", all(root, [...x, 0, ...y, 0, ...z, 0, ...a, 1]));
  }
  // The tail goes out behind him, then up in a lazy hook, so that it is seen from the front as well
  let at = all(root, move(...JOINTS.tail), rx(-1.45), rz(.0));
  const bend = [0, .3, .42, .42, .3, -.25], side = [.35, .3, .1, -.12, -.2, -.25];
  TAIL.forEach((long, i) => {
    const wag = breeze * Math.sin(t * 1.5 - i * .6) * (.03 + i * .018);
    at = all(at, rx(mix(bend[i], .02, air)), rz(mix(side[i], 0, air) + wag));
    put("tail" + i, at);
    at = all(at, move(0, long, 0));
  });
  return list;
}
