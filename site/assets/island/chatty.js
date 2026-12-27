// Chatty, the treeble who shows visitors around. He is a character from Free Realms; this drawing of him is ours,
// made here from numbers by looking at him. No model, texture or movement of the game is used.
//
// Measures: feet at y 0, face towards +z, top of the head near y .96 and the crest above it.
// buildChatty() gives his parts, each around its own joint; poseChatty() says where every part goes.
import { M, Mesh, TAU, add, ball, blend, clamp, cross, curve, hex, lumps, mix, scale, smooth, sub, tube, unit, withNormals } from "./shapes.js";

const { all, move, size, rx, ry, rz } = M;

// Quiet, dusty paints. `paint` darkens them for the bright light of the island.
const paint = (list, by) => Object.fromEntries(Object.entries(list).map(([k, v]) => [k, hex(v).map((x) => x * by)]));
export const COAT = {
  ...paint({ fur: "#a05526", furDark: "#673216", furLight: "#b0652f", cream: "#ead0c6", creamDark: "#a9857e", blush: "#cb9c94", pink: "#dc9c90", ear: "#bd8468", brow: "#6b4722" }, .62),
  ...paint({ crest: "#30364e", crestDark: "#181b2b", crestLight: "#494f6e", streak: "#24648f", streakLight: "#3a8ab4", paw: "#3b4048", nose: "#171a20", eye: "#e4dcd8", line: "#1d1512", iris: "#2a8f80", irisDark: "#135450" }, .66),
};
// The last number, 2, asks the shader for strokes of fur that run along y. FLAT things are painted plain.
const FUR = [.02, 0, .2, 2], FLAT = [.02, 0, 0, 0], WET = [.02, 0, 0, .55];

// Where the parts are joined
export const JOINTS = { head: [0, .66, -.03], arm: [.095, .6, -.035], leg: [.098, .25, -.015], tail: [0, .3, -.085], ear: [.118, .195, -.045] };
const ARM = .36, LEG = .25, TAIL = [.2, .2, .21, .21, .2, .2];

const lerpRows = (rows, y) => { // a row of measures at any height
  let i = 0; while (i < rows.length - 2 && y > rows[i + 1][0]) i++;
  const [a, b] = [rows[i], rows[i + 1]], t = clamp((y - a[0]) / (b[0] - a[0]));
  return a.map((v, k) => mix(v, b[k], t));
};
const soften = (rows, steps) => { // the same rows, drawn as a soft line
  const n = rows[0].length, out = Array.from({ length: steps + 1 }, () => []);
  for (let k = 0; k < n; k += 3) curve(rows.map((r) => [r[k], r[k + 1] ?? 0, r[k + 2] ?? 0]), steps).forEach((v, i) => out[i].push(...v.slice(0, Math.min(3, n - k))));
  return out;
};
// Slices from bottom to top: [height, half width, reach to the front, reach to the back, wedge]. A wedge makes the front narrow.
const slice = ([y, wide, front, back, wedge = 0], a) => {
  const s = Math.sin(a), c = Math.cos(a);
  return [wide * s * (1 - wedge * Math.max(0, c) ** 1.3), y, c > 0 ? front * c : back * c];
};
function loft(rows, sides) {
  const p = [], f = [], w = sides + 1;
  for (const row of rows) for (let i = 0; i <= sides; i++) p.push(slice(row, (i / sides) * TAU));
  for (let j = 0; j < rows.length - 1; j++) for (let i = 0; i < sides; i++) { const a = j * w + i, b = a + 1, c = a + w, d = c + 1; f.push([a, b, c], [b, d, c]); }
  const s = withNormals(p, f);
  for (let j = 0; j < rows.length; j++) { const a = j * w, b = a + sides, n = unit(add(s.n[a], s.n[b])); s.n[a] = n; s.n[b] = n; }
  return s;
}
// The light version, for small screens, is made of fewer pieces: `cut` tells how many
let light = false;
const cut = (n, least = 3) => (light ? Math.max(least, Math.round(n * .55)) : n);
const thin = (rows) => (light ? rows.filter((_, i) => i % 2 === 0) : rows);
const round = () => ball(light ? 2 : 3), pipe = (path, fat, sides, steps) => tube(path, fat, cut(sides), cut(steps, 5));
// Uneven like the edge between two colours of fur
const ragged = (a, b) => .55 * (Math.abs(((a * 1 + 50) % 1) - .5) * 2 - .5) + .45 * Math.sin(a * 9.7 + b * 3);

