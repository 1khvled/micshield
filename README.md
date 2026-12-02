# Mic Shield

**A macOS-style control surface for the Equalizer APO microphone chain on Windows.**

Clean keyboard clicks, fans and room noise out of your mic for League, Discord,
OBS and anything else - and actually see how much noise is being removed.

![Mic Shield](docs/screenshots/protection.png)

[Watch the 22-second promo](docs/promo/mic-shield-promo.mp4)

## Why

Equalizer APO is the best free way to filter a microphone on Windows, but setting it up
means editing config files, matching DLL paths and remembering that unquoted paths with
spaces silently fail. Mic Shield wraps that in a real app:

- one switch for protection
- three strengths in plain language (**Best / Light / Off**)
- a **noise check** that measures how much quieter your mic actually gets
- a setup page that tells you exactly what is missing

## Features

| | |
|---|---|
| **Live protection** | toggle from the app or press Space |
| **Noise check** | 12-second measurement, reports % quieter and dB reduction |
| **Plain language** | "Best" = DeepFilterNet3, "Light" = RNNoise, "Off" = bypass |
| **Setup page** | live status for the engine, both filters and write permission |
| **Native feel** | frameless window, traffic lights, Inter type, no Electron |
| **Tiny** | ~8 MB, no runtime, no service, ~0% idle CPU |
| **Scriptable** | --status, --set, --check, --level |

| Noise check | Setup |
|---|---|
| ![](docs/screenshots/noise-check.png) | ![](docs/screenshots/setup.png) |

## Install

1. Download MicShield.exe from [Releases](https://github.com/1khvled/micshield/releases).
2. Run it. The **Setup** page shows what is still needed.
3. If the engine is missing, install [Equalizer APO](https://sourceforge.net/projects/equalizerapo/)
   and restart Windows once.
4. Put a filter DLL in C:\Program Files\EqualizerAPO\VSTPlugins\:
   - [RNNoise](https://github.com/werman/noise-suppression-for-voice/releases) (GPL-3.0, ~1% CPU)
   - [DeepFilterNet VST](https://github.com/Rygtx/DeepFilterNet-VST/releases) (AGPL-3.0, best quality)

> Mic Shield does not bundle Equalizer APO or the filter DLLs. Those are separate
> projects with their own licenses - see [THIRD_PARTY.md](THIRD_PARTY.md).

## How it works

```
USB mic -> audiodg.exe -> EqualizerAPO.dll -> VST filter -> every app
```

The filtering happens inside Windows' own audio engine, so there is no virtual cable,
no background process and no extra latency beyond the filter itself. Mic Shield only
writes this file:

```
C:\Program Files\EqualizerAPO\config\config.txt
VSTPlugin: Library "C:\Program Files\EqualizerAPO\VSTPlugins\DeepFilterNet.dll"
```

It watches the file, so edits made in the Equalizer APO editor show up in the app
immediately - and vice versa.

## Noise check

The check runs on one continuous capture stream:

1. 3.5 s with the filter bypassed
2. 3.5 s with it active

Equalizer APO applies config edits to a live stream, so the same microphone stream is
measured across both states and the reduction is real, not estimated.

## CLI

```powershell
MicShield.exe --status           # RNNoise installed=true writable=true
MicShield.exe --set dfn          # DeepFilterNet3
MicShield.exe --set rnnoise
MicShield.exe --set bypass
MicShield.exe --check            # runs the check, writes %TEMP%\micshield-check.txt
MicShield.exe --level 3          # sample 3 s of mic level
MicShield.exe --page setup       # open a specific page
```

## Build

Windows, Rust stable, MSVC toolchain:

```powershell
cargo build --release
# target\release\micshield.exe
```

The icon and version resources are compiled in by build.rs (winres, needs rc.exe from
the Windows SDK).

## Permissions

Writing config.txt under Program Files needs a one-time ACL grant:

```powershell
icacls "C:\Program Files\EqualizerAPO\config" /grant "<user>:(OI)(CI)M" /T
```

The Setup page has a **Grant** button that runs this via UAC.

## License

GPL-3.0-or-later. See [LICENSE](LICENSE) and [THIRD_PARTY.md](THIRD_PARTY.md).

Not affiliated with Equalizer APO, RNNoise or DeepFilterNet.

