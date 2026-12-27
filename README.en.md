# RapBear · 说唱熊

**English** | [简体中文](README.md)

**Type at the speed of speech.**

**RapB** is the name of this open-source voice-input project. **RapBear** is the product name, also called **说唱熊** in Chinese.

RapBear is a Windows desktop voice-input tool. Press a shortcut to start speaking and press it again to stop; the recognized text is typed into the current window. You can also hold the shortcut while speaking and release it to insert the text. Speech recognition runs on your computer without uploading recordings. The app also provides dictation history, a custom vocabulary, optional translation, and three interface appearances.

![RapBear General page photographed in the maintenance setup window: left Ctrl shortcut, click-to-toggle and hold-to-speak modes, short and long output styles, Chinese recognition, a recording indicator, and muting system audio while recording](docs/assets/regular-live.jpg)

**Start with General.** The shortcut shown is the maintainer's **left `Ctrl`** customization, not everyone's default. The default is `Ctrl+Shift+F9`, and you can set your own. Recognition language, recording mute, and other controls are here too. The image shows the upper part of the page; language and startup options can be adjusted further down.

The screenshots come from the current settings interface and retain its displayed names; they will be replaced when the interface is renamed. The text on this page describes the current functions.

## History and usage

**Review what you said and see how much typing you saved.** History keeps dictation entries on your computer. Usage summarizes those saved records to show how much you have entered by voice. On History, click an entry to copy its full text to the clipboard. You can also export CSV, delete entries, or clear history. Keep history permanently or retain it for 30 days, 7 days, or 24 hours. Copy uses the clipboard and does not paste automatically into other windows. The page displays a summary of each entry; use export when you need the complete text for keeping.