const HEAD = soften([
  [-.07, .125, .02, .15, .4], [-.022, .146, .08, .169, .78], [-.002, .149, .146, .171, .78], [.014, .151, .174, .171, .72], [.036, .153, .188, .17, .63], [.065, .154, .192, .167, .53], [.098, .159, .191, .162, .43], [.13, .16, .189, .153, .36],
  [.165, .156, .184, .143, .3], [.2, .144, .17, .133, .2], [.235, .12, .145, .114, .1], [.265, .084, .104, .08, 0], [.284, .04, .05, .04, 0], [.289, .001, .001, .001, 0],
], 64).map((r) => r.map((v, i) => (i ? Math.max(i === 4 ? 0 : .0005, v) : v)));
// A place on the face: height and angle from the nose, with the way it looks
function onFace(y, a, lift = 0) {
  const at = (h, b) => slice(lerpRows(HEAD, h), b), p = at(y, a);
  const u = sub(at(y, a + .03), at(y, a - .03)), v = sub(at(y + .006, a), at(y - .006, a)), n = unit(cross(u, v));
  return { p: add(p, scale(n, lift)), n, u: unit(u), v: unit(cross(n, unit(u))) };
}
const seat = (y, a, lift) => { const { p, n, u, v } = onFace(y, a, lift); return [...u, 0, ...v, 0, ...n, 0, ...p, 1]; };

function buildHead(head) {
  const C = COAT;
  head.put(loft(thin(HEAD), cut(128)), null, (p, n) => {
    const x = Math.abs(p[0]), y = p[1], z = p[2], tooth = ragged(y * 42 + z * 9, x * 30);
    let c = blend(C.fur, C.furDark, .6 * smooth(.05, -.01, y) * smooth(.0, .06, z));
    c = blend(c, C.furLight, .75 * smooth(.1, .25, y) + .35 * smooth(.05, .0, x) * smooth(.1, .19, z));
    // The pale mask on both sides of the nose
    const inner = lerpRows([[-.05, .02], [.025, .028], [.06, .037], [.112, .05], [.15, .064], [.18, .082], [.205, .104], [.3, .3]], y)[1];
    const back = lerpRows([[-.05, .1], [.0, .08], [.035, .048], [.075, .03], [.11, .032], [.135, .056], [.17, .066], [.2, .092]], y)[1];
    const top = .211 - 11 * (x - .116) ** 2;
    const mask = smooth(-.004, .005, x - inner + tooth * .0015) * smooth(-.009, .009 + .03 * smooth(.08, .03, y), z - back + tooth * .009) * smooth(.006, -.006, y - top + tooth * .002);
    const under = smooth(.022, .008, y) * smooth(.1, .15, z);
    // darker above the eye, as if the brow threw a shadow; lightest on the cheek
    const pale = blend(blend(C.cream, C.blush, .9 * smooth(.1, .16, y) + .5 * smooth(.05, .02, y) * smooth(.12, .06, z)), C.creamDark, .55 * smooth(.016, -.004, y) + .35 * smooth(.012, .0, x - inner) + .3 * smooth(.17, .2, y));
    const rim = Math.min(x - inner, top - y), brow = smooth(-.017, -.012, rim) * smooth(.001, -.003, rim) * smooth(.15, .18, y) * smooth(.03, .06, z);
    c = blend(c, C.brow, .95 * brow);
    c = blend(c, pale, Math.max(mask, under));
    // The parting of the crest
    const band = z > 0 ? .06 * smooth(.2, .275, y) : .066;
    return blend(c, C.crestDark, smooth(band + .004, band - .006, x) * (y > .19 || z < -.03 ? 1 : 0) * smooth(0, .01, band));
  }, FUR);
  // Nose, a plain small mouth, thin whiskers
  const tip = onFace(.022, 0);
  head.put(ball(light ? 2 : 3, (v) => (v[1] < 0 ? -.42 * Math.abs(v[0]) * -v[1] : .04)), all(move(0, .024, tip.p[2] - .006), rx(-.12), size(.0255, .0195, .016)), (q) => blend(C.nose, blend(C.nose, "#8090a0", .1), smooth(.022, .04, q[1])), [.02, 0, 0, .25]);
  for (const s of [-1, 1]) {
    const mouth = [[.006, .12], [-.001, .3], [.0, .5], [.006, .68], [.014, .82]].map(([y, a]) => onFace(y, s * a, .0005).p);
    head.put(pipe(mouth, (t) => .0022 * (1 - t * .6), 5, 18), null, C.line, FLAT);
    for (const [y, a, long, drop, up] of [[.03, .5, .13, .012, .012], [.022, .46, .17, .075, .0], [.014, .42, .14, .1, -.01]]) {
      const from = onFace(y, s * a, -.002).p;
      head.put(pipe([from, add(from, [s * long * .5, up - drop * .25, .03]), add(from, [s * long, up - drop, .0])], (t) => .0009 * (1 - t * .75), 4, 10), null, C.brow, FLAT);
    }
  }
}

