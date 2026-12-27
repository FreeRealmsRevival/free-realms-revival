// The home page: everything around the island. The island itself (island/engine.js) is fetched last,
// drawn only while it is on the screen, and the page is whole without it.
// Nothing here is counted, sent or kept: after a reload the page has forgotten you.
import { JOBS, LOST, dayName, eventsOn, realmHour, seasonOf } from "./realm.js";

const $ = (id) => document.getElementById(id);
const make = (tag, text = "", className = "") => { const made = document.createElement(tag); made.textContent = text; if (className) made.className = className; return made; };
const face = (name) => { const made = make("span", "", `face f-${name}`); made.setAttribute("aria-hidden", "true"); return made; };
const calm = matchMedia("(prefers-reduced-motion: reduce)");
const stage = $("stage"), bubble = $("bubble"), slider = $("hour"), root = document.documentElement;

let island = null, byHand = false, hushed = 0, shownHour = -1;
let weather = seasonOf(new Date());

// ---- Chatty speaks ----
function speak(text, seconds = 3.4) {
  if (!island) return;
  bubble.textContent = text;
  bubble.classList.add("on");
  clearTimeout(hushed);
  hushed = setTimeout(() => bubble.classList.remove("on"), seconds * 1000);
  place();
}
function place() {
  if (!island || !bubble.classList.contains("on")) return;
  const [x, y] = island.where("chatty"), canvas = $("island").getBoundingClientRect(), box = stage.getBoundingClientRect();
  const left = Math.min(box.width - bubble.offsetWidth - 8, Math.max(8, x + canvas.left - box.left - bubble.offsetWidth / 2));
  bubble.style.transform = `translate(${left}px, ${Math.max(4, y + canvas.top - box.top - bubble.offsetHeight - 10)}px)`;
}
const LINES = ["Whee!", "Again! Again!", "My hair does this by itself.", "It is snowing in Snowhill. It is always snowing in Snowhill.", "Psst. The warpstone hums. I hum back.",
  "Race you round the lake at Camp Chatty! Guess who it is named after.", "Have you seen a sock?", "That kart has no brakes. I checked. Twice.", "Meet me in Sanctuary. I am the orange one.", "That tickles!"];
let line = 0;

// ---- Time of day ----
const clockText = (hour) => { const m = Math.floor(hour * 60) % 1440; return `${String(Math.floor(m / 60)).padStart(2, "0")}:${String(m % 60).padStart(2, "0")}`; };
function paintSky(hour, light) {
  if (Math.abs(hour - shownHour) < .015) return;
  shownHour = hour;
  light.page.forEach((c, i) => root.style.setProperty(`--sky${i + 1}`, `rgb(${c})`));
  root.style.setProperty("--night", light.night.toFixed(3));
}
function tellTime() {
  const hour = realmHour(Date.now());
  $("realm-time").textContent = clockText(hour);
  $("dial").style.setProperty("--turn", `${(hour / 24) * 360 + 180}deg`);
  if (!byHand) {
    slider.value = hour;
    $("hour-now").textContent = clockText(hour);
    island?.setHour(hour);
  }
}

// ---- Today ----
function showToday() {
  const { on, next } = eventsOn(new Date()), list = $("events");
  list.replaceChildren(...on.map((event) => {
    const item = make("li");
    item.append(make("strong", event[0]), `until ${dayName(event[2])}`);
    if (event[3]) item.append(make("small", event[3]));
    return item;
  }));
  $("no-event").hidden = on.length > 0;
  $("next-event").textContent = `Next: ${next.event[0]}, from ${dayName(next.event[1])}. That is ${next.days === 1 ? "tomorrow" : `in ${next.days} days`}.${next.event[3] ? ` ${next.event[3]}` : ""}`;
}

// ---- Weather ----
function setWeather(kind) {
  weather = kind;
  for (const button of document.querySelectorAll("[data-weather]")) button.setAttribute("aria-pressed", String(button.dataset.weather === kind));
  island?.setWeather(kind);
}

// ---- Jobs ----
function setJob(id, talk = true) {
  const [, name, kind, quests, text] = JOBS.find((job) => job[0] === id);
  for (const button of document.querySelectorAll("[data-job]")) button.setAttribute("aria-pressed", String(button.dataset.job === id));
  const card = $("job-card"), about = make("div");
  about.append(make("h3", name), make("p", text), make("p", `${quests} quests${kind === "fights" ? ". A combat job" : kind ? ". A crafting job" : ""}. Up to level 20.`, "small"));
  card.replaceChildren(face(id), about);
  card.firstChild.classList.add("big");
  if (talk) { island?.setHat(id); speak(`${name}! How do I look?`); }
}
function showJobs() {
  $("jobs").replaceChildren(...JOBS.map(([id, name]) => {
    const button = make("button");
    button.type = "button"; button.dataset.job = id; button.title = name;
    button.setAttribute("aria-label", name);
    button.append(face(id));
    button.addEventListener("click", () => { setJob(id); blip(520); });
    return button;
  }));
  setJob(JOBS[0][0], false);
}

