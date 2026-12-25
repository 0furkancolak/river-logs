# river-logs

Birden çok kaynağın logunu canlı izler.

## Requirements

- Follow several sources at once: local files, and commands such as `ssh host journalctl -f` defined in a TOML file.
- Merge into one `ratatui` screen with the source name, text filter, level filter, pause and scroll; a plain output mode without a terminal.
- Recognise JSON lines and show time, level and message; leave other lines as they are.
- Survive log rotation and truncation; restart a dropped command with increasing delays.
- Remove terminal control sequences from log lines. Bound the lines kept in memory.
- Filter and exclude by text or regular expression, optionally in every field of JSON lines. The screen, the plain output and the window share these rules. Recognise lower-case levels such as `level=warn`.
- Read the standard input as a source: `command | river-logs -`.
- An optional GPUI window, opened with `--gui`. It is behind the Cargo feature `gui`, which is off by default; without it `--gui` explains how to install it.
- The window follows tens of thousands of lines smoothly in a virtual list, with level colors, switches for each source, text filters, a level choice, pause and return to the end, selecting and copying lines, and all fields of a clicked JSON line.
- Its look is its own, a river: a full-width strip of stacked counts over time, where dragging chooses a time range; sources as colored arms that can also flow side by side in lanes; details that open below the clicked line; a map of errors at the right edge. Dark first, dense but calm, cyan and violet, with designed empty, waiting and error states.
- Join the lines of a stack trace into one record, group lines of the same pattern with their number, and optionally sort by time stamp.
- Read the fields of JSON lines and of lines that consist of `key=value` pairs (logfmt), without changing how those look. Filter by the value of a field, equal or not equal, and show fields as columns.
- Jump to the next or previous error, match and bookmark. Mark lines. Highlight and alert by rules of the user.
- Save filters by name in a local settings file, write the shown lines to a file, and let the window remember its size and filter.
- Read a rotated file that was compressed with gzip. The terminal screen offers what fits it of all this.
- The window follows the light or dark system theme, works with the keyboard and in small sizes, and ends the program when it is closed. Its state is tested without a display.

## Done

Every check in `CLAUDE.md` passes, the program was run and its output seen, the README is complete, and a pull request to `main` is open with its CI green.
