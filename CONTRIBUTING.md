# Contributing to Enigma

Thank you for helping improve Enigma. This guide explains how to report problems, propose features, submit changes, and publish releases.

## Contents

- [Ways to Contribute](#ways-to-contribute)
- [Development Setup](#development-setup)
- [Contribution Workflow](#contribution-workflow)
- [Code Standards](#code-standards)
- [Pull Requests](#pull-requests)
- [Releases](#releases)
- [AI Usage](#ai-usage)
- [Licensing](#licensing)

## Ways to Contribute

| Contribution | Where to start |
|---|---|
| Report a bug | Open a **Bug report** issue with the problem, steps to reproduce, and gameserver output. |
| Request a feature | Search existing issues, then open a **Feature request**. |
| Fix or add something | Open or claim an issue before writing code. |
| Get setup help | Ask on [Discord](https://discord.gg/CQCT2jVHZP). |

Remove access tokens, account details, and other personal data from logs and captures before posting them.

## Development Setup

Follow [Building from Source](README.md#building-from-source) in the README. CI builds with the `nightly-2025-12-06` Rust toolchain, so use it if your local results differ:

```bash
rustup toolchain install nightly-2025-12-06
cargo +nightly-2025-12-06 build --release -p gameserver -p sdkserver -p muipserver
```

## Contribution Workflow

1. Open or claim an issue.
2. Update your local `dev` branch and create a branch from it:

   ```bash
   git fetch origin
   git switch -c fix/short-description origin/dev
   ```

3. Make one focused change.
4. Test it.
5. Open a pull request into `dev` and link the issue.

## Code Standards

- Follow the structure, naming, and style of the surrounding code.
- Add tests for new behavior and bug fixes, or explain why they are unnecessary.
- Do not include generated files, local configuration, databases, or game data unrelated to the change.

Before opening a pull request, run these checks and fix any problems your change introduces:

```bash
cargo fmt --all
cargo clippy --workspace --all-targets
cargo test --workspace
```

## Pull Requests

Complete the pull request template, including:

- **Issue:** the issue being addressed.
- **Change:** the root cause and the smallest fix that solves it.
- **Context:** logs, screenshots, or other evidence that helps the reviewer.
- **Validation:** the commands you ran and what you tested manually.

Keep the branch ready for review, and address feedback with further commits to the same branch.

## Releases

This section is for maintainers.

Land changes in `dev`. Do not commit directly to `main` or merge a `dev` pull request into `main` with GitHub's merge button. Promote a release by fast-forwarding `main` to the existing `dev` commit:

```powershell
git fetch origin
git push origin refs/remotes/origin/dev:refs/heads/main
```

Git rejects the push if `main` cannot fast-forward, preserving both branches without a force push. After a successful promotion, `dev` and `main` point to the same commit.

The **Build and Release** workflow then builds Linux, Windows, and Windows ARM bundles:

| Trigger | Result |
|---|---|
| Push to `main` | Pre-release named `Latest vN` |
| Push of a `v*` tag | Full release named after the tag |
| Manual run | Pre-release named `Latest vN` |

## AI Usage

AI use is fine. Verify the result before submitting and check the box in the pull request template.

## Licensing

By submitting a contribution, you agree to the contribution terms in [section 5 of the license](LICENSE.md#5-contributions). Only submit work you have the right to share.

Before opening a pull request:

- Keep existing copyright, license, and attribution notices.
- If you add code or assets written by someone else, confirm their terms allow it and record the source in [THIRD_PARTY.md](THIRD_PARTY.md). Say so in the pull request, including for AI-assisted code that you know copies an outside source.
- On your first contribution, you may add your name or GitHub handle to [CONTRIBUTORS.md](CONTRIBUTORS.md).
