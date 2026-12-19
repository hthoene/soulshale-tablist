<p align="center">
  <img src="https://raw.githubusercontent.com/hthoene/soulshale/dev/docs/assets/logo.svg" width="96" alt="Soulshale logo">
</p>

<h1 align="center">Soulshale Tablist</h1>

<p align="center">
  <b>Live server numbers in the tab list.</b><br>
  A native Soulshale plugin that shows RAM, CPU and tick time in every player's tab-list footer.
</p>

<p align="center">
  <a href="https://github.com/hthoene/soulshale-tablist/actions/workflows/check.yml?query=branch%3Amain"><img src="https://img.shields.io/github/actions/workflow/status/hthoene/soulshale-tablist/check.yml?branch=main&label=check&logo=github" alt="Check status on main"></a>
  <a href="https://github.com/hthoene/soulshale-tablist/releases"><img src="https://img.shields.io/github/v/release/hthoene/soulshale-tablist?include_prereleases&sort=semver&label=release" alt="Latest release"></a>
  <img src="https://img.shields.io/badge/plugin%20API-1.0-dea584" alt="Plugin API 1.0">
  <a href="LICENSE"><img src="https://img.shields.io/github/license/hthoene/soulshale-tablist?color=blue" alt="License: Apache 2.0"></a>
</p>

<p align="center">
  <a href="https://github.com/hthoene/soulshale"><img src="https://img.shields.io/badge/server-Soulshale-e2ac3f" alt="Soulshale"></a>
  <a href="https://docs.soulshale.org"><img src="https://img.shields.io/badge/docs-docs.soulshale.org-e2ac3f" alt="Documentation"></a>
  <a href="https://discord.soulshale.org"><img src="https://img.shields.io/badge/Discord-join-5865f2?logo=discord&logoColor=white" alt="Discord"></a>
</p>

<p align="center">
  <a href="#features">Features</a> ·
  <a href="#installation">Installation</a> ·
  <a href="#configuration">Configuration</a> ·
  <a href="#building-from-source">Building</a> ·
  <a href="https://github.com/hthoene/soulshale-tablist/releases">Downloads</a>
</p>

For server owners who want to see at a glance how their server is doing. Every player's tab list
(the player list shown while Tab is held) gets a footer like this:

> RAM 812 / 1536 MiB · CPU 0.4 / 1.5 cores

## Features

- **RAM**: on Linux in its own control group (a systemd service, a Docker container), the group's
  memory in use without inactive file cache, against its limit (`memory.max`); otherwise the
  server process's resident memory.
- **CPU**: the cores used on average since the last update, against the control group's CPU quota
  (`cpu.max`), else the machine's cores.
- **MSPT** (off by default): the average milliseconds per tick over the last 100 ticks.
- **Never empty:** RAM and CPU are read on Linux only; elsewhere, or with both turned off, the
  footer shows the tick time.
- **Optional header** above the list, with markup (`<gold>`, `<bold>`, ...).
- **No work per tick:** it updates on a timer and sends the latest numbers to every player who
  joins. Sleep-safe: the server may sleep with it loaded while nobody is online.

## Installation

1. Download `soulshale-<version>-mc<minecraft>-tablist.soul` from the
   [releases](https://github.com/hthoene/soulshale-tablist/releases) whose version matches your
   Soulshale server (tag `v<version>+mc<minecraft>`). One package holds the plugin for Linux
   (x86_64, arm64), Windows (x86_64) and macOS (arm64, x86_64).
   Releases start with Beta.35; through Beta.34 the package is in the
   [server release](https://github.com/hthoene/soulshale/releases).
2. Put it into the server's `plugins/` folder and restart the server. The first numbers appear
   5 seconds after the start, then every `interval` seconds.

Plugins need `plugins.enabled` (on by default). On Linux the server starts `soulshale-gnu` for
them, which the server's release archive holds.

### Verify a download

Each release has `SHA256SUMS`, a keyless Sigstore signature of it and a build provenance
attestation:

```sh
sha256sum -c SHA256SUMS
cosign verify-blob --bundle SHA256SUMS.sigstore.json \
  --certificate-identity https://github.com/hthoene/soulshale-tablist/.github/workflows/release.yml@refs/heads/main \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com SHA256SUMS
gh attestation verify soulshale-*-tablist.soul --repo hthoene/soulshale-tablist
```

## Configuration

`plugins/soulshale-tablist/config.toml` is written with every key and its explanation on the
first start. Changes take effect after a restart.

| Key | Default | What |
|---|---|---|
| `interval` | `10` | Seconds between updates (5 to 3600). |
| `ram` | `true` | Show the memory (Linux). |
| `cpu` | `true` | Show the CPU (Linux). |
| `mspt` | `false` | Show the average tick time. |
| `header` | empty | Header above the list, with markup; empty = none. |

Details: [tab-list guide](https://github.com/hthoene/soulshale/blob/dev/docs/tablist.md).

The plugin has no commands.

## Building from source

```sh
cargo build --locked --release
```

The toolchain is pinned in `rust-toolchain.toml`; the plugin SDK `soulshale-plugin` is pinned to
a commit of [Soulshale](https://github.com/hthoene/soulshale) in `Cargo.toml`. Put `plugin.toml`
and the library from `target/release/` (`libsoulshale_tablist.so`, `soulshale_tablist.dll` or
`libsoulshale_tablist.dylib`) into `plugins/soulshale-tablist/` of the server folder.

## License

Licensed under the [Apache License, Version 2.0](LICENSE); see [NOTICE](NOTICE).

Soulshale is not an official Minecraft product and is not approved by or associated with Mojang
or Microsoft.
