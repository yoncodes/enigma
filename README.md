# Enigma

<p align="center">
  <strong>A Rust-based server emulator for the PC version of Reverse: 1999.</strong>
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
- [Quick Start](#quick-start)
- [Building from Source](#building-from-source)
- [Logging In](#logging-in)
- [Features](#features)
- [Known Limitations](#known-limitations)
- [MUIP Panel](#muip-panel)
- [Contributing](#contributing)
- [Acknowledgements](#acknowledgements)
- [Community](#community)

---

## Overview

**Enigma** is a Rust server emulator for the PC version of *Reverse: 1999*.

The project is actively developed, and support for game systems and mechanics continues to expand. Some newer characters, stages, and events may rely on functionality that has not yet been implemented.

> [!TIP]
> Prefer a pre-built version? Visit the **[Releases](https://github.com/Everlasting-Arcade/enigma/releases)** page to download the available builds without compiling the project yourself.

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

Copy `common/Config.toml` beside the executables and rename the copy to `config.toml`.

**7. Move the required files.**

Copy the compiled files and the required configuration and data folders into the server directory you created earlier.

**8. Start the servers.**

Launch the server executables to start Enigma.

---

## Logging In

Open the game client and log in using an email address.

> [!WARNING]
> **Do not use the Register button.**
>
> If the account does not already exist, it will be created automatically when you log in.

![Enigma login screen](/images/r99-email.png)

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
  <img src="/images/GachaMemes-logo.png" alt="GachaMemes logo" width="300">
</p>
