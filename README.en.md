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

This example uses **Left Ctrl** and Chinese recognition. Use the shortcut shown on your own General page; the installed default is **Ctrl+Shift+F9**, with Chinese, English, or automatic language selection.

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

## Download v1.0.1 and see the app

Get the files from the [RapBear v1.0.1 release](https://github.com/chichi233/Raper-B/releases/tag/v1.0.1). Users can download a packaged release without building it:

| File | Which one to choose |
| --- | --- |
| `RapBear-1.0.1-Windows-x64.msi` | Installer. Installs the application and creates a `RapBear` Start menu shortcut. |
| `RapBear-Portable-v1.0.1-win-x64.zip` | Portable edition. Extract it and run `RapBear.exe` in the extracted folder; the app keeps its data under `userdata` beside it. |

Each package has its own `.sha256` file to check download integrity. **The v1.0.1 installer, portable archive, and app executable have no Authenticode digital signature.** A matching hash checks bytes, not a code-signing identity or signature validity. Read the [release and signing notes](docs/CODE-SIGNING.md) for verification details, installation and uninstall scope, and known naming differences. Prepare the model and speech engine separately after installing or extracting; they are not bundled.

Above, **eight original pictures** illustrate the pages. The repository includes all **13 original screenshots** requested for publication: 12 interface images (including one narrow navigation crop) and one app icon. See the [screenshot index](docs/SCREENSHOTS.md) for the remaining photographs and the icon. Every original image is unedited; visible development-era labels, example data, and local paths remain.

The installer's MSI properties use `RapBear`, as does its Start menu shortcut. The current public source is not an exact snapshot of the code used to build the release package. Some interface text, tray strings, and internal identifiers still use development or compatibility names. See the [release and signing notes](docs/CODE-SIGNING.md); those strings do not indicate a separate product.

The interface and backend are written in Rust. The settings window uses Tauri 2 and bundles its front-end assets. The source targets Windows 10/11 x64. Microsoft Edge WebView2 Runtime is required at runtime and is normally included with Windows 11. Neither the source nor a build you make includes a speech engine, model, or CUDA runtime.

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

The [Windows build and tests workflow](.github/workflows/release.yml) runs on pushes to `main`, `v*` tags, pull requests, and manual dispatch. It runs the Rust workspace tests only. **It does not build release packages, submit cloud signing requests, or create Releases.** v1.0.1 was packaged locally by the maintainer and uploaded manually, not produced end to end by that public CI workflow. The optional [local signing helper](pack/sign.ps1) only runs when a builder supplies their own certificate. The repository contains no private keys, certificates, or API tokens. SignPath Foundation remote signing is not configured yet.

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
