# RustFin

[Português](README.md) · [English](README.en.md) · [Español](README.es.md)

A Jellyfin and Ferrofin client in Rust for Android, with no embedded
web client and no thin shell. The whole interface is drawn in Rust
with Slint, matching the Jellyfin look and behavior, and Media3 with
ExoPlayer is only the playback engine controlled by Rust.

## Features

- Local network server discovery, remembered servers and optional
  automatic connection to the last server, falling back between the
  local network and Tailscale when an address does not answer.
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

PC and webOS come after the Android 1.0, sharing the same Rust core.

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