// An eye is a flat almond that lies on the face, painted: line, white, then the iris that moves
const almond = (w, h, bulge, n = 14) => {
  const p = [], f = [], c = n * 2 + 1;
  for (let i = 0; i <= n; i++) for (let k = 0; k < c; k++) {
    const t = (k / (c - 1)) * 2 - 1, edge = Math.max(0, 1 - Math.abs(t) ** 2.3) ** .72, v = (i / n) * 2 - 1;
    const y = v > 0 ? v * h * edge : v * h * .84 * edge;
    p.push([t * w, y + .12 * h * t, bulge * (1 - t * t) * (1 - v * v * .8)]);
  }
  for (let i = 0; i < n; i++) for (let k = 0; k < c - 1; k++) { const a = i * c + k, b = a + 1, d = a + c; f.push([a, b, d], [b, d + 1, d]); }
  return withNormals(p, f);
};
const EYE = [.139, .8]; // height and angle on the face

const EARW = (u) => .076 * (1 - u) ** .95 * (.62 + 2.1 * u) + .0006; // a leaf
function buildEar(ear) {
  const C = COAT, across = cut(24), along = cut(30), long = .238;
  const layer = (inner) => {
    const p = [], f = [];
    for (let i = 0; i <= along; i++) for (let k = 0; k <= across; k++) {
      const u = i / along, v = (k / across) * 2 - 1, w = EARW(u);
      const cup = .052 * (1 - v * v) * (1 - u) ** .8;
      p.push([v * w * (inner ? .985 : 1) + .012 * u * u, u * long, (inner ? .0035 : -.0035) - cup + .012 * u]);
    }
    for (let i = 0; i < along; i++) for (let k = 0; k < across; k++) { const a = i * (across + 1) + k, b = a + across + 1; f.push([a, a + 1, b], [a + 1, b + 1, b]); }
    const s = withNormals(p, f);
    return { p, n: s.n.map((v) => scale(v, inner ? 1 : -1)), f };
  };
  const at = (q) => { const u = q[1] / long, w = EARW(u); return [u, Math.abs(q[0] - .012 * u * u) / w]; };
  ear.put(layer(false), null, (q) => { const [u, v] = at(q); return blend(blend(C.furDark, C.fur, smooth(0, .3, u)), C.paw, smooth(.66, .8, u + v * .1)); }, FUR);
  ear.put(layer(true), null, (q) => {
    const [u, v] = at(q), rim = Math.max(smooth(.74, .84, v) * smooth(.1, .2, u), smooth(.74, .84, u + v * .14));
    return blend(blend(C.furDark, blend(C.ear, C.blush, .35 * smooth(.25, .6, u) * (1 - v)), smooth(.02, .3, u)), C.paw, rim);
  }, FUR);
}

