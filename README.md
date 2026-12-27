<div align="center">

<img src="assets/logo/logo.svg" width="112" alt="River Logs logo">

<h1>River Logs</h1>

Follows several log files and commands at once and merges them into one stream.

[Website](https://river-logs.nafru.com/en/) | [Download](https://github.com/0furkancolak/river-logs/releases/latest) | [Sponsor](https://github.com/sponsors/nafrucom)

English | [Türkçe](README.tr.md) | [Deutsch](README.de.md)

[![Release](https://img.shields.io/github/v/release/0furkancolak/river-logs)](https://github.com/0furkancolak/river-logs/releases/latest)
[![CI](https://github.com/0furkancolak/river-logs/actions/workflows/ci.yml/badge.svg)](https://github.com/0furkancolak/river-logs/actions/workflows/ci.yml)
[![Licence: Apache-2.0](https://img.shields.io/badge/licence-Apache--2.0-blue)](LICENSE)

</div>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/ekran-koyu.png">
  <source media="(prefers-color-scheme: light)" srcset="docs/ekran.png">
  <img src="docs/ekran.png" alt="The River Logs window: sources, levels and search at the left, a chart of lines per minute above the merged log table, and the fields of the selected error below it. The logs are invented.">
</picture>

## The problem it solves

One request passes through three services, and each of them writes its own file. You open three terminals and match the times by eye. When a log rotates, the view goes quiet, and an `ssh` connection that ended does not mention the lines you missed.

River Logs reads files and commands together and shows one stream in which every line carries the name of its source. You filter it by level, text or a field such as `status=500`. It works in the terminal, in a window and as plain output for scripts.

## Features

- **Files, pipes and commands.** Sources are local files, the standard input and commands such as `ssh host journalctl -f`.
- **JSON and logfmt.** It reads JSON lines and `key=value` pairs, filters by field and shows fields as columns.
- **Filters.** Text, regular expression, level, field value and time range. A filter can be saved under a name.
- **Stack traces stay whole.** Lines that belong together form one entry, and lines of the same pattern can be grouped.
- **Rotation and lost connections.** It follows rotated and shortened files and restarts a command that ended.
- **Order of arrival or of time.** `--sort` orders the lines of all sources by their time stamps.
- **Highlights and alerts.** Mark a text in colour, or be told when a new line contains it.
- **Compressed logs.** Older files that were packed as `.gz` can be read too.

## Install

**macOS** (13 or later, Apple Silicon and Intel), with [Homebrew](https://brew.sh). The command for the terminal comes with the app:

```sh
brew install --cask 0furkancolak/tap/river-logs
```

**Windows** (x86_64), with [Scoop](https://scoop.sh):

```powershell
scoop bucket add 0furkancolak https://github.com/0furkancolak/scoop-bucket
scoop install river-logs
```

**Installers** are on the [page of the latest release](https://github.com/0furkancolak/river-logs/releases/latest): `.dmg` for macOS, `setup.exe` for Windows and `.deb` for Debian and Ubuntu (x86_64). A `.tar.gz` for other Linux distributions and `SHA256SUMS` are there as well. The Mac package is signed and approved by Apple. The Windows files are not signed, so Windows warns when you open a copy that you downloaded yourself.

**From source**, with Rust 1.101 or newer:

```sh
git clone https://github.com/0furkancolak/river-logs
cd river-logs
cargo install --path . --locked                  # terminal only
cargo install --path . --locked --features gui   # with the window
```

On Linux, building the window needs `libxkbcommon-x11-dev`, `libwayland-dev` and `libfontconfig-dev`.

## Quick start

```sh
river-logs api.log worker.log                              # follow two files
river-logs app.log --level warn --filter timeout           # by level and text
river-logs api.log --where status=500 --columns status,duration_ms
kubectl logs -f pod/api | river-logs - app.log             # a pipe and a file
river-logs --gui --config sources.toml                     # the window, with sources from a file
```

Commands are defined in a TOML file. River Logs starts them again when they end:

```toml
[[source]]
name = "worker"
file = "worker.log"

[[source]]
name = "api"
command = ["ssh", "-o", "BatchMode=yes", "host", "journalctl", "-f", "-n", "50"]

[[alert]]
pattern = "payment failed"
```

Without sources, `river-logs --gui` asks which files to open. The most useful keys:

| Window | Terminal | What it does |
| --- | --- | --- |
| `Space` | `Space` | Pause, or return to the newest line |
| `Cmd+F` | `/` | Edit the text filter |
| `E`, `Shift+E` | `e`, `E` | Next and previous error |
| `Cmd+G` | `g` | Group lines of the same pattern |
| `Cmd+Shift+T` | `o` | Switch between order of arrival and of time |
| `Enter` | `j` or `k`, then `Enter` | Show the details of a line |

On Linux and Windows it is `Ctrl` instead of `Cmd`. In the terminal, `?` lists all keys.

## Limits

- Lines are merged in order of arrival unless you ask for `--sort`, which works on the screen and in the window but not in plain output.
- Time stamps without a time zone count as UTC. A source that writes local time looks shifted beside the others.
- Commands have no terminal, so `ssh` cannot ask for a password. You need to sign in with a key.
- On Windows the tests run on a Windows Server 2022 machine of GitHub, and a picture of the window was checked there. Nobody has used it there by hand. The file dialog, the clipboard and `ssh` sources are untried there.
- The present window has not been run on Linux yet, only its predecessor on X11. Wayland is untried.
- On macOS it was tried on an Apple M4 with macOS 27.3. The Intel half of the Mac package was only started with Rosetta, never used on a real Intel Mac. `ssh` sources, choosing a file in the system dialog and VoiceOver are untried.
- At most 64 sources are followed, and lines are cut after 16 KiB.

The [full list](docs/usage.md#limits) is in the reference.

## Documentation

- [Full reference](docs/usage.md): every option and key, how it works, how it was checked, all limits
- [Changelog](CHANGELOG.md)
- `river-logs --help` shows the options in the terminal

## Contributing

Bug reports and ideas are welcome as an [issue](https://github.com/0furkancolak/river-logs/issues). Before a pull request, please run `cargo test --locked`. The tests of the window also need `--features gui`. Please report security problems privately, as described in [SECURITY.md](SECURITY.md). For everything else there is the [Nafru contact page](https://nafru.com/en/contact).

## Support

If River Logs saves you time, you can support its development through [GitHub Sponsors](https://github.com/sponsors/nafrucom). Every feature stays free either way.

## Licence

[Apache-2.0](LICENSE). The licences of third party software are in [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt). Made by [Nafru](https://nafru.com/en).
