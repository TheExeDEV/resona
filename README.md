# Resona

[![CI](https://github.com/TheExeDEV/resona/actions/workflows/ci.yml/badge.svg)](https://github.com/TheExeDEV/resona/actions/workflows/ci.yml)

Resona is a lightweight, cross-platform digital audio workstation written in Rust.
It is built to record, create, shape and arrange sound, starts instantly, uses
very little CPU and memory, and works the same on Windows, macOS and Linux.

> **Status:** early development. The real-time core works. The studio
> workspace is being built step by step (see the [roadmap](#roadmap)).

## Features

- **Real-time audio engine.** The audio thread never allocates, locks or
  blocks. The interface sends commands through a lock-free queue and reads
  levels through atomics.
- **Instruments.** A polyphonic synth with anti-aliased (PolyBLEP) oscillators
  and ADSR envelopes, plus a sample-accurate metronome.
- **Transport.** Play, pause, stop and seek, tempo from 10 to 999 BPM, and a
  bar/beat/tick display.
- **Low overhead.** The window repaints only when something changes, audio is
  processed in blocks, and buffers are allocated once.
- **Fully configurable.** Tempo, buffer size, polyphony, key bindings, colors
  and refresh rate all live in `settings.toml`.

## Installation

Every release ships **Resona Installer**, a small program that detects your
system, installs the latest Resona, and later updates or removes it.

1. Open the [latest release](https://github.com/TheExeDEV/resona/releases/latest).
2. Download `resona-installer-<system>-<arch>` for your platform.
3. Run it and press **Install**.

| Platform | Installs to | Shortcuts |
|----------|-------------|-----------|
| Windows  | `%LOCALAPPDATA%\Programs\Resona` | Start menu, Apps & features entry |
| macOS    | `~/Applications/Resona.app` | Launchpad, `~/.local/bin/resona` |
| Linux    | `~/.local/share/resona` | application menu, `~/.local/bin/resona` |

The installer also works from a terminal:

```bash
resona-installer status
resona-installer update
resona-installer uninstall --purge
```

Script alternatives live in [`installer/scripts`](installer/scripts):

```bash
sh install.sh            # Linux and macOS: install | update | uninstall | status
```

```powershell
powershell -ExecutionPolicy Bypass -File install.ps1 -Action update
```

While the repository is private, the installer needs a GitHub token: set
`GITHUB_TOKEN`, or sign in once with `gh auth login`.

## Architecture

```
 ┌──────────────── UI thread (egui) ────────────────┐
 │  ui::*  →  app::ResonaApp  →  EngineHandle       │
 └───────────────┬──────────────────────▲───────────┘
       commands  │ rtrb (lock-free)     │ atomics (playhead, peaks, voices)
 ┌───────────────▼──────────────────────┴───────────┐
 │  Audio thread (cpal callback)                    │
 │  engine::Engine                                  │
 │    ├─ Transport                                  │
 │    ├─ Instruments                                │
 │    ├─ Metronome                                  │
 │    └─ Master (smoothed gain)                     │
 └──────────────────────────────────────────────────┘
```

## Project layout

```
src/
  main.rs          entry point
  lib.rs           library root (used by the tests)
  app/             wires settings, audio and the interface together
  audio/           device I/O through cpal
  config/          settings and their location on disk
  dsp/             oscillators, envelopes, smoothing, unit conversions
  engine/          real-time renderer, commands, telemetry, transport
  instruments/     synth, voices, metronome
  ui/              panels and widgets
tests/             integration tests, kept apart from the sources
installer/         Resona Installer (separate crate) and install scripts
.github/workflows/ CI and release builds
```

## Building

Requires Rust 1.85 or newer.

```bash
cargo run --release
```

On Linux, install the ALSA headers first:

```bash
sudo apt install libasound2-dev pkg-config
```

Checks that CI runs:

```bash
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## Configuration

On first launch Resona writes `settings.toml` to the platform config directory
and prints the exact path to the log:

| OS      | Location                                             |
|---------|------------------------------------------------------|
| Windows | `%APPDATA%\Resona\config\settings.toml`              |
| macOS   | `~/Library/Application Support/<bundle id>/settings.toml` |
| Linux   | `~/.config/resona/settings.toml`                     |

Delete the file to restore the defaults.

## Keyboard

| Action             | Keys                                                   |
|--------------------|--------------------------------------------------------|
| Play / stop        | `Space`                                                |
| Play notes         | `Z S X D C V G B H N J M`, `Q 2 W 3 E R 5 T 6 Y 7 U`   |
| Octave down / up   | `-` / `=`                                              |

Notes use physical key positions, so the layout works with any keyboard language.

## Roadmap

- [x] **Core:** audio output, transport, metronome, polyphonic synth, level
      meter, settings, CI on three platforms
- [ ] **Studio workspace:** full-screen layout, menu bar, toolbar, browser,
      CPU meter
- [ ] **Channel rack:** synth, drum and sampler channels with a step sequencer
- [ ] **Mixer:** per-channel volume, pan, mute and solo, insert effects (filter,
      EQ, compressor, distortion, delay, reverb), master bus
- [ ] **Recorder and sound editor:** microphone recording, waveform view,
      trim, cut, fades, normalize, reverse, offline effects, WAV import and export
- [ ] **Piano roll:** note editing per channel
- [ ] **Playlist:** arranging patterns and audio clips into a song, automation
- [ ] **Projects:** save and load, undo and redo, song export
- [ ] **Plugins:** CLAP hosting, then VST3

## Releasing

Bump `version` in `[workspace.package]` of `Cargo.toml`, commit, then tag:

```bash
git tag v0.2.0
git push origin v0.2.0
```

The release workflow checks that the tag matches the version, builds Resona and
the installer for Windows, macOS and Linux (x64 and ARM64), and publishes them
together with the install scripts.

## Security

See [SECURITY.md](SECURITY.md) for how to report a vulnerability.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in this project, as defined in the Apache-2.0 license, is dual
licensed as above, without any additional terms or conditions.