// One blade of the crest: flat, bent, pointed, with strands painted along it. Places are [z, y] in the middle plane.
function blade(m, root, tip, { x = 0, lean = 0, wide = .06, thick = .05, bow = .03, base, light, dark }) {
  const n = cut(12), sides = cut(14), p = [], f = [], paint = [], d = [tip[0] - root[0], tip[1] - root[1]], l = Math.hypot(...d), side = [-d[1] / l, d[0] / l];
  for (let i = 0; i <= n; i++) {
    const u = i / n, b = bow * (Math.sin(u * Math.PI * .8) - .55 * u ** 3), w = wide * (1 - u) ** 1.05 * (1 + .5 * u) * mix(.2, 1, smooth(-.04, .3, u)) + .0006, t = thick * (1 - u) ** .85 * mix(.15, 1, smooth(-.04, .3, u)) + .0005;
    const c = [root[0] + d[0] * u + side[0] * b, root[1] + d[1] * u + side[1] * b];
    for (let k = 0; k < sides; k++) {
      const a = (k / sides) * TAU, e = Math.sin(a), rough = 1 + .07 * Math.sin(k * 5.1 + u * 7 + root[0] * 60);
      p.push([x + lean * u + Math.sign(Math.cos(a)) * Math.abs(Math.cos(a)) ** 1.5 * t, c[1] + side[1] * e * w * rough, c[0] + side[0] * e * w * rough]);
      paint.push([u, k]);
    }
  }
  for (let i = 0; i < n; i++) for (let k = 0; k < sides; k++) { const a = i * sides + k, b = i * sides + (k + 1) % sides; f.push([a, b, a + sides], [b, b + sides, a + sides]); }
  // How far a place is from the middle line of the blade; the shader paints its strands by this
  const across = (q) => { const u = clamp(((q[2] - root[0]) * d[0] + (q[1] - root[1]) * d[1]) / (l * l)); return ((q[2] - root[0]) * side[0] + (q[1] - root[1]) * side[1] - bow * (Math.sin(u * Math.PI * .8) - .55 * u ** 3)) / (wide * 1.1 * (1.05 - u)); };
  const s = withNormals(p, f), look = new Map(p.map((q, i) => [q, paint[i]]));
  m.put(s, null, (q, nn, o) => {
    const [u, k] = look.get(o), e = Math.sin((k / sides) * TAU);
    return blend(blend(dark, base, smooth(-.02, .42, u)), light, .6 * smooth(.2, .6, u) * (1 - .7 * smooth(.7, 1, u)) * (.5 + .5 * e));
  }, (q, nn) => [.02, 0, across(q), 1.5]);
}
function buildCrest(front, top, nape, fringe) {
  const C = COAT, navy = { base: C.crest, light: C.crestLight, dark: C.crestDark }, blue = { base: C.streak, light: C.streakLight, dark: C.crestDark };
  // head measures: the skull goes from y 0 to .29 here
  blade(front, [.165, .265], [.199, .19], { ...navy, wide: .03, thick: .058, bow: .004 }); // the point between the eyes
  blade(front, [.14, .235], [.165, .445], { ...navy, x: .006, lean: -.012, wide: .062, thick: .06, bow: -.02 });
  blade(front, [.186, .232], [.2, .4], { ...blue, x: -.004, lean: .008, wide: .026, thick: .032, bow: -.02 });
  for (const s of [-1, 1]) {
    blade(front, [.186, .222], [.212, s < 0 ? .345 : .31], { ...blue, x: s * .018, lean: s * .008, wide: .02, thick: .02, bow: -.014 });
    blade(front, [.14, .222], [.15, s < 0 ? .36 : .395], { ...navy, x: s * .03, lean: s * .002, wide: .054, thick: .034, bow: -.01 });
  }
  const rows = [[[.085, .25], [.085, .505], .066, .068], [[.02, .255], [-.05, .5], .07, .07], [[-.045, .24], [-.165, .425], .066, .068], [[-.09, .2], [-.225, .325], .06, .064], [[-.115, .15], [-.235, .225], .056, .06]];
  rows.forEach(([a, b, wide, thick], i) => {
    blade(top, a, b, { ...navy, x: i % 2 ? -.012 : .012, lean: i % 2 ? -.008 : .008, wide, thick, bow: .034 });
    for (const s of [-1, 1]) {
      blade(top, [a[0] - .034, a[1] - .014], [mix(a[0], b[0], .74) - .05, mix(a[1], b[1], .72)], { ...navy, x: s * .036, lean: s * -.012, wide: wide * .74, thick: .034, bow: .026 });
      blade(top, [a[0] + .008, a[1] - .02], [mix(a[0], b[0], .5) - .01, mix(a[1], b[1], .5)], { ...navy, x: s * .046, lean: s * -.006, wide: wide * .6, thick: .024, bow: .018 });
    }
  });
  [[[-.125, .1], [-.235, .11], .056], [[-.135, .045], [-.225, .005], .054], [[-.14, -.015], [-.2, -.115], .05]].forEach(([a, b, wide]) => {
    blade(nape, a, b, { ...navy, wide, thick: .05, bow: .03 });
    for (const s of [-1, 1]) blade(nape, [a[0], a[1] + .02], [b[0] + .02, b[1] + .035], { ...navy, x: s * .032, lean: s * .008, wide: wide * .7, thick: .03, bow: .024 });
  });
  for (const [x, long, c] of [[-.022, .07, navy], [.022, .07, navy], [0, .095, blue]]) blade(fringe, [.15, .262], [.2, .262 - long], { ...c, x, wide: .024, thick: .02, bow: .024 });
}

