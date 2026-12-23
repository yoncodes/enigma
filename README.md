# Enigma

<p align="center">
  <strong>A Rust-based server emulator for the PC version of Reverse: 1999.</strong><br>
  Community-developed, source-available, and free for non-commercial use.
</p>

<p align="center">
  <a href="https://github.com/yoncodes/enigma/actions/workflows/rust.yml">
    <img src="https://github.com/yoncodes/enigma/actions/workflows/rust.yml/badge.svg" alt="Build and Release">
  </a>
</p>

<p align="center">
  <strong>Current supported version: 4.0.0</strong><br>
  Steam and Global clients
</p>

---

## Table of Contents

- [Overview](#overview)
- [Requirements](#requirements)
- [Quick Start](#quick-start)
- [Building from Source](#building-from-source)
- [Logging In](#logging-in)
- [Configuration](#configuration)
- [Troubleshooting](#troubleshooting)
- [Project Structure](#project-structure)
- [Features](#features)
- [Known Limitations](#known-limitations)
- [MUIP Panel](#muip-panel)
- [Contributing](#contributing)
- [Acknowledgements](#acknowledgements)
- [Community](#community)
- [Disclaimer](#disclaimer)
- [License](#license)

---

## Overview

**Enigma** is a Rust server emulator for the PC version of *Reverse: 1999*.

The project is actively developed, and support for game systems and mechanics continues to expand. Some newer characters, stages, and events may rely on functionality that has not yet been implemented.

> [!TIP]
> Prefer a pre-built version? Visit the **[Releases](https://github.com/Everlasting-Arcade/enigma/releases)** page to download the available builds without compiling the project yourself.

---

## Requirements

| Requirement | Details |
|---|---|
| Game client | PC version of *Reverse: 1999* 4.0.0 (Steam or Global) |
| Game data | `excel2json` from [sonetto-data](https://gitlab.com/yoncodes/sonetto-data), including `explore_map.json` |
| Client patch | [sonetto-patch](https://github.com/yoncodes/sonetto-patch) |
| Build tools (source builds only) | Git and a Rust toolchain with Rust 2024 edition support (1.85 or newer) |

---

## Quick Start

Follow these steps to set up Enigma using the pre-built server files.

### 1. Download the server builds

Download the matching builds from the [Enigma Releases page](https://github.com/yoncodes/enigma/releases):

| File | Description |
|---|---|
| `gameserver` | Main game server |
| `sdkserver` | SDK server |
| `muipserver` | Optional GM panel server |

### 2. Extract the files

Extract the downloaded archives into the **same directory**.

### 3. Install the game data

Download [sonetto-data](https://gitlab.com/yoncodes/sonetto-data), then copy its `excel2json` folder into the `data` directory alongside the server files.

The resulting directory should include:

```text
data/
└── excel2json/
```

> [!IMPORTANT]
> Use a matching data snapshot that includes the exported `explore_map.json` table.

### 4. Install the client patch

Download [sonetto-patch](https://github.com/yoncodes/sonetto-patch).

Place the following files in the game directory:

- `launcher.exe`
- `sonetto.dll`

### 5. Start the servers

Start the server executables in the following order:

```bash
sdkserver
gameserver
muipserver
```

`muipserver` is optional and is only needed if you intend to use the GM panel.

### 6. Launch the game

Run the game using `launcher.exe`.

---

## Building from Source

Use this section if you want to compile Enigma yourself instead of downloading pre-built binaries.

### Prerequisites

- [Rust](https://rust-lang.org/tools/install)
- [Git](https://git-scm.com/)
- The [sonetto-data](https://gitlab.com/yoncodes/sonetto-data) repository

### Build instructions

**1. Clone the Enigma repository.**

```bash
git clone https://github.com/yoncodes/enigma.git
```

**2. Install Rust.**

If Rust is not already installed, follow the instructions on the [official Rust website](https://rust-lang.org/tools/install).

**3. Create a data directory.**

Inside the directory you intend to use for the server executables, create a folder named `data`.

**4. Clone the game data repository.**

```bash
git clone https://gitlab.com/yoncodes/sonetto-data.git
```

**5. Copy the exported data.**

Copy `sonetto-data/excel2json` into `data/excel2json`. Make sure the data includes the exported `explore_map.json` table.

**6. Compile the server binaries.**

From the Enigma repository directory, run:

```bash
cargo build --release -p gameserver -p sdkserver -p muipserver
```

The compiled executables will be placed in:

```text
target/release/
```

A release build also copies `common/Config.toml` to `target/release/config.toml`.

**7. Move the required files.**

Copy the executables, `config.toml`, and the `data` folder into the server directory you created earlier. Rebuilding overwrites `target/release/config.toml`, so keep your customized copy in the server directory.

**8. Start the servers.**

Start `sdkserver`, then `gameserver`, then (optionally) `muipserver`.

---

## Logging In

Open the game client and log in using an email address.

> [!WARNING]
> **Do not use the Register button.**
>
> If the account does not already exist, it will be created automatically when you log in.

![Enigma login screen](/images/r99-email.png)

---

## Configuration

Server settings are stored in `config.toml`. The server uses the file named by the `ENIGMA_CONFIG` environment variable if set; otherwise it looks in the current directory, then beside the executable.

| Section | Key | Default | Purpose |
|---|---|---|---|
| `[server]` | `host` | `127.0.0.1` | Server bind address |
| `[server]` | `http_port` | `21000` | HTTP port |
| `[server]` | `game_port` | `23301` | Game port |
| `[server]` | `skip_tutorial` | `false` | Skip the tutorial |
| `[muip]` | `host` | `0.0.0.0` | GM panel bind address |
| `[muip]` | `port` | `21100` | GM panel port |
| `[muip]` | `token` | `1999` | GM panel access token |
| `[muip_gm]` | `port` | `21101` | Internal GM command port |
| `[paths]` | `excel_data` | `./data/excel2json` | Game data location |
| `[database]` | `path` | `./db/sonetto.db` | SQLite database location |

> [!CAUTION]
> By default the GM panel listens on **all network interfaces** (`0.0.0.0`). If you only use it on this computer, set `[muip] host` to `127.0.0.1`. Always change the default token before exposing it to a network.

---

## Troubleshooting

| Problem | What to check |
|---|---|
| Server cannot find game data | `data/excel2json/` exists and `[paths] excel_data` points to it. |
| Errors about missing tables | Your data snapshot includes `explore_map.json` and matches the supported version. |
| Client does not connect | `sdkserver` and `gameserver` are running, the patch files are in the game directory, and you launched with `launcher.exe`. |
| GM panel does not work | `gameserver` was started first and `[muip_gm] enabled` is `true`. |

When reporting a problem, include your operating system, client version, steps to reproduce, and relevant server logs. Remove tokens and personal information first.

---

## Project Structure

| Crate | Area |
|---|---|
| `gameserver` | Main game server |
| `sdkserver` | SDK server |
| `muipserver` | GM panel server |
| `battle`, `battle_check`, `battle_preview` | Battle engine and related tools |
| `logic` | Game logic |
| `protocol` | Network protocol |
| `database` | Persistence |
| `config`, `config_codegen` | Game data configuration and code generation |
| `common` | Shared code and server configuration |

---

## Features

Enigma currently supports the following systems and functionality:

### Server and progression

- SQLite persistence with automatic database migrations
- Working tutorial
- Main Story and resource-stage progression
- Server-authoritative, data-driven battle engine

### Combat systems

- Battle cards and buffs
- Passives and damage calculations
- Battle waves and summons
- Battle replay support

### Characters and equipment

- Heroes
- Psychubes
- Skins
- Destiny stones
- Talents
- Teams

### Account and management systems

- Inventory and currencies
- Rewards, shops, and mail
- Sign-in and gacha systems
- Room and building systems
- Manufacture and character placement
- MUIP panel for granting resources and unlocking heroes, stages, or chapters

> [!NOTE]
> Feature availability and implementation completeness may vary. See [Known Limitations](#known-limitations) for current development gaps.

---

## Known Limitations

Enigma is still under active development. The following areas are known to be incomplete:

- **Battle mechanics:** Battle parity is still being expanded for unsupported skills and mechanics.
- **Tower:** Support is a work in progress.
- **Event modes:** Some event modes and Tower Compose settlement paths are incomplete.

Additional functionality may be added as development continues.

---

## MUIP Panel

The MUIP panel provides GM functionality, including tools for granting in-game resources and unlocking heroes, stages, or chapters.

### Starting the panel

1. Start `gameserver` first.
2. Start `muipserver`.
3. Open the following address in your browser:

```text
http://127.0.0.1:21100
```

### Default access token

The default token is:

```text
1999
```

You can change this token in `config.toml`.

> [!WARNING]
> If you keep the default token, anyone with access to the panel may be able to use its GM functionality. Change it in `config.toml` as appropriate for your setup.

---

## Contributing

Contributions are welcome.

Before submitting a pull request:

1. Open an issue to discuss the proposed change.
2. Follow the contribution instructions in [`CONTRIBUTING.md`](CONTRIBUTING.md).
3. Submit your pull request to the `dev` branch.

---

## Acknowledgements

Special thanks to the following contributors and projects:

- [Luotianyi-0712](https://github.com/Luotianyi-0712) — For the original script used to automate builds for new updates.
- [Yoshk4e](https://github.com/Yoshk4e) — For helping investigate the custom protocol required to log in to the original server.

---

## Community

Have questions or want to follow project discussions?

Join the **[Enigma Discord server](https://discord.gg/CQCT2jVHZP)**.

---

<p align="center">
  <img src="/images/logo.png" alt="GachaMemes logo" width="300">
</p>

---

## Disclaimer

Enigma is an unofficial, fan-made project. It is not affiliated with, endorsed by, or sponsored by the developers or publishers of *Reverse: 1999*. All game names, trademarks, characters, and assets belong to their respective owners, and no rights to them are granted by this project. This repository does not include the game client or its data tables; users obtain those separately. It does contain some material from the game, including a login screenshot and in-game announcement text, which remains the property of its owners. You are responsible for complying with the game's terms of service and the laws that apply to you.

---

## License

Copyright © 2026 Gacha Memes contributors. This notice covers only material owned by the contributors, not *Reverse: 1999* material or third-party and inherited code.

Materials owned by the Gacha Memes contributors are **source-available** under the [Gacha Memes Community Non-Commercial License](LICENSE.md).

| You may | You may not |
|---|---|
| Use, study, and modify the code | Sell the software or access to it |
| Share copies under the same license, with notices | Offer paid memberships, perks, or hosting |
| Run free community servers | Use project branding to imply official status |

This table is only a summary; [LICENSE.md](LICENSE.md) contains the governing terms. Third-party and inherited code remains under its owners' terms.
