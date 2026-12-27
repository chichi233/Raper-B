# RapBear

**English** | [简体中文](README.md)

**Type at the speed of speech.**

RapBear is local voice-input software: speak, and it enters the text in your current window.

RapBear is a Windows desktop voice-input tool. Press a shortcut to start speaking and press it again to stop; the recognized text is typed into the current window. You can also hold the shortcut while speaking and release it to insert the text. Speech recognition runs on your computer without uploading recordings. The app also provides dictation history, a custom vocabulary, optional translation, and three interface appearances.

## RapBear in pictures

These are photographs of the app. Each one introduces the page on screen; your settings do not have to match the example.

### General: put text into the app you are using

![RapBear General page in a light example, with Left Ctrl as the shortcut and toggle and long output selected](docs/assets/general-light-live.jpg)

The **Dictation** section shows the basic choices: pick a shortcut, then decide how to speak and how the words should arrive. **Press once to start and again to finish**, or **hold while speaking and release to finish**. **Short** and **Long** are output options for delivering text to the current window, not instructions for the app. The sound section below lets you turn on a recording indicator, change its bottom margin, and mute system sound while recording. The indicator sits near the bottom of the screen; it does not edit your text.

This example uses **Left Ctrl** and Chinese recognition. Use the shortcut shown on your own General page; the v1.0.2 installed default is **Right Ctrl**. Left Ctrl is only a demonstration setting. Chinese, English, or automatic language selection is available.

![Another photograph of the RapBear General page, showing the Left Ctrl example and recording indicator settings](docs/assets/regular-live.jpg)

### Models and engines: prepare the local speech engine and model

![RapBear Models and engines photograph: the Intel Arc A770 example uses Vulkan, Lite Q4 is in use and Standard Q8 is available to select](docs/assets/models-live.jpg)

Think of this page as a **checklist before dictation**. The **inference engine** passes your audio to a **speech model**, which turns it into text. In this photograph the recommended engine is Vulkan and is ready. There are two recognition model cards: **Lite Q4 is in use; Standard Q8 is not yet in use**. Pick Lite if you want to save space; if you prefer Standard, select it instead. You only need one.

The Intel card is an example, not a requirement for your computer. Recommendations depend on the device. The engine and model must be prepared separately; recognition runs locally.

### Translation: turn spoken words into the target language

![RapBear Translation page photograph: translation is off, Right Shift is the translation shortcut and English is the target language](docs/assets/translation-live.jpg)

In this photograph **Enable translation** is off, so Right Shift does not trigger a translation yet. To use it, switch it on and speak with the **translation shortcut**. The translated text replaces the recognized text and is inserted into the current window. This example targets English; choose another target on the page if needed.

Translation uses a separate **endpoint**: the service to which the app sends text for translation. It is not a local model bundled with dictation. The example retains the default local address and a model-name field. Prepare a compatible translation service separately; local dictation works on its own, and the original recognized text is output when the translation service fails.

### History: find what you said earlier

![RapBear History page photograph: timestamped entries, a seven-day retention example, and Export CSV and Clear buttons](docs/assets/history-live.jpg)

**History** lists past dictation with text and time. A small cross deletes an individual entry; the upper-right controls can export records as a **CSV spreadsheet** or clear them. This is a text log, not a chat transcript or a separate recording archive.

The photograph shows **7 days** under Keep history. The actual default is **permanent**, with 30-day, 7-day, and 24-hour options available. Export anything you want to keep before clearing history or uninstalling.

### Usage: see how much you have typed by voice

![RapBear Usage page photograph with cumulative characters, days used, speed, use count, time and a 14-day bar chart](docs/assets/usage-live.jpg)

This page is a **summary of your saved dictations**, not a keyboard speed test or a claim about books you have read. The large number is the character total, with today's characters and days used nearby. The three figures below show characters per minute, number of uses, and total time. In the bar chart, each bar represents characters recorded on that day; it shows which of the last 14 days were busier.

The numbers shown are example records. Clearing history or having old entries removed also changes these totals. Visit History for the actual sentences; use Usage to see how much you have entered.

### Dictionary: tell the app which names matter

![RapBear Dictionary photograph of an empty list, with Import and Add Hot Words controls and a count of 0/40](docs/assets/vocabulary-live.jpg)

Here the list is **empty**: the count is `0 / 40`. **Hot words** are names or expressions you want the app to recognize correctly. **Add hot words** lets you add terms to favor; it does not edit an already recognized sentence. **Import** brings in a dictionary file. This blank page shows the controls and capacity, not a filled-in example.

### Appearance: change the look, keep the features

