# Amazon Web Services (AWS)

Read [Rent a server for your realm](README.md) first and do its steps 1 to 3.

> **Not tested at this provider yet.** The steps and names come from its documentation, as of December 23, 2026. The
> Terraform files passed `terraform validate`, but nobody has run `terraform apply` with them.
> If something looks different there, please [tell us](https://github.com/FreeRealmsRevival/free-realms-revival/issues).

| | Way 1: Lightsail | Way 2: EC2 with Terraform |
|---|---|---|
| For | everyone | people who are comfortable with files and commands |
| Choose | Linux, 2 GB, with public IPv4 | t3.small, 2 GB |
| Price per month | **$12**, with 3,000 GB of traffic | about **$20**: $15.20 computer, $3.65 address, $1.60 disk. More than 100 GB of traffic costs extra |

Sources, December 23, 2026: [Lightsail bundles](https://docs.aws.amazon.com/lightsail/latest/userguide/amazon-lightsail-bundles.html),
[t3.small in the USA](https://instances.vantage.sh/aws/ec2/t3.small), [addresses](https://aws.amazon.com/vpc/pricing/),
[disks](https://aws.amazon.com/ebs/pricing/) (at $0.08 per GB). Other regions can cost more.

> **A new AWS account starts on the free plan if you choose it.** That plan ends after six months, or sooner if you use up its credits. Then AWS
> closes the account and you lose access to your server and players. You have 90 days to switch to the paid plan before everything is deleted. To
> keep your realm, choose **Upgrade plan** before the free plan ends, and download a backup.
> ([AWS](https://docs.aws.amazon.com/awsaccountbilling/latest/aboutv2/free-tier-plans.html), December 23, 2026)

## First: the budget alert

Open **Billing and Cost Management** > **Budgets** > **Create budget**. Choose **Use a template**, then **Monthly cost budget**. Type
`20` and your email address. The alert only sends you an email. It doesn't stop the charges.

## Way 1: Lightsail

1. Open [lightsail.aws.amazon.com](https://lightsail.aws.amazon.com) and choose **Create instance**:
   - Region: near your players. **Linux/Unix** > **OS Only** > **Ubuntu 24.04**.
   - SSH key: upload your `id_ed25519.pub`. If AWS doesn't accept it, make a new key there and download it. Then add `-i THAT-FILE` to
     `scp` and `ssh` in step 5.
   - Leave **Add launch script** empty. It's for a different kind of script.
   - Plan: the one for $12, with a public IPv4 address.
2. Open **Networking** > **Create static IP**, and attach it to your instance. It's free as long as it's attached.
3. Open your instance > **Networking**. In the **IPv4 firewall**:
   - add **Custom**, **UDP**, `20041-20042`;
   - add **Custom**, **TCP**, `20043`;
   - add **Custom**, **TCP**, `17782` (the card game and High Scores);
   - change **SSH** to only your own home address ([what is it?](https://checkip.amazonaws.com));
   - delete the rule for **HTTP**.

   In the **IPv6 firewall**, delete all rules.

Continue with [step 5](README.md#5-start-your-realm). Use the static address and follow "No box for cloud-init?".

### Delete everything

Delete the instance, then **Networking** > the static IP > **Delete**. It costs money when it isn't attached. Delete your snapshots too.

## Way 2: EC2 with Terraform

You need [Terraform](https://developer.hashicorp.com/terraform/install), the
[AWS command line](https://docs.aws.amazon.com/cli/latest/userguide/getting-started-install.html), signed in, and a copy of this repository.

```sh
cd packaging/cloud/terraform/aws
terraform init
terraform apply -var region=us-east-1 -var my_ip=YOUR-HOME-ADDRESS -var "server_name=My Realm"
```

Read the list it shows, then type `yes`. It creates one computer, one permanent address and a firewall. SSH is open only for
`my_ip`, or for nobody if you leave that out. The computer has no rights in your AWS account. Terraform writes a file
`terraform.tfstate`. Keep it: you need it to change or delete things later. It contains your home address, but no password or key.

Continue with [step 5](README.md#5-start-your-realm).

**Did your home address change, or are you done with SSH?** Run `terraform apply` again with another `my_ip`, or `my_ip=`.

**Do you have a new SSH key?** Add its public line to `~/.ssh/authorized_keys` on the server while the old key still works. Terraform only uses the key
to make a new computer.

**Terraform says `Instance cannot be destroyed`?** Good: your change would have deleted the computer with your players. Undo the change. For
example, you can't change the region later.

### Delete everything

Download a backup first, because this deletes the disk with your players. In `main.tf`, change `prevent_destroy = true` to `false`. Then run
`terraform destroy` with the same `-var` options.
