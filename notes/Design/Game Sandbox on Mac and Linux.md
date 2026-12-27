# A sandbox for the game on Mac and Linux

Study of 2026-12-27. Nothing of this is built. (R) marks what nobody has tried.

**Today.** On Windows the game runs with less than the player's rights (`launcher/src/sandbox.rs`). In Wine it runs with all of
them. A flaw in the 2014 client could let a stranger's server read and change the player's files, and Wine is no wall:
a Windows program can call the Mac or Linux system directly. The launcher says so and asks before it joins another
person's realm.

**Answer.** It can be done on both systems without admin rights, by putting the whole of Wine, its server included, into
a cage of the system's own. Taking away the Z: drive is not enough.

## Mac: `sandbox-exec`

Part of macOS, needs no rights and no installation. Apple has called it deprecated for years, but its own programs and
browsers use the same mechanism. The App Sandbox is no way: it needs our own signature on Wine and allows no free choice
of folders.

Tried on one Mac (M4 Pro, macOS 27.3) with Mach9 0.8.1 and Wine's own 32-bit command prompt, not with the game:

| Try | Without | In the cage |
|---|---|---|
| Read a file in a home folder | works | "Access denied" |
| Write a file there | works | "Access denied" |
| Write in the game's own Windows folder | works | works |
| Start a Mac program | works | does not start; the command that waited for it hung |

The profile allowed all but this: reading and writing in home folders and `/Volumes`, writing anywhere but the Windows folder and
the temporary folders, starting programs other than Wine's, and connections to other computers. The Windows folder was made
outside the cage first. One Wine server must be inside too: with one that was started outside, the files are opened
outside.

## Linux: Landlock first, `bwrap` second

- **Landlock** (Linux 5.13 and later) lets a program give up its own access to files, without rights or packages. The launcher
  would do it between `fork` and `exec`. Not on every system: some build Linux without it. (R)
- **`bwrap`** (Bubblewrap, used by Flatpak and Steam) shows the game only the folders it is given and can hide other
  programs. It must be installed, and it needs user namespaces, which Ubuntu 24.04 and later refuse to programs without a
  profile of their own.
- Neither closes X11: a program there can read the keys typed in other windows. Wayland without XWayland does, but Wine's
  support for it is young.

## What may break

| Part | Expected |
|---|---|
| Client folder | Must be readable, and the same few files writable as on Windows (`WRITABLE`, `WRITABLE_FOLDERS`, the card games' files) |
| Graphics, sound, controller | Allowed by the profile we tried, but only a real game shows it (R) |
| Retina and first setup | `regedit` and `wineboot` run before the game; they can stay outside, if their server has ended first |
| Joining a realm | The realm's IP address must be allowed. `sandbox-exec` takes only `localhost` or `*` as a host, so it cannot name one server (R); Landlock knows TCP ports, not UDP |
| The player's own Wine, CrossOver | Other folders and helper programs. Leave them without a cage and keep the question |
| Screen pictures, clipboard | Not closed on either system |

## Proposal

1. Mac with our own Mach9 or Wine: `Running::sandboxed` in `game/unix.rs` starts Wine through `sandbox-exec`, with a profile
   that is made for each start. If it fails, the question of today stays. About two days of work with the trials (R).
2. Trial before players get it: ten starts, a battle, a card game, photos, sound, a controller, Retina on and off.
3. Linux with Landlock after that, on a real Linux PC. We have run the game on none so far.

**Not worth it:** a separate user account (needs admin rights), a virtual machine (no 3D fast enough, a Windows licence),
Docker (no window or graphics on a Mac).
