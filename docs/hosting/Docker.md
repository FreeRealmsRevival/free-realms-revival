# Run the server with Docker

For people who already use Docker, on an x86-64 Linux computer with 2 GB of memory. If Docker is new to you, the
[normal way](README.md) is easier.

> **Not tested yet.** Nobody has built this image or started it. We only tried its start script, outside a container.

This always sets up a **public** server that only invited players can join. For friends on a VPN, use the normal way.

1. Get a copy of this repository on the server, and make the file with your game's data as in
   [step 2 of the guide](README.md#2-get-the-files-from-your-game).
2. Prepare the folder:

   ```sh
   cd packaging/cloud/docker
   mkdir import
   cp ~/game-files.frgame import/
   chmod 644 import/game-files.frgame
   printf 'ADDRESS=%s\nSERVER_NAME=%s\n' 203.0.113.7 'My Realm' > .env
   ```

   `ADDRESS` is the internet address of this computer.
3. Start it. The first start downloads the world, about 650 MB.

   ```sh
   docker compose up -d --build
   docker compose logs -f
   ```

4. The log shows the [terms for running a server](../Server-operator-terms.md), and the container waits. Read them. If you accept them:

   ```sh
   docker compose exec server freerealms-server terms accept
   ```

   The server starts within ten seconds. You can also write `FREEREALMS_ACCEPT_TERMS=` and the date of the version in the file
   `.env` before you start it.
5. Invite people. Other commands go the same way:

   ```sh
   docker compose exec server freerealms-server invite pip
   docker compose exec server freerealms-server status
   ```

Open **UDP 20041**, **UDP 20042**, **TCP 20043** and **TCP 17782** (the card game and High Scores) in your provider's firewall, and nothing else. Docker bypasses `ufw`, so a rule there
doesn't close a port that Docker opened.

**Backup:** there are no automatic backups. Stop the server to make one:

```sh
docker compose stop
docker compose run --rm server backup
docker compose up -d
docker compose cp server:/data/backups ./my-backups
```

**"Two worlds are in /data"?** A restore was interrupted, and you have to choose which world to keep. Until you do, the server keeps restarting, so
stop it and open a shell in its folder:

```sh
docker compose logs --tail 30
docker compose stop
docker compose run --rm --entrypoint sh server
```

The log shows the steps for each world. In that shell, `freerealms-server doctor` shows them again. Type the `mv` lines for the
world you want, then `exit`, then `docker compose up -d`.

**Update:** always make a backup first, because nothing is undone automatically here. Write down the version you have:

```sh
docker compose exec server cat /opt/free-realms-server/VERSION
docker compose stop
docker compose run --rm server backup
docker compose build --pull --no-cache
docker compose up -d
docker compose logs -f
```

The first start of 0.8.0 or newer waits until you have accepted the terms, as in step 4. Nobody can play until then.

The build only accepts a release signed with our key. We don't publish a ready-made image. Never publish yours with your `import` folder or
volume, because they contain game files and secret keys.

**The new version doesn't work?** Go back to the old version and to the backup you made before the update. An old version may not be able to read newer saves,
so do both. Put the old version in the file `.env`, for example `VERSION=v0.6.0`, and use the folder that `backup` named:

```sh
docker compose stop
docker compose build --no-cache
docker compose run --rm server restore /data/backups/freerealms-backup-2026-12-23-120000
docker compose up -d
```

You lose everything that happened in the game since that backup. To update again later, remove the `VERSION=` line.

**Stop:** `docker compose stop` saves every character. It can take up to 90 seconds. Don't use `kill`.

**Delete everything:** `docker compose down --volumes` also deletes your players.
