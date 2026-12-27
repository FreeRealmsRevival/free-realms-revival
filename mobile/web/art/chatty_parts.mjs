// Chatty's parts for chatty.py: node chatty_parts.mjs FILE.json
// He is the figure of the website's island (site/assets/island). There every corner has a colour of
// its own and the graphics card paints the strokes of fur and hair; our models have a picture instead. So the colours,
// the strokes and the website's screen tones are painted into one: shapes that go round or lie flat as a map of their
// grid, everything small as a strip from one end of its colours to the other.
import { writeFileSync } from "node:fs";
import { M, Mesh, blend, clamp, cross, dot, hex, mix, smooth, sub, unit } from "../../../site/assets/island/shapes.js";
import { JOINTS, buildChatty, poseChatty } from "../../../site/assets/island/chatty.js";

const SIDE = 1024, LIGHT = [1.62, 1.47, 1.27];        // The warm light that the painted colours are seen in.
const picture = new Float32Array(SIDE * SIDE * 3).fill(.05), shapes = new Map();
Mesh.prototype.put = function (shape, matrix, look, mat = [0, 0, 1, 0]) {
  if (!shapes.has(this)) shapes.set(this, []);
  shapes.get(this).push({ shape, at: matrix || M.one(), look: typeof look === "function" ? look : () => hex(look), mat: typeof mat === "function" ? mat : () => mat });
  return this;
};

// --- the website's strokes and tones (shaders.js), for one place
const part = (v) => v - Math.floor(v), hash = (x, y) => part(Math.sin(x * 41.3 + y * 289.1) * 43758.5);
function soft(x, y) {
  const i = Math.floor(x), j = Math.floor(y), s = (t) => t * t * (3 - 2 * t), u = s(x - i), v = s(y - j);
  return mix(mix(hash(i, j), hash(i + 1, j), u), mix(hash(i, j + 1), hash(i + 1, j + 1), u), v);
}
function strokes(p, n, [, , across, kind]) {
  if (kind > 1.75) {
    const turn = smooth(.35, .75, Math.abs(n[0])), bent = soft(p[0] * 9 + p[2] * 7, p[1] * 9 + p[2] * 7) * 2;
    const wide = mix(soft(p[0] * 75 + bent, p[1] * 24 + p[2] * 9), soft(p[2] * 75 + bent, p[1] * 24), turn);
    const thin = mix(soft(p[0] * 230 + bent * 2, p[1] * 46 + p[2] * 20), soft(p[2] * 230 + bent * 2, p[1] * 46), turn);
    return .79 + .26 * wide + .16 * thin;
  }
  if (kind < 1.2) return 1;
  const far = Math.hypot(...p), at = across * 5.5 + far * 5, a = soft(at, Math.hypot(p[1], p[2]) * 5), b = soft(at * 3.1 + 7, Math.hypot(p[1], p[2]) * 9);
  // Halfway to how it looks from afar, where the strands melt into one colour.
  return mix((.5 + .75 * a + .35 * b) * (1 - .55 * .7 * smooth(.12, 0, Math.abs(a - .42))), 1.2, .5);
}
const screen = (c, k) => { c *= .92 * LIGHT[k]; return clamp((c * (2.35 * c + .1)) / (c * (2.1 * c + .62) + .14)) ** (1 / 2.2); };

// --- where things go in the picture: x, y, width, height
const TILES = { head0: [0, 0, 512, 512], body0: [512, 0, 384, 512], arm0: [896, 0, 128, 256], leg0: [896, 256, 128, 256], ear0: [768, 512, 128, 192], ear1: [896, 512, 128, 192], sail0: [0, 864, 160, 160], sail1: [160, 864, 160, 160] };
for (let i = 0; i < 6; i++) TILES[`tail${i}0`] = [(i % 3) * 256, 512 + 96 * (i > 2), 256, 96];
let blades = 0, strips = 0;
const strip = new Map(), painted = new Uint8Array(SIDE * SIDE);
const paint = (x, y, c) => { for (let k = 0; k < 3; k++) picture[(y * SIDE + x) * 3 + k] = c[k]; };

