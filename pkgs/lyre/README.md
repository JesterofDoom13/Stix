# lyre

YouTube Music in the terminal. Vim keys, and the colours follow a file, so when
Noctalia regenerates your palette the player changes with it, no restart.

- Search YouTube Music, queue, radio (similar tracks when the queue runs out)
- Playback by mpv + yt-dlp; controlled over mpv's IPC socket
- MPRIS: media keys, `playerctl` and Noctalia's media widget work, with cover art
- Two panes when the window is wide (100+ columns), one when narrow
- `lyre --play file-or-url` plays anything mpv can open, no network needed

## Run

    lyre                  # start empty, press / to search
    lyre daft punk        # start with a search
    lyre --play ~/Music/x.flac
    lyre --print-theme    # the theme file format, with the built-in colours

Needs `mpv` and `yt-dlp` on PATH (the Nix package wraps them in).

Flags: `--theme FILE` (or `$LYRE_THEME`), `--mpv PATH`, `--mpv-arg=ARG`
(repeatable, e.g. `--mpv-arg=--audio-device=pipewire`), `--volume N`,
`--no-radio`, `--no-mpris`.

## Keys

| | |
|---|---|
| `j k` `↓ ↑` | move; counts work (`5j`, `12k`) |
| `gg` `G` `3G` | top, bottom, line 3 |
| `Ctrl-d` `Ctrl-u` `Ctrl-f` `Ctrl-b` | half / full page |
| `Tab` | switch Results / Queue |
| `Enter` | play. On a result: play it and queue the rest of the results |
| `Space` | pause / resume |
| `h l` `← →` | seek 5s (`3l` = 15s) |
| `H L` `< >` | previous (restarts the track after 3s) / next |
| `- +` | volume |
| `/` | search |
| `:` | `:vol 40` `:seek 1:30` `:seek -10` `:repeat all` `:radio on/off` `:clear` `:q` |
| `a` `A` | queue this (`3a` = three) / all results |
| `dd` `D` | remove from queue (`2dd`) / clear |
| `J K` | move queue item down / up |
| `gp` | jump to the playing track |
| `R` | radio from this track |
| `r` `s` | cycle repeat / shuffle what's left |
| `yy` | copy the link (wl-copy, falls back to xclip) |
| `?` `q` | help, quit |

Prompts: `Enter` runs, `Esc` cancels, `Ctrl-u` clears, `Ctrl-w` deletes a word,
Backspace on an empty prompt leaves it.

## Theme

lyre loads a TOML file and reloads it whenever it changes (it watches the
directory, so write-then-rename updates are caught). Default path:
`$XDG_CONFIG_HOME/noctalia/generated/lyre.toml`. Missing keys keep their
defaults. A file that doesn't parse is reported in the status line and the
previous colours stay.

    [colors]
    surface = "#14141c"                 # window background
    surface_container = "#1b1b26"       # player bar, inactive selection
    surface_container_high = "#232331"  # selected row
    surface_container_highest = "#2c2c3d"  # help popup
    on_surface = "#d9dce8"              # text
    on_surface_variant = "#a0a4b8"      # artist names, secondary text
    outline = "#5b6078"                 # borders, durations, hints
    primary = "#8aadf4"                 # focus, progress bar, NORMAL badge
    secondary = "#a6da95"               # playing track, COMMAND badge
    tertiary = "#c6a0f6"                # loading state, SEARCH badge
    primary_container = "#3b4a7a"
    error = "#ed8796"

    [options]
    transparent = true   # leave the background to the terminal (window opacity)

## Noctalia

`lyre.nix` installs the template at `~/.config/noctalia/templates/lyre.toml`.
Register it next to your other user templates:

    [theme.templates.user.lyre]
    input_path  = "$XDG_CONFIG_HOME/noctalia/templates/lyre.toml"
    output_path = "$XDG_CONFIG_HOME/noctalia/generated/lyre.toml"

No `post_hook` is needed; lyre notices the file change itself.

## umbriel

lyre sets the terminal title to "lyre". Run it in any terminal; for a
scratchpad rule that matches on app_id, start the terminal with its app-id
option (e.g. `foot --app-id lyre -e lyre`).

Media keys: lyre registers as `org.mpris.MediaPlayer2.lyre.instance<pid>`, so
umbriel keybinds can call `playerctl -p lyre play-pause`, `next`, `previous`.

## Build

    cargo build --release            # needs a recent Rust (edition 2024)
    cargo test                       # unit tests
    cargo test -- --ignored          # also the real-mpv round trip (needs mpv)

## Not done yet

Library, playlists and history need a login (cookies), so they aren't here.
Album art isn't drawn in the terminal; it is passed to MPRIS only. The queue
isn't saved between runs.
