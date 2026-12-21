# Enigma
 
### Current supported version: **4.0.0 Steam & Global client.**
 
[![Build and Release](https://github.com/yoncodes/enigma/actions/workflows/rust.yml/badge.svg)](https://github.com/yoncodes/enigma/actions/workflows/rust.yml)
 
---
 
## What is Enigma?
 
Enigma is a Rust server emulator for the PC version of *Reverse: 1999*.
 
The project is still under active development. Added support for certain game mechanics, but newer heroes, stages, and events may use things that have not been implemented yet.
 
---
 
> [!TIP]
> Head to the **[Release](https://github.com/Everlasting-Arcade/enigma/releases)** section for pre-build versions, so you don't need to do anything manually.
 
---
 
## How to login
 
Login using an email address in the game client (**DO NOT USE THE REGISTER BUTTON**, if the account doesn't exist it will be created automatically).
 
![login image](/images/r99-email.png)
 
---
 
## Features
 
- SQLite persistence with automatic migrations
- Tutorial works now
- Main story and resource-stage progression
- Server-authoritative, data-driven battle engine
- Battle cards, buffs, passives, damage, waves, summons, and replay support
- Heroes, psychubes, skins, destiny stones, talents, and teams
- Inventory, currency, rewards, shops, mail, sign-in, and gacha
- Room, buildings, manufacture, and character placement
- MUIP panel for granting resources and unlocking heroes, stages, or chapters
 
---
 
## Known limitations
 
- Battle parity is still being expanded for unsupported skills and mechanics.
- Tower support (wip)
- Some event modes and Tower Compose settlement paths are incomplete.
 
 
---
 
## MUIP
 
Start `gameserver` before `muipserver`, then open:
 
```text
http://127.0.0.1:21100
```
 
The default token is `1999`. Change it in `config.toml` 
 
You can use this to get all the currency and items in the game
 
---
 
## Contributing
 
Open an issue first, then submit a pull request into `dev`. See
[CONTRIBUTING.md](CONTRIBUTING.md) for the contribution steps.
 
---
 
## Thanks
 
- Using [Luotianyi-0712](https://github.com/Luotianyi-0712) original script to auto build new updates
 
- [Yoshk4e](https://github.com/Yoshk4e) for helping on figuring the custom protocol needed to login on the original server
 
---
 
## Discord
 
Join the [Discord](https://discord.gg/CQCT2jVHZP).
 
---
 
<p align="center">
  <img src="/images/GachaMemes-logo.png" alt="GachaMemes logo" width="300">
</p>
 