const BODY = soften([
  [.15, .02, .02, .02, 0], [.175, .1, .055, .065, 0], [.225, .148, .1, .098, 0], [.29, .164, .134, .122, 0], [.355, .163, .148, .127, 0], [.42, .155, .144, .118, 0], [.485, .15, .13, .112, 0],
  [.54, .157, .115, .138, 0], [.6, .165, .092, .168, 0], [.645, .16, .074, .175, 0], [.685, .15, .066, .171, 0], [.725, .14, .062, .164, 0], [.765, .13, .058, .153, 0], [.82, .09, .03, .1, 0], [.84, .01, .01, .01, 0],
], 64).map((r) => r.map((v, i) => (i && i < 4 ? Math.max(.0005, v) : v)));

function buildBody(body) {
  const C = COAT;
  body.put(loft(thin(BODY), cut(112)), null, (p) => {
    const x = Math.abs(p[0]), y = p[1], z = p[2], tooth = ragged(y * 40 + x * 10, z * 30);
    let c = C.fur;
    c = blend(c, C.furDark, .6 * smooth(.07, .13, x) * smooth(.56, .46, y) * smooth(.27, .42, y) * smooth(-.1, .03, z));
    const wide = lerpRows([[.1, .03], [.17, .055], [.22, .092], [.3, .125], [.4, .135], [.54, .136], [.6, .115], [.64, .07], [.67, .03]], y)[1];
    const belly = smooth(-.006, .007, wide - x + tooth * .007) * smooth(.0, .03, z);
    const shade = blend(blend(C.cream, C.blush, smooth(.075, .0, wide - x)), C.creamDark, .65 * smooth(.3, .17, y));
    c = blend(c, shade, belly);
    const stripe = lerpRows([[.15, .05], [.3, .045], [.42, .026], [.5, .03], [.6, .05], [.9, .06]], y)[1];
    return blend(c, blend(C.crestDark, C.crest, .7), smooth(-.005, .006, stripe - x + tooth * .008) * smooth(0, -.03, z));
  }, FUR);
}

