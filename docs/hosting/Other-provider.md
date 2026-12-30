# Any other provider, or a computer at home

Read [Rent a server for your realm](README.md) first and do its steps 1 to 3.

> **Never tried.** Nobody has set up a server at a provider that has no page here. This page says what the installer needs,
> so that you can check it before you pay. Whether it works for you or not, please
> [tell us](https://github.com/FreeRealmsRevival/free-realms-revival/issues).

## Before you pay

Ask the provider, or look at its price page. All of these must be true:

- **A whole virtual computer** ("VPS", "cloud server", "virtual machine"), where you can become `root`. Web hosting and
  "game server" panels cannot run it.
- **Ubuntu 24.04**, on an **Intel or AMD** processor (x86-64).
- **2 GB of memory** or more and 20 GB of disk. See [how much it needs](README.md#how-much-it-needs) for more players.
- **An IPv4 address of its own.** Some cheap offers have only IPv6, or share one address and give you a few ports: players could
  not join.
- **Its firewall can open UDP**, not only TCP.
- **You can delete it yourself**, and you know what it costs each month with the address, the disk and the traffic.

A protection against attacks ("DDoS protection") sometimes takes the game's UDP packets for an attack. If everybody loses the
connection after a few minutes, ask the provider about UDP 20041 and 20042.

## Make the computer

1. Choose Ubuntu 24.04 and a place near your players.
2. Give it the public line of your key ("SSH key").
3. If there is a box called "user data", "cloud-init" or "custom data", paste all of
   [cloud-init.yaml](../../packaging/cloud/cloud-init.yaml). If there is none, use the two lines under **No box for cloud-init?** in
   [step 5](README.md#5-start-your-realm).
4. Open these ports for incoming connections in the provider's firewall. Some have none: then the one on your server does it, which
   the installer sets up.

   | Protocol | Port | Who |
   |---|---|---|
   | UDP | 20041-20042 | everyone (`0.0.0.0/0`) |
   | TCP | 20043 | everyone |
   | TCP | 17782 | everyone |
   | TCP | 22 | your own home address ([what is it?](https://checkip.amazonaws.com)) |

5. Copy its IPv4 address and go on with [step 5](README.md#5-start-your-realm). The name you sign in with depends on the provider. It's usually `root`, `ubuntu` or
   `debian`, and the provider shows it.

## It runs, but nobody can join

Go through these in order:

1. On the server: `freerealms-server doctor`. It names what is wrong there.
2. On the server: `sudo ufw status`. The four ports above must be listed.
3. In the provider's firewall: is it **UDP** for 20041 and 20042? This is the usual mistake.
4. Does the invite hold the address that the provider shows? If not: `sudo free-realms-install --address RIGHT-ADDRESS`, then send
   new invites.

## A computer at home

This works with an old PC, too, if it has Ubuntu 24.04, an Intel or AMD processor and 4 GB of memory. Install it by hand as in step 3. In your
router, send the four ports ("port forwarding") to that computer, but **never port 22**. Three things to know:

- Your friends see your home address. If you do not want that, use Tailscale ([Staying safe](README.md#staying-safe)).
- Many homes get a new address now and then. After that, run `sudo free-realms-install --address NEW-ADDRESS` and send new invites.
- Some connections, mostly mobile ones, have no address of their own ("CGNAT"). Then only Tailscale works.

## Delete everything

Download one last backup. Then delete the computer, its disk, its snapshots, and its address, because each one can cost money on its own. Check
the bill a few days later.
