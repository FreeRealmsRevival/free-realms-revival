# Microsoft Azure

Read [Rent a server for your realm](README.md) first and do its steps 1 to 3.

> **Not tested at this provider yet.** The steps and names come from its documentation, as of December 23, 2026.
> If something looks different there, please [tell us](https://github.com/FreeRealmsRevival/free-realms-revival/issues).

**Choose:** Standard_B1ms (1 processor, 2 GB) with a 32 GB Standard SSD. **Price:** about $21 per month in East US: $15.10 for the
computer, $3.65 for its address, $2.40 for the disk. B2als_v2 (2 processors, 4 GB) comes to about $33.50. Heavy traffic costs extra.
([Azure's price list](https://prices.azure.com/api/retail/prices), December 23, 2026)

## Create the computer

1. Open [portal.azure.com](https://portal.azure.com) and choose **Virtual machines** > **Create**.
2. **Basics:**
   - Resource group: **Create new**, named `free-realms`. Everything goes in it, so you can delete it all at once.
   - Region: near your players. Image: **Ubuntu Server 24.04 LTS - x64**. Size: **B1ms**.
   - Sign in with an **SSH public key**, user name `ubuntu`, **Use existing public key**: the public line of your key.
   - Public inbound ports: **None**.
3. **Disks:** Standard SSD.
4. **Networking:** keep the new public IP, and make sure it's **Static**.
5. **Advanced** > **Custom data**: paste all of [cloud-init.yaml](../../packaging/cloud/cloud-init.yaml).
6. Create it. Then open the computer > **Networking** and add these inbound rules:

   | Source | Protocol | Destination port |
   |---|---|---|
   | Any | UDP | 20041-20042 |
   | Any | TCP | 20043 |
   | Any | TCP | 17782 |
   | your own home address ([what is it?](https://checkip.amazonaws.com)) | TCP | 22 |

7. Copy its public IP address.

Continue with [step 5](README.md#5-start-your-realm).

## Budget alert

Open the resource group `free-realms` > **Budgets** > **Add**. Type `25` per month, a warning at 80%, and your email address. The alert only sends you an email. It
doesn't stop the charges.

## Delete everything

Open the resource group `free-realms` > **Delete resource group**, and type its name. This deletes the computer, disk, address and firewall together.
Just choosing "Stop" isn't enough: the disk and the address still cost money.