/** Paint one face, whose corners lie at `uvs` (texels). */
function fill([a, b, c], corners, colour, [tx, ty, tw, th]) {
  const area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
  if (Math.abs(area) < 1e-9) return;
  const lo = (k) => Math.floor(Math.min(a[k], b[k], c[k])) - 3, hi = (k) => Math.ceil(Math.max(a[k], b[k], c[k])) + 3;
  for (let y = Math.max(ty, lo(1)); y <= Math.min(ty + th - 1, hi(1)); y++) for (let x = Math.max(tx, lo(0)); x <= Math.min(tx + tw - 1, hi(0)); x++) {
    const px = x + .5 - a[0], py = y + .5 - a[1];
    let v = (px * (c[1] - a[1]) - py * (c[0] - a[0])) / area, w = ((b[0] - a[0]) * py - (b[1] - a[1]) * px) / area, u = 1 - v - w;
    const inside = Math.min(u, v, w) > -1e-3, key = y * SIDE + x;
    if (painted[key] > (inside ? 1 : 0)) continue;   // Over the edge only where nothing else is.
    painted[key] = inside ? 2 : 1;
    [u, v, w] = [clamp(u), clamp(v), clamp(w)];
    const s = u + v + w;
    paint(x, y, colour((k) => corners[0][k].map((_, i) => (corners[0][k][i] * u + corners[1][k][i] * v + corners[2][k][i] * w) / s)));
  }
}

/** The grid that a shape's points were made in: how many lie side by side, and whether the last is joined to the first. */
function gridOf(id, n, shape) {
  if (id === "sail") { const w = Math.sqrt(shape.p.length); return [w, false]; }
  if (id === "ear") return [shape.f[0][2], false];                    // [a, a + 1, b]
  if (/^tail|head|body/.test(id)) { const wide = shape.f.reduce((most, f) => Math.max(most, Math.max(...f) - Math.min(...f)), 0); return [wide, false]; }
  const wide = Math.max(...shape.f[0]) - Math.min(...shape.f[0]);      // Tubes and blades: [a, b, a + sides]
  return [wide, true];
}

function shapeOut(id, n, { shape, at, look, mat }) {
  const p = shape.p.map((v) => M.point(at, v)), normal = shape.n.map((v) => M.normal(at, v));
  const colours = p.map((v, i) => look(v, normal[i], shape.p[i])), crest = /front|top|nape|fringe/.test(id);
  const tile = crest ? [(blades % 25) * 40, 704 + 80 * Math.floor(blades++ / 25), 40, 80] : TILES[id + n];
  const corner = (i, uv) => ({ p: p[i], n: normal[i], c: colours[i], uv: uv.map((v) => v / SIDE), q: shape.p[i] });
  let faces;
  if (tile) {
    const [wide, joined] = gridOf(id, n, shape), rows = Math.floor(shape.p.length / wide), across = joined ? wide : wide - 1;
    const caps = shape.p.length - rows * wide;                          // The middles of a tube's two ends.
    const round = /head|body/.test(id) ? .5 : 0;                        // Their first point is the front: the seam goes to the back.
    const lies = (u, v) => [tile[0] + 2 + u * (tile[2] - 4), tile[1] + 2 + v * (tile[3] - 4)];
    // Each piece of the tail stands open over the next, so its end is seen from inside as well.
    const both = /^tail[0-4]/.test(id) ? shape.f.filter((f) => Math.min(...f) >= wide * Math.floor(rows * .6)).map((f) => [...f].reverse()) : [];
    faces = [...shape.f, ...both].map((f) => {
      const k = f.map((i) => i % wide), last = joined && Math.max(...k) - Math.min(...k) > 1;
      let u = k.map((v) => (last && v === 0 ? wide : v) / across), v = f.map((i) => Math.floor(i / wide) / (rows - 1));
      if (round) { const back = Math.max(...u) > .5 + 1e-6; u = u.map((x) => x + (back ? -.5 : .5)); }
      if (caps && f.some((i) => i >= rows * wide)) { const end = f.some((i) => i < wide) ? 0 : 1; u = [.4, .5, .6]; v = [end, end, end]; }
      return f.map((i, j) => corner(i, lies(u[j], v[j])));
    });
    for (const face of faces) fill(face.map((c) => c.uv.map((v) => v * SIDE)), face, (of) => {
      const here = of("p"), out = unit(of("n")), base = crest ? of("c") : look(here, out, here), much = strokes(here, out, mat(here, out));
      return base.map((v, k) => screen(v * much, k));
    }, tile);
  } else {
    // The two colours that are furthest apart, and where between them each corner is.
    const away = (a, b) => Math.hypot(...sub(a, b)), far = (from) => colours.reduce((best, c) => (away(c, from) > away(best, from) ? c : best), from);
    const a = far(colours[0]), b = far(a), key = [...a, ...b].map((v) => v.toFixed(3)).join();
    if (!strip.has(key)) {
      const x0 = 320 + 160 * Math.floor(strips / 40), y0 = 864 + 4 * (strips % 40);
      if (strips++ >= 160) throw new Error("too many strips of colour");
      for (let k = 0; k < 4; k++) for (let x = 0; x < 160; x++) paint(x0 + x, y0 + k, blend(a, b, clamp((x - 2) / 155)).map(screen));
      strip.set(key, [x0, y0]);
    }
    const [x0, y0] = strip.get(key), way = sub(b, a), size = dot(way, way);
    faces = shape.f.map((f) => f.map((i) => corner(i, [x0 + 2.5 + 155 * (size > 1e-7 ? clamp(dot(sub(colours[i], a), way) / size) : 0), y0 + 2])));
  }
  return faces.map((face, i) => Object.assign(face, { inside: i >= shape.f.length }));
}