![RapBear Usage page photographed in the maintenance setup window, showing total and today's characters, days used, input speed, number of sessions, total time, and a bar chart of characters over the last 14 days](docs/assets/usage-live.jpg)

*Usage* summarizes the app's saved dictation records:

- **Total characters entered** is the sum across all saved dictation records. Today's characters appear separately underneath.
- **Days used** counts calendar dates with at least one saved record, not consecutive daily streaks. The first recorded date is shown too.
- **Characters per minute, number of uses, and time used** are totals derived from the saved records. Input speed is based on saved characters and total recorded time; it is not a typing-speed test.
- **Characters in the last 14 days** are grouped by calendar day, including today. Days with no input have no bar.

Usage and history come from the same local records. Clearing history or automatically removing expired entries changes the corresponding statistics. In the screenshot, **5,431 characters, 5 days, 305 uses, and 32 minutes** are the developer's local figures at capture time. The line about having entered nine tenths of *The Art of War* is a playful conversion of the cumulative character count into book-length equivalents, not a claim that anyone read the book. Your figures will differ.

## Interface at a glance

**General, models and engines, usage, translation, and appearance.** These pages are all part of the same settings window. The screenshots show the actual interface.

![RapBear Models and engines photograph: the computer's Intel Arc A770 uses Vulkan only, the engine is ready, Lite Q4 is in use and Standard Q8 is waiting for selection](docs/assets/models-live.jpg)

**Models and engines.** This computer keeps Vulkan only, has Lite Q4 selected, and offers Standard Q8 as an alternative. Your hardware, recommendations, local resources, and status may differ.

![RapBear Translation page photograph: translation is off, Right Shift is the translation key, English is the target language, and the endpoint defaults to the local machine](docs/assets/translation-live.jpg)

**Translation.** It is off by default. When enabled, use the translation shortcut to send translated text to the current window. You need to prepare the endpoint and model separately; recognition and translation are distinct workflows.

![RapBear appearance settings photographed with the glass appearance selected among light, dark, and glass](docs/assets/appearance.png)

**Appearance.** Light, dark, and glass change how the interface looks, not what it does.

## Download and setup

**The current public release is v1.0.1, and its installation packages are not digitally signed.** Download the installer or lightweight portable edition from [GitHub Releases](https://github.com/chichi233/Raper-B/releases/tag/v1.0.1), together with the matching checksum file. Verify the SHA-256 using the [download and verification guide](docs/CODE-SIGNING.md). Windows may show an unknown publisher or SmartScreen warning. A checksum confirms file integrity but is not a digital signature.

| Edition | How to use it |
| --- | --- |
| Windows x64 installer (`.msi`) | Download the attached installer from the release; it installs for the current user. |
| Windows x64 lightweight portable edition (`.zip`) | Download the attached archive, extract the entire archive to an ordinary writable folder, then run the main `.exe` inside it. |

The existing v1.0.1 attachments retain their historical filenames. No packages were rebuilt for this documentation change; the files and checksums are unchanged.

Both require Microsoft Edge WebView2 Runtime, which is normally included with Windows 11. They do **not** include a speech engine, model, or CUDA runtime; those resources are downloaded separately when you start using the app. The interface and backend are written in Rust. The settings window uses Tauri 2. Supported systems are Windows 10/11 x64; other systems are outside the current release scope.

### Choose one speech model

The app uses **Confucius4-R2T2 1.7B**. The Lite edition (Q4) is about **1.11 GiB** and uses less disk space. The Standard edition (Q8) is about **2.31 GiB** for more detail. Choose one; there is no need to download both.

[The authors' paper](https://arxiv.org/abs/2611.06043) reports a **5.76% recognition error rate** on 13 Chinese and English streaming tests, placing R2T2 first among the evaluated open models. **This is the authors' benchmark under their test setup, not a universal ranking of all models.** The model supports audio chunks from 80 ms to 2 s. In the 80 ms low-latency configuration, which trades some accuracy, the authors report average output lag below **0.5 seconds**. This refers to when text becomes stable, excluding computation, queuing, and insertion into the target window. **The current app records first and recognizes afterward; it is not a live subtitle tool.**

### Choose a speech engine for your graphics hardware

Open *Models* and handle the speech engine recommended for your computer, then choose either model under *Recognition models*. The app uses the [audio.cpp v0.9.4 official package](https://github.com/0xShug0/audio.cpp/releases/tag/v0.9.4). **You do not need to install CUDA Toolkit separately.** If the automatic choice is unsuitable, expand the manual selection and choose a package within the vendor's supported range.

- **NVIDIA RTX 20–50**: with driver major version ≥580 and only NVIDIA graphics detected, the app normally chooses CUDA 13.3. With a driver below 580, it chooses CUDA 12.4; you can also update the driver as appropriate for your card.
- **RTX laptops with Intel/AMD integrated graphics, or AMD/Intel graphics**: the app normally chooses Vulkan.
- **No usable graphics card**: choose CPU. CUDA 13.3 requires compute capability ≥7.5 and driver ≥580; GTX 10-series and V100 are outside that package's support range. Availability of CPU, Vulkan, and other options still depends on your hardware, driver, model-page recommendation, and [NVIDIA compatibility notes](https://docs.nvidia.com/cuda/cuda-toolkit-release-notes/index.html).

### If automatic downloads fail: install a model manually

Try the built-in download on *Models* first. The links below are pinned to specific commits matching the current source manifest. The original and mirror contain the same file; the mirror is a third-party route. Each download is one complete `.gguf` file, not an installer. **If the mirror reports “Entry not found”, returns a tiny file, or never verifies, keep the mirror link handy and download from the pinned Hugging Face original, then verify it.** Availability can vary; see the [resource notes](docs/RESOURCES.md).

| Choice | Original | Mirror | Manifest SHA-256 |
| --- | --- | --- | --- |
| Lite Q4 | [Hugging Face](https://huggingface.co/Nairod785/Confucius4-R2T2-1.7B-GGUF/resolve/b1ea19256fb77a8d8ab7b091dc75378e15952605/r2t2-q4_k_m.gguf) | [hf-mirror](https://hf-mirror.com/Nairod785/Confucius4-R2T2-1.7B-GGUF/resolve/b1ea19256fb77a8d8ab7b091dc75378e15952605/r2t2-q4_k_m.gguf) | `d740d6636f2ea2f3736800c3c88a6e22ecb6c0f26c567fe22b0572ae9c2c4ec8` |
| Standard Q8 | [Hugging Face](https://huggingface.co/davidxifeng/Confucius4-R2T2-gguf/resolve/a8e6b385d7df7eae9519363e07034a209004797a/r2t2-q8_0.gguf) | [hf-mirror](https://hf-mirror.com/davidxifeng/Confucius4-R2T2-gguf/resolve/a8e6b385d7df7eae9519363e07034a209004797a/r2t2-q8_0.gguf) | `19f5ccd624484bcb5d44301437de41560b0ecc40c430e8850dfeefefbe82ccf5` |

Keep the `.gguf` suffix, filename, and subdirectory exactly as shown. Use the location displayed on the Models page:

- **Normal installation:** Open *Models* in the app and use the per-user model location shown there. Under its `models` folder, use `r2t2-q4_k_m\r2t2-q4_k_m.gguf`; for Standard, replace `q4_k_m` with `q8_0`.
- **Portable location** (with `portable.flag` beside the app or `HB_PORTABLE=1` set): `userdata\models\r2t2-q4_k_m\r2t2-q4_k_m.gguf` in the program directory, with the same substitution for Standard.

Close the app. Rename and retain any unfinished `.part` file or old model that fails verification, then copy the complete `.gguf` into the exact model folder. Restart and click *Verify again* on Models. Both size and SHA-256 must match. Do not download automatically and copy a manual file into the same position at the same time.

## Privacy and optional translation

Recordings go to the local inference engine. Dictation entries are stored in the application data directory: the per-user data folder for installed builds and `userdata` for portable builds. **History is kept permanently by default**, with 30-day, 7-day, or 24-hour cleanup available on History. You can also delete entries individually or clear history. Remember to review what you want to keep before copying entries, clearing history, or uninstalling.

Translation is off by default. When enabled, use the translation shortcut (Right Shift by default) and speak what you want translated. The default endpoint is local, but still requires a separately running service; configure its model name there. If you enter an external HTTP(S) endpoint, text to translate is sent to that service. Recognition and translation are separate flows. See the [privacy notice](docs/PRIVACY.md).

| Optional translation interface | Custom vocabulary |
| --- | --- |
| ![Translation settings](docs/assets/translation.png) | ![Empty vocabulary and controls for adding terms](docs/assets/dictionary.png) |

## Build from source and contribute

Prepare Windows 10/11 x64, the Visual Studio 2022 Build Tools **Desktop development with C++** workload, and Rust stable with `rustfmt` and `clippy` (see `rust-toolchain.toml`; target `x86_64-pc-windows-msvc`). WiX Toolset 3.14.1 for local MSI builds and Inno Setup 6 for EXE installers are optional. The front end uses static files in the repository; Node.js is not needed.

```powershell
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked

cargo build --release --target x86_64-pc-windows-msvc -p hlz-desktop -p hlz-core

# Unsigned installers for checking the build
powershell -NoProfile -ExecutionPolicy Bypass -File pack\build_msi.ps1 -Version 1.0.1 -UnsignedForCI
powershell -NoProfile -ExecutionPolicy Bypass -File pack\build.ps1 -Arch x64 -UnsignedForCI
```

The [Windows build and tests workflow](.github/workflows/release.yml) runs on pushes to `main`, `v*` tags, pull requests, and manual dispatch. It checks the build and can also build an unsigned MSI for testing. **CI makes no cloud-signing requests and does not modify Releases. Unsigned artifacts are kept for 7 days.** The current v1.0.1 release files were verified and uploaded manually by the maintainer; they are not rebuilt by the tag workflow. The MSI and the executable inside the portable ZIP are not Authenticode-signed. The [local signing helper](pack/sign.ps1) only runs when the caller supplies their own certificate. The repository contains no private keys, certificates, or API tokens and is not affiliated with a cloud-signing provider.

Read the [contribution guide](CONTRIBUTING.md) before proposing changes. Include a minimal reproduction and version information in feedback, and keep real recordings, dictations, tokens, and identity documents out of issues. For verifying older installers, see the [download and verification guide](docs/CODE-SIGNING.md).

## Layout and third-party components

| Directory | Role |
| --- | --- |
| `apps/hlz-app/` | Tauri 2 settings window, tray, global hotkeys, and static UI. |
| `crates/hlz-core/` | Dictation state machine, engine process management, translation, and resource verification. |
| `crates/hlz-engine/`, `crates/hlz-platform/` | Local inference, Windows audio, keyboard, graphics detection, and window integration. |
| `crates/hlz-text/`, `crates/hlz-storage/` | Text processing and vocabulary; settings and history. |
| `crates/hlz-pill/`, `crates/hlz-types/` | Floating status bar and shared types. |
| `resources/manifest.json` | Versions, sources, sizes, and SHA-256 values for separately downloaded resources. See [resource notes](docs/RESOURCES.md). |
| `pack/`, `.github/workflows/release.yml` | Installer scripts and checking workflow. |

**Repository source is licensed under [Apache License 2.0](LICENSE), Copyright 2026 RapB contributors.** `audio.cpp` v0.9.4 (`0xShug0/audio.cpp`, Apache-2.0) is a separate upstream engine. Quantized models come from the `Nairod785` and `davidxifeng` Confucius4 R2T2 GGUF repositories and are subject to the NetEase Youdao [model license](https://github.com/netease-youdao/Confucius4-R2T2/blob/master/MODEL_LICENSE), **not the project's Apache-2.0 license**. Both are downloaded on demand and are not bundled in the repository or lightweight package. Smiley Sans v1.1.1 is licensed under SIL Open Font License 1.1; copyright atelierAnchor. Check each upstream component's terms when publishing, modifying, or redistributing it.
