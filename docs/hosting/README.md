# Rent a server for your realm

This guide is for people who have never rented a server. You need about an hour, a credit or debit card for the provider, and
your own copy of the game, installed by the launcher on a Windows PC.

Just want to play with friends for an evening? Use **Host** in the launcher instead. It's free and easier.

This is an unofficial fan project, not affiliated with Daybreak Game Company or Sony.

> **New and only partly tested.** We installed it once on a real Ubuntu 24.04 system in a virtual machine at home, but not
> at any of the providers below yet. We've only tried updates, going back after a bad update and the nightly backup in a
> simulation, not on a real rented server. Nobody has played on a rented server over the internet yet.
> You need a server release newer than 0.5.1.

## 1. Choose a provider

You need a computer with **2 GB of memory**, an **Intel or AMD processor (x86-64)**, 20 GB of disk and **Ubuntu 24.04**.
Releases after 0.5.1 also include a server for ARM processors (aarch64), and the installer picks it automatically. Nobody has tried
it yet, so choose Intel or AMD.

| Provider | Choose | About, per month | Good to know |
|---|---|---|---|
| [Hetzner](Hetzner.md) | CX23, 4 GB | €6 + tax | cheapest, but often sold out |
| [DigitalOcean](DigitalOcean.md) | Basic, 2 GB | $12 | simple, with one fixed price |
| [AWS](AWS.md) | Lightsail, 2 GB | $12 | fixed price; more steps |
| [Google Cloud](Google-Cloud.md) | e2-small, 2 GB | $18 + traffic | many settings |
| [Oracle Cloud](Oracle-Cloud.md) | E4 Flex, 1 OCPU, 2 GB | $21 | its free computers are either too small or ARM |
| [Azure](Azure.md) | B1ms, 2 GB | $21 + traffic | many settings |
| [Any other](Other-provider.md) | see there what it must have | | never tried |

We looked up these prices on December 23, 2026. Tax isn't included. Each page names its source. **Prices change, so go by what
the provider shows you before you click.** You pay for as long as the computer exists, even while it's turned off.

If you already use Docker, see [Docker](Docker.md).

## 2. Get the files from your game

The server needs a few files from your own copy of the game. We're not allowed to give them to you, so you have to bring your own.