![RapBear Appearance photograph listing Light, Dark and Glass, with Glass selected](docs/assets/appearance-live.jpg)

This page changes the look of the settings window only. The photograph selects **Glass**, and the note underneath describes the Windows materials behind the three options. Pick whichever you like; your recognition language, model and history stay the same. The two General photos above are examples of the same kind of settings under different appearances.

## Download v1.0.2 and what changed

Get the files from the [RapBear v1.0.2 release](https://github.com/chichi233/Raper-B/releases/tag/v1.0.2). Users can download a packaged release without building it:

| File | Which one to choose |
| --- | --- |
| `RapBear-1.0.2-Windows-x64.msi` | Installer. Installs to `C:\Program Files\RapBear` and creates a Start menu shortcut. Administrator permission is required. |
| `RapBear-Portable-v1.0.2-win-x64.zip` | Lightweight portable edition. Extract the complete archive and run `RapBear.exe`; app data lives in `userdata` beside it. Microsoft Edge WebView2 Runtime must already be available. |

Each package has its own `.sha256` file to check download integrity. **The v1.0.2 MSI, the app executable in the portable archive, and the ZIP archive have no Authenticode digital signature.** A matching hash checks bytes, not a signing identity. See the [release and signing notes](docs/CODE-SIGNING.md) for verification evidence and naming differences. Both packages ship without the speech models or inference engines and without a complete WebView2 runtime.

**This release makes resources easier to find and reduces the work needed to upgrade:**

- **One new home for installed-app data.** The default data root changes from `%LOCALAPPDATA%\Raper-B-Typer` to `%LOCALAPPDATA%\RapBear`. Settings, history, vocabulary, models, and engines default to this root instead of the legacy directory.
- **Automatic migration on first launch for the default directory.** If the old default exists and the new default does not, the app renames the old directory into the new location without a new resource download. It moves the directory without making an extra copy. **If the new default already exists, it leaves both directories alone and uses the new one without merging or importing the old contents.** Custom resource locations do not move automatically. Exit the old app and back up important data before upgrading.
- **Installed and portable data stay separate.** The installed edition uses the per-user root; the portable edition uses only its nearby `userdata`. It does not automatically borrow the other edition's data, engine, or model. Move the whole portable folder when relocating it.
- **Consistent release identity.** Both Windows x64 packages advance to v1.0.2 and ship `RapBear.exe`. The Chinese name is 「话多熊」 and the English name is 「Rap Bear」.

## See the app

Above, **eight original pictures** illustrate the pages. The repository includes all **13 original screenshots** requested for publication: 12 interface images (including one narrow navigation crop) and one app icon. See the [screenshot index](docs/SCREENSHOTS.md) for the remaining photographs and the icon. Every original image is unedited; visible development-era labels, example data, and local paths remain.

The current public source is not an exact snapshot of the code used to build this release. For example, the public source still has the old default hotkey and data path; for v1.0.2, use the release notes, packaged preset, and actual app UI as the reference. Some historic screenshots, interface text, and internal identifiers retain old names. See the [release and signing notes](docs/CODE-SIGNING.md).

The interface and backend are written in Rust. The settings window uses Tauri 2 and bundles its front-end assets. The source targets Windows 10/11 x64. Microsoft Edge WebView2 Runtime is required at runtime and is normally included with Windows 11. Neither the source nor a build you make includes a speech engine, model, or CUDA runtime.

### Choose one speech model

The app uses **Confucius4-R2T2 1.7B**. The Lite edition (Q4) is about **1.11 GiB** and uses less disk space. The Standard edition (Q8) is about **2.31 GiB** for more detail. Choose one; there is no need to download both.

[The authors' paper](https://arxiv.org/abs/2611.06043) reports a **5.76% recognition error rate** on 13 Chinese and English streaming tests, placing R2T2 first among the evaluated open models. **This is the authors' benchmark under their test setup, not a universal ranking of all models.** The model supports audio chunks from 80 ms to 2 s. In the 80 ms low-latency configuration, which trades some accuracy, the authors report average output lag below **0.5 seconds**. This refers to when text becomes stable, excluding computation, queuing, and insertion into the target window. **The current app records first and recognizes afterward; it is not a live subtitle tool.**

### Choose a speech engine for your graphics hardware

Open *Models* and handle the speech engine recommended for your computer, then choose either model under *Recognition models*. The app uses the [audio.cpp v0.9.4 official package](https://github.com/0xShug0/audio.cpp/releases/tag/v0.9.4). **You do not need to install CUDA Toolkit separately.** If the automatic choice is unsuitable, expand the manual selection and choose a package within the vendor's supported range.

- **NVIDIA RTX 20–50**: with driver major version ≥580 and only NVIDIA graphics detected, the app normally chooses CUDA 13.3. With a driver below 580, it chooses CUDA 12.4; you can also update the driver as appropriate for your card.
- **RTX laptops with Intel/AMD integrated graphics, or AMD/Intel graphics**: the app normally chooses Vulkan.
- **No usable graphics card**: choose CPU. CUDA 13.3 requires compute capability ≥7.5 and driver ≥580; GTX 10-series and V100 are outside that package's support range. Availability of CPU, Vulkan, and other options still depends on your hardware, driver, model-page recommendation, and [NVIDIA compatibility notes](https://docs.nvidia.com/cuda/cuda-toolkit-release-notes/index.html).

### Manual downloads: where to put engines and models

Try the built-in download on *Models and engines* first. **Prepare engines and models separately: install only the engine suited to your machine and choose one of the two models.** The links below follow the download metadata inside the v1.0.2 release packages. Extract each engine archive first and use the final paths; each model must be a complete `.gguf` file.

| Download and extract | Final location under the engine root `backends` | Final location under the model root `models` |
| --- | --- | --- |
| [Vulkan engine archive](https://github.com/0xShug0/audio.cpp/releases/download/v0.9.4/audio-v0.9.4-bin-windows-x64-vulkan.zip) | `bin-vulkan\audiocpp_server.exe` | — |
| [CPU engine archive](https://github.com/0xShug0/audio.cpp/releases/download/v0.9.4/audio-v0.9.4-bin-windows-x64-cpu.zip) | `bin\audiocpp_server.exe` | — |
| [CUDA 12.4 engine](https://github.com/0xShug0/audio.cpp/releases/download/v0.9.4/audio-v0.9.4-bin-windows-x64-cuda12.4.zip) and [runtime](https://github.com/0xShug0/audio.cpp/releases/download/v0.9.4/audio-v0.9.4-cudart-windows-x64-cuda12.4.zip) archives | `bin-cuda12.4\audiocpp_server.exe` | — |
| [CUDA 13.3 engine](https://github.com/0xShug0/audio.cpp/releases/download/v0.9.4/audio-v0.9.4-bin-windows-x64-cuda13.3.zip) and [runtime](https://github.com/0xShug0/audio.cpp/releases/download/v0.9.4/audio-v0.9.4-cudart-windows-x64-cuda13.3.zip) archives | `bin-cuda13.3\audiocpp_server.exe` | — |
| [Lite Q4 model](https://hf-mirror.com/Nairod785/Confucius4-R2T2-Q4_K_M-GGUF/resolve/main/r2t2-q4_k_m.gguf) | — | `r2t2-q4_k_m\r2t2-q4_k_m.gguf` |
| [Standard Q8 model](https://hf-mirror.com/davidxifeng/Confucius4-R2T2-gguf/resolve/main/r2t2-q8_0.gguf) | — | `r2t2-q8_0\r2t2-q8_0.gguf` |

**Choose the correct root first; it depends on the edition:**

| Edition | Engine root | Model root |
| --- | --- | --- |
| Installed | `%LOCALAPPDATA%\RapBear\backends\` | `%LOCALAPPDATA%\RapBear\models\` |
| Portable | `<extracted folder>\userdata\backends\` | `<extracted folder>\userdata\models\` |

- **Extract engines to the right level:** Put the archive's files directly in the matching `bin…` subfolder. `audiocpp_server.exe` and its DLLs belong together there; avoid an extra repeated folder level. For the installed Vulkan example, the final executable is `%LOCALAPPDATA%\RapBear\backends\bin-vulkan\audiocpp_server.exe`. For portable, only replace the root with `<extracted folder>\userdata\backends\`. Extract both CUDA archives into the same `bin-cuda…` folder, keeping their internal folders. A ZIP or `.part` file is not an installed engine. You do not need to install CUDA Toolkit separately.
- **Save models under their own names:** For the installed edition, Standard Q8 belongs at `%LOCALAPPDATA%\RapBear\models\r2t2-q8_0\r2t2-q8_0.gguf`; Lite Q4 uses `r2t2-q4_k_m\r2t2-q4_k_m.gguf` under the same root. For portable, replace the root with `<extracted folder>\userdata\models\`. Keep each subfolder, filename, and `.gguf` suffix. Do not leave models loose in the root or rename an unfinished `.part` download as a finished model. Do not write automatic and manual copies into the same path at the same time.

The package's [v1.0.2 NOTICE.md](https://github.com/chichi233/Raper-B/releases/download/v1.0.2/NOTICE.md) lists model lengths and SHA-256 values plus engine metadata. The links here are the sources used by the app's built-in downloads; the current public repository manifest and source defaults belong to an older snapshot. Actual automatic download availability depends on your network. Restart and check status on *Models and engines*, then select a verified model. Use *Verify again* if available. Keep installed and portable resources separate. See the [resource notes](docs/RESOURCES.md) for mirror, fixed-commit, and historical details.

## Privacy and optional translation

Recordings go to the local inference engine. Dictation entries are stored in the application data directory: `%LOCALAPPDATA%\RapBear` by default for installed builds and `userdata` for portable builds. **History is kept permanently by default**, with 30-day, 7-day, or 24-hour cleanup available on History. You can also delete entries individually or clear history. Remember to review what you want to keep before copying entries, clearing history, or uninstalling.

Translation is off by default. When enabled, use the translation shortcut (Right Shift by default) and speak what you want translated. The default endpoint is local, but still requires a separately running service; configure its model name there. If you enter an external HTTP(S) endpoint, text to translate is sent to that service. Recognition and translation are separate flows. See the [privacy notice](docs/PRIVACY.md).

## Build from source and contribute

Prepare Windows 10/11 x64, the Visual Studio 2022 Build Tools **Desktop development with C++** workload, and Rust stable with `rustfmt` and `clippy` (see `rust-toolchain.toml`; target `x86_64-pc-windows-msvc`). WiX Toolset 3.14.1 for local MSI builds and Inno Setup 6 for EXE installers are optional. The front end uses static files in the repository; Node.js is not needed.

```powershell
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked

cargo build --release --target x86_64-pc-windows-msvc -p hlz-desktop -p hlz-core

# Unsigned installers for checking the build
powershell -NoProfile -ExecutionPolicy Bypass -File pack\build_msi.ps1 -Version 1.0.2 -UnsignedForCI
powershell -NoProfile -ExecutionPolicy Bypass -File pack\build.ps1 -Arch x64 -UnsignedForCI
```

The [Windows build and tests workflow](.github/workflows/release.yml) runs on pushes to `main`, `v*` tags, pull requests, and manual dispatch. It runs the Rust workspace tests only. **It does not build release packages, submit cloud signing requests, or create Releases.** v1.0.2 was packaged locally by the maintainer and uploaded manually; the current public source is not an exact snapshot of that release. The workflow does not publicly reproduce the v1.0.2 packages end to end. The optional [local signing helper](pack/sign.ps1) only runs when a builder supplies their own certificate. The repository contains no private keys, certificates, or API tokens. SignPath Foundation remote signing is not configured yet.

Read the [contribution guide](CONTRIBUTING.md) before proposing changes. Include a minimal reproduction and version information in feedback, and keep real recordings, dictations, tokens, and identity documents out of issues. For current download and signing status, see [build and signing status](docs/CODE-SIGNING.md).

## Layout and third-party components

| Directory | Role |
| --- | --- |
| `apps/hlz-app/` | Tauri 2 settings window, tray, global hotkeys, and static UI. |
| `crates/hlz-core/` | Dictation state machine, engine process management, translation, and resource verification. |
| `crates/hlz-engine/`, `crates/hlz-platform/` | Local inference, Windows audio, keyboard, graphics detection, and window integration. |
| `crates/hlz-text/`, `crates/hlz-storage/` | Text processing and vocabulary; settings and history. |
| `crates/hlz-pill/`, `crates/hlz-types/` | Floating status bar and shared types. |
| `resources/manifest.json` | Versions, sources, sizes, and SHA-256 values for separately downloaded resources. See [resource notes](docs/RESOURCES.md). |
| `pack/`, `.github/workflows/release.yml` | Optional local packaging scripts and a tests-only workflow. |

**Repository source is licensed under [Apache License 2.0](LICENSE), Copyright 2026 RapBear contributors.** `audio.cpp` v0.9.4 (`0xShug0/audio.cpp`, Apache-2.0) is a separate upstream engine. Quantized models come from the `Nairod785` and `davidxifeng` Confucius4 R2T2 GGUF repositories and are subject to the NetEase Youdao [model license](https://github.com/netease-youdao/Confucius4-R2T2/blob/master/MODEL_LICENSE), **not the project's Apache-2.0 license**. Both are obtained separately on demand and are not bundled in this repository or its source distribution. Smiley Sans v1.1.1 is licensed under SIL Open Font License 1.1; copyright atelierAnchor. Check each upstream component's terms when publishing, modifying, or redistributing it.
