// Small modelling kit: every shape on the island is made here from numbers, no model files.
// A Mesh is a list of loose triangles: position, normal, colour and four material numbers:
//   glow (lights up at night; above 1 always), sway (moves in the wind), snow (how much snow lies on it),
//   kind (0 to 1 shiny; 2 fur; 1.5 strands of hair, with the place across the lock in `snow`; -1 a leaf that changes with the season; -2 a blossom).

export const TAU = Math.PI * 2;
export const mix = (a, b, t) => a + (b - a) * t;
export const clamp = (x, a = 0, b = 1) => Math.min(b, Math.max(a, x));
export const smooth = (a, b, x) => { const t = clamp((x - a) / (b - a)); return t * t * (3 - 2 * t); };

let seed = 7;
export const reseed = (value) => { seed = value; };
export function rnd(a = 1, b) {
  seed = (seed + 0x6d2b79f5) | 0;
  let t = Math.imul(seed ^ (seed >>> 15), 1 | seed);
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
  const r = ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  return b === undefined ? r * a : a + r * (b - a);
}

// Vectors and matrices (column by column, as WebGL wants them)
export const add = (a, b) => [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
export const sub = (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
export const scale = (a, s) => [a[0] * s, a[1] * s, a[2] * s];
export const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
export const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
export const length = (a) => Math.hypot(a[0], a[1], a[2]);
export const unit = (a) => { const l = length(a) || 1; return [a[0] / l, a[1] / l, a[2] / l]; };

export const M = {
  one: () => [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1],
  mul(a, b) {
    const o = new Array(16);
    for (let c = 0; c < 4; c++) for (let r = 0; r < 4; r++) {
      o[c * 4 + r] = a[r] * b[c * 4] + a[4 + r] * b[c * 4 + 1] + a[8 + r] * b[c * 4 + 2] + a[12 + r] * b[c * 4 + 3];
    }
    return o;
  },
  move: (x, y, z) => [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, x, y, z, 1],
  size: (x, y = x, z = x) => [x, 0, 0, 0, 0, y, 0, 0, 0, 0, z, 0, 0, 0, 0, 1],
  rx(a) { const c = Math.cos(a), s = Math.sin(a); return [1, 0, 0, 0, 0, c, s, 0, 0, -s, c, 0, 0, 0, 0, 1]; },
  ry(a) { const c = Math.cos(a), s = Math.sin(a); return [c, 0, -s, 0, 0, 1, 0, 0, s, 0, c, 0, 0, 0, 0, 1]; },
  rz(a) { const c = Math.cos(a), s = Math.sin(a); return [c, s, 0, 0, -s, c, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]; },
  all: (...list) => list.reduce((a, b) => M.mul(a, b)),
  point: (m, p) => [
    m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12],
    m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13],
    m[2] * p[0] + m[6] * p[1] + m[10] * p[2] + m[14],
  ],
  // Normals under a matrix that may stretch: the cofactors, so that no inverse is needed.
  normal(m, n) {
    const a = [m[0], m[1], m[2]], b = [m[4], m[5], m[6]], c = [m[8], m[9], m[10]];
    const x = cross(b, c), y = cross(c, a), z = cross(a, b);
    const s = dot(a, x) < 0 ? -1 : 1;
    return unit([0, 1, 2].map((i) => s * (x[i] * n[0] + y[i] * n[1] + z[i] * n[2])));
  },
  look(eye, at) {
    const z = unit(sub(eye, at)), x = unit(cross([0, 1, 0], z)), y = cross(z, x);
    return [x[0], y[0], z[0], 0, x[1], y[1], z[1], 0, x[2], y[2], z[2], 0, -dot(x, eye), -dot(y, eye), -dot(z, eye), 1];
  },
  lens(fov, aspect, near, far) {
    const f = 1 / Math.tan(fov / 2);
    return [f / aspect, 0, 0, 0, 0, f, 0, 0, 0, 0, (far + near) / (near - far), -1, 0, 0, (2 * far * near) / (near - far), 0];
  },
  box: (r, near, far) => [1 / r, 0, 0, 0, 0, 1 / r, 0, 0, 0, 0, -2 / (far - near), 0, 0, 0, -(far + near) / (far - near), 1],
};

