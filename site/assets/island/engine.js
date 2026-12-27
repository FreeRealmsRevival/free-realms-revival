// Draws the island and answers the pointer. The page around it (home.js) owns every word and button.
import { M, Mesh, TAU, add, clamp, dot, hex, length, mix, scale, smooth, sub, unit } from "./shapes.js";
import { BLOCKS, HOST, LOST, POND, SMOKE, WATER, buildCloud, buildHat, buildIslet, buildKart, buildWater, buildWorld, ground } from "./models.js";
import { buildChatty, hatSeat, poseChatty } from "./chatty.js";
import { DARK_F, DARK_V, DOT_F, DOT_V, SOLID_F, SOLID_V, WATER_F, WATER_V } from "./shaders.js";

const FOV = .5, MAX_DOTS = 900, GLIDE = 1.9, TALL = 1.4; // seconds that a glide lasts, and how large Chatty stands

const DEEP = new Set(["kart_driver", "demo_derby_driver", "ninja"]), HELMETS = new Set([...DEEP, "warrior"]); // deep ones sit a little higher, clear of his eyes

// The colours of a day, hour by hour: light of sun or moon, light from the sky and from below, and the page's own sky.
const DAY = [
  [0, "#5d7fd0", .62, "#1c2f66", "#141c3a", ["#0a1440", "#1d3a86", "#3f62b0"]],
  [4.8, "#6d84d0", .55, "#26386f", "#1a2040", ["#101c50", "#33479a", "#7a78c4"]],
  [6.3, "#ff9a5c", 1.5, "#6a6fa8", "#4a3a48", ["#3f63b8", "#f08fa0", "#ffd49a"]],
  [8, "#ffd9a0", 2.5, "#7fb0e0", "#55603f", ["#2f92e6", "#8fd0fa", "#fff0c9"]],
  [12, "#fff2d2", 2.9, "#8cc4f0", "#5f7040", ["#1583e0", "#5cbcf5", "#c9eeff"]],
  [16, "#ffe3a6", 2.7, "#86b8e8", "#5f6640", ["#1f88de", "#74c4f2", "#e2f3f0"]],
  [18, "#ff9a4a", 2.0, "#7a76b4", "#5a4044", ["#3d5fbe", "#f59a7e", "#ffdc8f"]],
  [19.4, "#c96a86", .85, "#3e4688", "#2c2648", ["#1d2c78", "#7d559e", "#f0918c"]],
  [21, "#5d7fd0", .62, "#1f326c", "#151d3c", ["#0c184a", "#223f8e", "#4c68b4"]],
  [24, "#5d7fd0", .62, "#1c2f66", "#141c3a", ["#0a1440", "#1d3a86", "#3f62b0"]],
];
const blendHex = (a, b, t) => a.map((v, i) => mix(v, b[i], t));
export function lightAt(hour) {
  const k = DAY.findIndex((row, i) => i < DAY.length - 1 && hour < DAY[i + 1][0]);
  const [a, b] = [DAY[Math.max(0, k)], DAY[Math.max(0, k) + 1]], t = (hour - a[0]) / (b[0] - a[0]);
  const c = (i) => blendHex(hex(a[i]), hex(b[i]), t);
  const day = hour > 5.6 && hour < 19, u = day ? (hour - 5.6) / 13.4 : ((hour + 24 - 19) % 24) / 10.6;
  const turn = mix(-1.05, 1.2, u);
  return {
    sun: scale(c(1), mix(a[2], b[2], t) * .86), sky: scale(c(3), .88), earth: scale(c(4), .85),
    dir: unit([Math.sin(turn) * .95, .42 + Math.sin(u * Math.PI) * .75, .62]),
    night: 1 - smooth(5.4, 7.2, hour) * (1 - smooth(17.4, 19.4, hour)), day, u,
    page: a[5].map((v, i) => blendHex(hex(v), hex(b[5][i]), t).map((x) => Math.round(255 * x ** (1 / 2.2)))),
  };
}

function program(gl, v, f) {
  const p = gl.createProgram();
  for (const [type, text] of [[gl.VERTEX_SHADER, v], [gl.FRAGMENT_SHADER, f]]) {
    const s = gl.createShader(type);
    gl.shaderSource(s, text); gl.compileShader(s); gl.attachShader(p, s);
  }
  gl.linkProgram(p);
  if (!gl.getProgramParameter(p, gl.LINK_STATUS)) {
    throw new Error(gl.getAttachedShaders(p).map((s) => gl.getShaderInfoLog(s)).join(" ") || gl.getProgramInfoLog(p) || "graphics program");
  }
  const u = {};
  for (let i = 0; i < gl.getProgramParameter(p, gl.ACTIVE_UNIFORMS); i++) { const { name } = gl.getActiveUniform(p, i); u[name.replace("[0]", "")] = gl.getUniformLocation(p, name); }
  return { p, u };
}

