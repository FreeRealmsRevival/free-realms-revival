// Home and Download pages. The buttons lead to the newest version's files without asking anybody: GitHub knows the address
// "latest". Its answer about the release only adds the version, and takes away a button whose file a release lacks. GitHub
// answers 60 questions an hour per internet address, so in a school it often does not. packaging/release_files.py compares
// the file names here and in the pages with a release's files.
"use strict";

const REPO = "FreeRealmsRevival/free-realms-revival";
const FILES = `https://github.com/${REPO}/releases/latest/download/`;
const SYSTEMS = {
  windows: ["Windows", "FreeRealmsRevival-Setup-x64.exe", "For Windows 10 and 11, 64-bit."],
  linux: ["Linux", "FreeRealmsRevival-x86_64.AppImage", "Experimental. The launcher is a native Linux app, and the game runs in Wine."],
  linuxArm: ["Linux on ARM", "FreeRealmsRevival-aarch64.AppImage", "Experimental. You'll need to install a version of Wine that can run PC programs yourself."],
};

function visitorSystem() {
  const agent = navigator.userAgent;
  // An iPad says it is a Mac, but no Mac has a touch screen.
  if (/Android|iPhone|iPad|iPod|Mobile/i.test(agent) || (/Macintosh/.test(agent) && navigator.maxTouchPoints > 1)) return "phone";
  if (/Windows/.test(agent)) return "windows";
  if (/Macintosh/.test(agent)) return "mac";
  if (/Linux/.test(agent) && !/CrOS/.test(agent)) return "linux";
  return "other";
}

// Browsers on ARM Linux often say x86_64. Some tell the truth when asked; else the player gets the PC file.
async function isArm() {
  if (/aarch64|arm64/i.test(navigator.userAgent)) return true;
  try {
    return (await navigator.userAgentData.getHighEntropyValues(["architecture"])).architecture === "arm";
  } catch {
    return false;
  }
}

// {state: "ready", version, assets} | {state: "none"} | {state: "unknown"}
async function latestRelease() {
  try {
    const reply = await fetch(`https://api.github.com/repos/${REPO}/releases/latest`, {
      headers: { Accept: "application/vnd.github+json" },
      referrerPolicy: "no-referrer",
      signal: AbortSignal.timeout(8000),
    });
    if (reply.status === 404) return { state: "none" };
    if (!reply.ok) return { state: "unknown" };
    const release = await reply.json();
    const version = /^v\d+\.\d+\.\d+[\w.-]{0,20}$/.test(release.tag_name) ? release.tag_name : "";
    return { state: "ready", version, assets: new Set(release.assets.map((asset) => asset.name)) };
  } catch {
    return { state: "unknown" };
  }
}

function showHome(system, release) {
  const button = document.getElementById("download");
  const note = document.getElementById("download-note");
  button.href = "download.html";
  if (release.state === "none") {
    button.textContent = "Coming soon";
    button.classList.add("waiting");
    note.textContent = "The first version isn't out yet. We're getting it ready.";
    return;
  }
  if (system === "phone") {
    button.textContent = "Get it on a computer";
    note.textContent = "You need a computer to play. We support Windows, and Mac and Linux versions are experimental. The phone app isn't out yet. An early version for iPhone and iPad is in a small, invitation-only test.";
    return;
  }
  if (system === "mac") {
    button.textContent = "Download for Mac";
    note.textContent = "The Mac version is experimental. We've only tried it on Macs with Apple chips.";
    return;
  }
  const choice = SYSTEMS[system];
  if (!choice) return;
  const [label, file, detail] = choice;
  button.textContent = `Download for ${label}`;
  note.textContent = release.version ? `${release.version}. ${detail}` : detail;
  if (release.state === "unknown" || release.assets.has(file)) button.href = FILES + file;
}

function showSystem(system) {
  if (system === "phone") {
    const note = document.createElement("p");
    note.textContent = "These files are for computers. They won't run on this device.";
    document.getElementById("release-status").after(note);
  }
  const mine = document.querySelector(`[data-system="${system}"]`);
  if (mine) {
    mine.querySelector(".yours").hidden = false;
    mine.parentElement.prepend(mine);
  }
}

function showDownloads(release) {
  if (release.state === "unknown") return; // the page is right as it is
  const status = document.getElementById("release-status");
  if (release.state === "none") {
    status.textContent = "There's no release yet. We're still working on the first version, so there's nothing to download today. The buttons on this page will start working when it's ready.";
  } else {
    status.textContent = `The newest version${release.version ? ` is ${release.version}` : " is ready"}. Pick your system below.`;
  }
  for (const link of document.querySelectorAll("a[data-asset]")) {
    if (release.state === "ready" && release.assets.has(link.dataset.asset)) continue;
    link.removeAttribute("href");
    link.setAttribute("role", "link");
    link.setAttribute("aria-disabled", "true");
    const why = release.state === "none" ? "Not ready yet" : "Not in this version";
    if (link.classList.contains("button")) link.textContent = why;
    else if (link.closest(".second")) link.closest(".second").hidden = true;
    else link.textContent += ` (${why.toLowerCase()})`;
  }
}

const answer = latestRelease(), system = visitorSystem();
if (document.getElementById("release-status")) {
  showSystem(system);
  answer.then(showDownloads);
} else {
  isArm().then((arm) => {
    const kind = system === "linux" && arm ? "linuxArm" : system;
    showHome(kind, { state: "unknown" });
    answer.then((release) => showHome(kind, release));
  });
}