// ---- Lost property ----
const found = new Set();
let hinted = "";
function shelfText(text) { $("lost-note").textContent = text; }
function showShelf() {
  $("shelf").replaceChildren(...LOST.map(([id, name, hint]) => {
    const item = make("li"), button = make("button");
    button.type = "button"; button.dataset.lost = id;
    button.setAttribute("aria-label", "Something is missing here. Get a hint");
    button.append(face(id));
    // First press: a hint, and the island turns there. Second press picks it up, so no mouse is needed.
    button.addEventListener("click", () => {
      if (found.has(id)) return shelfText(`${name}. ${LOST.find((x) => x[0] === id)[3]}`);
      if (hinted === id) return island ? island.act(id) : pickUp(id);
      hinted = id;
      for (const other of document.querySelectorAll("[data-lost]")) other.setAttribute("aria-pressed", String(other === button));
      shelfText(`${hint} ${island ? "Press it on the island, or press here again" : "Press here again"} to pick it up.`);
      island?.hint(id);
    });
    item.append(button);
    return item;
  }));
}
function pickUp(id) {
  const [, name, , text] = LOST.find((x) => x[0] === id), button = document.querySelector(`[data-lost="${id}"]`);
  found.add(id); hinted = "";
  button.setAttribute("aria-label", name); button.removeAttribute("aria-pressed"); button.parentElement.classList.add("found");
  setTimeout(() => { if (!hinted) island?.hint(""); }, 900);
  const left = LOST.length - found.size;
  $("lost-count").textContent = `${found.size} of ${LOST.length} found`;
  shelfText(left ? `${name}. ${text}` : `${name}. ${text} That was the last one: everything is back where it belongs. Royal Lost Property thanks you!`);
  speak(left ? `You found it! ${left === 1 ? "One is" : `${left} are`} still missing.` : "ALL of it! Party!", left ? 3.4 : 8);
  if (!left) { island?.party(14); [523, 659, 784, 1047].forEach((tone, i) => setTimeout(blip, i * 130, tone)); }
}

// ---- Poll ----
const ANSWERS = {
  quest: ["adventurer", "A good choice. The opening story is waiting, and 1,194 more quests after it."],
  kart: ["kart_driver", "Bring a helmet. The tutorial for racing is missing, so your first race is your lesson."],
  fish: ["fisherman", "When the fish shows a question mark, tug."],
  home: ["chef", "Everybody gets a first house. The sofa is up to you."],
  dance: ["soccer_star", "Put down a boombox in the middle of Sanctuary. No further plan is needed."],
};
function vote(event) {
  event.preventDefault();
  const choice = new FormData(event.target).get("first"), box = $("poll-answer");
  box.hidden = false;
  if (!choice) { box.textContent = "Pick one first."; return; }
  const [hat, text] = ANSWERS[choice];
  box.textContent = `${text} Result so far: 100% of you agree with you. We do not count votes, so that is all we know.`;
  setJob(hat);
}

// ---- Pictures ----
function showPicture(event) {
  const link = event.target.closest(".shots a");
  if (!link || event.metaKey || event.ctrlKey || event.shiftKey) return;
  event.preventDefault();
  for (const other of document.querySelectorAll(".shots a")) other.removeAttribute("aria-current");
  link.setAttribute("aria-current", "true");
  let shown;
  if (link.classList.contains("film")) {
    shown = document.createElement("video");
    Object.assign(shown, { src: link.href, poster: "assets/game/scenery.webp", controls: true, muted: true, loop: true, playsInline: true });
    shown.setAttribute("aria-label", link.dataset.say);
    if (!calm.matches) shown.play().catch(() => {});
  } else {
    shown = new Image(1280, 720);
    shown.src = link.href; shown.alt = link.querySelector("img").alt;
  }
  $("viewer").querySelector("img, video").replaceWith(shown);
  $("viewer").querySelector("figcaption").textContent = link.dataset.say;
}

// ---- The book ----
function openBook() {
  const book = $("book"), leaves = [...book.querySelectorAll(".leaf")], list = make("div");
  list.setAttribute("role", "tablist"); list.setAttribute("aria-label", "The honest book");
  const tabs = leaves.map((leaf) => {
    const tab = make("button", leaf.dataset.tab);
    tab.type = "button"; tab.id = `${leaf.id}-tab`;
    tab.setAttribute("role", "tab"); tab.setAttribute("aria-controls", leaf.id);
    leaf.setAttribute("role", "tabpanel"); leaf.setAttribute("aria-labelledby", tab.id); leaf.tabIndex = 0;
    return tab;
  });
  const open = (k, focus) => {
    tabs.forEach((tab, i) => { tab.setAttribute("aria-selected", String(i === k)); tab.tabIndex = i === k ? 0 : -1; leaves[i].hidden = i !== k; });
    if (focus) tabs[k].focus();
  };
  tabs.forEach((tab, i) => {
    tab.addEventListener("click", () => open(i));
    tab.addEventListener("keydown", (event) => {
      const to = { ArrowRight: i + 1, ArrowLeft: i - 1, Home: 0, End: tabs.length - 1 }[event.key];
      if (to !== undefined) { event.preventDefault(); open((to + tabs.length) % tabs.length, true); }
    });
  });
  list.append(...tabs);
  leaves[0].before(list);
  book.classList.add("ready");
  const asked = () => { const k = leaves.findIndex((leaf) => `#${leaf.id}` === location.hash); if (k >= 0) open(k); return k >= 0; };
  if (!asked()) open(0);
  addEventListener("hashchange", asked);
}

