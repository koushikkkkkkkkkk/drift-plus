# Changelog

Changes to drift. Loosely follows [Keep A Changelog](https://keepachangelog.com/en/1.0.0/).

## [1.7.0] - Upstream integration

- Merge upstream through `95071ea`, preserving drift-plus additions.
- Stage/card views, local likes, rename, speed, sleep, setup, completions, scrobbling, cross-platform controls, dependency and playback fixes.
- Keep cover-only view and high-resolution art; preserve linked playlist identity on rename.
- Document a branch-aware one-command Cargo update.

### Added

- drift-plus: tighter YouTube Music integration
  - Autoplay: when the queue or list runs out, playback continues with similar songs (`:autoplay`, `autoplay` under `[playback]`, now on by default)
  - Synced playlists: `:link URL [name]`, `:unlink name` and `:sync` keep playlists up to date with YouTube Music; with `cookies_from_browser` set, the account's library and Liked Music are linked automatically
  - `F` now cycles lyrics → cover art → cover art and lyrics → player
  - The next song's stream, and the stream of the song under the cursor, are looked up ahead of time so playback starts sooner
  - New `[youtube]` config section: `sync`, `sync_minutes`, `library`, `prewarm`, `prewarm_selected`
  - The program, its config, cache and state directories and its environment variables are now named `drift-plus` / `DRIFT_PLUS_*`, so it installs next to drift; drift's config and playlists are copied on the first run
  - "Sign in to confirm you're not a bot": songs are looked up without an account first, then with the `android` player client, then with cookies; the working way is remembered. New `[audio]` settings `cookies_file`, `stream_cookies`, `player_client`, `ytdlp_args`
  - `:sync` now finds a signed-in browser by itself, links the whole library and remembers the browser; `:sync <browser>`, `:sync <playlist URL>`, `:login`, `:logout`
  - Streams are always the best audio YouTube offers; cover art uses the largest thumbnail
  - The next two songs are looked up ahead and stream addresses are kept for 5 hours

- Download support for saving songs permanently to disk
  - Press `D` to download current song, `gd` for highlighted, `gD` for all in collection
  - Commands: `:download`, `:download selected`, `:download all` (alias `:dl`)
  - Configure save location with `download_dir` under `[audio]` in config.toml (default: `~/Music/drift`)
  - Background downloads with progress tracking and completion summary
  - Deduplication within batch, fails don't stop remaining downloads
  - Files saved in original audio format without transcoding
  - Configurable key bindings: `download`, `download_selected`, `download_all`

- Enhanced fullscreen lyrics and cover art display
  - Current line now bold white text on dark neutral band
  - Extra breathing room around current line with surrounding lines fading
  - Consistent styling across both fullscreen views

- Playlist pagination support
  - Browse collections beyond 50-item limit (tested up to 400+ tracks)
  - Proper continuation token handling and repetition detection
 
# New Contributors
- [@pnlt](https://github.com/pnlt) in [#6](https://github.com/socatlolmeow/drift/pull/6).
 

### Cover viewer fixes

- Re-upload cover graphics after clearing the terminal on view changes/resizes.
- Fall back to the next thumbnail when a candidate is corrupt or a tiny YouTube placeholder.

- Kitty: extract raw upload/placeholder rows from the text buffer and write them
  after the text frame using absolute coordinates. This keeps graphics escape
  payloads out of ratatui's text-width/diff accounting.

### Helium/account sync and playback

- Detect Helium's user-data directory and add `:sync helium`.
- Remember explicit browser choice across restarts, override stale cookie files,
  and prefer authenticated playback after browser selection.
- Extract account playlists through yt-dlp first; time out library subprocesses.
- Partition URL/in-flight caches by account/client settings, reject old account
  stream events, reset app caches and route preferences on account changes.
- Keep anonymous client overrides out of cookie-based streaming and prefer the
  authenticated failure message; show sync counts before potentially long errors.

- Fix `:sync-errors` being misparsed as `:sync -errors`, which could replace
  the remembered browser with an unsupported name. Validate browser selectors
  before changing account state and discard invalid remembered selections.

- Helium shortcut now targets the verified `Default` profile.
- Unsupported generated Mixes are reported as skipped while saved tracks/links
  are retained; ordinary missing playlists remain errors.
- Add `:audio` input codec/bitrate/sample-rate readout from mpv properties.

- Add explicit `:youtube <query>` upload search for testing broader coverage;
  keep normal Songs search unchanged.

- Search Songs and YouTube uploads concurrently, interleave and deduplicate by
  video ID, and show persistent source tags before track-table titles. Keep
  Songs metadata for duplicates and tolerate either source failing.

- Replace inline search-source tags with a fixed-width Source column (`SONG` /
  `YT`) for aligned, uncluttered titles in results, queue, and history tables.

- Begin Apple Music milestone 1: keyboard provider picker, explicit `youtube` /
  `apple` launch routing, loopback browser sign-in and catalog/account probes with
  isolated restricted Unix credential storage. Requires a separately supplied
  MusicKit developer token. Native Apple playback and shared Apple TUI are pending.

- Add a Linux vibez MPRIS playback-control panel as the default Apple route,
  with exact-player targeting, optional tmux launch/attach and no credential
  copying. Search/library/queue editing remain in vibez; native Rust MusicKit
  probes move under `apple native`. Read-only volume is explicitly unsupported.
