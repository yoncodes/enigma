# Security Policy

## Contents

- [Supported Versions](#supported-versions)
- [Reporting a Vulnerability](#reporting-a-vulnerability)
- [What to Expect](#what-to-expect)
- [Scope](#scope)
- [Secure Server Setup](#secure-server-setup)
- [Contributor Guidelines](#contributor-guidelines)

## Supported Versions

Security fixes are made against the latest code. Older builds do not receive separate patches.

| Version | Supported |
|---|---|
| Latest release and latest source code | Yes |
| Older builds | No |
| Modified forks | No, contact the fork's maintainer |

## Reporting a Vulnerability

> [!CAUTION]
> Do **not** report vulnerabilities in public issues, pull requests, or Discord channels.

1. Open the repository's **Security** tab and select **Report a vulnerability**, if available.
2. Otherwise, message a maintainer privately through [Discord](https://discord.gg/CQCT2jVHZP). Ask for a private channel before sending details.

Please include:

- The affected component (`gameserver`, `sdkserver`, `muipserver`, or other).
- The version or commit, and your operating system.
- Steps to reproduce, using test accounts only.
- The impact, and a suggested fix if you have one.

> [!WARNING]
> Remove real passwords, tokens, email addresses, and player data from anything you send.

## What to Expect

These are targets for a volunteer project, not guarantees.

| Stage | Target |
|---|---|
| Acknowledgement | Within 7 days |
| Initial assessment | Within 14 days |
| Progress updates | At least every 14 days while open |

Please give us time to fix the problem before you disclose it publicly. We will credit reporters who want to be named.

## Scope

**In scope:** code in this repository and its build and release workflows, including authentication bypass, unauthorized GM commands, exposure of account data, injection, and crashes that can be triggered remotely.

**Out of scope:** the official game and its services, third-party projects such as `sonetto-patch` and `sonetto-data`, and gameplay bugs with no security impact.

Test only on servers you own or have permission to test.

## Secure Server Setup

> [!WARNING]
> By default, the GM panel (`muipserver`) listens on all network interfaces (`0.0.0.0`) and uses the token `1999`. Change both before running it on any shared network.

In `config.toml`, change only the lines below and keep the other settings in each section. The `[muip_gm]` host is already `127.0.0.1` by default, so make sure it stays that way.

```toml
[muip]
host = "127.0.0.1"
token = "replace-with-a-long-random-value"

[muip_gm]
host = "127.0.0.1"
```

> [!CAUTION]
> Never expose the GM panel or the internal GM port (`21101` by default) to the internet. A token alone is not enough protection.

- Open only the ports your players need.
- Use a VPN for remote access.
- Back up the database (`./db/sonetto.db` by default) and restrict who can read it.
- Keep your build up to date.
- Ask players to use a password they do not use anywhere else.

> [!TIP]
> Generate a strong token with `openssl rand -hex 32`.

## Contributor Guidelines

- Never commit secrets, databases, local configuration, or personal data.
- Do not log passwords, password hashes, or tokens.
- Require authorization on any new endpoint that reads player data or changes state.
- Validate client input, and use parameterized database queries.
- Review new dependencies and commit `Cargo.lock` changes.

> [!TIP]
> Run `git diff --staged` before every commit to catch secrets and unrelated files.