/** Every face seen from the side that its normals point to. */
const front = (f) => (dot(cross(sub(f[1][0], f[0][0]), sub(f[2][0], f[0][0])), [0, 1, 2].map((i) => f[0][1][i] + f[1][1][i] + f[2][1][i])) < 0 ? [f[0], f[2], f[1]] : f);

const parts = buildChatty(true), ids = new Map(Object.entries(parts).map(([id, mesh]) => [mesh, id]));
const faces = Object.fromEntries(Object.entries(parts).map(([id, mesh]) => [id, (shapes.get(mesh) ?? []).flatMap((one, n) => shapeOut(id, n, one))]));
const round = (v) => +v.toFixed(5), out = [], tails = [], eyes = {}, seen = {}, still = { calm: true };
// The lids as they are when shut; chatty.py hides them behind the eyes.
const placed = [...poseChatty(parts, M.one(), still), ...poseChatty(parts, M.one(), { ...still, shut: 1 }).filter(([mesh]) => mesh === parts.lid)];
for (const [mesh, matrix] of placed) {
  const id = ids.get(mesh), side = (seen[id] = (seen[id] ?? 0) + 1) === 1 ? "R" : "L";
  if (/^tail/.test(id)) tails.push(M.point(matrix, [0, 0, 0]).map(round));
  if (id === "lid") eyes[side] = { at: M.point(matrix, [0, 0, 0]).map(round), out: M.normal(matrix, [0, 0, 1]).map(round) };
  // The first of a pair is at -x, which is his right.
  const holds = ({ q }) => ({ arm: { [`${side}_ARM`]: 1 }, leg: { [`${side}_LEG`]: 1 }, ear: { [`${side}_EAR`]: 1 }, lid: { [`${side}_LID`]: 1 }, body: { HIPS: 1 },
    sail: { [`${side}_ARM`]: round(clamp(q[0])), [`${side}_LEG`]: round(clamp(q[1])), HIPS: round(clamp(1 - q[0] - q[1])) } })[id] ?? (/^tail/.test(id) ? { [id.toUpperCase()]: 1 } : { HEAD: 1 });
  for (const face of faces[id]) {
    const one = front(face.map((c) => [M.point(matrix, c.p).map(round), M.normal(matrix, c.n).map(round), c.uv.map(round), holds(c)]));
    // Two heaps, for a model's piece may have 21845 faces at most.
    out.push([/^tail|front|top|nape|fringe/.test(id) ? "hair" : "paint", face.inside ? one.reverse() : one]);
  }
}
const texels = Buffer.from(Uint8Array.from({ length: SIDE * SIDE * 4 }, (_, i) => (i % 4 === 3 ? 255 : Math.round(255 * clamp(picture[(i >> 2) * 3 + (i % 4)])))));
writeFileSync(process.argv[2], JSON.stringify({ joints: { ...JOINTS, tails, eyes }, faces: out, side: SIDE, texels: texels.toString("base64") }));
