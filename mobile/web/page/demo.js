// The page's half of the demo: loading, input, sound, and what is written over the picture.
// The world and the drawing are in WebAssembly (see SOURCE.md here, and mobile/web in the repository). Use: mount(element, { more: "address of the full game" }).

const FILES = new URL("./files/", import.meta.url);
/** What the two downloads weigh, for the bar. build.py fills this in. */
const WEIGHT = 1;

const LOADING = `<svg viewBox="0 0 160 90" preserveAspectRatio="xMidYMid slice" aria-hidden="true">
<defs><linearGradient id="fr-sky" x2="0" y2="1"><stop stop-color="#2a7fd0"/><stop offset=".62" stop-color="#9fdcf5"/><stop offset=".8" stop-color="#fdf3cf"/></linearGradient></defs>
<path fill="url(#fr-sky)" d="M0 0h160v62H0z"/><path fill="#2f93b8" d="M0 58h160v32H0z"/>
<g fill="#fff" opacity=".85"><circle cx="24" cy="24" r="6"/><circle cx="32" cy="21" r="8"/><circle cx="41" cy="25" r="6"/><path d="M19 24h27v6H19z"/><circle cx="142" cy="16" r="5"/><circle cx="149" cy="14" r="7"/></g>
<path fill="#6d9fb6" d="M88 60c4-12 12-18 20-18s17 6 22 18z"/><path fill="#4aa83a" d="M20 72c18-14 40-6 58-14 14-7 24-12 40-9 18 3 22 12 42 15v26H0V84c6-5 12-8 20-12z"/><path fill="#66c447" d="M0 90c20-16 50-14 74-18 30-5 52-4 86 6v12z"/>
<path fill="#d9c79c" d="M96 90c-6-9 4-12 8-18 3-5 2-9 4-13l5 0c2 6-2 9-3 14-2 7 0 10 6 17z"/>
<path fill="#8a5735" d="M104 52c-2-10 0-22 7-27 6 6 7 18 4 28-3 2-8 2-11-1z"/><path fill="none" stroke="#7ff1ff" stroke-width="1.1" stroke-linecap="round" d="M111 29c-4 6-4 12 0 15 4-1 4-6 0-7M106.500 46c1-4 2-5 4.500-2"/>
<path fill="#e6cf94" d="M43 73c-3-8 1-14 13-14s16 6 13 14z"/><path fill="#1f7f8d" d="M52.500 73v-6a3.500 3.500 0 0 1 7 0v6z"/><circle cx="47.500" cy="67" r="1.800" fill="#ffd36a"/><circle cx="64.500" cy="67" r="1.800" fill="#ffd36a"/>
<path fill="#58b336" d="M56 55c-9 0-17 5-19 11 4-1 6-2 8-1 2-2 4-2 6-1 2-2 8-2 10 0 2-1 4-1 6 1 2-1 4 0 8 1-2-6-10-11-19-11z"/><path fill="none" stroke="#7a4a2c" stroke-width="1.200" d="M52.500 55a3.500 3.500 0 1 1 7 0"/></svg>`;
const ABOUT = `A small demo with our own art, running the revival's own code for drawing, quests, abilities and rewards. The full game is bigger and uses the original world.<br>
No account, nothing to install, nothing is saved. An unofficial, free fan project. <a href="SOURCE.md">Source</a> and <a href="THIRD-PARTY.txt">licences</a>.`;
const ICONS = [
  '<path d="M20 4L11 13M11 13l-3-2-5 6 4 4 6-5-2-3M5.500 15.500l3 3"/>',
  '<path d="M12 12a2.500 2.500 0 1 1 2.500 2.500A5 5 0 1 1 19.500 9.500M12 12a5 5 0 1 1-5-5M4 18c4 4 12 4 16-1"/>',
  '<path d="M3 9h10a3 3 0 1 0-3-3M3 13h15a3 3 0 1 1-3 3M3 17h7a2 2 0 1 1-2 2"/>',
];
const SKILLS = ["Sweep", "Spring Clean: a big sweep, needs energy", "Deep Breath: heals you, needs energy"];
const RESTS = [0.65, 4, 9], COSTS = [0, 35, 40];

