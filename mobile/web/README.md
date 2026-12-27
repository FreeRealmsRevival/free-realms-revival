# The browser demo

A few minutes of the game in a web page: walk a small island, talk to Chatty the treeble, sweep up dust bunnies, wake the warpstone. It is static files, for the project's website (`site/play`), and has nothing of the original game in it.

## What is real, and what is not

It is one WebAssembly program that holds both sides:

- **The client's side** is the native client's own code, taken by path from `mobile/app/src`: `gpu`, `scene` with `shader.wgsl`, `library`, `actor` (skeletons, clips, walking), `ground`, `pace`. Models go through the same readers (`mobile/assets`) as the game's.
- **The server's side** (`src/world.rs`) is the server's own rules from `prototype/osfr-tools`: `quest_engine`, `abilities`, `rewards` and `enemies`. They get small tables that are written in `world.rs`, and answer with the server's packets, which `mobile/net` reads as it does in the app.
- **Not in it:** the gateway, the login and the start messages, which need sockets, threads and tables with the original game's data. `enemies.rs` is an older engine that the live gateway does not use: its fights come from `encounter`, whose tables are partly built into the program. The interface is the page's own (`page/demo.js`), because the client's is made of the game's pictures.

`src/island.rs` is the place itself, as arithmetic; `src/paint.rs` makes the ground, sea and sky from it when the page loads; `src/game.rs` joins it all; `art/*.py` are the models and sounds. Chatty is the figure of the website's island: `art/chatty_parts.mjs` reads him from `site/assets/island` and paints his colours into a picture, and `art/chatty.py` gives him joints and movements.

## Build

Needed: Python 3.11 or later, Node 22 or later, Rust with the target `wasm32-unknown-unknown`, `wasm-bindgen` of the version in `Cargo.lock`, and `wasm-opt` from Binaryen. The files in `site/play` were made with Rust 1.100.1, wasm-bindgen 0.2.131, wasm-opt 134, Python 3.13.15 and Node 24.19.0; other versions may give other bytes. Without `wasm-opt` the build stops. It writes the commit it was made from into `SOURCE.md`, so commit the sources first and the built files after.

    python build.py              # everything, into site/play
    python build.py --page-only  # only the page
    python build.py --art-only   # models and sounds, and the page
    cargo test --lib             # the whole quest, played without a picture

`python licences.py FILE` writes the list of the libraries inside with their licence texts; `build.py` puts it beside the page. The same sources and tools give the same bytes, in any folder: `build.py` compiles through links in the target folder, below one root, for cargo names crates after their paths.

To look at it, serve `site` with any static server and open `/play/`. With `?test` in the address the page has `frDemo` for scripts.

The packs that go in must be wholly ours. `packs/plus-area-bare-hill` and `packs/plus-foes-big-nap` name models, textures and sounds of the original game, so they must not.

## Rules for shared code

This crate has a workspace of its own. What the web needs of the shared crates is behind `cfg(target_family = "wasm")`: `Packs::of` (files from memory), the shader without bit counting, and `fr-sound` without its unwinding guard. `Gpu::open` is `Gpu::new` without waiting, and `freerealms_net::events` reads one packet.