// "#ffcc00" to the straight light values that the shader works with
const known = new Map();
export function hex(text) {
  if (Array.isArray(text)) return text;
  let c = known.get(text);
  if (!c) known.set(text, c = [1, 3, 5].map((i) => (parseInt(text.slice(i, i + 2), 16) / 255) ** 2.2));
  return c;
}
export const blend = (a, b, t) => { a = hex(a); b = hex(b); return [0, 1, 2].map((i) => mix(a[i], b[i], t)); };
export const shade = (a, s) => hex(a).map((v) => v * s);

// Lumpy numbers between -1 and 1 that change slowly through space
export function lumps(x, y, z) {
  return (Math.sin(x * 1.7 + Math.sin(z * 1.3) * 1.1) + Math.sin(y * 1.9 + x * .7) + Math.sin(z * 1.5 + Math.sin(y * 1.1 + x * .6) * 1.4)) / 3;
}

export class Mesh {
  constructor() { this.data = []; }
  get count() { return this.data.length / 13; }

  corner(p, n, c, m) { this.data.push(p[0], p[1], p[2], n[0], n[1], n[2], c[0], c[1], c[2], m[0], m[1], m[2], m[3]); }

  // shape: {p: points, n: normals or null for flat faces, f: three indexes a face}
  // look: colour, or a function of (point, normal) that gives one; mat: [glow, sway, snow, kind]
  put(shape, matrix, look, mat = [0, 0, 1, 0]) {
    const at = matrix || M.one();
    const p = shape.p.map((v) => M.point(at, v));
    const n = shape.n && shape.n.map((v) => M.normal(at, v));
    const flip = dot([at[0], at[1], at[2]], cross([at[4], at[5], at[6]], [at[8], at[9], at[10]])) < 0;
    const colour = typeof look === "function" ? look : () => hex(look);
    const material = typeof mat === "function" ? mat : () => mat;
    for (const face of shape.f) {
      const f = flip ? [face[0], face[2], face[1]] : face;
      const flat = n ? null : unit(cross(sub(p[f[1]], p[f[0]]), sub(p[f[2]], p[f[0]])));
      if (flat) {
        const middle = scale(add(add(p[f[0]], p[f[1]]), p[f[2]]), 1 / 3);
        const c = colour(middle, flat), m = material(middle, flat);
        for (const i of f) this.corner(p[i], flat, c, m);
      } else {
        for (const i of f) this.corner(p[i], n[i], colour(p[i], n[i], shape.p[i]), material(p[i], n[i]));
      }
    }
    return this;
  }
}

export function withNormals(p, f) {
  const n = p.map(() => [0, 0, 0]);
  for (const [a, b, c] of f) {
    const face = cross(sub(p[b], p[a]), sub(p[c], p[a]));
    for (const i of [a, b, c]) n[i] = add(n[i], face);
  }
  return { p, n: n.map(unit), f };
}

const balls = new Map();
// A ball made from twenty faces, split `detail` times; `bump` moves each point in or out.
export function ball(detail = 2, bump) {
  if (!balls.has(detail)) {
    const t = (1 + Math.sqrt(5)) / 2;
    let p = [[-1, t, 0], [1, t, 0], [-1, -t, 0], [1, -t, 0], [0, -1, t], [0, 1, t], [0, -1, -t], [0, 1, -t], [t, 0, -1], [t, 0, 1], [-t, 0, -1], [-t, 0, 1]].map(unit);
    let f = [[0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11], [1, 5, 9], [5, 11, 4], [11, 10, 2], [10, 7, 6], [7, 1, 8], [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9], [4, 9, 5], [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1]];
    for (let i = 0; i < detail; i++) {
      const seen = new Map(), next = [];
      const half = (a, b) => {
        const key = a < b ? a * 65536 + b : b * 65536 + a;
        if (!seen.has(key)) { seen.set(key, p.length); p.push(unit(add(p[a], p[b]))); }
        return seen.get(key);
      };
      for (const [a, b, c] of f) {
        const x = half(a, b), y = half(b, c), z = half(c, a);
        next.push([a, x, z], [b, y, x], [c, z, y], [x, y, z]);
      }
      f = next;
    }
    balls.set(detail, { p, n: p, f });
  }
  const shape = balls.get(detail);
  return bump ? withNormals(shape.p.map((v) => scale(v, 1 + bump(v))), shape.f) : shape;
}

