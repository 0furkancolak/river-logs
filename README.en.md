<img src="assets/logo/logo.svg" width="128" alt="river-logs logo">

# river-logs

[Türkçe](README.md)

Follows several log files and commands at once and merges them into one stream, in the terminal or in a window.

![The river-logs window with invented sample logs](docs/ekran.png)

Dark appearance: [docs/ekran-koyu.png](docs/ekran-koyu.png)

- Sources are local files, the standard input and commands such as `ssh host journalctl -f`.
- Reads JSON lines and `key=value` pairs; filters by text, regular expression, level, field value and time range.
- Keeps stack traces together, groups lines of the same pattern, highlights text and alerts.
- Survives log rotation, reads `.gz` files and restarts commands that ended.
- Prints plain lines when there is no terminal.

## Install

**macOS**, with [Homebrew](https://brew.sh). The package runs on Apple Silicon and Intel:

```sh
brew install --cask 0furkancolak/tap/river-logs
```

The package for **Linux** is on the Releases page.

**Windows**, with [Scoop](https://scoop.sh):

```powershell
scoop bucket add 0furkancolak https://github.com/0furkancolak/scoop-bucket
scoop install river-logs
```

Installers are on [the page of the latest release](https://github.com/0furkancolak/river-logs/releases/latest): `.dmg` for Mac, `-setup.exe` for Windows, `.deb` for Debian and Ubuntu. The Windows file is not signed, so Windows warns when it is opened.

The packages can also be downloaded by hand from the
[Releases](https://github.com/0furkancolak/river-logs/releases) page. All of them contain the window.

- **macOS (Apple Silicon and Intel):** unzip and move `river-logs.app` to Applications. A double click opens the window and
  asks for files. The package is signed and approved by Apple.
- **Linux (x86_64):** unpack, copy `river-logs` to `~/.local/bin` and the content of `share` to `~/.local/share`.
  The window needs a Vulkan driver.
- **Windows (x86_64):** unzip and copy `river-logs.exe` to a folder on your `PATH`. A double click opens the window.
  The package is not signed, so Windows warns when a copy downloaded by hand is opened.

From source, with Rust 1.101 or newer:

```sh
cargo install --path . --locked                  # terminal
cargo install --path . --locked --features gui   # terminal and window
```

On Linux, building the window needs `libxkbcommon-x11-dev`, `libwayland-dev` and `libfontconfig-dev`.

## Examples

```sh
river-logs /var/log/syslog app.log
river-logs app.log --level warn --filter timeout
river-logs api.log --where status=500 --columns status,duration_ms
kubectl logs -f pod/api | river-logs - app.log
river-logs --plain app.log --alert 'out of memory'
river-logs --gui --config sources.toml
```

Commands are defined in a TOML file:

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

On Windows commands do not run in a shell. Where one is needed, also for `.cmd` and `.bat` files, write
`command = ["cmd", "/C", "gcloud logging tail"]`. Settings are in `%APPDATA%\river-logs\settings.json` there, elsewhere in
`~/.config/river-logs/settings.json`.

`river-logs --help` lists all options, `?` lists the keys of the terminal screen. The
[Turkish README](README.md) describes the window and every option in detail.

## Limits

- On Windows the tests run on a Windows Server 2022 machine of GitHub. The window was opened there without a graphics
  card and a picture of it was checked, but nobody has used it by hand. The file dialog, the clipboard and `ssh` sources
  were not tried there.
- On Windows commands are ended at once, without time to tidy up. A password question of `ssh` stays invisible and the
  source waits; `-o BatchMode=yes` turns it into an error. Patterns such as `*.log` are not expanded, and UTF-16 files,
  which Windows PowerShell writes with `>`, are not read.
- On Windows the settings and the written files get the access rules of their folder. Your profile is closed to other
  users, a folder outside of it may not be.
- Tried on macOS 27.3 (Apple M4): following files, the standard input, the terminal screen and the window. Not tried
  there: choosing a file in the system dialog (it opens, and opening a typed path works), the buttons beside the
  fields of a line, `ssh` sources and VoiceOver. The Intel version is tried with Rosetta, not on a real Intel Mac. On Linux the present window has not been run yet, only its
  predecessor on X11. Wayland was never tried.
- The interface is in English, the detailed documentation is in Turkish.
- Time stamps without a time zone count as UTC.
- Commands have no terminal, so `ssh` cannot ask for a password.
- Lines are cut after 16 KiB. At most 64 sources are followed.

## License

[Apache-2.0](LICENSE). The licenses of the used software and icons are in
[THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt).
