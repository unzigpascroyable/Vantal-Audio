<div align="center">

<img src="logo1.png" width="120" alt="Vantal Logo" />

<h1>Vantal 0.2.0</h1>

**Paint vocal and audio effects directly onto a waveform timeline.**  
A studio effect canvas plugin built in Rust (`nih_plug` + native `wry` WebView) for **VST3**, **CLAP**, and **Standalone**.

[![Formats](https://img.shields.io/badge/formats-VST3%20%7C%20CLAP%20%7C%20Standalone-111111?style=flat-square)](#quick-start)
[![Rust](https://img.shields.io/badge/rust-2021-orange?style=flat-square&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![License](https://img.shields.io/badge/license-GPL--3.0--or--later-blue?style=flat-square)](#license)

</div>

---

## Why Vantal?

Instead of automating dozens of mixer tracks and send buses for vocal chops, stutters, and transitions, Vantal lets you capture or drop an audio track onto a canvas, brush effects directly where you want them, audition against your instrumental, and drag the rendered 24-bit result—or separated stems—straight back into your DAW.

## Features

- **27 Paintable Effects & Free Multi-Lane Placement** — Paint and stack effects (including BPM-synced stereo **Delay** with vocal ducking) freely on any horizontal lane (6+ auto-expanding tracks, up to 16 lanes, with zero forced auto-repacking), BPM grid snapping (40–240 BPM), and 64-level undo/redo.
- **Brush Paint & Select Modes** — Switch seamlessly between **Brush** mode (`B`: click to stamp, sweep to paint across layers, right-click sweep to erase) and **Select** mode (`V`: move, resize, and sculpt fades).
- **Per-Region Dynamics** — Shape every painted region individually with Gain (`-24 dB` to `+12 dB`) and draggable Fade-In / Fade-Out handles.
- **Instant Live Capture & Import** — Starts recording incoming audio immediately the moment you press **Capture** (`C`), capturing live vocals, instrumentals, or DAW playback continuously until you press Stop (up to 60 minutes), or drag-and-drop any `.wav` file.
- **Edison-Style Audio Editing** — Highlight any section of the waveform (using **Edit** mode `X` or `Shift + Drag` from any tool) to **Cut/Delete**, **Trim/Crop**, **Silence**, or **Normalize** (`-0.3 dBFS`) with automatic region shifting and full Undo/Redo.
- **Reference Beat Auditioning** — Load an instrumental `.wav` to switch between **Solo** and **With Song** modes without baking the beat into exports.
- **Native Drag-Out & Stem Export** — Drag the rendered 24-bit stereo mix or separated per-effect stems directly onto FL Studio's Playlist or any DAW timeline via Windows OLE drag-and-drop (reveals in Finder/file manager on macOS and Linux).
- **Factory & User Presets** — Ships with curated presets per effect alongside persistent local user presets.

---

## Quick Start

### Prerequisites

- **Rust** stable toolchain (edition 2021)
- A system WebView runtime (required by `wry`)

<details>
<summary>Platform-specific WebView requirements</summary>

- **Windows**: WebView2 Runtime (preinstalled on Windows 10/11)
- **macOS**: System WebKit (preinstalled)
- **Linux**: `webkit2gtk` and `gtk3` development packages (e.g., `libwebkit2gtk-4.1-dev` and `libgtk-3-dev` on Debian/Ubuntu)

</details>

### Build VST3 & CLAP Bundles

```bash
git clone https://github.com/unzigpascroyable/Vantal-Audio.git
cd Vantal-Audio
cargo xtask bundle vantal --release
```

Compiled plugins are written to `target/bundled/`:
- `target/bundled/Vantal.vst3`
- `target/bundled/Vantal.clap`

### Run Standalone

```bash
cargo run --release --bin vantal-standalone
```

---

## Workflow

1. **Capture or Drop Audio** — Hit Play in your DAW to auto-capture up to 60 minutes of audio, or drag any `.wav` directly onto the canvas.
2. **Load a Reference Beat (Optional)** — Drop your instrumental into the reference track to audition vocals in context.
3. **Paint & Sculpt** — Pick one of the 27 effects, click or sweep in **Brush** mode (`B`) to paint regions on the waveform (or switch to **Select** mode `V` to move/resize and sculpt per-region gain/fades), and adjust parameters or presets.
4. **Drag Back to Your DAW** — Drag the rendered 24-bit mix or separated per-effect stems straight onto your timeline.

---

## Effects

| Effect | What It Does |
| :--- | :--- |
| **Stutter** | Pre-word lead-in vocal stutter, loop repeat & reverb |
| **Throw** | Ping-pong dub delay & stereo tail |
| **Deep** | Pitch down & dark low-end body |
| **High** | Pitch up & airy top-end lift |
| **Chop** | Tempo-synced smoothed trance gate |
| **Dirt** | 4-mode saturation & distortion (Tube, Tape, Crush, Fuzz) |
| **Phone** | Bandpass carbon mic & subtle grit |
| **Doubler** | Haas stereo width & micro-detune |
| **Tape Stop** | Hold-and-brake tape speed curve |
| **Reverse** | Crossfaded time flip & bloom |
| **BackVerb** | Reverse reverb swell leading into the word |
| **Underwater** | Submerged 24 dB lowpass, liquid wobble & dark reverb |
| **Halftime** | BPM-synced 0.5x half-speed slowdown & dark warmth |
| **Tape Start** | Vinyl spin-up speed curve & filter sweep |
| **Harmonies** | 2–4 voice scale-locked choir & stereo spread |
| **Glitch** | Raw rhythmic slice repeat, gate & decay |
| **Formant** | Pitch-locked STFT cepstral vocal timbre shift |
| **Shimmer** | Octave-pitched feedback reverb & ethereal tail |
| **Freeze** | Spectral FFT vocal freeze pad & shimmer decay |
| **Riser** | Vocal reverb riser with pitch climb & filter sweep |
| **Spinback** | DJ vinyl backspin & BPM-synced platter scratch |
| **Granular** | Stereo micro-grain vocal cloud & octave sparkle |
| **Orbit** | BPM-synced 8D spatial auto-pan & depth filter |
| **Flanger** | BPM-synced stereo jet flanger & resonant sweep |
| **Delay** | BPM-synced stereo echo with vocal ducking & warm tape feedback |
| **Chorus** | Lush 3-voice analog stereo ensemble chorus |
| **Tremolo** | BPM-synced rhythmic amplitude & stereo-phase modulation |

---

## Keyboard Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Space` | Play / Stop |
| `C` | Record / Stop Live Capture |
| `B` / `V` / `X` | Switch tool: **Brush Paint** / **Select** / **Edison Edit** |
| `Shift + Drag` | Select an audio range on the waveform (from any mode) |
| `Del` / `Ctrl + X` | Cut & delete selected audio range (or delete selected effect region) |
| `Ctrl + Del` / `Ctrl + T` | Trim / crop audio to selected range |
| `Alt + Del` | Silence selected audio range |
| `Ctrl + Shift + N` | Normalize selected audio range (or full clip) to `-0.3 dBFS` |
| `Ctrl + A` / `Esc` | Select full audio / Clear selection |
| `Ctrl + Z` / `Ctrl + Y` | Undo / Redo (effects & audio edits) |
| `Ctrl + D` / `Ctrl + B` | Duplicate / Bypass selected region |
| `N` / `Z` / `+` / `-` | Toggle 1/16 Snap / Zoom Fit / Zoom In & Out |
| `H` / `M` / `K` | Toggle Solo/With Song / Mute Reference Beat / Audition selected region |
| `Home` / `Enter` | Seek playhead to start (`0:00`) |
| `←` / `→` | Nudge selected region or playhead by `1/16` beat (`Shift` = fine) |
| `Ctrl+R` | Reverse selected audio range (Edison+) |
| `Alt+I` / `Alt+O` | Fade-In / Fade-Out selected audio range (Edison+) |
| `Ctrl+C` / `Ctrl+V` | Copy selected audio slice / Paste at playhead |
| `L` | Toggle Loop playback on selected range |
| `Tab` | Global Bypass A/B (instant raw vs. processed) |
| `1–0`, `Q–P`, `A–G`, `J`, `;` | Select effect brush (1–27) |

---

## Architecture & Specs

<details>
<summary>Project structure</summary>

```text
vantal/
├── src/
│   ├── lib.rs                 # Plugin entry point, real-time audio callback, VST3/CLAP exports
│   ├── main.rs                # Standalone binary wrapper
│   ├── editor.rs              # Native wry WebView host (dark SS_BLACKRECT pre-surface, fast init) & IPC bridge
│   ├── model.rs               # Effect types, parameters, lane packing, factory presets
│   ├── state.rs               # Audio clips, 24-bit WAV codec, undo snapshots, plugin state
│   ├── dsp/
│   │   ├── worker.rs          # Lock-free background rendering worker & state sync
│   │   ├── effects.rs         # DSP implementations for all 27 effects
│   │   └── utils.rs           # Interpolation, filtering, soft clipping & DSP helpers
│   ├── platform/
│   │   └── drag_out.rs        # 24-bit WAV / stem export & Windows OLE drag-and-drop
│   └── ui/
│       └── index.html         # Single-file interactive waveform canvas UI
├── xtask/                     # nih_plug_xtask plugin bundler
├── bundler.toml               # Bundle metadata
└── Cargo.toml
```

</details>

<details>
<summary>Technical specifications</summary>

| Property | Value |
| :--- | :--- |
| **Plugin Formats** | VST3 (`VantalAudioFx001`), CLAP (`audio.vantal.vantal`), Standalone |
| **Audio I/O Layouts** | Stereo (`2→2`), Mono-to-Stereo (`1→2`), Mono (`1→1`) |
| **Export Format** | 24-bit PCM Stereo `.wav` |
| **Max Capture / Import** | 60 minutes |
| **Undo History** | 64 levels |
| **BPM Range** | 40 – 240 BPM |

</details>

## Demo

[Listen / Download Audio Demo (0:54, WAV)](Demo%20Vantal.wav)

*Beat produced by me (**heaven943**) — coming soon on YouTube. Check out my other beats on [YouTube](https://www.youtube.com/@oplmyt6495).*



---

## License

Licensed under **GPL-3.0-or-later**. See `Cargo.toml` or the repository license file for details.