// Turned on a lathe: profile is a list of [radius, height] from bottom to top.
export function lathe(profile, sides = 24, bend) {
  const p = [], f = [], w = sides + 1;
  for (const [r, y] of profile) for (let i = 0; i <= sides; i++) {
    const a = (i / sides) * TAU;
    const v = [Math.cos(a) * r, y, Math.sin(a) * r];
    p.push(bend ? bend(v, a) : v);
  }
  for (let j = 0; j < profile.length - 1; j++) for (let i = 0; i < sides; i++) {
    const a = j * w + i, b = a + 1, c = a + w, d = c + 1;
    f.push([a, c, b], [b, c, d]);
  }
  const s = withNormals(p, f);
  for (let j = 0; j < profile.length; j++) {
    const a = j * w, b = a + sides, n = unit(add(s.n[a], s.n[b]));
    s.n[a] = n; s.n[b] = n;
  }
  return s;
}
export const cone = (r, h, sides = 16) => lathe([[r, 0], [r * .5, h * .5], [.001, h]], sides);
export const drum = (r, h, sides = 20) => lathe([[0, 0], [r * .92, 0], [r, h * .08], [r, h * .92], [r * .92, h], [0, h]], sides);

// A soft line through the points, for stems, branches, handles and smiles
export function curve(points, steps) {
  const out = [], last = points.length - 1;
  for (let i = 0; i <= steps; i++) {
    const t = (i / steps) * last, k = Math.min(last - 1, Math.floor(t)), u = t - k;
    const [a, b, c, d] = [points[Math.max(0, k - 1)], points[k], points[k + 1], points[Math.min(last, k + 2)]];
    out.push([0, 1, 2].map((j) => .5 * (2 * b[j] + (c[j] - a[j]) * u + (2 * a[j] - 5 * b[j] + 4 * c[j] - d[j]) * u * u + (3 * b[j] - a[j] - 3 * c[j] + d[j]) * u * u * u)));
  }
  return out;
}
export function tube(points, radius, sides = 8, steps = points.length * 5) {
  const line = curve(points, steps), p = [], f = [], w = sides;
  let side = Math.abs(unit(sub(line[1], line[0]))[1]) > .9 ? [1, 0, 0] : [0, 1, 0];
  line.forEach((at, i) => {
    const along = unit(sub(line[Math.min(steps, i + 1)], line[Math.max(0, i - 1)]));
    const x = unit(cross(side, along)), y = cross(along, x);
    side = y;
    const r = typeof radius === "function" ? radius(i / steps) : radius;
    for (let k = 0; k < sides; k++) {
      const a = (k / sides) * TAU;
      p.push(add(at, add(scale(x, Math.cos(a) * r), scale(y, Math.sin(a) * r))));
    }
  });
  for (let i = 0; i < steps; i++) for (let k = 0; k < sides; k++) {
    const a = i * w + k, b = i * w + ((k + 1) % sides), c = a + w, d = b + w;
    f.push([a, b, c], [b, d, c]);
  }
  for (const [at, first, out] of [[line[0], 0, 1], [line[steps], steps * w, -1]]) {
    p.push(at);
    for (let k = 0; k < sides; k++) {
      const a = first + k, b = first + ((k + 1) % sides);
      f.push(out > 0 ? [p.length - 1, b, a] : [p.length - 1, a, b]);
    }
  }
  return withNormals(p, f);
}
// A box with soft edges
export function brick(x, y, z, soft = .18) {
  const s = ball(3), e = (v) => Math.sign(v) * Math.abs(v) ** soft;
  const p = s.p.map((v) => { const q = [e(v[0]), e(v[1]), e(v[2])]; return [q[0] * x / 2, q[1] * y / 2, q[2] * z / 2]; });
  return withNormals(p, s.f);
}
export function star(points, outer, inner, thick) {
  const p = [[0, 0, thick], [0, 0, -thick]], f = [];
  for (let i = 0; i < points * 2; i++) {
    const a = (i / (points * 2)) * TAU + Math.PI / 2, r = i % 2 ? inner : outer;
    p.push([Math.cos(a) * r, Math.sin(a) * r, 0]);
  }
  for (let i = 0; i < points * 2; i++) {
    const a = 2 + i, b = 2 + ((i + 1) % (points * 2));
    f.push([0, a, b], [1, b, a]);
  }
  return { p, n: null, f };
}