const make = (tag, name, html = "") => Object.assign(document.createElement(tag), { className: name, innerHTML: html });

/** A download with its progress, unpacked: static hosts do not all pack what they send. */
async function fetched(name, progress) {
  const answer = await fetch(new URL(name, FILES));
  if (!answer.ok) throw new Error(`${name}: ${answer.status}`);
  const reader = answer.body.getReader(), parts = [];
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    parts.push(value);
    progress(value.length);
  }
  const blob = new Blob(parts);
  const head = new Uint8Array(await blob.slice(0, 2).arrayBuffer());
  if (head[0] !== 0x1f || head[1] !== 0x8b) return new Uint8Array(await blob.arrayBuffer());
  return new Uint8Array(await new Response(blob.stream().pipeThrough(new DecompressionStream("gzip"))).arrayBuffer());
}

/** The sounds in the pack: name, then bytes, each behind its length. */
function* sounds(pack) {
  const view = new DataView(pack.buffer, pack.byteOffset, pack.byteLength);
  const part = (at) => pack.subarray(at + 4, at + 4 + view.getUint32(at, true));
  for (let at = 0; at < pack.length;) {
    const name = part(at), bytes = part(at + 4 + name.length);
    at += 8 + name.length + bytes.length;
    const text = new TextDecoder().decode(name);
    if (text.endsWith(".wav")) yield [text.slice(0, -4).replace("plus_creatures_attic_", ""), bytes];
  }
}

class Noise {
  constructor() {
    this.clips = new Map();
    this.on = true;
  }
  /** Only after a click: browsers allow no sound before. */
  start(pack) {
    const Context = window.AudioContext || window.webkitAudioContext;
    if (this.context || !Context) return;
    const context = (this.context = new Context());
    this.out = new GainNode(context, { gain: this.on ? 0.8 : 0 });
    this.out.connect(context.destination);
    for (const [name, bytes] of sounds(pack)) {
      context.decodeAudioData(bytes.slice().buffer).then((clip) => this.clips.set(name, clip), () => {});
    }
    this.sea();
    this.next = context.currentTime + 1.5;
    this.note = 0;
  }
  sea() {
    const { context } = this, seconds = 4;
    const noise = new AudioBuffer({ length: context.sampleRate * seconds, sampleRate: context.sampleRate });
    const data = noise.getChannelData(0);
    for (let i = 0; i < data.length; i++) data[i] = Math.random() * 2 - 1;
    const source = new AudioBufferSourceNode(context, { buffer: noise, loop: true });
    const low = new BiquadFilterNode(context, { type: "lowpass", frequency: 420 });
    const swell = new GainNode(context, { gain: 0.045 });
    const wave = new OscillatorNode(context, { frequency: 0.11 }), much = new GainNode(context, { gain: 0.03 });
    wave.connect(much).connect(swell.gain);
    source.connect(low).connect(swell).connect(this.out);
    source.start();
    wave.start();
  }
  /** A slow tune for a small island, a little ahead of the clock. */
  tune() {
    const TUNE = "67 . 74 . 71 . 69 . 64 . 71 . 67 . 62 . 60 . 67 . 76 . 74 . 62 . 69 . 66 . 69 . 67 . 74 . 79 . 71 . 64 . 71 . 76 . 74 . 60 64 67 . 72 . . . 62 . 69 . 74 . . .".split(" ");
    const BASS = [43, 40, 36, 38, 43, 40, 36, 38], BEAT = 0.27;
    if (!this.context || this.context.state !== "running") return;
    // After a pause it goes on from now.
    if (this.next < this.context.currentTime) this.next = this.context.currentTime + 0.05;
    while (this.next < this.context.currentTime + 0.4) {
      const at = this.note++ % (TUNE.length * 2);
      // The second time round it rests.
      if (at < TUNE.length) {
        if (TUNE[at] !== ".") this.bell(+TUNE[at], 1.5, 0.05);
        if (at % 8 === 0) this.bell(BASS[at / 8] + 12, 2.6, 0.06);
      }
      this.next += BEAT;
    }
  }
  bell(key, long, loud) {
    const { context, next } = this, pitch = 440 * 2 ** ((key - 69) / 12);
    for (const [times, share] of [[1, 1], [2.01, 0.3], [3.9, 0.1]]) {
      const tone = new OscillatorNode(context, { frequency: pitch * times });
      const fade = new GainNode(context, { gain: 0 });
      fade.gain.setValueAtTime(loud * share, next);
      fade.gain.exponentialRampToValueAtTime(0.0001, next + long);
      tone.connect(fade).connect(this.out);
      tone.start(next);
      tone.stop(next + long);
    }
  }
  play(name, volume = 1, pan = 0) {
    const clip = this.clips.get(name);
    if (!clip || this.context.state !== "running") return;
    const source = new AudioBufferSourceNode(this.context, { buffer: clip, playbackRate: 0.94 + Math.random() * 0.12 });
    const loud = new GainNode(this.context, { gain: volume });
    source.connect(loud);
    (this.context.createStereoPanner ? loud.connect(new StereoPannerNode(this.context, { pan })) : loud).connect(this.out);
    source.start();
  }
  mute() {
    this.on = !this.on;
    if (this.out) this.out.gain.value = this.on ? 0.8 : 0;
    return this.on;
  }
}

