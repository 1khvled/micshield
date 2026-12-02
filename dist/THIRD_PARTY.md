# Third-party components

Mic Shield is a control surface. It does **not** include the audio engine or the
noise filters in this repository - it drives an existing Equalizer APO installation.

| Component | License | Source |
|---|---|---|
| Equalizer APO | GPL-2.0 | https://sourceforge.net/projects/equalizerapo/ |
| RNNoise VST (werman) | GPL-3.0 | https://github.com/werman/noise-suppression-for-voice |
| DeepFilterNet | MIT / Apache-2.0 (see upstream) | https://github.com/Rikorose/DeepFilterNet |
| DeepFilterNet VST (Rygtx) | AGPL-3.0 | https://github.com/Rygtx/DeepFilterNet-VST |
| Inter typeface | SIL Open Font License 1.1 | https://github.com/rsm/inter |

## Why the app is GPL-3.0

The most widely used filter (RNNoise, by werman) is GPL-3.0. Mic Shield is built to
ship alongside it, so this project uses the same license to stay unambiguously
compatible.

## Why binaries are not bundled

Redistributing Equalizer APO and the filter DLLs would oblige us to redistribute
their corresponding source and comply with GPL-2.0 / GPL-3.0 / AGPL-3.0
requirements. Instead, the app's **Setup** page links to the official releases and
verifies what is installed on the machine.