// ---- Sound: off until you want it, and made here, not fetched ----
let audio = null;
function blip(tone = 660) {
  if (!audio) return;
  const at = audio.currentTime, wave = audio.createOscillator(), loud = audio.createGain();
  wave.type = "triangle";
  wave.frequency.setValueAtTime(tone, at); wave.frequency.exponentialRampToValueAtTime(tone * 1.5, at + .09);
  loud.gain.setValueAtTime(.16, at); loud.gain.exponentialRampToValueAtTime(.001, at + .22);
  wave.connect(loud).connect(audio.destination);
  wave.start(at); wave.stop(at + .24);
}

// ---- The island ----
let stopped = false, onScreen = false, started = false;
const run = () => island?.run(onScreen && !document.hidden && !stopped);
function heard(what, id) {
  if (what === "frame") { paintSky(island.hour(), island.light()); place(); }
  else if (what === "lost") {
    // The graphics card let go: back to the painted island, under the sky it was painted for.
    island = null;
    stage.classList.remove("awake"); stage.style.cursor = "";
    bubble.classList.remove("on"); $("tools").hidden = true;
    for (const name of ["--sky1", "--sky2", "--sky3", "--night"]) root.style.removeProperty(name);
  }
  else if (what === "touch") {
    if (id === "chatty") { speak(LINES[line++ % LINES.length]); blip(720); }
    else if (id === "kart") { speak("Three, two, one, GO!"); blip(300); }
    else if (id === "pond") blip(440);
    else { pickUp(id); blip(880); }
  }
}
async function start() {
  if (started) return;
  started = true;
  const loading = $("loading");
  loading.hidden = false;
  try {
    const { openIsland } = await import("./island/engine.js");
    island = await openIsland({ canvas: $("island"), stage, calm: calm.matches, small: matchMedia("(max-width: 52rem)").matches, say: heard });
  } catch (error) {
    // No WebGL, or a graphics card that refuses: the painted island stays.
    console.info("The island stays a picture:", error.message);
    loading.hidden = true;
    return;
  }
  const stacked = matchMedia("(max-width: 62rem)"), shift = () => (stacked.matches ? island?.setShift(0, 0) : island?.setShift(.27, -.02));
  shift(); addEventListener("resize", shift);
  island.setHour(byHand ? +slider.value : realmHour(Date.now()), true);
  island.setWeather(weather, true);
  loading.hidden = true; $("tools").hidden = false;
  if (calm.matches) $("stop").hidden = true;
  run();
  requestAnimationFrame(() => requestAnimationFrame(() => stage.classList.add("awake")));
  setTimeout(() => { if (island && !bubble.classList.contains("on")) { island.wave(); speak("Hi, I am Chatty! Poke me."); } }, 1600);
}
new IntersectionObserver(([seen]) => {
  onScreen = seen.isIntersecting;
  if (onScreen && !started) (window.requestIdleCallback || setTimeout)(start, { timeout: 1500 });
  run();
}, { rootMargin: "80px" }).observe(stage);
document.addEventListener("visibilitychange", run);

slider.addEventListener("input", () => { byHand = true; $("hour-now").textContent = clockText(+slider.value); $("hour-back").hidden = false; island?.setHour(+slider.value); });
$("hour-back").addEventListener("click", () => { byHand = false; $("hour-back").hidden = true; tellTime(); slider.focus(); });
for (const button of document.querySelectorAll("[data-weather]")) button.addEventListener("click", () => { setWeather(button.dataset.weather); blip(500); });
for (const button of document.querySelectorAll("[data-turn]")) button.addEventListener("click", () => island?.turnBy(+button.dataset.turn));
$("stop").addEventListener("click", () => { stopped = !stopped; $("stop").setAttribute("aria-pressed", String(stopped)); run(); });
$("sound").addEventListener("click", () => {
  if (audio) { audio.close(); audio = null; } else { audio = new AudioContext(); blip(660); }
  $("sound").setAttribute("aria-pressed", String(!!audio));
});
$("poll").addEventListener("submit", vote);
document.addEventListener("click", showPicture);

showToday(); showJobs(); showShelf(); openBook(); setWeather(weather); tellTime();
setInterval(tellTime, 5000);
for (const box of document.querySelectorAll("[data-needs-script]")) box.hidden = false;