export async function mount(place, { more = "../download.html" } = {}) {
  const root = make("div", "fr-demo");
  root.setAttribute("role", "application");
  root.setAttribute("aria-label", "Lights Out, a small game");
  place.replaceChildren(root);
  let canvas = root.appendChild(make("canvas", ""));
  const load = root.appendChild(make("div", "fr-load", `${LOADING}<h1>Lights Out</h1><p>The warpstone on Snooze Isle has gone dark. Somebody should do something about the dust.</p><div><progress max="1" value="0" aria-label="Loading"></progress></div>`));
  const foot = load.lastElementChild;
  const small = foot.appendChild(make("small", ""));
  const failed = (why, error) => {
    console.error(error);
    root.dataset.failed = "yes";
    load.hidden = false;
    foot.innerHTML = `<p>${why}</p><div class="fr-row"><button type="button">Try again</button> <a class="fr-link" target="_top">Get the full game</a></div>`;
    foot.querySelector("a").href = more;
    foot.querySelector("button").onclick = () => location.reload();
  };

  if (typeof WebAssembly !== "object" || typeof DecompressionStream !== "function" || !(navigator.gpu || window.WebGL2RenderingContext)) {
    return failed("This browser is too old for the demo. It runs in a current Chrome, Edge, Firefox or Safari (16.4 or later).", "missing: WebAssembly, DecompressionStream or WebGL 2");
  }
  let pack, code;
  try {
    let got = 0;
    const bar = foot.querySelector("progress");
    const progress = (bytes) => { got += bytes; bar.value = Math.min(got / WEIGHT, 1); small.textContent = `${(got / 1e6).toFixed(1)} MB`; };
    [code, pack] = await Promise.all([fetched("demo.wasm.gz", progress), fetched("demo.pack.gz", progress)]);
  } catch (error) {
    return failed("The demo could not be loaded. Is the connection still there?", error);
  }
  small.textContent = "Raising the island…";
  await new Promise((go) => setTimeout(go, 30));
  const sharp = () => Math.min(window.devicePixelRatio || 1, matchMedia("(pointer: coarse)").matches ? 1.5 : 2);
  const size = () => [root.clientWidth, root.clientHeight].map((side) => Math.max(1, Math.round(side * sharp())));
  const query = new URLSearchParams(location.search);
  /** Start, or fail: a program that breaks while it waits for the graphics never answers, but the window hears of it. */
  const begin = async (webgl) => {
    // A program that broke is of no more use, so the second try has one of its own.
    const wasm = await import(new URL(webgl ? "demo_wasm.js?webgl" : "demo_wasm.js", FILES));
    await wasm.default({ module_or_path: code });
    [canvas.width, canvas.height] = size();
    let broke, late;
    const trouble = new Promise((_, no) => {
      broke = (e) => { if ((e.error ?? e.reason) instanceof WebAssembly.RuntimeError) no(e.error ?? e.reason); };
      late = setTimeout(() => no(new Error("the graphics did not answer")), 30000);
    });
    addEventListener("error", broke);
    addEventListener("unhandledrejection", broke);
    try {
      return await Promise.race([wasm.Demo.start(canvas, pack, webgl), trouble]);
    } finally {
      clearTimeout(late);
      removeEventListener("error", broke);
      removeEventListener("unhandledrejection", broke);
    }
  };
  let demo;
  for (const webgl of query.has("webgl") || !navigator.gpu ? [true] : [false, true]) {
    try {
      demo = await begin(webgl);
      break;
    } catch (error) {
      if (webgl) return failed("The demo needs WebGPU or WebGL 2, and here neither works. Often it helps to turn on hardware acceleration, or to use another browser.", error);
      console.warn("WebGPU did not work, now WebGL 2:", error);
      // A canvas keeps the first kind of drawing it was asked for.
      const fresh = make("canvas", "");
      canvas.replaceWith(fresh);
      canvas = fresh;
    }
  }
  code = null;
  canvas.tabIndex = 0;
  play(root, canvas, demo, pack, { load, foot, failed, more, size, query });
}

