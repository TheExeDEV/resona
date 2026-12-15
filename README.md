# Resona

[![CI](https://github.com/TheExeDEV/resona/actions/workflows/ci.yml/badge.svg)](https://github.com/TheExeDEV/resona/actions/workflows/ci.yml)

Resona is a lightweight, cross-platform digital audio workstation written in Rust.
It is built to record, create, shape and arrange sound, starts instantly, uses
very little CPU and memory, and works the same on Windows, macOS and Linux.

> **Status:** early development. The real-time core works. The studio
> workspace is being built step by step (see the [roadmap](#roadmap)).

## Features

- **GPU interface.** The interface is drawn with wgpu on Vulkan (Windows and
  Linux) or Metal (macOS), with DirectX 12 and OpenGL as fallbacks. Panels are
  frosted glass over a living stage that the music lights up: low, mid and high
  frequencies each drive their own light, and the floor grid moves with the
  beat. Springs animate tabs, windows and buttons. Everything is tunable under
  Settings > Appearance or `[appearance]` in `settings.toml`.
- **Start screen.** Create a project from a template, open one, or pick from
  recent projects, much like a photo editor's welcome screen.
- **Projects.** Save and load `.resona` projects; recorded and imported sounds
  are stored next to the project in a `samples` folder. Unsaved changes are
  never lost silently.
- **Studio workspace.** Opens full screen with a menu bar, transport toolbar,
  browser, playlist, channel rack, piano roll, sound editor, mixer and inspector.
- **Playlist.** Colored tracks with a bar ruler and a song playhead. Paint
  pattern clips and audio clips, drag to move, drag the edge to resize,
  right-click to delete, mute tracks, zoom and scroll. `PAT`/`SONG` switches
  between looping a pattern and playing the arrangement.
- **Channel rack and patterns.** Synth, kick, snare, hi-hat, clap and sampler
  channels with a step sequencer; any number of patterns, each with its own
  notes and length.
- **Piano roll.** Notes with pitch and length for every channel; the step
  sequencer and the piano roll edit the same pattern.
- **Settings.** Output device, sample rate and buffer size applied without a
  restart, microphone choice with a live level test, project defaults, sample
  folders and the accent color.
- **Mixer and effects.** Every channel and the master bus has a chain of up to
  eight inserts: filter, three-band equalizer, compressor, distortion, delay
  and reverb, each with knobs, bypass and reordering.
- **Recorder and sound editor.** Record from the microphone, then trim, delete,
  silence, normalize, reverse, fade, change gain, invert or apply any effect
  offline, with undo and redo, a time ruler, a stereo view, a context menu and
  shortcuts. Open and save WAV files, preview the selection and send the result
  to the project as a sampler channel and a playlist clip.
- **Spectrum analyzer.** A live master spectrum in the toolbar and behind the
  equalizer curves, computed with an FFT on the interface thread.
- **Parametric EQ.** Six bands with an interactive response graph: drag the
  points, scroll to change the width, double-click to reset.
- **Export.** Render the pattern or the whole song to a 16-bit, 24-bit or
  32-bit float WAV file.
- **Real-time audio engine.** The audio thread never allocates, locks or
  blocks. Commands travel through a lock-free queue, replaced effects and
  samples are sent back to be freed on the interface thread, and meters, the
  playhead and CPU load are read through atomics.
- **Low overhead.** The window repaints only when something changes, audio is
  processed in blocks with sample-accurate step timing, and buffers are
  allocated once.
- **Fully configurable.** Tempo, pattern length, buffer size, polyphony, drum
  sounds, key bindings, colors, panel sizes and more live in `settings.toml`.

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
 ┌──────────────────── UI thread (egui) ─────────────────────┐
 │  ui::*  →  app::ResonaApp  →  project::Project            │
 │                                   │ commands              │
 │                              EngineHandle ◀── garbage ──┐ │
 └───────────────────┬──────────────────▲──────────────────┼─┘
          rtrb queue │                  │ atomics          │ rtrb queue
 ┌───────────────────▼──────────────────┴──────────────────┴─┐
 │  Audio thread (cpal callback)        engine::Engine        │
 │    Transport ─ step grid ─▶ Channels (synth/drum/sampler)  │
 │                               └─ inserts ─ gain/pan ─┐     │
 │    Metronome, preview ─────────────────────────────▶ Master│
 └────────────────────────────────────────────────────────────┘
 Microphone ─▶ audio::AudioInput ─ rtrb ─▶ app::Recorder ─▶ sound editor
```

## Project layout

```
src/
  main.rs          entry point
  lib.rs           library root (used by the tests)
  app/             wires settings, audio and the interface together
  audio/           device I/O through cpal
  config/          settings and their location on disk
  dsp/             oscillators, filters, envelopes, delay lines, units
  effects/         filter, equalizer, compressor, distortion, delay, reverb
  engine/          real-time renderer, channels, inserts, sequencer, telemetry
  instruments/     synth, drums, sampler, metronome
  project/         channels, patterns, playlist, song compiler, project files
  sound/           audio clips, WAV files, editing operations, waveform summary
  ui/              start screen, menu, toolbar, browser, playlist, rack,
                   piano roll, mixer, sound editor
tests/             integration tests, kept apart from the sources
installer/         Resona Installer (separate crate) and install scripts
.github/workflows/ CI and release builds
```

## Building

Requires Rust 1.88 or newer.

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
| Open piano roll    | double-click a channel                                 |
| Zoom sound editor  | mouse wheel                                            |
| Fine knob control  | `Shift` + drag, double-click to reset                  |

Notes play on the selected channel and use physical key positions, so the
layout works with any keyboard language.

## Roadmap

- [x] **Core:** audio engine, transport, metronome, settings, CI on three platforms
- [x] **Studio workspace:** full-screen layout, menu bar, toolbar, browser, CPU meter
- [x] **Channel rack:** synth, drum and sampler channels with a step sequencer
- [x] **Piano roll:** notes with pitch and length per channel
- [x] **Mixer:** volume, pan, mute, solo and eight insert effects per track
- [x] **Recorder and sound editor:** microphone recording, editing, undo, WAV
- [x] **Installer:** detects the platform, installs, updates and removes
- [x] **Playlist:** arrange patterns and audio clips into a song
- [x] **Projects:** save and load, start screen, recent projects
- [x] **Settings:** audio devices, microphone test, project defaults
- [ ] **Automation clips** and undo and redo across the whole project
- [ ] **More formats:** FLAC, MP3 and OGG import, resampling on load
- [ ] **More instruments and effects:** multi-oscillator synth, chorus, limiter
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

## Third-party assets

The interface font is [Inter](https://github.com/rsms/inter) by The Inter Project
Authors, embedded under the SIL Open Font License 1.1 (see
`assets/fonts/OFL.txt`).

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in this project, as defined in the Apache-2.0 license, is dual
licensed as above, without any additional terms or conditions.
