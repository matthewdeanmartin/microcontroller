# Homelab

Finds every device and website on your home network and keeps a directory of them. You click **Scan**, and it lists what
answered, with working links, certificates and your own notes.

It is a small Node.js service with an Angular page. It runs on your PC and only your PC can open it.

## Install

You need [Node.js](https://nodejs.org/) 24.15 or newer.

```sh
cd apps/homelab
npm install
npm start           # http://127.0.0.1:4201, building the page the first time
```

## Use

1. Choose your Wi-Fi or Ethernet network and click **Scan network**.
2. **Online web services** shows everything with a web page. **Only ping** shows devices that answered with nothing else.
3. Open a device to see its names, addresses and certificate, and to add a label or notes.
4. Use **Export JSON** for a backup. Your notes are stored in this browser only.

The list starts with the author's own `.local` names. They will be offline for you, and you can ignore them.

[How it scans, and what the labels mean](docs/how-it-works.md)

## Prior art

- **[NetAlertX](https://github.com/netalertx/NetAlertX)** watches a network all the time and warns you about new devices.
  Homelab only looks when you click.
- **[Homepage](https://gethomepage.dev/)** and **[Homarr](https://homarr.dev/)** are polished dashboards for services you
  list yourself. Homelab's job is finding them.

## Limits

- Sleeping devices, firewalls and guest Wi-Fi hide things from it.
- It scans private IPv4 networks only, and checks common ports, not all of them.
- "Online" means it answered the last scan.
- Notes belong to one browser and one address. Another browser starts empty.
- Scan only networks you are allowed to.
