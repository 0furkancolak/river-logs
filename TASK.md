# river-logs

Birden çok kaynağın logunu canlı izler.

## Requirements

- Follow several sources at once: local files, and commands such as `ssh host journalctl -f` defined in a TOML file.
- Merge into one `ratatui` screen with the source name, text filter, level filter, pause and scroll; a plain output mode without a terminal.
- Recognise JSON lines and show time, level and message; leave other lines as they are.
- Survive log rotation and truncation; restart a dropped command with increasing delays.
- Remove terminal control sequences from log lines. Bound the lines kept in memory.

## Done

Every check in `CLAUDE.md` passes, the program was run and its output seen, the README is complete, and a pull request to `main` is open with its CI green.