// Arms and legs hang down along -y; the pose turns them
function claws(m, at, colour, list) {
  for (const [x, z, out, down, fat] of list) m.put(pipe([[x * .4, .012, z * .4], [x * .8, -.012, z * .8 + out * .3], [x, -down * .6, z + out * .8], [x * 1.05, -down, z + out]], (t) => fat * (1 - t) ** .8 + .0012, 7, 12), at, colour, FLAT);
}
function buildArm(arm) {
  const C = COAT;
  arm.put(pipe([[.034, .085, -.012], [.014, -.02, -.006], [.004, -.13, -.006], [.002, -.23, -.004], [0, -.32, .004], [0, -ARM - .01, .006]], (t) => lerpRows([[0, .05], [.16, .076], [.36, .057], [.6, .038], [.85, .026], [1, .02]], t)[1], 18, 26), size(.92, 1, 1.05),
    (p, n) => blend(blend(C.fur, C.furDark, .6 * smooth(.2, -.8, n[0]) * smooth(0, -.1, p[1])), C.paw, smooth(-ARM * .9, -ARM * .98, p[1] + .01 * ragged(p[0] * 90, p[2] * 90))), FUR);
  arm.put(pipe([[0, -.2, -.02], [0, -.215, -.045], [0, -.235, -.075]], (t) => .02 * (1 - t) + .001, 7, 7), null, C.fur, FUR); // a tuft at the elbow
  arm.put(round(), all(move(0, -ARM - .022, .008), size(.023, .032, .023)), C.paw, FLAT);
  claws(arm, move(0, -ARM - .04, .008), C.paw, [[-.022, -.018, -.004, .07, .0115], [-.004, -.004, .006, .083, .012], [.014, .008, .01, .074, .0115]]);
  claws(arm, all(move(-.004, -ARM - .012, .026), rx(-.35)), C.paw, [[-.03, .004, .006, .06, .011]]);
}
function buildLeg(leg) {
  const C = COAT;
  leg.put(pipe([[-.02, .06, .005], [.0, -.01, .012], [.025, -.09, .006], [.045, -.155, -.004], [.052, -LEG + .035, -.012]], (t) => lerpRows([[0, .04], [.2, .056], [.5, .058], [.8, .04], [1, .031]], t)[1], 18, 22), size(1, 1, 1.12),
    (p, n) => blend(blend(C.fur, C.furDark, .6 * smooth(.1, -.8, n[0]) * smooth(.02, -.06, p[1]) + .3 * smooth(-.1, -.2, p[1])), C.paw, smooth(-.172, -.2, p[1] + .012 * ragged(p[0] * 80, p[2] * 80))), FUR);
  leg.put(ball(light ? 2 : 3, (v) => (v[2] > .3 ? .12 * (v[2] - .3) : 0)), all(move(.054, -LEG + .024, .012), ry(.12), size(.033, .024, .062)), C.paw, FLAT);
  for (const k of [-1, 0, 1]) leg.put(pipe([[.056 + k * .012, -LEG + .032, .045], [.058 + k * .021, -LEG + .034, .075], [.06 + k * .025, -LEG + .018, .1], [.061 + k * .026, -LEG + .002, .115]], (t) => .0145 * (1 - t) ** .7 + .001, 8, 12), null, C.paw, FLAT);
}

// The gliding skin is a cloth with three corners: [1,0] at the wrist, [0,1] at the ankle, [0,0] at the shoulder.
function buildSail(sail) {
  const C = COAT, n = cut(18), p = [], f = [], at = (i, k) => i * (n + 1) + k;
  const bay = (a) => 1 - .06 * Math.sin(a * Math.PI) ** .8 - .05 * Math.sin(a * Math.PI * 2);
  for (let i = 0; i <= n; i++) for (let k = 0; k <= n; k++) { const a = i / n, r = (k / n) * bay(a); p.push([(1 - a) * r, a * r, 0]); }
  for (let i = 0; i < n; i++) for (let k = 0; k < n; k++) f.push([at(i, k), at(i, k + 1), at(i + 1, k + 1)], [at(i, k), at(i + 1, k + 1), at(i + 1, k)]);
  const where = (q) => { const s = q[0] + q[1], a = s ? q[1] / s : 0; return [s / bay(a), a]; };
  sail.put({ p, n: p.map(() => [0, 0, 1]), f }, move(0, 0, .003), (q) => {
    const [r, a] = where(q), inner = blend(C.pink, C.cream, .25 * smooth(.35, .85, r) * smooth(1, .5, a));
    return blend(blend(inner, C.creamDark, .7 * smooth(.62, .98, a) + .5 * smooth(.45, .15, r)), C.furDark, smooth(.945, .985, r + .012 * ragged(a * 17, 1)));
  }, FUR);
  sail.put({ p, n: p.map(() => [0, 0, -1]), f }, move(0, 0, -.003), (q) => { const [r] = where(q); return blend(C.fur, C.furDark, .5 * smooth(.6, .2, r) + .6 * smooth(.94, 1, r)); }, FUR);
}