// 24 bytes a corner: place as floats, the rest as small whole numbers
function upload(gl, mesh) {
  const n = mesh.count, bytes = new ArrayBuffer(n * 24), f = new Float32Array(bytes), i8 = new Int8Array(bytes), u8 = new Uint8Array(bytes), d = mesh.data;
  for (let i = 0; i < n; i++) {
    const s = i * 13, o = i * 24;
    f.set([d[s], d[s + 1], d[s + 2]], i * 6);
    for (let k = 0; k < 3; k++) { i8[o + 12 + k] = Math.round(d[s + 3 + k] * 127); u8[o + 16 + k] = Math.round(Math.sqrt(clamp(d[s + 6 + k])) * 255); }
    for (let k = 0; k < 4; k++) i8[o + 20 + k] = Math.round(clamp(d[s + 9 + k] / 2, -1, 1) * 127);
  }
  mesh.data = [];
  const vao = gl.createVertexArray();
  gl.bindVertexArray(vao);
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
  gl.bufferData(gl.ARRAY_BUFFER, bytes, gl.STATIC_DRAW);
  [[0, 3, gl.FLOAT, false, 0], [1, 3, gl.BYTE, true, 12], [2, 3, gl.UNSIGNED_BYTE, true, 16], [3, 4, gl.BYTE, true, 20]].forEach(([at, size, type, norm, from]) => {
    gl.enableVertexAttribArray(at); gl.vertexAttribPointer(at, size, type, norm, 24, from);
  });
  gl.bindVertexArray(null);
  return { vao, n };
}

const wait = () => new Promise((done) => setTimeout(done));

