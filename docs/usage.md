# River Logs: full reference

[Back to the README](../README.md) | English | [Türkçe](usage.tr.md)

## Installing a package by hand

The [Releases](https://github.com/0furkancolak/river-logs/releases) page has a `.dmg` for macOS, a `-setup.exe` for Windows, and a `.deb` and a `.tar.gz` for Linux. All of them contain the window.

- **macOS (Apple Silicon and Intel):** open the `.dmg` and drag `River Logs.app` to the Applications folder. A double click opens the window, which asks for the files to follow. `brew install --cask 0furkancolak/tap/river-logs` installs the same app and also puts the command `river-logs` on your `PATH`. The package is signed and approved by Apple.
- **Linux (x86_64):** install the `.deb`, or unpack the `.tar.gz` and copy the program `river-logs` to `~/.local/bin` and the contents of `share` to `~/.local/share`. The window then appears in the application menu.
- **Windows (x86_64):** install with the `-setup.exe` or with Scoop. A double click opens the window. The package is not signed, so Windows warns when a copy that was downloaded by hand is opened for the first time.

`packaging/package.sh` creates the package below `dist/`.

## Running it

```sh
river-logs /var/log/syslog app.log
```

To follow commands, define the sources in a TOML file:

```toml
[[source]]
name = "worker"
file = "worker.log"            # a relative path starts at the directory of this TOML file

[[source]]
name = "api"
command = ["ssh", "-o", "BatchMode=yes", "host", "journalctl", "-f", "-n", "50"]

[[source]]
name = "db"
command = ["sh", "-c", "docker logs -f db | grep --line-buffered -v healthcheck"]
```

The same file can hold rules for highlights and alerts:

```toml
[[highlight]]
pattern = "order-\\d+"
regex = true
color = "magenta"              # or cyan, green, yellow, blue, red

[[alert]]
pattern = "payment failed"
```

The file may have at most 1 MiB, and at most 64 highlights and alerts together.

On Windows a command does not run in a shell. Where one is needed, write `command = ["cmd", "/C", "gcloud logging tail"]`. `.cmd` and `.bat` files are started in the same way. File paths can stand in single quotes (`file = 'C:\logs\api.log'`). In double quotes each backslash is written twice.

`grep` collects its output when it writes to a pipe. `--line-buffered` makes it send each line at once.

```sh
river-logs --config sources.toml
river-logs --config sources.toml other.log --level warn --filter timeout
river-logs --plain app.log | grep payment
kubectl logs -f pod/api | river-logs - app.log
river-logs app.log --regex --filter 'timeout|refused' --exclude 'health(check|z)'
river-logs api.log --fields --filter status=500
river-logs api.log --where status=500 --where method!=GET --columns status,duration_ms
river-logs app.log.2.gz app.log --sort
river-logs --plain app.log --alert 'out of memory'
```

The plain output looks like this:

```
worker | 2026-12-24 09:59:58 INFO worker started
api    | 2026-12-24T21:46:52.000Z WARN  slow request
api    | -- command ended (exit status: 255), restarting in 1 s
worker | 2026-12-24 10:00:00 ERROR after rotation
```

Lines that begin with `--` are notices of the program itself. In plain output they go to stderr, and log lines go to stdout.

The exit code is 0 when the program ends normally and 2 for every error, wrong arguments included.

### Window

The window is a separate feature (`--features gui`) because it brings many additional dependencies. The ready-made packages contain it:

```sh
river-logs --gui --config sources.toml
river-logs --gui
```

Without a source the window lets you choose log files or a TOML file. You can also type the path of a file into the field. While the window is open, `Ctrl-O` or the button "Open files" in the toolbar adds sources.

On Linux, building needs `libxkbcommon-x11-dev`, `libwayland-dev` and `libfontconfig-dev`, and running needs a Vulkan driver (`mesa-vulkan-drivers`). On macOS it was built with Xcode, and building with the command line tools alone is untried.

- **Table:** Each line shows its time (UTC), level, source and message. Only the levels of warnings and errors are coloured. "Lines" shows all sources in one table, "By source" gives each source a column of its own (`Ctrl-L`). Sources that do not fit share the last column.
- **Time chart:** The bars are the number of lines at that time, with errors at the bottom and warnings above them. Drag to choose a time range, and click once to remove it. Point at a bar to see its numbers.
- **Side panel:** Here you hide and show sources, choose the lowest level, enter a text whose lines are hidden, and extend the search to regular expressions or to all fields. Matches can also be marked without hiding the other lines. Filters are saved here by name. `Ctrl-B` opens and closes the panel, and in a narrow window it starts closed.
- **Details:** The whole text of the clicked line, its continuation lines and its fields appear in the panel below the list. Buttons beside a field filter for values that are equal or not equal, make the field a column or copy its value.
- **Groups:** "Groups" (`Ctrl-G`) collects lines that differ only in their numbers and counts them. A click leaves only the lines of that group.
- **Scroll bar:** It shows the whole list in small: a red line is an error, a blue line a bookmark. A click goes there.
- The menu at the top right writes lines to a file, sorts by time stamp and changes the appearance (system, light, dark).
- The size of the window, its filter, columns and appearance return at the next start. A filter on the command line takes precedence. If you chose no appearance, the setting of the system applies.

| Key (on macOS `Cmd` instead of `Ctrl`) | What it does |
| --- | --- |
| `↑` `↓` `PageUp` `PageDown` `Home` | Moves the selection. `Shift` with `↑` `↓` extends it |
| `End` | Removes the selection and returns to the newest line |
| `Space`, `Ctrl-P` | Pauses, and returns to the newest line when pressed again |
| `Enter` | Opens and closes the details |
| `Ctrl-A`, `Ctrl-C` | Selects all lines, copies the selected lines |
| `←` `→` | Scrolls long lines sideways |
| `E`, `Shift-E` | Next and previous error |
| `N`, `Shift-N` | Next and previous match |
| `B` | Sets or removes a bookmark. `]` and `[` jump between bookmarks |
| `Ctrl-G`, `Ctrl-L` | Groups, one column for each source |
| `Ctrl-Shift-T` | Switches between order of arrival and of time |
| `Ctrl-O`, `Ctrl-S` | Opens files, writes the visible lines to a file |
| `Ctrl-Shift-O` | Goes to the saved filters |
| `Ctrl-B`, `Ctrl-T` | Side panel, appearance |
| `Ctrl-F`, `Ctrl-Shift-F` | Goes to the field for searching, for hiding |
| `Esc` | Returns from the field to the list, then closes groups, then details, then removes the selection |
| `Ctrl-W`, `Ctrl-Q` | Quits. Closing the window also ends the program |

### Options

The value of a long option can follow after a space or after `=` (`--level warn`, `--level=warn`).

| Option | Meaning |
| --- | --- |
| `-c`, `--config FILE` | TOML file that defines sources |
| `-f`, `--filter TEXT` | Only lines that contain the text. Upper and lower case make no difference (`i`, `ı`, `I`, `İ` count as equal) |
| `-x`, `--exclude TEXT` | Hides lines that contain the text |
| `-r`, `--regex` | Reads both texts as regular expressions |
| `--fields` | Searches both texts in all fields too. Fields have the form `name=value` (`status=500`) |
| `-w`, `--where RULE` | By the value of a field: `status=500` or `status!=200`. It can be repeated, and equal rules for one field are alternatives |
| `--saved NAME` | Starts with a filter that was saved on the screen or in the window |
| `-l`, `--level LEVEL` | Lowest level: `trace`, `debug`, `info`, `warn`, `error`, `fatal` |
| `-n`, `--lines COUNT` | Lines to show from the end of each file at the start, default 100 |
| `--max-lines COUNT` | Lines that the screen keeps in memory, default 10000, at most 100000 |
| `--split-lines` | Treats each line of a stack trace as an entry of its own |
| `--sort` | Sorts by time stamp instead of arrival (screen and window) |
| `--columns NAMES` | Turns fields into columns, separated by commas (screen and window) |
| `--highlight TEXT` | Marks the text in colour, can be repeated (screen and window) |
| `--alert TEXT` | Alerts when a new line contains the text, can be repeated |
| `--plain` | Plain output, even in a terminal |
| `--gui` | Opens a window, and lets you choose files if there is no source. Needs a build with the `gui` feature |
| `-h`, `--help` and `-V`, `--version` | Prints the help and the version |
| `-` | In place of a file name: reads the standard input as a source. For a file named `-`, write `./-` |

Saved filters and the settings of the window are in `~/.config/river-logs/settings.json` (below `XDG_CONFIG_HOME` if that is set), on Windows in `%APPDATA%\river-logs\settings.json`.

### Keys of the terminal screen

| Key | What it does |
| --- | --- |
| `Space` | Pauses, and returns to the newest line when pressed again. `+N new` counts the lines that arrived meanwhile and pass the filter |
| `/` | Edits the text filter. `Enter` applies it, `Esc` cancels |
| `x` | Edits the text whose lines are hidden |
| `r` | Turns regular expressions on and off |
| `f` | Turns the search in fields on and off |
| `Esc` | Clears the filter and the hidden text |
| `l` | Goes to the next lowest level, and shows everything after the last one |
| `↑` `↓` `PageUp` `PageDown` `Home` `End` | Scrolls. Scrolling up pauses, reaching the end goes on |
| `←` `→` | Scrolls sideways and stops at the end of the longest visible line |
| `j` `k` | Selects a line, `Enter` opens its details |
| `e` `E`, `n` `N` | Next and previous error, next and previous match |
| `b`, `[` `]` | Bookmarks the line, jumps between bookmarks |
| `t` | Shows and hides the time strip |
| `g` | Groups lines of the same pattern |
| `o` | Switches between order of arrival and of time |
| `m` | Only marks matches, without hiding the other lines |
| `w` | Adds a rule for a field (`status=500`) |
| `c` | Edits the fields that become columns |
| `S`, `F` | Saves the filter by name, opens a saved filter |
| `s` | Writes the visible lines to a file |
| `?` | All keys |
| `q`, `Ctrl-C` | Quits |

## How it works

- **Sources:** Each source has a thread of its own. All of them write into one channel of 1024 lines. When it is full, the sources wait, and memory does not grow.
- **Files:** A file is read every 200 ms. If the identity of the file at that path changed (its inode, on Windows its file number), the new one is opened and the old one is read for another 5 seconds. While the new file is empty, only the old one is followed, because the writing program may still use it. If the file is shorter than the position reached, it is read from the beginning.
- **Commands:** Each command starts in a session of its own. At the end its whole process group gets SIGTERM and, if needed, SIGKILL one second later. A program that was opened from the desktop gets a short `PATH`, so commands are also looked up in `/opt/homebrew/bin`, `/usr/local/bin` and `/usr/bin`, after the directories of `PATH`. On Windows a command starts in an invisible console and in a Job Object, and is closed at the end with its child processes and without waiting. After a run of more than 30 seconds the waiting time before a restart goes back to 1 second. Otherwise it grows from 1 over 2 and 4 to at most 60 seconds.
- **JSON:** The time is read from `time`, `timestamp`, `@timestamp` or `ts`, the level from `level`, `severity`, `lvl` or `levelname`, and the message from `message`, `msg` or `fields.message`. Numeric times are converted to UTC. The numeric levels of pino and bunyan are known. Severe levels such as `critical`, `alert` and `emergency` count as `FATAL`. An unknown level is shown as it was written.
- **Fields:** All top-level fields of JSON lines and all pairs of `key=value` lines (logfmt) are read. A line counts as logfmt if every word after the time stamp, an optional `machine program[12]:` and the level is a pair. A value with spaces needs double quotes (`err="connection lost"`) and may use the escapes of JSON. The look of the line does not change.
- **Filter:** Regular expressions ignore upper and lower case too. A broken expression gives an error at the start. On the screen and in the window the reason is shown, and the last valid filter stays. The compiled size of an expression is limited to 4 MiB.
- **Window:** The components come from `gpui-component`, the icons from Lucide (ISC licence). It uses the same store and filter as the terminal screen. Only visible lines are drawn. When the filter changes, old lines are searched in the background and the window keeps answering.
- **Entries of several lines:** Indented lines and beginnings such as `Caused by:` are added to the previous entry of the same source. The filter looks at the whole entry. An entry holds at most 500 continuation lines or 256 KB.
- **Time:** It reads ISO 8601, syslog and Apache formats at the beginning of a line, and the field `time=`. A line without a time gets the moment it arrived. The window shows times in UTC.
- **Alert:** The screen and the window ring the bell, at most once in 10 seconds. The window also shows a line above the list and asks for attention, and the plain output writes to stderr. Old lines that are read in the first 2 seconds raise no alert.
- **Level filter:** In plain lines it first looks for a field such as `level=warn` or `lvl: error` in any case, and then among the first 16 words for a level in capitals or in the form `warn:` or `[warn]`. While the filter is on, lines without a known level are hidden. Notices are always visible.
- **Cleaning:** Control sequences of the terminal are removed, also those that hide in JSON as `\u001b`. A tab becomes four spaces. The text of a sequence that was not closed stays visible.
- **End:** If the terminal closes or SIGTERM, SIGINT or SIGHUP arrives (on Windows `Ctrl+C` or `Ctrl+Break`), the program closes together with its commands.

Checks:

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

For the window, `--features gui` is added. The test that really opens a window needs a display and is skipped by default:

```sh
xvfb-run -a -s "-screen 0 1280x1024x24 -noreset" cargo test --locked --features gui -- --include-ignored
```

## Limits

- On Windows the tests run on a Windows Server 2022 machine of GitHub. The window was opened there without a graphics card and a picture of it was checked, but nobody has used it by hand. The file dialog, `ssh` sources and the clipboard are untried there.
- On Windows commands get no time to tidy up before they are closed, because `Ctrl+Break` does not reach their invisible consoles.
- On Windows, if `ssh` asks for a password, the question is invisible and the source waits. `-o BatchMode=yes` turns that into an error.
- On Windows the shell does not expand patterns such as `*.log`, so file names have to be written one by one. UTF-16 files, which Windows PowerShell writes with `>`, are not read. They have to be UTF-8.
- On Windows the settings file and the written lines get the access rules of their folder. The user profile is closed to others, a folder outside of it may be open.
- Tried on macOS 27.3 (Apple M4): files that grow, shrink, are renamed and deleted, the standard input, a file of 400 MB, the terminal screen, closing the terminal, `Ctrl+C`, and the window (light and dark, the `Cmd` keys, the menu, writing to a file, closing). Untried: choosing and opening a file in the system dialog (the dialog opens, and opening a typed path was tried), the buttons beside the fields in the details, `ssh` sources and VoiceOver. The Intel half of the Mac package was only started with Rosetta, never used on a real Intel Mac.
- The present window has not been run on Linux yet, only its predecessor on X11 (Xvfb). Wayland was never tried.
- Lines are merged in order of arrival by default. `--sort` and `--columns` cannot be used with plain output.
- Time stamps without a time zone count as UTC. A source that writes local time looks shifted when it is sorted with others or shown in the time chart.
- For JSON lines the plain output shows only time, level and message. Nested objects are shown as one field in JSON form. JSON without a message field is shown as it is.
- `i`, `ı`, `I` and `İ` are equal only in the text filter, not in regular expressions.
- A continuation line is recognised by its indentation and by known beginnings, so continuation lines without indentation stay separate entries. If several processes write into one source at the same time, a line can join the wrong entry.
- Rules for fields and columns work only with JSON and logfmt lines. The fields of a line with free text between its pairs (`INFO request done status=500`) are not read.
- Patterns ignore only changing parts such as numbers, identifiers and addresses. Sentences of similar meaning are not joined.
- An alert sends no desktop notification.
- Of compressed files only gzip is read. Such a file is read once and not followed.
- Lines longer than 16 KiB are cut and marked with `…`. JSON that was cut appears as plain text.
- What is written to the old file more than 5 seconds after a rotation is not shown.
- A last part without an end of line is shown when the line is complete.
- If a file is shortened and grows beyond its old size between two readings, this goes unnoticed. If two rotations follow each other within 200 ms, the file between them can be skipped.
- Only regular files and the standard input are followed. Named pipes are not supported.
- "following" says that the command runs or the file is being read, not that the remote system is healthy.
- Lines in the window are not wrapped. They scroll sideways, and at most 600 characters are drawn. In the details they are wrapped. Of a very long text the first 200 lines or 8000 characters and the first 100 fields are visible, and copying takes the whole text. On the terminal screen lines also scroll sideways in the list and are wrapped on the page with details.
- A chosen time range is not part of saved filters and does not return at the next start.
- Without a file dialog of the system, visible lines are written to the working directory, and the path of a file to open is typed into the field. The system dialog on Linux is untried, because the test environment had none.
- Files that were opened from the window are not remembered. An open source cannot be removed from the list, only hidden.
- Dropping a file on the icon of the application is not supported.
- After a source is added to the window, alerts stay silent for 2 seconds, because the old lines of the file are read then.
- On Linux a clear error is expected if `DISPLAY` names a display that cannot be reached. This part was written on a Mac and has not been run on Linux yet.
- New lines are collected during a pause too. When the memory limit is reached, the oldest lines disappear, and if all of them are gone the screen says so. For very busy logs you can raise `--max-lines`.
- Commands cannot reach the terminal, so `ssh` cannot ask for a password. You need to sign in with a key.
- Whether the remote command ends when `ssh` breaks off depends on the other side. A command that connects again can show old lines once more (`journalctl -n 0 -f` avoids this).
- If river-logs is killed with SIGKILL, it cannot close its commands. Child processes that open a session of their own are not closed either. On Windows the system closes both.
- If the reader of the plain output closes (`| head`), the program notices it when it writes the next line.
- At most 64 sources are followed.
