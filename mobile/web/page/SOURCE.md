# The browser demo: what is in this folder

Plain files for any static host. They need no server of ours, set no cookies, save nothing and fetch nothing from other sites.

- `index.html`: the demo as a page of its own. `index.html?webgl` uses WebGL 2 where there is WebGPU too.
- `demo.js`, `demo.css`: loading, input, sound and the texts over the picture. To put the demo into another page:
  `import { mount } from "./play/demo.js"; mount(element, { more: "address of the full game" })`, with `demo.css`. The element needs a height.
- `files/demo.wasm.gz`, `files/demo_wasm.js`: the program, made from `mobile/web`, `mobile/app`, `mobile/assets`, `mobile/net` and `prototype/osfr-tools`.
- `files/demo.pack.gz`: models, movements, pictures and sounds.

## Whose it is

Everything here is the project's own or a free library, under AGPL-3.0-or-later as the rest of the repository:

- the player, the island, the lighthouse and its sounds: `mobile/web/art`;
- Mister Hush, the dust bunnies and the light in a jar: `packs/plus-creatures-attic`;
- the ground, the sea, the sky, the tune, the quest, its words and all numbers of the fight: `mobile/web/src` and `mobile/web/page`.

No file, picture, sound, text or table of the original game is in it, and it does not load any. The libraries inside the program are in `mobile/web/Cargo.lock`; all have licences that AGPL-3.0-or-later allows.

## Make it again

`python mobile/web/build.py`, see `mobile/web/README.md`. Do not edit the files here by hand.
