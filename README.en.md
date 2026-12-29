# RustFin

[Português](README.md) · [English](README.en.md) · [Español](README.es.md)

A Jellyfin and Ferrofin client in Rust for Android, PC (Windows) and
webOS (LG TV), with no embedded web client and no thin shell.

- Android: interface drawn in Rust with Slint, Media3 with ExoPlayer
  only as the playback engine controlled by Rust.
- PC: interface in Rust with GPUI, libmpv as the playback engine.
- webOS: Rust core and service running on the TV, with its own
  minimal and light web interface for the webOS engine.

All three screens share the same Rust core, matching the Jellyfin
look and behavior.

## Features

- Local network server discovery, remembered servers and optional
  automatic connection to the last server, falling back between the
  local network and Tailscale when an address does not answer.
- Optional embedded Tailscale on Android and PC, with its own
  tailnet node, no system VPN and no need for the Tailscale app.
  Off by default. The local network always tries direct first
  and the node stays as backup only, for away from home.
- Home with continue watching, next up and recently added, library
  grid, search as you type and details with cast, seasons and
  episodes.
- Player with resume, audio and subtitle tracks, quality, speed and
  fullscreen. Direct play when the device can decode it and server
  transcoding as fallback.
- Downloads for offline watching, with pause and resume.
- Profiles with user switching without leaving the server.
- Light, dark and OLED themes, tablet layout from 600dp, smart
  floating bottom bar and in-app back navigation.
- In-app updates downloading the GitHub release.
- Portuguese, English and Spanish, following the system language
  with a manual option in Settings.


## Building

```sh
cargo test
cargo build -p rustfin-android
```

The signed arm64 APK comes from the scripts in `scripts/`, with the
Rust library built by cargo-ndk, the Media3 dex and packaging with
aapt2, 16 KB page zipalign and apksigner. The GitHub release ships
the APK inside a zip.

## License

MIT. RustFin is an independent client, with no Jellyfin code, logo
or artwork, and is not affiliated with the Jellyfin project.