1. On your Windows PC, get `free-realms-server-windows-x86_64.zip` from our
   [download page](https://freerealmsrevival.github.io/free-realms-revival/download.html) and unpack it.
2. Open the folder with `freerealms-server.exe`, right-click an empty spot, and choose **Open in Terminal**.
3. Type:

   ```powershell
   .\freerealms-server export-game
   ```

This makes `game-files.frgame` (about 5 MB). This doesn't change your game. The file is only for your own server, so don't share it.

If it can't find the game, add the game's folder: `--game "D:\Games\Free Realms"`.

**Card duels between two players** need the card scripts from your game, which are included in `game-files.frgame`. If yours was
made by an older version, players see a message that card duels aren't available on this realm yet, and the server's log gives the
reason once at startup (`card_rules_unavailable`). Make the file again and install it the same way. You can also copy the folder
`tcg/data/archetypes` from your game (six files, under 2 MB) to any folder the server can read, and set that folder in the
server's environment: `FREEREALMS_CARD_SCRIPTS=/path/to/archetypes`.

The **card tournaments** (the Events button) keep `card_events.json` beside the character saves: names and results of the
running event, the two-week Top Duelist board and the prizes that still wait. Within a minute a deleted character is taken
out of it, and a banned one is hidden until the ban ends and gets no place in an event that ends during the ban.

## 3. Make your key

You sign in to your server with a key file instead of a password. In the same window:

```powershell
ssh-keygen -t ed25519
Get-Content $HOME\.ssh\id_ed25519.pub
```

Press Enter at the first question, and choose a password for the key at the second. If it says the file already
exists, answer `n`: you already have a key. The last command shows one line that starts with `ssh-ed25519`. This is the
**public** half, which the provider will ask for. Never give anyone the file without `.pub`.

## 4. Rent the computer

Open your provider's page from the table and follow the steps. Then come back here with your server's **address**, four
numbers like `203.0.113.7`.

Most providers have a box called "user data" or "cloud-init". Use the copy button on GitHub and paste all of
[cloud-init.yaml](../../packaging/cloud/cloud-init.yaml) into it. It installs the server for you.

## 5. Start your realm

Wait ten minutes after you create the computer. Then type this in the window from step 2, with your own address:

```powershell
scp game-files.frgame ubuntu@203.0.113.7:
ssh ubuntu@203.0.113.7
```

On DigitalOcean and Hetzner, use `root` instead of `ubuntu`. The first time, it asks if you trust the computer.
Type `yes`. Now you're typing on your server:

```sh
cloud-init status --wait
sudo free-realms-install --game-files game-files.frgame
```

It shows the **terms for running a server**. Read them, and type `yes` if you accept them; without that the server does not start.
In short: this is an unofficial fan project, you pay for your server and are responsible for it, you sell nothing, donations only
cover what it costs, and you shut it down when a rights holder asks. All of it: [server operator terms](../Server-operator-terms.md).

When it says **Your server runs**, invite yourself and your friends. Everyone needs their own name:

```sh
freerealms-server invite pip
```

Send each friend what it prints. In the launcher they press **Change**, then **Join a friend's realm**, and paste it.
Do more than three friends share one internet
connection? If only invited names can join, which is the default here, they can all get in. But after ten failed tries
with new names, such as typos, that connection has to wait and gets one more try every 20 minutes.

**No box for cloud-init?** Then install it yourself. Type this on your server instead of the two commands above:

```sh
curl -fLO https://raw.githubusercontent.com/FreeRealmsRevival/free-realms-revival/main/packaging/cloud/install.sh
sudo bash install.sh --name "My Realm" --game-files game-files.frgame
```

## Looking after it

| You want to | Type on the server |
|---|---|
| see if it's running | `freerealms-server status` |
| find out what's wrong | `freerealms-server doctor` |
| become the admin, once you've joined | `freerealms-server admin add YOUR-NAME` |
| update to the newest version | `sudo free-realms-install` |
| read player reports | `freerealms-server reports` |
| make a backup now | `sudo free-realms-backup` |
| stop, start | `sudo systemctl stop free-realms-server`, or `start` |
| watch its log | `journalctl -u free-realms-server -f` |
| change the name | `sudo free-realms-install --name "New Name"` |

If anyone may join (`accounts = anyone` in `server.conf`), people on the same internet connection can make three new accounts in total right
away, then one more every 20 minutes. The next player sees how long to wait, and your server window tells you that someone
had to. For a large family or a club, change the number in `server.conf` (1 to 50), then restart the server:

```
new_accounts_per_address = 10
```

Without this line, the number is three. Players who already have an account never have to wait. If you ever go back to version
0.7.1 or older yourself, delete this line first: those versions don't know it and won't start. The same goes
for the line `listed` with version 0.7.4 or older, and for `solo_achievements`, `worlds` and `worlds_port` with 0.8.0 or older.

All other commands are in [Host a server from the command line](../Host-from-the-command-line.md).

**Update often.** An update downloads the new version, checks our signature, makes a backup, and keeps your players and
settings. If the new version doesn't start, or a lost connection or a restart interrupts the update, the old version comes back with your players.
There's one exception: if the power fails in the first few minutes after a new version starts, and that version never runs, the old one doesn't come back. Your players are safe
in the backup, and the next release fixes it.
**The first update from 0.7.4 or older to 0.8.0 or newer needs the new installer,** because the new version asks you to accept the
[terms for running a server](../Server-operator-terms.md) and your old update command does not know that. Type this once:

```sh
curl -fLO https://raw.githubusercontent.com/FreeRealmsRevival/free-realms-revival/main/packaging/cloud/install.sh
sudo bash install.sh
```

It shows the terms and asks before it stops anything. If you do not accept, the old version runs on. After that,
`sudo free-realms-install` does the same at every update. Did you use the old command first? Then your server was off for some minutes and
the old version came back with your players. Nothing is lost: type the two lines above. In a script, without a window to type in, add
`--accept-terms` and the date of the terms, after you have read them.

If your world comes from 0.7.4 or older, the first start of 0.8.0 or newer saves one more copy of it as the older version left it: `backups/freerealms-from-0.7-or-older-...`. It's
never deleted automatically. If you ever go back to 0.7.4 or older yourself, restore that whole folder as described below, never single
files. Anything played since then is lost. A server with fewer than about 150 accounts can also
[go back with its present world](../Host-from-the-command-line.md#backups); older versions can't read a longer list of accounts.
An update never changes the server's firewall. To set the firewall up again, add `--firewall`.

**Watch it.** There is no web page for this: you look when you want to, or let your provider look.

- `freerealms-server status` says how many play and whether something is wrong. `freerealms-server doctor` checks more, and says what to do.
- `journalctl -u free-realms-server --since today` shows what happened. Look for these: "turned away" (full, or too much load), "could not
  be saved" (usually a full disk) and "memory".
- `free -m` shows the memory and `df -h /` the disk. Under 1 GB of free disk, delete old copies in
  `/var/lib/free-realms-server/backups`, but fetch them first.
- If your provider has an alarm for the processor or for "the computer does not answer", turn it on.
- After a crash or a restart of the computer, the server starts again automatically.

**Backups.** Every night at 04:30 (the server's clock, usually UTC), the server stops for a moment and copies its players, settings and keys. Players who are online
get a warning one minute before. It keeps the newest 14 copies, but on the same computer. **If you lose that computer, you lose them too.** So
download a copy now and then. On the server:

```sh
sudo tar -czf my-backup.tar.gz -C /var/lib/free-realms-server/backups .
sudo chown "$USER" my-backup.tar.gz
```

Then, on your PC: `scp ubuntu@203.0.113.7:my-backup.tar.gz .` Keep it private, because it contains your server's secret keys.

**To restore a copy**, look up its name and use it instead of the one below:

```sh
sudo ls /var/lib/free-realms-server/backups
sudo systemctl stop free-realms-server
freerealms-server restore backups/freerealms-backup-2026-12-23-043000
sudo systemctl start free-realms-server
```

Restoring a copy from your PC to a new server? Set up the new server first, copy the file to it with `scp`, and unpack it with
`sudo tar -xzf my-backup.tar.gz -C /var/lib/free-realms-server/backups`. The copy also restores the old address, so finish with
`sudo free-realms-install --address NEW-ADDRESS` and send new invites.

**The address changed?** Send new invites after `sudo free-realms-install --address NEW-ADDRESS`.

## Staying safe

- Only four ports should be open to everyone: **UDP 20041**, **UDP 20042**, **TCP 20043** and **TCP 17782** (the card game and High Scores). Port 22 (SSH) is only for you, so allow
  only your own home address. If your home address changes, change that rule.
- Was your server set up with version 0.6.1 or older? Then TCP 17782 is still closed, and players who join can't play cards or see High Scores. Open it in
  your provider's firewall, and on the server with `sudo ufw allow 17782/tcp` (not on Oracle Cloud: see [its page](Oracle-Cloud.md)).
- Only people you invite can make an account.
- The game's traffic isn't encrypted, so someone between you and your players could read the chat. See
  [Who may join](../Host-from-the-command-line.md#who-may-join).
- Turn on two-step sign-in for your provider account. Someone who gets in there can spend your money.
- **Set a budget alert on the first day.** Each provider's page says where. An alert only sends you an email. It doesn't stop
  the charges.
- Free trials end. The AWS, Google and Oracle pages say when, and what happens to your server then.

**For friends only, without open ports:** put [Tailscale](https://tailscale.com) on the server and on every friend's PC, then run
`sudo free-realms-install --friends --address TAILSCALE-ADDRESS`. Then you can remove the three game ports from the provider's
firewall.

## How much it needs

| Players at once | Computer | How sure |
|---|---|---|
| up to 40 (the setting of a new server) | 2 processors, 2 GB | an estimate: tried on a Mac slowed down to about a quarter of its speed, never on a rented computer |
| up to 100 | 2 fast full processors, 4 GB | 100 simulated players on a fast Mac; the rented computer is an estimate |
| more | - | not promised |

We measured this on December 27, 2026 with a test version of 0.8.0, **on a Mac with an M4 Pro, not on a rented computer**. The players were test programs that walked,
chatted, fought, traveled, and entered battles. They didn't play minigames, visit houses, or trade.
There were three runs, each with one minute of measuring after all 100 were in. **We haven't tried it with real people,** and they may need more.

| | Nobody playing | 100 simulated players |
|---|---|---|
| Memory of the game server | about 830 MB | about 1.4 GB |
| Processor | at most a few percent of one core | about 40% of one fast core |

- **Memory:** 1 GB isn't enough. Plan on about 830 MB for the server and 6 MB more for each player, and leave some for the system.
- **Processor:** the game server does its work on one core, so **a faster core helps and more cores hardly do**. A core on a cheap rented computer
  is several times slower than the one we measured on. These computers also often share their processor and slow down when they're busy for hours.
  If the game stutters, switch to a type with full (dedicated) processors. You keep your players and settings.
- **When it's too much:** a full or overloaded server tells new players so in the launcher, before the game starts. Players who are already in can keep playing.
- **To change the number of players,** set `max_players` in `server.conf` and start the server again. Raise it in small steps, and look at the server
  while people play.
  A file without this line means 40 players, and one without `max_accounts` means 1000 accounts (up to 0.7.4 it was 16 and 64). Numbers you have
  set yourself stay as they are.
- **More than one world on the same computer:** possible, but only useful on a large one. See
  [Several worlds](../Host-from-the-command-line.md#several-worlds). **On a computer from the table above it gains nothing.**
- **Traffic to the players:** about 12 MB per player for each hour in the same test with 100 simulated players. An older test, on 23 December with ten
  who walked and chatted, used 20 to 40 MB, so plan on 40. Ten players for three hours a day then use about 40 GB per month. Most
  providers include that much. Google Cloud charges for all of it. AWS and Azure charge when it's a lot.
- **Disk:** about 0.7 GB for the server and its world, plus Ubuntu and the backups.

## Stop paying

Download one last backup, then follow **Delete everything** on your provider's page. Turning the computer off isn't
enough. Check your bill again a few days later to make sure the charges have stopped.
