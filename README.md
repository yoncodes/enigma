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
  <img src="/images/logo.png" alt="GachaMemes logo" width="300">
</p>

---

## License

## Gacha Memes Community Non-Commercial License

**Copyright (c) 2026 Gacha Memes contributors**

All rights reserved, subject to the permissions below.

## 1. Purpose

Gacha Memes is intended to be a free community project. This license allows people to use, study, modify, and share covered project materials for non-commercial purposes.

## 2. Permissions

For project materials owned by the Gacha Memes copyright holders and covered by this license, you are permitted to:

- Download and use the project free of charge.
- View, study, and modify the source code.
- Share original or modified copies for non-commercial purposes.
- Create and operate free community servers.
- Submit modifications and improvements through GitHub pull requests.
- Fork the project for personal, educational, or community use.

## 3. Restrictions

You may not use covered materials for commercial purposes without prior written permission from the relevant copyright holder.

Commercial purposes include:

- Selling the software or copies of it.
- Charging users for access to a server running the covered software.
- Offering paid subscriptions, memberships, or premium access based on the covered software.
- Operating a paid hosting service using the covered software.
- Redistributing the covered software as part of a paid product or service.

Receiving permission to use the software for non-commercial purposes does not grant permission to use Gacha Memes branding or trademarks.

## 4. Modifications and Distribution

You may modify and redistribute covered materials for non-commercial purposes, provided that you:

- Include this license with redistributed copies.
- Preserve applicable copyright and attribution notices.
- Clearly identify significant modifications.
- Do not claim that your modified version is the official Gacha Memes project.
- Do not remove notices identifying material that is subject to a different license.

## 5. Contributions

Contributions submitted through pull requests are welcome.

Unless a separate written agreement says otherwise, contributors retain copyright in their own contributions. By submitting a contribution, you grant the project maintainers permission to review, incorporate, modify, and distribute that contribution as part of the project, subject to the applicable licensing terms.

Contributors must have the right to submit the material they contribute.

## 6. Third-Party and Inherited Code

This license applies only to materials for which the Gacha Memes copyright holders have the necessary rights to grant these permissions and restrictions.

Code, assets, or other materials inherited from the original Enigma project or other third parties may be subject to separate copyright ownership or licensing conditions.

Nothing in this license overrides or removes rights granted by another applicable license or permission.

Where no permission to relicense inherited material has been obtained, this license does not grant additional rights to that material.

## 7. No Warranty

The software is provided "AS IS", without warranties or conditions of any kind, express or implied, to the extent permitted by applicable law.

The copyright holders and contributors are not liable for claims, damages, or other liabilities arising from the use or distribution of the software, except where liability cannot legally be excluded.

## 8. Permission for Commercial Use

Requests for commercial use of materials covered by this license must be submitted to the relevant copyright holder and approved in writing before such use.

## 9. Termination

If you violate the terms of this license, the permissions granted to you for the affected materials terminate to the extent permitted by applicable law.

## 10. Governing Law

This license is subject to applicable copyright laws and other applicable laws.

---

**Gacha Memes is a community project. Keep it free, share improvements, and help the community grow.**
