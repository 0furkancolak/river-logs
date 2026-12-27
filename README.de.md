<div align="center">

<img src="assets/logo/logo.svg" width="112" alt="River Logs Logo">

<h1>River Logs</h1>

Verfolgt mehrere Logdateien und Befehle gleichzeitig und führt sie zu einem Strom zusammen.

[Website](https://river-logs.nafru.com/en/) | [Download](https://github.com/0furkancolak/river-logs/releases/latest) | [Unterstützen](https://github.com/sponsors/nafrucom)

[English](README.md) | [Türkçe](README.tr.md) | Deutsch

[![Version](https://img.shields.io/github/v/release/0furkancolak/river-logs)](https://github.com/0furkancolak/river-logs/releases/latest)
[![CI](https://github.com/0furkancolak/river-logs/actions/workflows/ci.yml/badge.svg)](https://github.com/0furkancolak/river-logs/actions/workflows/ci.yml)
[![Lizenz: Apache-2.0](https://img.shields.io/badge/licence-Apache--2.0-blue)](LICENSE)

</div>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/ekran-koyu.png">
  <source media="(prefers-color-scheme: light)" srcset="docs/ekran.png">
  <img src="docs/ekran.png" alt="Das Fenster von River Logs: links Quellen, Level und Suche, über der gemeinsamen Logtabelle ein Diagramm der Zeilen pro Minute, darunter die Felder des ausgewählten Fehlers. Die Logs sind erfunden.">
</picture>

## Wobei es hilft

Eine Anfrage läuft durch drei Dienste, und jeder schreibt in seine eigene Datei. Sie öffnen drei Terminals und gleichen die Uhrzeiten mit den Augen ab. Nach einer Logrotation bleibt die Ansicht still, und eine beendete `ssh`-Verbindung verrät nicht, welche Zeilen fehlen.

River Logs liest Dateien und Befehle zusammen und zeigt einen Strom, in dem jede Zeile den Namen ihrer Quelle trägt. Sie filtern nach Level, Text oder einem Feld wie `status=500`. Das geht im Terminal, im Fenster und als einfache Ausgabe für Skripte.

## Funktionen

- **Dateien, Pipes und Befehle.** Quellen sind lokale Dateien, die Standardeingabe und Befehle wie `ssh host journalctl -f`.
- **JSON und logfmt.** Es liest JSON-Zeilen und Paare der Form `key=value`, filtert nach Feldern und zeigt sie als Spalten.
- **Filter.** Text, regulärer Ausdruck, Level, Feldwert und Zeitraum. Filter lassen sich unter einem Namen speichern.
- **Stacktraces bleiben ganz.** Zusammengehörige Zeilen bilden einen Eintrag, Zeilen mit gleichem Muster lassen sich gruppieren.
- **Rotation und Verbindungsabbrüche.** Rotierte und gekürzte Dateien werden weiter verfolgt, beendete Befehle neu gestartet.
- **Nach Eingang oder nach Zeit.** `--sort` ordnet die Zeilen aller Quellen nach ihrem Zeitstempel.
- **Hervorhebung und Alarm.** Ein Text lässt sich farbig markieren oder löst einen Alarm aus, sobald er in einer neuen Zeile steht.
- **Komprimierte Logs.** Ältere, als `.gz` gepackte Dateien werden ebenfalls gelesen.

## Installation

**macOS** (ab Version 13, Apple Silicon und Intel) mit [Homebrew](https://brew.sh). Der Befehl für das Terminal wird mit der App installiert:

```sh
brew install --cask 0furkancolak/tap/river-logs
```

**Windows** (x86_64) mit [Scoop](https://scoop.sh):

```powershell
scoop bucket add 0furkancolak https://github.com/0furkancolak/scoop-bucket
scoop install river-logs
```

**Installationsdateien** finden Sie auf der [Seite der neuesten Version](https://github.com/0furkancolak/river-logs/releases/latest): `.dmg` für macOS, `setup.exe` für Windows und `.deb` für Debian und Ubuntu (x86_64). Dort liegen auch ein `.tar.gz` für andere Linux-Distributionen und `SHA256SUMS`. Das Mac-Paket ist signiert und von Apple freigegeben. Die Windows-Dateien sind nicht signiert, deshalb warnt Windows beim Öffnen einer selbst heruntergeladenen Kopie.

**Aus dem Quellcode** mit Rust 1.101 oder neuer:

```sh
git clone https://github.com/0furkancolak/river-logs
cd river-logs
cargo install --path . --locked                  # nur Terminal
cargo install --path . --locked --features gui   # mit Fenster
```

Unter Linux braucht das Fenster zum Kompilieren `libxkbcommon-x11-dev`, `libwayland-dev` und `libfontconfig-dev`.

## Schnellstart

```sh
river-logs api.log worker.log                              # zwei Dateien verfolgen
river-logs app.log --level warn --filter timeout           # nach Level und Text
river-logs api.log --where status=500 --columns status,duration_ms
kubectl logs -f pod/api | river-logs - app.log             # eine Pipe und eine Datei
river-logs --gui --config quellen.toml                     # Fenster mit Quellen aus einer Datei
```

Befehle werden in einer TOML-Datei festgelegt. Endet einer, startet River Logs ihn neu:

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

Ohne Quellen fragt `river-logs --gui`, welche Dateien geöffnet werden sollen. Die nützlichsten Tasten:

| Fenster | Terminal | Wirkung |
| --- | --- | --- |
| `Leertaste` | `Leertaste` | Anhalten oder zurück zur neuesten Zeile |
| `Cmd+F` | `/` | Textfilter bearbeiten |
| `E`, `Shift+E` | `e`, `E` | Nächster und vorheriger Fehler |
| `Cmd+G` | `g` | Zeilen mit gleichem Muster gruppieren |
| `Cmd+Shift+T` | `o` | Zwischen Eingangs- und Zeitreihenfolge wechseln |
| `Enter` | `j` oder `k`, dann `Enter` | Details einer Zeile zeigen |

Unter Linux und Windows gilt `Ctrl` statt `Cmd`. Im Terminal zeigt `?` alle Tasten.

## Grenzen

- Ohne `--sort` werden Zeilen in der Reihenfolge ihres Eingangs zusammengeführt. `--sort` gilt für den Terminalbildschirm und das Fenster, nicht für die einfache Ausgabe.
- Zeitstempel ohne Zeitzone gelten als UTC. Eine Quelle mit Ortszeit wirkt neben den anderen verschoben.
- Befehle haben kein Terminal, `ssh` kann also nicht nach einem Passwort fragen. Nötig ist die Anmeldung mit einem Schlüssel.
- Unter Windows laufen die Tests auf einem Windows Server 2022 von GitHub, dort wurde auch ein Bild des Fensters geprüft. Von Hand hat es dort noch niemand benutzt. Dateiauswahl, Zwischenablage und `ssh`-Quellen sind dort ungetestet.
- Das heutige Fenster lief noch nicht unter Linux, nur sein Vorgänger auf X11. Wayland ist ungetestet.
- Unter macOS wurde es auf einem Apple M4 mit macOS 27.3 getestet. Der Intel-Teil des Mac-Pakets wurde nur mit Rosetta gestartet, nie auf einem echten Intel-Mac benutzt. `ssh`-Quellen, die Dateiauswahl des Systems und VoiceOver sind ungetestet.
- Es werden höchstens 64 Quellen verfolgt, und Zeilen werden nach 16 KiB abgeschnitten.

Die [vollständige Liste](docs/usage.md#limits) steht in der englischen Referenz.

## Dokumentation

- [Vollständige Referenz](docs/usage.md) (auf Englisch): alle Optionen und Tasten, Funktionsweise, Tests und sämtliche Grenzen
- [Änderungen](CHANGELOG.md)
- `river-logs --help` zeigt die Optionen im Terminal (auf Englisch)

## Mitwirken

Fehler und Ideen können Sie als [Issue](https://github.com/0furkancolak/river-logs/issues) melden. Vor einem Pull Request führt `cargo test --locked` die Tests aus. Die Tests des Fensters brauchen zusätzlich `--features gui`. Sicherheitsprobleme melden Sie bitte vertraulich, wie in [SECURITY.md](SECURITY.md) beschrieben. Für alles andere gibt es die [Kontaktseite von Nafru](https://nafru.com/de/kontakt).

## Unterstützung

Wenn River Logs Ihnen Zeit spart, können Sie die Entwicklung über [GitHub Sponsors](https://github.com/sponsors/nafrucom) unterstützen. Alle Funktionen bleiben in jedem Fall kostenlos.

## Lizenz

[Apache-2.0](LICENSE). Die Lizenzen der Software von Dritten stehen in [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt). Entwickelt von [Nafru](https://nafru.com/de).
