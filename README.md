<p align="center">
  <img src="https://raw.githubusercontent.com/hthoene/soulshale/dev/docs/assets/logo.svg" width="96" alt="Soulshale logo">
</p>

<h1 align="center">Soulshale Tablist</h1>

<p align="center">
  <b>See how your server is doing in the player list.</b><br>
  A Soulshale plugin that shows memory, CPU and tick times below the list.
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
  <a href="#install">Install</a> ·
  <a href="#what-it-shows">What it shows</a> ·
  <a href="#settings">Settings</a> ·
  <a href="https://github.com/hthoene/soulshale-tablist/releases">Downloads</a>
</p>

Hold Tab, and every player sees a line like this below the player list:

> RAM 812 / 1536 MiB · CPU 0.4 / 1.5 cores

## Install

Players need nothing.

1. Download the `.soul` file from the [releases](https://github.com/hthoene/soulshale-tablist/releases). **Take the
   release with the same version as your server**; `/soulshale version` shows it. One file works on Linux,
   Windows and macOS (64-bit).
2. Put it into the `plugins/` folder of your server and restart the server.

**It works when** you see the line in the player list. The first numbers come 5 seconds after the start,
then new ones every 10 seconds.

## What it shows

| Value | Meaning |
|---|---|
| **RAM** | Memory in use. In a container or a service with a limit, it also shows the limit. |
| **CPU** | Processor cores used since the last update, and how many the server may use |
| **MSPT** (off by default) | Milliseconds for one step of the game. Below 50 the server keeps up. |

RAM and CPU are shown on Linux only. On Windows and macOS you see the tick time instead.

You can add a line above the list with `header`. The plugin has no commands.

## Settings

The first start writes `plugins/soulshale-tablist/config.toml`, where every setting is explained. Change what you
need and restart the server. 
<details>
<summary>All settings</summary>

| Key | Default | What |
|---|---|---|
| `interval` | `10` | Seconds between updates (5 to 3600). |
| `ram` | `true` | Show the memory (Linux). |
| `cpu` | `true` | Show the CPU (Linux). |
| `mspt` | `false` | Show the average tick time. |
| `header` | empty | Header above the list, with markup; empty = none. |

</details>

**In the browser:** with a panel such as [SoulPanel](https://github.com/hthoene/SoulPanel) you change the
settings on a page, with the explanation of each one beside it. They are written to `config.toml` and count
after a restart. Without a panel nothing changes.

## AI agents

An AI agent can read and change the settings for you. You need a plugin that connects AI agents to your
server; it finds these functions by itself:

| Function | What | Kind |
|---|---|---|
| `get_numbers` | The numbers players see now | reads |
| `get_settings` | The settings | reads |
| `change_settings` | Changes settings | changes |

Changed settings are written to `config.toml` with the limits of the table above and count after a
restart.

`change_settings` is locked for WebAssembly plugins until you allow it:
`/wasm grant <plugin> plugins.call.soulshale-tablist:tools`. Native and Paper plugins can always call it.

## More

- [Guide: server numbers in the player list](https://docs.soulshale.org/guides/tab-list-numbers)
- [Technical reference](https://github.com/hthoene/soulshale/blob/main/docs/tablist.md)
- Questions: [Discord](https://discord.soulshale.org)
- Problems: [issues](https://github.com/hthoene/soulshale-tablist/issues)

<details>
<summary>Check a download</summary>

Each release has the checksums `SHA256SUMS`, a Sigstore signature of them and a build provenance attestation:

```sh
sha256sum -c SHA256SUMS
cosign verify-blob --bundle SHA256SUMS.sigstore.json \
  --certificate-identity https://github.com/hthoene/soulshale-tablist/.github/workflows/release.yml@refs/heads/main \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com SHA256SUMS
gh attestation verify soulshale-*-tablist.soul --repo hthoene/soulshale-tablist
```

</details>

<details>
<summary>Build it yourself</summary>

```sh
cargo build --locked --release
```

The toolchain is pinned in `rust-toolchain.toml`; the plugin SDK `soulshale-plugin` is pinned to
a commit of [Soulshale](https://github.com/hthoene/soulshale) in `Cargo.toml`. Put `plugin.toml`
and the library from `target/release/` (`libsoulshale_tablist.so`, `soulshale_tablist.dll` or
`libsoulshale_tablist.dylib`) into `plugins/soulshale-tablist/` of the server folder.

</details>

## License

Licensed under the [Apache License, Version 2.0](LICENSE); see [NOTICE](NOTICE).

Soulshale is not an official Minecraft product and is not approved by or associated with Mojang
or Microsoft.
