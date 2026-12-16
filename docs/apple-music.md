# Independent Rust Apple Music probes — experimental

**The default Apple route now uses the installed vibez playback-control bridge.**
See [vibez-helper.md](vibez-helper.md); it needs no independent developer token.
The rest of this page documents the optional `apple native` probes, not that bridge.

This is **not yet an Apple Music player**. The first vertical slice provides
provider selection, independent credential storage, browser authorization,
account/storefront verification and a catalog search probe. Native Apple
playback, shared TUI browsing, playlists and radio are still pending.

## Launch

- `drift-plus`: keyboard provider picker on an interactive terminal.
- `drift-plus youtube [query]`: existing player; no picker.
- `drift-plus apple`: experimental backend help, not a fake playback screen.
- Existing unprefixed search arguments continue to launch YouTube search.
- Utility flags (`--check`, completions, Last.fm login/logout) skip the picker.

## Authentication prerequisite

Set `DRIFT_PLUS_APPLE_DEVELOPER_TOKEN` locally to a valid MusicKit developer JWT
issued for your application. Do not paste tokens or private signing keys into
chat, command arguments, issues, or logs. Use a protected local environment setup
rather than typing secrets into shell history. Developer-token issuance and
refresh are not implemented in Drift+ yet; an expired JWT must be replaced.

We do **not** scrape vibez credentials, use its release broker, import its Apple
user token, or silently reuse its app identity. A public release needs our own
MusicKit developer-token arrangement or explicit permission from a provider.
An Apple Music subscription alone does not supply that developer token.

On the user's local computer:

```text
drift-plus apple native login
drift-plus apple native status
drift-plus apple native search Drake The Heart Part 6
drift-plus apple native logout
```

The browser page loads Apple's MusicKit JS, launches Apple authorization when
clicked, and sends a user token to a temporary loopback-only HTTP callback. The
server verifies the token with Apple's storefront endpoint before saving it.
No Apple password is handled by Drift+. Browser popup approval may be necessary.
The sandbox's outbound allowlist prevents testing Apple endpoints here; this
flow must be verified on a normal user machine with developer credentials.

The listener intentionally binds to `127.0.0.1`, not a remotely exposed preview
port: it must run on the same computer as the browser. It expires after five
minutes. Requests have bounded sizes/read time and callbacks require the exact
Host, Origin and random per-login state header; no CORS access is granted.

On Unix, credentials are written atomically with mode 600 inside a mode-700
`apple` directory under Drift+'s config root (including DRIFT_PLUS_CONFIG_DIR
support). This is permission-restricted plaintext, **not a keychain or encrypted
vault**. Windows secure persistence is not implemented yet. Logout removes only
Drift+'s Apple credential file; it does not revoke Apple authorization remotely.
No account tokens or Apple API response bodies are logged. API redirects are
disabled so authentication headers cannot be forwarded elsewhere.

## Architecture and next milestones

`provider.rs` handles startup routing without changing the YouTube track model.
`apple.rs` owns authentication and catalog probes. Apple catalog IDs are printed
as Apple IDs only: they never enter YouTube's Track.url(), queues, mpv, sync,
scrobbling or saved sessions. No YouTube playlist/history state is overwritten.

Next:

1. Establish a developer-token arrangement and verify browser sign-in locally.
2. Prototype the native playback boundary: Widevine library discovery/loading,
   CDM session/license handling, HLS/fMP4 streaming and native audio output.
   An installed Widevine library alone is not a complete player. Do not load or
   download proprietary libraries automatically until the bridge and applicable
   distribution requirements are reviewed.
3. Introduce provider-aware track identities and a backend interface for events,
   load/play/pause/seek/volume. Preserve YouTube's current playback implementation.
4. Route Apple search/library to the shared TUI, then add queue playback/radio.
5. Isolate history, playlist stores, credentials and caches per provider before
   exposing Apple tracks to the shared application state.
6. Cross-platform lifecycle, cancellation and failure tests; real authenticated
   full-track playback is required before marking the provider available.

## Architectural reference

Reviewed https://github.com/simonepelosi/vibez (MIT), notably
`internal/auth/{musickit.go,devtoken.go}`, the login page, and
`internal/player/browserless/cdm/cdm_bridge.h`.

The current Rust milestone is an independent implementation using MusicKit JS;
no upstream source files or proprietary CDM binaries are vendored. If native
bridge code is adapted later, retain its complete MIT copyright/license notice
and audit transitive headers and dependencies separately. The MIT application
license does not license Apple's service or Google's proprietary Widevine CDM.
