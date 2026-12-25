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

Packages will appear on the [Releases](https://github.com/0furkancolak/river-logs/releases) page. Nothing is released yet.

- **macOS (Apple Silicon):** unzip and move `river-logs.app` to Applications. A double click opens the window and
  asks for files. If the package is not notarized by Apple, macOS blocks the first start; allow it under System
  Settings → Privacy & Security.
- **Linux (x86_64):** unpack, copy `river-logs` to `~/.local/bin` and the content of `share` to `~/.local/share`.
  The window needs a Vulkan driver.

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

`river-logs --help` lists all options, `?` lists the keys of the terminal screen. The
[Turkish README](README.md) describes the window and every option in detail.

## Limits

- Tried on macOS 27.3 (Apple M4): following files, the standard input, the terminal screen and the window. Not tried
  there: choosing a file in the system dialog (it opens, and opening a typed path works), the buttons beside the
  fields of a line, `ssh` sources, VoiceOver, Intel Macs and the packaged app. On Linux the present window has not been run yet, only its
  predecessor on X11. Wayland was never tried.
- The interface is in English, the detailed documentation is in Turkish.
- Time stamps without a time zone count as UTC.
- Commands have no terminal, so `ssh` cannot ask for a password.
- Lines are cut after 16 KiB. At most 64 sources are followed. Windows is not supported.

## License

[MIT](LICENSE). The licenses of the used software and icons are in
[THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt).
