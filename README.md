# RaperB

A Windows desktop dictation tool that turns speech into editable text: hold or press a global hotkey and speak, and the transcript is entered into the active application. It can also translate spoken Chinese into English and other target languages. The UI and backend are written in Rust, the settings window uses Tauri 2, and the frontend assets are embedded directly in the application.

> **Release status:** v1.0.1 is available on [GitHub Releases](https://github.com/chichi233/Raper-B/releases/tag/v1.0.1) as an **unsigned** Windows x64 MSI installer and a lightweight portable ZIP, each with its matching `.sha256` checksum file. See [Download and file verification](docs/CODE-SIGNING.md) for verification instructions. Cloud code signing is not enabled; Windows may report an unknown publisher or display a SmartScreen warning.

## Features

- **Local dictation:** Hold or toggle the global hotkey to record. When recording ends, the local inference service outputs text and types it at the active cursor.
- **Local translation:** Configure a local OpenAI-compatible service in settings (the default is `http://127.0.0.1:1234/v1/chat/completions`) to translate spoken Chinese into English text.
- **Local storage:** The installed edition stores recognition history and settings in the current user's data directory; the portable edition keeps its app-managed data in its own `userdata` folder. History can be set to be cleared automatically after 24 hours, 7 days, or 30 days; other values (such as keeping it forever) do not trigger automatic cleanup.
- **Unobtrusive interface:** Runs in the system tray with a floating dictation status pill. The dark or light appearance follows the system setting or can be switched manually.

## Download and first use

1. From [v1.0.1 Releases](https://github.com/chichi233/Raper-B/releases/tag/v1.0.1), choose the Windows x64 MSI installer or the lightweight portable ZIP, together with its matching `.sha256` checksum file. The MSI installs for the current user. To use the portable ZIP instead, extract the entire archive into an ordinary writable folder and launch `RaperB.exe`; it uses the system-installed Microsoft Edge WebView2 Runtime and does not bundle the runtime, inference engines, or models. Verify the downloaded file's SHA-256 hash using the [verification instructions](docs/CODE-SIGNING.md) before launching it.
2. Open the settings window after launching the app and check the microphone, trigger mode, and hotkey (default: `Ctrl+Shift+F9`). On the **Models / Engines** page, choose Lite Q4 or Standard Q8. The app downloads the corresponding engine and GGUF model from the upstream URLs listed in the manifest and verifies their SHA-256 hashes.
3. To use translation, enable it on the **Translation** page and enter a compatible service URL. The default URL, `http://127.0.0.1:1234/v1/chat/completions`, points to the local machine. The app also allows other HTTP(S) URLs; in that case, the text to be translated is sent to the service you specify. Review that service's rules before using an external URL.

## Supported platforms

- Windows 10/11 x64 (the development and release target).
- WebView2 Runtime is required (included with Windows 11; on Windows 10, it can be installed from Microsoft's official download).
- Desktop integration features such as audio devices, global hotkeys, and floating windows rely on Windows APIs. Other operating systems are outside the scope of the current release.

## Building from source

### Development environment

- Windows 10/11 x64 and Visual Studio 2022 Build Tools with the **Desktop development with C++** workload.
- Rust stable with `rustfmt` and `clippy` (see `rust-toolchain.toml`), targeting `x86_64-pc-windows-msvc`.
- Optional: WiX Toolset 3.14.1, required only to build the MSI installer. If it is missing, the scripts download it from the official release to `%TEMP%` and verify its hash.
- Optional: Inno Setup 6, needed only to build the EXE installer locally.
- Node.js is **not required**: the frontend consists of static files already provided in the repository. Tauri is compiled through Cargo.

### Common commands

```powershell
# Run all tests (the first compilation takes several minutes)
cargo test --workspace --locked

# Build only the main application and core process
cargo build --release --target x86_64-pc-windows-msvc -p hlz-desktop -p hlz-core

# Build an unsigned x64 MSI in out\ci-msi-unsigned\ to inspect the build result (CI uses this entry point too)
powershell -NoProfile -ExecutionPolicy Bypass -File pack\build_msi.ps1 -Version 1.0.1 -UnsignedForCI

# Build an unsigned x64 EXE installer and internal executables in out\ci-unsigned\
powershell -NoProfile -ExecutionPolicy Bypass -File pack\build.ps1 -Arch x64 -UnsignedForCI

# Optional: build a signed EXE using a local certificate that you supply (not used by CI or this repository's releases)
#   RAPERB_SIGN_PFX / RAPERB_SIGN_PFX_PASSWORD or RAPERB_SIGN_THUMBPRINT
powershell -NoProfile -ExecutionPolicy Bypass -File pack\build.ps1 -Arch x64

```

Build artifacts are written to the git-ignored `tmp/` or `out/` directories inside the repository. Packages produced with `-UnsignedForCI` **are not digitally signed** and are intended only for local inspection or CI artifacts; pushing a tag does not publish them automatically. The repository does not store any private keys, certificates, or `.pfx` files. `pack/sign.ps1` is a local helper only for scenarios where you sign builds yourself; the publisher identity and trust chain depend on the certificate supplied by the caller.

## GitHub Actions and releases

- `.github/workflows/release.yml` runs on `push` to `main`, on a `push` of a `v*` tag, on a pull request, or when triggered manually. On a hosted `windows-latest` runner, it builds the project, runs `cargo test --workspace --locked`, and generates an unsigned MSI for inspection.
- The workflow does not call a cloud signing service, does not need cloud signing credentials, and does not automatically create, update, or overwrite a GitHub Release when a tag is pushed. Unsigned CI artifacts are retained for 7 days and are separate from the files attached to a Release.
- The current v1.0.1 Release provides the MSI installer and lightweight portable ZIP, each with its matching `.sha256` checksum file. These existing artifacts were checked and uploaded manually by the maintainer; this does not claim that CI rebuilt them from the tag. Neither package is Authenticode-signed. For future versions, verify the tests and artifact provenance first, then attach verifiable checksums in the same way.
- Publishing source code does not require handing a private key to CI. The current release is not Authenticode-signed and does not use a cloud code signing service. See [CODE-SIGNING.md](docs/CODE-SIGNING.md) for details.

## Project structure

| Path | Purpose |
| --- | --- |
| `apps/hlz-app/` | Desktop settings window (Tauri 2), system tray, global hotkeys, and static UI assets. |
| `crates/hlz-core/` | Dictation state machine, engine process management, translation, and resource manifest verification. |
| `crates/hlz-engine/` | Local inference HTTP client and loopback address validation. |
| `crates/hlz-platform/` | Windows integration for recording, keyboard injection, GPU detection, desktop windows, and related features. |
| `crates/hlz-text/` | Text normalization, replacement dictionaries, deduplication, and legacy behavior comparison tests. |
| `crates/hlz-storage/` | Local persistence for settings and history. |
| `crates/hlz-pill/` | Floating dictation status pill. |
| `crates/hlz-types/` | Shared data types and serialization. |
| `pack/` | MSI and EXE installer build scripts and generated MSI inputs (`msi/`, `hlz.iss`). |
| `resources/manifest.json` | Manifest of inference engines and models downloaded at runtime (versions, sizes, SHA-256 hashes, and upstream URLs). |
| `.github/workflows/release.yml` | GitHub Actions tests and unsigned MSI build. |

## Third-party components and open-source licenses

- The project's **source code license** is the [Apache License 2.0](LICENSE), Copyright 2026 RaperB contributors.
- **Inference engine:** `audio.cpp` v0.9.4 (`0xShug0/audio.cpp`, Apache-2.0) is a separate upstream component. The source repository does not include the engine; the app can download it on demand.
- **Speech models:** The GGUF quantized weights for Confucius4 R2T2 come from `Nairod785/Confucius4-R2T2-Q4_K_M-GGUF` and `davidxifeng/Confucius4-R2T2-gguf`. The model weights are subject to the NetEase Youdao model license (**not** this project's Apache-2.0 license). The repository does not track model files; the app can download them on demand.
- **UI font:** Smiley Sans v1.1.1, licensed under the SIL Open Font License 1.1, copyright atelierAnchor.
- **Application runtime:** Windows 11 includes WebView2; on Windows 10, install WebView2 Evergreen Runtime using Microsoft's official instructions. The portable package does not include a WebView2 runtime.

This repository contains no private keys, certificates, or API tokens.

## FAQ

- **There is no engine or model on first launch:** Open settings and download the recommended inference backend for your graphics card, then choose a Lite Q4 model (about 1.1 GB) or a Q8 model (about 2.3 GB). The app verifies the SHA-256 hash after downloading.
- **Windows reports an unknown publisher:** The v1.0.1 MSI and the `RaperB.exe` in the portable ZIP are not Authenticode-signed. Verify the download's SHA-256 hash using the [verification instructions](docs/CODE-SIGNING.md) and confirm the source.
- **`pack/build_msi.ps1` fails to download WiX:** Download it manually from the official release and specify it with `-WixBin <bin directory>` or `HLZ_WIX_BIN`.
- **Model downloads are slow:** The manifest uses Hugging Face mirror URLs by default (see `resources/manifest.json`). You can change them to other trusted mirrors.

## License

This project is released under the Apache License 2.0. See [LICENSE](LICENSE) for details.