// canvas: where to draw. stage: what listens to the pointer. say: called with what happened.
export async function openIsland({ canvas, stage, calm = false, small = false, say = () => {} }) {
  const gl = canvas.getContext("webgl2", { alpha: true, antialias: true, premultipliedAlpha: true, powerPreference: "low-power" });
  if (!gl) throw new Error("no WebGL 2");
  const solid = program(gl, SOLID_V, SOLID_F), dark = program(gl, DARK_V, DARK_F), wet = program(gl, WATER_V, WATER_F), dots = program(gl, DOT_V, DOT_F);
  await wait();
  const { mesh, lamps } = buildWorld();
  await wait();
  const world = upload(gl, mesh);
  await wait();
  const parts = Object.fromEntries(Object.entries(buildChatty(small)).map(([k, m]) => [k, upload(gl, m)]));
  const hats = {}, kart = upload(gl, buildKart());
  const clouds = [0, 1, 2].map((i) => upload(gl, buildCloud(i))), islets = [0, 1].map((i) => upload(gl, buildIslet(i)));
  await wait();
  const lost = Object.entries(LOST).map(([id, thing]) => { const m = new Mesh(); thing.build(m); return { id, ...thing, mesh: upload(gl, m), found: 0 }; });
  const flat = (list) => {
    const vao = gl.createVertexArray();
    gl.bindVertexArray(vao); gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer()); gl.bufferData(gl.ARRAY_BUFFER, list, gl.STATIC_DRAW);
    gl.enableVertexAttribArray(0); gl.vertexAttribPointer(0, 3, gl.FLOAT, false, 20, 0);
    gl.enableVertexAttribArray(1); gl.vertexAttribPointer(1, 2, gl.FLOAT, false, 20, 12);
    return { vao, n: list.length / 5 };
  };
  const { pond, fall, foot } = buildWater(), water = [flat(pond), flat(fall)];

  // Shadows: the sun's own view of the island, kept as a picture of depths
  const SHADOW = small ? 1024 : 2048, depth = gl.createTexture(), shadow = gl.createFramebuffer();
  gl.bindTexture(gl.TEXTURE_2D, depth);
  gl.texStorage2D(gl.TEXTURE_2D, 1, gl.DEPTH_COMPONENT24, SHADOW, SHADOW);
  for (const [k, v] of [[gl.TEXTURE_MIN_FILTER, gl.LINEAR], [gl.TEXTURE_MAG_FILTER, gl.LINEAR], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE], [gl.TEXTURE_COMPARE_MODE, gl.COMPARE_REF_TO_TEXTURE]]) gl.texParameteri(gl.TEXTURE_2D, k, v);
  gl.bindFramebuffer(gl.FRAMEBUFFER, shadow);
  gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.TEXTURE_2D, depth, 0);
  gl.drawBuffers([gl.NONE]);
  gl.bindFramebuffer(gl.FRAMEBUFFER, null);

  const dotData = new Float32Array(MAX_DOTS * 10), dotBuffer = gl.createBuffer(), dotVao = gl.createVertexArray();
  gl.bindVertexArray(dotVao); gl.bindBuffer(gl.ARRAY_BUFFER, dotBuffer); gl.bufferData(gl.ARRAY_BUFFER, dotData.byteLength, gl.DYNAMIC_DRAW);
  [[0, 3, 0], [1, 4, 12], [2, 3, 28]].forEach(([at, size, from]) => { gl.enableVertexAttribArray(at); gl.vertexAttribPointer(at, size, gl.FLOAT, false, 40, from); });

  // ---- What is going on right now ----
  const now = {
    t: 0, hour: 12, hourTo: 12, turn: -.12, turnTo: -.12, tilt: .3, tiltTo: .3, near: 1, nearTo: 1,
    snow: 0, wet: 0, season: 0, leaf: hex("#ff9a2e"), weather: "clear", party: 0, hat: "", hatPop: 9,
    hop: 9, look: [0, 0], lookTo: [0, 0], blink: 2, rings: [0, 1, 2, 3].map(() => [0, 0, 9, 0]), ring: 0, rush: 0, lap: .2, kartWay: 1, turnKart: 0,
  };
  const falling = Array.from({ length: small ? 170 : 330 }, () => ({ x: Math.random(), y: Math.random(), z: Math.random(), s: Math.random(), a: Math.random() * TAU }));
  const sparks = [];
  const fireflies = Array.from({ length: 22 }, (_, i) => ({ a: i * 2.4, r: 1 + (i * .7) % 2.8, h: .3 + (i * .37) % 1.4, s: .4 + (i * .23) % .7 }));
  const puffs = [0, 1, 2, 3, 4, 5].map((i) => i / 6), mist = Array.from({ length: 12 }, (_, i) => i / 12);
  let view = M.one(), eye = [0, 0, 10], reachable = true, running = false, frame = 0, last = 0, quality = 1, slow = 0, dead = false;

  const spark = (at, how) => { if (sparks.length < 260) sparks.push({ at: [...at], go: [0, 0, 0], life: 1, age: 0, size: .16, kind: 4, colour: [1, .85, .3], fall: 1.2, a: Math.random() * TAU, ...how }); };
  function burst(at, amount, colours = [[1, .83, .25], [1, .5, .7], [.45, .85, 1], [1, 1, 1]], speed = 1) {
    for (let i = 0; i < (calm ? 0 : amount); i++) {
      const a = Math.random() * TAU, up = Math.random() * 1.6 + .5, s = (.4 + Math.random()) * speed;
      spark(at, { go: [Math.cos(a) * s, up * speed, Math.sin(a) * s], colour: colours[i % colours.length], life: .7 + Math.random() * .7, size: .1 + Math.random() * .16 });
    }
  }

  const kartAt = () => {
    const a = mix(1.62, 4.3, now.lap), x = Math.cos(a) * 3.5, z = Math.sin(a) * 3.45;
    return { at: [x, ground(x, z), z], face: -a - Math.PI / 2 };
  };
  const lostMatrix = (one) => {
    const [x, y, z] = one.at, up = one.found ? smooth(0, 1, now.t - one.found) : 0;
    const swing = one.swing ? Math.sin(now.t * 1.5) * .12 : 0, bob = one.float ? Math.sin(now.t * 1.7) * .014 : 0;
    const wobble = one.id === "jar" ? Math.sin(now.t * 21) * .045 * smooth(.75, 1, Math.sin(now.t * .9)) : 0;
    return M.all(M.move(x, y + bob + up * 1.1, z), M.ry(one.turn + up * 9 + (one.float ? Math.sin(now.t * .3) * .8 : 0)), M.rz(swing + wobble), M.size(1.25 * (1 - smooth(.6, 1, up))));
  };

  // ---- Pointer: a line from the eye through the picture ----
  function line(event) {
    const box = canvas.getBoundingClientRect(), x = ((event.clientX - box.left) / box.width) * 2 - 1, y = 1 - ((event.clientY - box.top) / box.height) * 2;
    const z = unit(sub(eye, focus())), right = unit([z[2], 0, -z[0]]), up = [z[1] * right[2] - z[2] * right[1], z[2] * right[0] - z[0] * right[2], z[0] * right[1] - z[1] * right[0]];
    const h = Math.tan(FOV / 2), w = h * box.width / box.height, shift = lensShift();
    return unit(add(add(scale(right, (x - shift[0]) * w), scale(up, (y - shift[1]) * h)), scale(z, -1)));
  }
  const hit = (way, at, r) => { const d = sub(at, eye), l = dot(d, way), gap = dot(d, d) - l * l; return l > 0 && gap < r * r ? l - Math.sqrt(r * r - gap) : Infinity; };
  function under(way) {
    let best = { id: "", l: Infinity };
    for (const [x, y, z, r] of BLOCKS) { const l = hit(way, [x, y, z], r * .85); if (l < best.l) best = { id: "", l }; }
    const offer = (id, at, r) => { const l = hit(way, at, r); if (l < best.l) best = { id, l, at }; };
    offer("chatty", add(HOST, [0, .45, 0]), .46); offer("chatty", add(HOST, [0, 1.12, 0]), .5);
    offer("kart", add(kartAt().at, [0, .35, 0]), .48);
    for (const one of lost) if (!one.found) offer(one.id, add(one.at, [0, one.id === "sock" || one.id === "umbrella" ? 0 : .12, 0]), one.r);
    if (best.l === Infinity && way[1] < 0) {
      const l = (WATER - eye[1]) / way[1], p = add(eye, scale(way, l));
      if (Math.hypot(p[0] - POND[0], p[2] - POND[1]) < 1) return { id: "pond", l, at: p };
    }
    return best;
  }
  const lensShift = () => [now.shiftX || 0, now.shiftY || 0];
  const focus = () => add([.1, .62, 0], scale(now.aim || [0, 0, 0], 1));

  let grab = null, hover = "";
  function moved(event) {
    if (dead) return;
    if (grab && event.pointerId === grab.id) {
      const x = event.clientX - grab.x, y = event.clientY - grab.y;
      if (Math.abs(x) + Math.abs(y) > 6) grab.dragged = true;
      now.turnTo = grab.turn - x * .008;
      if (event.pointerType === "mouse") now.tiltTo = clamp(grab.tilt + y * .004, .08, .85);
      wake();
      return;
    }
    const way = line(event), box = canvas.getBoundingClientRect();
    const head = toScreen(add(HOST, [0, 1.06, 0]));
    now.lookTo = [clamp((event.clientX - box.left - head[0]) / (box.width * .3), -1, 1), clamp((event.clientY - box.top - head[1]) / (box.height * .4), -1, 1)];
    const next = under(way).id;
    if (next !== hover) { hover = next; stage.style.cursor = hover && hover !== "pond" ? "pointer" : ""; say("over", hover); }
    if (!calm && event.pointerType === "mouse" && Math.random() < .35) {
      const p = add(eye, scale(way, length(eye) - 3.6));
      spark(p, { go: [(Math.random() - .5) * .3, .1, 0], life: .7, size: .05 + Math.random() * .07, fall: .6 });
    }
    wake();
  }
  function toScreen(p) {
    const box = canvas.getBoundingClientRect(), v = [0, 1, 3].map((r) => view[r] * p[0] + view[4 + r] * p[1] + view[8 + r] * p[2] + view[12 + r]);
    return [(v[0] / v[2] * .5 + .5) * box.width, (.5 - v[1] / v[2] * .5) * box.height];
  }
  function act(id, at) {
    if (id === "chatty") { if (now.hop > GLIDE) now.hop = 0; burst(add(HOST, [0, 1.2, 0]), 14); }
    if (id === "kart") { now.rush = 2.2; burst(add(kartAt().at, [0, .2, 0]), 8, [[.95, .95, .9]], .5); }
    if (id === "pond" && at) { now.rings[now.ring++ % 4] = [at[0], at[2], 0, 1]; }
    const one = lost.find((x) => x.id === id);
    if (one) {
      if (one.found) return;
      one.found = now.t || .001;
      burst(add(one.at, [0, .3, 0]), 30);
      if (one.float) now.rings[now.ring++ % 4] = [one.at[0], one.at[2], 0, 1];
    }
    say("touch", id);
    wake();
  }
  const press = (event) => { if (event.button || event.target.closest("a, button, input, select")) return; grab = { id: event.pointerId, x: event.clientX, y: event.clientY, turn: now.turnTo, tilt: now.tiltTo }; };
  const release = (event) => {
    if (!grab || event.pointerId !== grab.id) return;
    const tap = !grab.dragged && event.type === "pointerup";
    grab = null;
    if (tap) { const what = under(line(event)); if (what.id) act(what.id, what.at); }
  };
  stage.addEventListener("pointerdown", press);
  addEventListener("pointermove", moved, { passive: true });
  addEventListener("pointerup", release);
  addEventListener("pointercancel", release);

  // ---- One picture ----
  function measure() {
    const box = canvas.getBoundingClientRect(), want = Math.min(devicePixelRatio || 1, 2) * quality;
    const fit = Math.min(want, Math.sqrt((small ? 1.6e6 : 4.6e6) / Math.max(1, box.width * box.height)));
    const w = Math.max(1, Math.round(box.width * fit)), h = Math.max(1, Math.round(box.height * fit));
    if (canvas.width !== w || canvas.height !== h) { canvas.width = w; canvas.height = h; }
  }

  function draw() {
    const light = lightAt(now.hour), w = canvas.width, h = canvas.height, t = now.t;
    const grey = now.weather === "rain" ? .55 : now.weather === "snow" ? .82 : 1;
    const sun = scale(light.sun, grey), sky = scale(light.sky, mix(1.12, 1, grey));
    const party = now.party > 0;

    const aspect = w / h, back = 19.4 * now.near * Math.max(1, 1.12 / aspect), at = focus();
    const lazy = calm ? 0 : Math.sin(t * .16) * .07;
    eye = add(at, scale([Math.sin(now.turn + lazy) * Math.cos(now.tilt), Math.sin(now.tilt), Math.cos(now.turn + lazy) * Math.cos(now.tilt)], back));
    const lens = M.lens(FOV, aspect, 4, 40);
    lens[8] = -lensShift()[0]; lens[9] = -lensShift()[1];
    view = M.mul(lens, M.look(eye, at));

    // Who stands where
    const list = [[world, M.one()]];
    // Poked, he leaps, opens his arms and glides down again
    const since = now.hop, up = since < GLIDE ? smooth(.12, .5, since) * (1 - smooth(.6, GLIDE, since) ** 1.15) : 0, air = smooth(.3, .55, since) * (1 - smooth(GLIDE - .35, GLIDE - .05, since));
    now.lift = up * .95;
    const crouch = since < .12 ? since / .12 : since > GLIDE && since < GLIDE + .3 ? Math.sin((since - GLIDE) / .3 * Math.PI) : 0;
    const squash = 1 - .12 * crouch + .07 * smooth(.12, .2, since) * (1 - smooth(.2, .5, since)) + (calm ? 0 : Math.sin(t * 2.1) * .008);
    const step = party ? Math.abs(Math.sin(t * 7)) * .1 : 0, rock = party ? Math.sin(t * 7) * .1 : Math.sin(since * 4.2) * .1 * air;
    const stand = M.all(M.move(HOST[0] + Math.sin(since * 3.3) * .16 * air, HOST[1] + now.lift + step, HOST[2]), M.size(TALL), M.ry(.12 + now.look[0] * .3 + Math.sin(since * 3.3) * .35 * air), M.rz(rock), M.size(1 / Math.sqrt(squash), squash, 1 / Math.sqrt(squash)));
    const arms = [-1, 1].map((s) => {
      const rest = party ? .55 + Math.sin(t * 14 + s) * .45 : now.wave > 0 && s > 0 ? mix(-.75, 1.05 + Math.sin(t * 12) * .35, smooth(0, .3, now.wave) * smooth(1.8, 1.5, now.wave)) : -.75 + (calm ? 0 : Math.sin(t * 2.1) * .03);
      return mix(rest, .16 + Math.sin(since * 9) * .06, air);
    });
    const shut = now.blink < .16 ? Math.sin(now.blink / .16 * Math.PI) : 0;
    const host = poseChatty(parts, stand, { t, look: now.look, shut, arms, air, hat: hats[now.hat] && (HELMETS.has(now.hat) ? "helmet" : true), calm });
    list.push(...host);
    const pop = 1 + (now.hatPop < .5 ? Math.sin(now.hatPop / .5 * Math.PI) * .22 : 0);
    if (hats[now.hat]) list.push([hats[now.hat], hatSeat(host.head, (DEEP.has(now.hat) ? .03 : 0) + (now.hatPop < .3 ? (.3 - now.hatPop) * 1.3 : 0), pop)]);
    const s = kartAt(), shake = now.rush > 0 ? Math.sin(t * 40) * .012 : 0;
    list.push([kart, M.all(M.move(...s.at), M.ry(s.face + now.turnKart * Math.PI), M.rx(shake * 2), M.size(1, 1 + shake, 1))]);
    for (const one of lost) if (!one.found || t - one.found < 1) list.push([one.mesh, lostMatrix(one), one.id === now.hint ? .5 + .5 * Math.sin(t * 6) : hover === one.id ? .35 : 0]);
    const drift = calm ? 0 : t;
    if (!now.hint) islets.forEach((m, i) => list.push([m, M.all(M.move(i ? 5.0 : -5.25, (i ? .95 : -.55) + Math.sin(drift * .6 + i * 2) * .1, i ? -1.6 : .5), M.ry(i + drift * .05), M.size(i ? .95 : .82))]));
    const cloudsAt = [[-4.9, 2.6, -3.2, 1.0, 0], [5.4, 3.3, -3.4, .95, 1], [4.6, -2.2, 1.4, .85, 2], [-4.3, -2.7, 1.9, .8, 1], [-.6, -3.9, -1.6, 1.1, 2]];
    cloudsAt.forEach(([x, y, z, size, m]) => list.push([clouds[m], M.all(M.move(x + Math.sin(drift * .07 + x) * .5, y + Math.sin(drift * .2 + z) * .08, z), M.size(size)), 0, true]));

    const cast = M.mul(M.box(6.2, 1, 26), M.look(add([0, .4, 0], scale(light.dir, 13)), [0, .4, 0]));
    gl.enable(gl.DEPTH_TEST); gl.disable(gl.BLEND); gl.depthMask(true);
    gl.bindFramebuffer(gl.FRAMEBUFFER, shadow); gl.viewport(0, 0, SHADOW, SHADOW); gl.clear(gl.DEPTH_BUFFER_BIT);
    gl.useProgram(dark.p);
    gl.uniformMatrix4fv(dark.u.uSun, false, cast); gl.uniform1f(dark.u.uTime, t); gl.uniform1f(dark.u.uWind, calm ? 0 : 1);
    for (const [m, matrix, , cloud] of list) if (!cloud) { gl.uniformMatrix4fv(dark.u.uModel, false, matrix); gl.bindVertexArray(m.vao); gl.drawArrays(gl.TRIANGLES, 0, m.n); }

    gl.bindFramebuffer(gl.FRAMEBUFFER, null); gl.viewport(0, 0, w, h); gl.clearColor(0, 0, 0, 0); gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    gl.useProgram(solid.p);
    const u = solid.u;
    gl.uniformMatrix4fv(u.uView, false, view); gl.uniformMatrix4fv(u.uSun, false, cast);
    gl.uniform3fv(u.uEye, eye); gl.uniform3fv(u.uSunDir, light.dir); gl.uniform3fv(u.uSunLight, sun); gl.uniform3fv(u.uSky, sky); gl.uniform3fv(u.uEarth, light.earth); gl.uniform3fv(u.uLeaf, now.leaf);
    gl.uniform4fv(u.uLamps, lamps.slice(0, 4).flatMap((p, i) => [...p, i === 3 ? .8 : 1]));
    gl.uniform1f(u.uNight, light.night); gl.uniform1f(u.uSnow, now.snow); gl.uniform1f(u.uWet, now.wet); gl.uniform1f(u.uSeason, now.season); gl.uniform1f(u.uTime, t); gl.uniform1f(u.uWind, calm ? 0 : 1);
    gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, depth); gl.uniform1i(u.uShadow, 0);
    for (const [m, matrix, hot = 0] of list) { gl.uniformMatrix4fv(u.uModel, false, matrix); gl.uniform1f(u.uHot, hot); gl.bindVertexArray(m.vao); gl.drawArrays(gl.TRIANGLES, 0, m.n); }

    gl.enable(gl.BLEND); gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA); gl.depthMask(false);
    gl.useProgram(wet.p);
    gl.uniformMatrix4fv(wet.u.uView, false, view); gl.uniform3fv(wet.u.uEye, eye); gl.uniform3fv(wet.u.uSunDir, light.dir); gl.uniform3fv(wet.u.uSunLight, sun); gl.uniform3fv(wet.u.uSky, sky);
    gl.uniform1f(wet.u.uTime, t); gl.uniform1f(wet.u.uIce, now.snow); gl.uniform4fv(wet.u.uRings, now.rings.flat().map((v, i) => (i % 4 === 3 ? v * Math.max(0, 1 - now.rings[i >> 2][2] / 2.4) : v)));
    water.forEach((m, i) => { gl.uniform1f(wet.u.uFall, i); gl.bindVertexArray(m.vao); gl.drawArrays(gl.TRIANGLES, 0, m.n); });

    // The small things that fly
    let n = 0;
    const put = (p, c, a, size, kind, turn = 0) => { if (n < MAX_DOTS && a > .003) dotData.set([p[0], p[1], p[2], c[0], c[1], c[2], a, size, kind, turn], n++ * 10); };
    const bright = mix(1, .42, light.night), white = [bright, bright, Math.min(1, bright * 1.05)], flake = light.page[0].map(() => mix(1, .86, light.night));
    if (light.night > .05) {
      lamps.forEach((p, i) => put(p, [1, .72, .32], .55 * light.night, i === 3 ? 2.2 : 1.5, 0));
      if (!now.snow && now.weather !== "rain") for (const f of fireflies) {
        const x = Math.cos(f.a + t * .12 * f.s) * f.r + Math.sin(t * f.s) * .3, z = Math.sin(f.a + t * .12 * f.s) * f.r + Math.cos(t * f.s * 1.3) * .3;
        put([x, ground(x, z) + f.h + Math.sin(t * f.s * 1.7) * .15, z], [.85, 1, .4], light.night * (.25 + .75 * Math.max(0, Math.sin(t * 1.3 * f.s + f.a * 3))), .2, 0);
      }
    }
    for (const u1 of mist) { const q = (u1 + t * .16) % 1, a = u1 * 40; put([foot[0] + Math.cos(a) * q * .5, foot[1] + .5 + q * .35, foot[2] + Math.sin(a) * q * .5], white, .2 * Math.sin(q * Math.PI) * mix(1, .4, light.night), 1.1 + q * .9, 5); }
    for (const u1 of puffs) { const q = (u1 + t * .13) % 1; put(add(SMOKE, [q * .35 + Math.sin(q * 5 + t) * .06, q * 1.15, 0]), white, .5 * Math.sin(Math.min(1, q * 1.3) * Math.PI), .2 + q * .62, 5); }
    const jar = lost.find((x) => x.id === "jar");
    if (!jar.found) put(add(jar.at, [0, .15, 0]), [1, .5, .85], .22 + .18 * Math.sin(t * 3), .8, 0);
    if (now.weather !== "clear") {
      const rain = now.weather === "rain", snowing = now.weather === "snow";
      const speed = rain ? 1.6 : snowing ? .13 : .1;
      for (const f of falling) {
        if (!rain && !snowing && f.s < .45) continue;
        const y = 1 - ((f.y + t * speed * (.7 + f.s * .6)) % 1), side = rain ? 0 : Math.sin(t * (.6 + f.s) + f.a) * .35;
        const p = [(f.x - .5) * 10.5 + side, y * 9 - 3.2, (f.z - .5) * 9 + side * .5];
        const floor = Math.hypot(p[0], p[2]) < 3.8 && p[1] < ground(p[0], p[2]);
        if (floor) continue;
        const edge = smooth(0, .12, y) * smooth(1, .85, y);
        if (rain) put(p, [.75 * bright, .87 * bright, 1 * bright], .55 * edge, .55, 3);
        else if (snowing) put(p, flake, .92 * edge, .06 + f.s * .075, 1);
        else put(p, now.weather === "petals" ? [1 * bright, .72 * bright, .84 * bright] : [[1, .55, .12], [.93, .32, .12], [1, .8, .25]][Math.floor(f.a * 3) % 3].map((v) => v * bright), edge, .13 + f.s * .08, 2, t * (1 + f.s * 2) + f.a);
      }
    }
    for (const p of sparks) { const q = p.age / p.life; put(p.at, p.colour, 1 - q * q, p.size * (1 - q * .4), p.kind, p.a + p.age * 3); }
    gl.bindVertexArray(dotVao); gl.bindBuffer(gl.ARRAY_BUFFER, dotBuffer); gl.bufferSubData(gl.ARRAY_BUFFER, 0, dotData.subarray(0, n * 10));
    gl.useProgram(dots.p); gl.uniformMatrix4fv(dots.u.uView, false, view); gl.uniform1f(dots.u.uHigh, h / Math.tan(FOV / 2) * .5);
    gl.drawArrays(gl.POINTS, 0, n);
    gl.depthMask(true); gl.bindVertexArray(null);
  }

  function step(dt) {
    const near = (a, b, speed) => (calm ? b : mix(a, b, 1 - Math.exp(-dt * speed)));
    now.t += dt;
    let gap = now.hourTo - now.hour; if (gap > 12) gap -= 24; if (gap < -12) gap += 24;
    now.hour = (now.hour + (calm ? gap : gap * (1 - Math.exp(-dt * 3.2))) + 24) % 24;
    now.turn = near(now.turn, now.turnTo, 7); now.tilt = near(now.tilt, now.tiltTo, 7); now.near = near(now.near, now.nearTo, 3.5);
    now.look = now.look.map((v, i) => near(v, now.lookTo[i], 8));
    now.aim = (now.aim || [0, 0, 0]).map((v, i) => near(v, (now.aimTo || [0, 0, 0])[i], 3.5));
    now.snow = near(now.snow, now.weather === "snow" ? 1 : 0, .9); now.wet = near(now.wet, now.weather === "rain" ? 1 : 0, 1.4); now.season = near(now.season, now.weather === "leaves" ? 1 : 0, 1.1);
    now.hop += dt; now.hatPop += dt; now.blink -= dt; if (now.blink < 0) now.blink = 2 + Math.random() * 4;
    now.wave = Math.max(0, (now.wave || 0) - dt); now.party = Math.max(0, now.party - dt); now.rush = Math.max(0, now.rush - dt);
    for (const r of now.rings) r[2] += dt;
    if (!calm) {
      if (now.rush > 0) now.lap += now.kartWay * dt * .27;
      if (now.lap > 1 || now.lap < 0) { now.lap = clamp(now.lap); now.kartWay *= -1; }
      now.turnKart = near(now.turnKart, now.kartWay > 0 ? 0 : 1, 5);
      if (now.rush > 0 && Math.random() < .5) spark(add(kartAt().at, [0, .08, 0]), { kind: 5, colour: [.55, .8, 1], size: .24, life: .5, fall: -.4 });
      if (now.party > 0 && Math.random() < .09) burst([(Math.random() - .5) * 7, 3 + Math.random() * 2.4, (Math.random() - .5) * 3], 26, [[Math.random(), .6, 1], [1, .85, .3], [1, .45, .65]], 1.3);
    }
    for (let i = sparks.length - 1; i >= 0; i--) {
      const p = sparks[i]; p.age += dt; p.go[1] -= p.fall * dt * 1.6; p.at = add(p.at, scale(p.go, dt));
      if (p.age > p.life) sparks.splice(i, 1);
    }
  }

  function tick(stamp) {
    frame = 0;
    if (!running || dead) return;
    const gap = Math.min(.1, (stamp - last) / 1000 || .016); last = stamp;
    // A slow computer gets a smaller picture, not a slower island.
    slow = mix(slow, gap, .05);
    if (now.t > 2 && slow > .03 && quality > .5) { quality *= .82; slow = .016; }
    measure(); step(gap); draw(); say("frame");
    frame = requestAnimationFrame(tick);
  }
  // With less motion the island stands still and is drawn anew only when something changed.
  let still = 0;
  function wake() {
    if (dead) return;
    if (calm) { if (!still && reachable) still = requestAnimationFrame(() => { still = 0; measure(); step(.001); now.hop = 9; now.hatPop = 9; for (const one of lost) if (one.found) one.found = -9; draw(); say("frame"); }); return; }
    if (running && !frame) { last = performance.now(); frame = requestAnimationFrame(tick); }
  }
  canvas.addEventListener("webglcontextlost", (event) => { event.preventDefault(); dead = true; cancelAnimationFrame(frame); say("lost"); });

  return {
    light: () => lightAt(now.hour), hour: () => now.hour,
    run(on) { reachable = on; running = on && !calm; if (!running) { cancelAnimationFrame(frame); frame = 0; } wake(); },
    setHour(hour, at = false) { now.hourTo = hour; if (at) now.hour = hour; wake(); },
    setWeather(kind, at = false) { now.weather = kind; if (at) { now.snow = +(kind === "snow"); now.wet = +(kind === "rain"); now.season = +(kind === "leaves"); } wake(); },
    setHat(job) { if (!hats[job]) hats[job] = upload(gl, buildHat(job)); now.hat = job; now.hatPop = 0; burst(add(HOST, [0, 1.45, 0]), 10); wake(); },
    setShift(x, y) { now.shiftX = x; now.shiftY = y; wake(); },
    turnBy(x, y = 0) { now.turnTo += x; now.tiltTo = clamp(now.tiltTo + y, .08, .85); wake(); },
    wave() { now.wave = 1.8; wake(); },
    hint(id) {
      const one = lost.find((x) => x.id === id);
      now.hint = one && !one.found ? id : ""; now.aimTo = now.hint ? scale(sub(one.at, [.1, .62, 0]), .62) : [0, 0, 0]; now.nearTo = !now.hint ? 1 : one.at[1] < -.5 ? .42 : .6;
      if (now.hint) { const a = Math.atan2(one.at[0], one.at[2]); now.turnTo = clamp(a * (Math.abs(a) > 1.6 ? .75 : .45), -2.2, 2.2); now.tiltTo = one.at[1] < -.5 ? -.12 : .34; }
      else if (now.tiltTo < .08) now.tiltTo = .3;
      wake();
    },
    act, party(seconds = 9) { now.party = seconds; now.hop = 0; wake(); },
    where: (id) => toScreen(id === "chatty" ? add(HOST, [0, 1.8 + (now.lift || 0), 0]) : (lost.find((x) => x.id === id) || { at: HOST }).at),
  };
}