function play(root, canvas, demo, pack, { load, foot, failed, more, size, query }) {
  const noise = new Noise();
  const hud = make("div", "fr-hud");
  const over = make("div", "fr-over");
  const add = (tag, name, html) => hud.appendChild(make(tag, name, html));
  const button = (parent, name, html, label, act) => {
    const b = parent.appendChild(make("button", name, html));
    b.type = "button";
    b.setAttribute("aria-label", label);
    b.title = label;
    // At once, and without taking the keyboard from the game.
    b.addEventListener("pointerdown", (e) => { e.preventDefault(); e.stopPropagation(); act(); });
    b.addEventListener("click", (e) => { if (e.detail === 0) act(); });
    return b;
  };
  const bars = add("div", "fr-bars", '<div class="fr-job" title="Adventurer"><svg viewBox="0 0 24 24"><path fill="#8a5735" d="M1.500 14.500C5 18 19 18 22.500 14.500c-1.500-.6-3-.4-5 .2L16 7.500c-.4-1.600-2.400-1-4-1s-3.600-.6-4 1L6.500 14.700c-2-.6-3.500-.8-5-.2z"/><path fill="#ffce4a" d="M7 12.300c3 1.300 7 1.300 10 0l.5 2.400c-3.500 1.300-7.500 1.300-11 0z"/><path fill="#46a7e8" d="M16.500 11c-.5-4 1-7 4.500-9 .5 4-1 7.500-4.500 9z"/></svg><b>1</b></div><div class="fr-bar"><i></i><b></b></div><div class="fr-bar fr-energy"><i></i></div>');
  const [health, energy] = bars.querySelectorAll("i"), healthText = bars.querySelector(".fr-bar b");
  const tracker = add("div", "fr-tracker fr-box");
  const boss = add("div", "fr-boss", '<span></span><div class="fr-bar"><i></i></div>');
  const corner = add("div", "fr-corner");
  const mute = button(corner, "", "♪", "Sound on or off (M)", () => { mute.style.opacity = noise.mute() ? 1 : 0.45; });
  const hint = add("div", "fr-hint");
  const skills = add("div", "fr-skills");
  const use = (slot) => { if (!talk && !ended) demo.act("use", slot); };
  const slots = ICONS.map((icon, i) => button(skills, "fr-skill", `<svg viewBox="0 0 24 24">${icon}</svg><kbd>${i + 1}</kbd>`, SKILLS[i], () => use(i)));
  button(skills, "fr-skill fr-jump", '<svg viewBox="0 0 24 24"><path d="M12 20V5M6 11l6-6 6 6"/></svg>', "Jump", () => { jump = true; });
  const ask = button(hud, "fr-ask", "Talk", "Talk (E)", () => demo.act("talk", 0));
  const stick = add("div", "fr-stick", "<i></i>");
  const words = add("div", "fr-talk fr-box", '<h2></h2><p aria-live="polite"></p><div></div>');
  const next = button(words.lastElementChild, "", "", "Next", () => turnPage());
  next.removeAttribute("aria-label");
  next.removeAttribute("title");
  const down = make("div", "fr-down", "<div>Out of breath.<br>Chatty is coming, and has a lot to say about it.</div>");
  for (const one of [tracker, boss, ask, stick, words, down]) one.hidden = true;

  // --- input
  const keys = new Set();
  let jump = false, turn = [0, 0], zoom = 1, moved = false, talk = null, page = 0, ended = false, begun = false;
  const fingers = new Map();
  let walking = null;
  const touch = (yes) => root.classList.toggle("fr-touch", yes);
  touch(matchMedia("(pointer: coarse)").matches);
  const KEYS = { KeyW: "up", ArrowUp: "up", KeyS: "down", ArrowDown: "down", KeyA: "left", ArrowLeft: "left", KeyD: "right", ArrowRight: "right" };
  const onKey = (e) => {
    if (!begun || e.ctrlKey || e.metaKey || e.altKey || !root.contains(document.activeElement) && document.activeElement !== document.body) return;
    const pressed = e.type === "keydown", way = KEYS[e.code];
    if (way) {
      pressed ? keys.add(way) : keys.delete(way);
    } else if (!pressed) {
      return;
    } else if (talk && (e.code === "Space" || e.code === "Enter" || e.code === "KeyE")) {
      if (!e.repeat) turnPage();
    } else if (e.target.closest?.("button, a") && (e.code === "Space" || e.code === "Enter")) {
      return;
    } else if (e.code === "Space") {
      jump ||= !e.repeat;
    } else if (e.code === "KeyE" || e.code === "KeyF") {
      if (!e.repeat && !ask.hidden) demo.act("talk", 0);
    } else if (/^Digit[123]$/.test(e.code)) {
      use(+e.code[5] - 1);
    } else if (e.code === "KeyM") {
      if (!e.repeat) mute.style.opacity = noise.mute() ? 1 : 0.45;
    } else {
      return;
    }
    e.preventDefault();
  };
  addEventListener("keydown", onKey);
  addEventListener("keyup", onKey);
  addEventListener("blur", () => keys.clear());
  canvas.addEventListener("contextmenu", (e) => e.preventDefault());
  canvas.addEventListener("pointerdown", (e) => {
    canvas.setPointerCapture(e.pointerId);
    canvas.focus({ preventScroll: true });
    const finger = { x: e.clientX, y: e.clientY, far: 0, touch: e.pointerType !== "mouse", button: e.button };
    fingers.set(e.pointerId, finger);
    if (finger.touch) touch(true);
    const box = root.getBoundingClientRect();
    if (finger.touch && !walking && e.clientX - box.left < box.width * 0.45) {
      walking = { id: e.pointerId, x: e.clientX, y: e.clientY, dx: 0, dy: 0 };
      stick.style.left = `${e.clientX - box.left}px`;
      stick.style.top = `${e.clientY - box.top}px`;
      stick.firstChild.style.transform = "";
      stick.hidden = false;
    }
  });
  canvas.addEventListener("pointermove", (e) => {
    const finger = fingers.get(e.pointerId);
    if (!finger) return;
    const dx = e.clientX - finger.x, dy = e.clientY - finger.y;
    [finger.x, finger.y] = [e.clientX, e.clientY];
    finger.far += Math.hypot(dx, dy);
    if (walking?.id === e.pointerId) {
      const x = e.clientX - walking.x, y = e.clientY - walking.y, far = Math.max(Math.hypot(x, y), 1), most = Math.min(far, 48);
      [walking.dx, walking.dy] = far < 6 ? [0, 0] : [(x / far) * (most / 48), (y / far) * (most / 48)];
      stick.firstChild.style.transform = `translate(${(x / far) * most}px, ${(y / far) * most}px)`;
      return;
    }
    const pull = finger.touch ? 0.0065 : 0.0045;
    turn[0] += dx * pull;
    turn[1] -= dy * pull;
  });
  const lift = (e) => {
    const finger = fingers.get(e.pointerId);
    fingers.delete(e.pointerId);
    if (walking?.id === e.pointerId) {
      walking = null;
      stick.hidden = true;
    } else if (finger && !finger.touch && finger.button === 0 && finger.far < 6 && e.type === "pointerup") {
      // A click that was no drag.
      talk ? turnPage() : use(0);
    }
  };
  canvas.addEventListener("pointerup", lift);
  canvas.addEventListener("pointercancel", lift);
  canvas.addEventListener("wheel", (e) => { e.preventDefault(); zoom *= Math.exp(Math.sign(e.deltaY) * 0.09); }, { passive: false });

  // --- what the world says
  let hinted = 0;
  const say = (text, seconds = 5) => {
    hint.textContent = text;
    hint.style.opacity = text ? 1 : 0;
    clearTimeout(hinted);
    if (seconds) hinted = setTimeout(() => { hint.style.opacity = 0; }, seconds * 1000);
  };
  const showPage = () => {
    words.querySelector("h2").textContent = talk.name;
    words.querySelector("p").textContent = talk.pages[page];
    next.textContent = page + 1 < talk.pages.length ? "Next" : talk.button;
    words.hidden = false;
    noise.play("page", 0.6);
  };
  const turnPage = () => {
    if (!talk) return;
    if (++page < talk.pages.length) return showPage();
    const { then } = talk;
    talk = null;
    words.hidden = true;
    if (then === "accept") {
      demo.act("accept", 0);
      noise.play("accept");
      say(root.classList.contains("fr-touch") ? "Big button: sweep. The others need energy." : "Click or 1: sweep. 2 and 3 need energy. Drag to look.", 9);
    } else if (then === "finish") {
      demo.act("finish", 0);
    } else if (then === "end") {
      finish(null);
    }
  };
  const TELL = {
    talk(told) { [talk, page] = [told, 0]; keys.clear(); showPage(); },
    tracker({ title, lines }) {
      tracker.hidden = !lines.length;
      tracker.replaceChildren(Object.assign(make("h2", ""), { textContent: title }), ...lines.map(([text, now, of]) => Object.assign(make("p", ""), { textContent: of > 1 ? `${text} ${now}/${of}` : text })));
    },
    notice({ text }) { say(text, 6); },
    reward(told) { setTimeout(() => finish(told), 6500); },
    down() { down.hidden = false; },
    up() { down.hidden = true; },
  };
  const finish = (paid) => {
    if (ended) return;
    ended = true;
    keys.clear();
    const card = root.appendChild(make("div", "fr-card", `<section class="fr-box" role="dialog" aria-label="The end of the demo"><h1>The warpstone shines!</h1>
      <div class="fr-pay"${paid ? "" : " hidden"}><span>${paid?.coins} coins</span><span>${paid?.stars} stars</span><span>a little light</span></div>
      <p>That was one small island of our own. The full game is bigger, uses the original world, and is free as well.</p>
      <div class="fr-row"><a class="fr-link" target="_top">Get the full game</a><button type="button" class="fr-quiet">Stay a little</button></div></section>`));
    card.querySelector("a").href = more;
    card.querySelector("button").onclick = () => { card.remove(); ended = false; canvas.focus({ preventScroll: true }); };
    card.querySelector("a").focus({ preventScroll: true });
  };

  // --- each frame
  const marks = new Map();
  const share = ([now, most]) => `scaleX(${most > 0 ? Math.max(0, now / most) : 0})`;
  const show = (seen, width, height) => {
    health.style.transform = share(seen.health);
    healthText.textContent = `${seen.health[0]} / ${seen.health[1]}`;
    energy.style.transform = share(seen.energy);
    seen.rest.forEach((rest, i) => {
      slots[i].style.setProperty("--rest", Math.min(1, rest / RESTS[i]).toFixed(3));
      slots[i].classList.toggle("fr-poor", seen.energy[0] < COSTS[i]);
    });
    ask.hidden = !seen.talk || !!talk || ended;
    skills.style.visibility = talk ? "hidden" : "";
    hint.style.visibility = talk ? "hidden" : "";
    const here = new Set();
    let big = null;
    for (const mark of seen.marks) {
      here.add(mark.id);
      if (mark.name.startsWith("Grandmother")) big = mark;
      let label = marks.get(mark.id);
      if (!label) {
        label = over.appendChild(make("div", "fr-mark", '<div><em></em><span></span><div class="fr-bar"><i></i></div></div>'));
        marks.set(mark.id, label);
      }
      label.classList.toggle("fr-foe", !!mark.health);
      label.style.transform = `translate(${(mark.x * width).toFixed(1)}px, ${(mark.y * height).toFixed(1)}px)`;
      const [sign, name] = [label.querySelector("em"), label.querySelector("span")];
      sign.textContent = { quest: "!", turnin: "?" }[mark.kind] ?? "";
      sign.hidden = !sign.textContent || !!talk;
      name.textContent = mark.name;
      const bar = label.querySelector(".fr-bar");
      bar.hidden = !mark.health || mark === big || (mark.kind !== "target" && mark.health[0] === mark.health[1]);
      if (mark.health) bar.firstChild.style.transform = share(mark.health);
    }
    for (const [id, label] of marks) if (!here.has(id)) { label.remove(); marks.delete(id); }
    boss.hidden = !big;
    if (big) {
      boss.firstChild.textContent = big.name;
      boss.querySelector("i").style.transform = share(big.health);
    }
    for (const { x, y, text, kind } of seen.numbers) {
      const number = over.appendChild(make("div", `fr-number fr-${kind}`));
      number.textContent = text;
      number.style.left = `${x * width + (Math.random() - 0.5) * 26}px`;
      number.style.top = `${y * height}px`;
      number.addEventListener("animationend", () => number.remove());
    }
    for (const { name, volume, pan } of seen.sounds) noise.play(name, volume, pan);
    for (const told of seen.told) TELL[told.is]?.(told);
  };

  let last = 0, running = false, [w, h] = [0, 0];
  const times = [];
  const step = (now) => {
    if (!running) return;
    try {
      const [width, height] = size();
      if (width !== w || height !== h) demo.resize(([w, h] = [width, height])[0], height);
      const dt = Math.min((now - last) / 1000, 1);
      last = now;
      if (times.push(dt) > 600) times.shift();
      const has = (k) => +keys.has(k);
      const walkX = walking ? walking.dx : has("right") - has("left"), walkY = walking ? -walking.dy : has("up") - has("down");
      moved ||= begun && Math.hypot(walkX, walkY) > 0;
      show(JSON.parse(demo.frame(begun ? dt : dt * 0.6, walkX, walkY, jump, turn[0], turn[1], zoom, !!talk || ended)), root.clientWidth, root.clientHeight);
      [jump, turn, zoom] = [false, [0, 0], 1];
      if (begun) noise.tune();
    } catch (error) {
      running = false;
      hud.remove();
      over.remove();
      noise.context?.suspend();
      return failed("Something in the demo broke. That is our fault, not yours.", error);
    }
    requestAnimationFrame(step);
  };
  /** Nothing moves and nothing sounds where nobody looks. */
  const wake = () => {
    const awake = !document.hidden;
    if (awake && !running) {
      running = true;
      demo.resume();
      requestAnimationFrame((now) => { last = now; step(now); });
    } else if (!awake) {
      running = false;
      keys.clear();
    }
    if (begun) awake ? noise.context?.resume() : noise.context?.suspend();
  };
  document.addEventListener("visibilitychange", wake);
  canvas.addEventListener("webglcontextlost", () => {
    running = false;
    failed("The computer took the graphics away from the demo.", "webglcontextlost");
  });

  const start = make("button", "");
  start.type = "button";
  start.textContent = "Play";
  start.onclick = () => {
    begun = true;
    noise.start(pack);
    pack = null;
    load.hidden = true;
    root.append(over, hud, down);
    canvas.focus({ preventScroll: true });
    say(root.classList.contains("fr-touch") ? "Left thumb walks, right thumb looks. Somebody waits up the path." : "W A S D walks, drag looks around. Somebody waits up the path.", 12);
  };
  foot.replaceChildren(start, Object.assign(make("small", ""), { innerHTML: ABOUT }));
  if (query.has("test")) window.frDemo = { demo, times, noise, state: () => JSON.parse(demo.report()), use, get talk() { return talk; } };
  root.dataset.backend = demo.backend();
  root.dataset.ready = "yes";
  wake();
}
