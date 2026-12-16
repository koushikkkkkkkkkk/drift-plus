# Apple Music via the installed vibez release (Linux)

## Current capability — playback-control bridge, not full provider integration

Drift+ can control an already authenticated, running vibez through its Linux
MPRIS interface. Your existing vibez release owns authentication, playback,
Widevine, Apple API access and library data. Drift+ does not read its config,
copy tokens, contact its developer-token broker, or require an independent
Apple Developer membership for this route.

This first helper step is deliberately limited. It does **not** yet put Apple's
catalog, playlist browser or queue editor into Drift+'s normal results table.
Choose music using vibez. Drift+ displays current metadata and provides basic
playback controls. No terminal output is scraped.

## CachyOS / Arch setup

Install the official vibez release separately. Keep your existing installation
if it already works. Install the bridge's extra runtime tools:

```sh
sudo pacman -S playerctl tmux
```

`playerctl` is required for the bridge. `tmux` is optional: it supplies a terminal
for a managed background vibez process; it is not necessary if vibez is already
running in another terminal. Do not run these programs with sudo.

### Easiest test with your existing player

1. Start vibez normally and begin playing a playlist or track.
2. In another terminal, verify:
   ```sh
   playerctl --player vibez status
   ```
3. Open `drift-plus apple` (or select Apple at the startup picker).
4. Verify the title/artist and use Space, n/p, arrows, s and r.

Both processes must run as the same user in the same desktop D-Bus session.
If `playerctl` cannot find vibez, verify that your installed version exports
`org.mpris.MediaPlayer2.vibez`; do not fall back to controlling a different
player. Older releases may not expose the server present on upstream main.

### Managed background session

```sh
drift-plus apple start
tmux attach -t drift-plus-vibez
```

Sign in if necessary and choose music in vibez. Detach with **Ctrl+b, then d**.
Then run:

```sh
drift-plus apple
```

In Drift+, **b** attaches to that managed session for playlist selection, search,
queue editing or volume. Detach again to return to the Drift+ control panel.
This is an explicit switch to vibez's UI, not a shared library browser.

The start command creates only a named tmux session; it never overwrites or
kills an existing session. If vibez is already discoverable, it does not start a
second copy. Launch may take time; the control panel retries discovery once a
second. Exit Drift+ with q/Esc; vibez keeps playing. To stop vibez, attach and use
`:q` in its own interface. There is no hidden process termination.

`drift-plus apple login` delegates directly to `vibez auth login` in your terminal.
This is independent from the experimental Rust-auth path.

## Control mapping

| Key | Action |
|---|---|
| Space | Play/pause |
| n / p | Next / previous |
| Left / Right | Seek backward / forward 10 seconds |
| s | Toggle shuffle |
| r | Cycle repeat off / playlist / track |
| b | Open the managed vibez tmux session |
| q / Esc / Ctrl+c | Leave Drift+ without stopping vibez |

Upstream's current MPRIS Volume property is read-only. +/- therefore display a
message rather than pretending to change it. Use vibez's `:vol 40` or the desktop
mixer. MPRIS methods may acknowledge an action even when the underlying player
cannot perform it; verify playback state in the panel.

No new Drift+ history, scrobbling, Discord or MPRIS broadcaster is started for
this control panel: vibez remains responsible for those integrations. This
avoids reporting each play twice or showing duplicate players from Drift+.

## Why the full interface still needs a helper API

Reviewed upstream files:

- https://github.com/simonepelosi/vibez/blob/main/internal/player/mpris/server.go
- https://github.com/simonepelosi/vibez/blob/main/internal/player/mpris/properties.go
- https://github.com/simonepelosi/vibez/blob/main/cmd/root.go

The current server supports transport/seek, repeat and shuffle. `OpenUri` is a
no-op, Volume is read-only, and there are no catalog/library/queue APIs. Running
vibez in a pseudo-terminal does not create those APIs. This bridge cannot load a
specific Apple track or browse a playlist through MPRIS.

A full backend needs an upstream-supported headless/JSON-RPC or Unix-socket mode
with search, library, playlist tracks, queue load/edit, state events, volume and
shutdown operations. That mode should keep account tokens inside the helper,
use a private per-user socket or pipes, bound all messages and validate request
IDs. Drift+ would then map those records to provider-aware tracks and reuse its
normal UI. A modified source build still needs a supported developer-token
arrangement; shipping an unofficial helper does not automatically inherit the
official release's broker configuration.

Until then, the installed release bridge is usable **only for controlling music
selected in vibez**. It is not represented as the completed integration.

Independent Rust MusicKit probes remain under `drift-plus apple native ...`;
see apple-music.md. They are not required for this helper route.