// The tail: long, thick and low. Each piece ends in a ragged edge over the root of the next. +y along it, +z its blue upper side.
const THICK = [[0, .04], [.12, .062], [.3, .1], [.5, .128], [.66, .134], [.82, .1], [1, .003]];
function buildTail(i) {
  const C = COAT, last = i === TAIL.length - 1, sides = cut(72), rows = cut(20), m = new Mesh(), p = [], f = [];
  const from = TAIL.slice(0, i).reduce((a, b) => a + b, 0), whole = TAIL.reduce((a, b) => a + b, 0), long = TAIL[i];
  for (let j = 0; j <= rows; j++) for (let k = 0; k <= sides; k++) {
    const u = j / rows, a = (k / sides) * TAU, t = last ? u * 1.32 : u * 1.1, w = clamp((from + t * long) / (whole * 1.055));
    const tooth = .5 + .5 * Math.sin(k * TAU * 9 / sides + i * 2) * .7 + .25 * Math.sin(k * TAU * 21 / sides);
    const flare = last ? 0 : .009 * smooth(.7, 1, u) - .012 * smooth(.25, 0, u);
    const r = Math.max(.001, lerpRows(THICK, w)[1] * (last && u === 1 ? 0 : 1) + flare);
    p.push([Math.cos(a) * r * 1.24, t * long + (last ? 0 : .028 * tooth * smooth(.75, 1, u)), Math.sin(a) * r]);
  }
  for (let j = 0; j < rows; j++) for (let k = 0; k < sides; k++) { const a = j * (sides + 1) + k, b = a + 1, c = a + sides + 1; f.push([a, c, b], [b, c, c + 1]); }
  const s = withNormals(p, f);
  for (let j = 0; j <= rows; j++) { const a = j * (sides + 1), b = a + sides, n = unit(add(s.n[a], s.n[b])); s.n[a] = n; s.n[b] = n; }
  m.put(s, null, (q) => {
    const h = q[2] / (Math.hypot(q[0] / 1.24, q[2]) || 1), along = (from + q[1]) / whole, tooth = ragged((q[1] + from) * 26 + h, h * 3), blotch = lumps(q[0] * 40, q[1] * 22, q[2] * 40);
    const end = smooth(.86, 1.0, along);
    const blue = smooth(-.05, .05, h + .1 - end * 1.4 + tooth * .16), pale = smooth(.05, -.05, h + .62 + tooth * .13) * (1 - end);
    // Rows of ragged locks, each dark where it lies under the one before
    const row = (from + q[1]) * 13, turn = Math.atan2(q[2], q[0] / 1.24) * 2.6, step = row + .5 * Math.abs(((turn + Math.floor(row) * .37 + 40) % 1) * 2 - 1) + .3 * blotch, lock = step - Math.floor(step);
    const c = blend(blend(C.furDark, C.fur, .55 + .4 * blotch), blend(blend(C.crest, C.crestLight, .15 + .6 * lock), C.crestDark, .85 * smooth(.35, .0, lock)), blue);
    return blend(c, blend(C.creamDark, C.cream, .55 + .3 * blotch), pale);
  }, FUR);
  return m;
}

export function buildChatty(small = false) {
  light = small;
  const C = COAT, parts = {};
  const make = (id, build) => { parts[id] = new Mesh(); build(parts[id]); };
  make("body", buildBody); make("head", buildHead); make("ear", buildEar);
  for (const id of ["front", "top", "nape", "fringe"]) parts[id] = new Mesh();
  buildCrest(parts.front, parts.top, parts.nape, parts.fringe);
  make("arm", buildArm); make("leg", buildLeg); make("sail", buildSail);
  TAIL.forEach((_, i) => { parts["tail" + i] = buildTail(i); });
  make("eye", (m) => {
    m.put(almond(.0338, .0262, .003), move(0, .0008, 0), C.line, FLAT);
    m.put(almond(.0312, .0232, .0045), move(0, -.0006, .0008), (q) => blend(C.eye, C.creamDark, .85 * smooth(.0, .02, q[1])), WET);
  });
  make("pupil", (m) => {
    const disc = (r, z, colour, mat = FLAT) => m.put(ball(2), all(move(0, 0, z), size(r, r, .0012)), colour, mat);
    disc(.0205, 0, C.irisDark);
    disc(.0178, .0005, (q) => blend(C.irisDark, C.iris, smooth(.016, -.012, q[1])), WET);
    disc(.0102, .001, "#0a0d10");
    m.put(ball(1), all(move(-.002, .0095, .0024), size(.0056, .006, .0006)), "#e8f2f0", [.7, 0, 0, 0]);
  });
  make("lid", (m) => { // hangs from the upper edge of the eye
    m.put(almond(.0335, .0262, .0085), null, (q) => blend(C.blush, C.creamDark, smooth(-.02, .03, q[1])), FLAT);
    m.put(pipe([-1, -.6, -.2, .2, .6, 1].map((t) => [t * .032, .12 * .026 * t - .84 * .026 * Math.max(0, 1 - Math.abs(t) ** 2.3) ** .72, .003 + .006 * (1 - t * t)]), .0018, 5, 14), null, C.line, FLAT);
  });
  return parts;
}

// Hats are made for a head whose top is at (0, .77, 0); this puts them on his.
export const hatSeat = (head, lift = 0, pop = 1) => all(head, move(0, .288 + lift, .0), rx(-.1), size(.62 * pop), move(0, -.745, 0));

// how: t seconds, look [x, y] from -1 to 1, shut 0 to 1, arms [left, right] in radians (0 is straight out, + is up),
//      air 0 to 1 while he glides, hat true hides the top of the crest ("helmet": the lock on the forehead too),
//      side: how far the tail swings round to be seen from the front, calm true keeps the tail still.
export function poseChatty(parts, root, how) {
  const { t = 0, look = [0, 0], shut = 0, arms = [-.62, -.62], air = 0, hat = false, side = 1, calm = false } = how, list = [];
  const put = (id, matrix) => { list.push([parts[id], matrix]); return matrix; };
  const breeze = calm ? 0 : 1, flip = (s) => (s < 0 ? size(-1, 1, 1) : M.one());
  put("body", root);
  const head = put("head", all(root, move(...JOINTS.head), ry(look[0] * .42), rx(look[1] * .16 - air * .12), rz(look[0] * -.05), move(0, 0, -JOINTS.head[2])));
  list.head = head;
  put("nape", head);
  if (hat === "helmet") ; else if (hat) put("fringe", head); else { put("front", head); put("top", head); }
  for (const s of [-1, 1]) {
    const twitch = breeze * (Math.sin(t * 1.3 + s) * .025 + .2 * Math.max(0, Math.sin(t * .9 + s * 1.9) - .96) * Math.sin(t * 40) * 4);
    put("ear", all(head, move(s * JOINTS.ear[0], JOINTS.ear[1], JOINTS.ear[2]), flip(s), rx(-.28), rz(-.8 + twitch - air * .15), ry(.75)));
    const eye = all(head, flip(s), seat(EYE[0], EYE[1], .0008), rz(.2), size(1.18));
    put("eye", eye);
    if (shut < .6) put("pupil", all(eye, move(s * look[0] * .0085 - .002, look[1] * -.004 + .0005, .0062), rz(-.2), flip(s)));
    if (shut > .03) put("lid", all(eye, move(0, .026 * (1 - shut), .001), size(1, Math.max(.02, shut), 1)));

    const up = arms[s < 0 ? 0 : 1];
    put("arm", all(root, move(s * JOINTS.arm[0], JOINTS.arm[1], JOINTS.arm[2]), flip(s), rz(up + Math.PI / 2), rx(-.1)));
    const kick = air * .55;
    put("leg", all(root, move(s * JOINTS.leg[0], JOINTS.leg[1], JOINTS.leg[2]), flip(s), rz(kick), rx(air * .25)));
    const a = [s * JOINTS.arm[0], JOINTS.arm[1] - .03, JOINTS.arm[2] - .005], far = ARM * .97;
    const wrist = [s * (JOINTS.arm[0] + Math.cos(up) * far), JOINTS.arm[1] + Math.sin(up) * far - .012, JOINTS.arm[2] + .035];
    const ankle = [s * (JOINTS.leg[0] + Math.cos(kick) * .068 + Math.sin(kick) * LEG * .74), JOINTS.leg[1] - Math.cos(kick) * LEG * .74 + Math.sin(kick) * .06, JOINTS.leg[2] - .01 - air * .03];
    const x = sub(wrist, a), y = sub(ankle, a), n = unit(cross(x, y)), z = n[2] < 0 ? scale(n, -1) : n;
    put("sail", all(root, [...x, 0, ...y, 0, ...z, 0, ...a, 1]));
  }
  // The tail leaves him low and lies out behind him
  let at = all(root, move(...JOINTS.tail), rx(-Math.PI / 2 - mix(.75, .1, air)));
  const bend = [0, .5, .26, .04, -.02, 0], round = [.15, .3, .3, .22, .12, -.1];
  TAIL.forEach((long, i) => {
    at = all(at, rx(bend[i] * (1 - air)), rz(round[i] * side * (1 - air) + breeze * Math.sin(t * 1.3 - i * .55) * (.02 + i * .014)));
    put("tail" + i, at);
    at = all(at, move(0, long, 0));
  });
  return list;
}
