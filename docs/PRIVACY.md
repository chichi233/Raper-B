# RaperB Privacy Notice

Last updated: December 26, 2026. Applies to RaperB 1.0.1 source code and release builds in this repository. Third-party inference engines, models, and services you choose separately are governed by their own rules.

## What is processed on your device

- Microphone audio, dictation text, and optional text for translation are used for the features you start. The Windows version uses local microphones, hotkeys, and input integration; dictation inference is processed by an inference engine that the app launches on your device. The default translation URL is the local address `http://127.0.0.1:1234/v1/chat/completions`.
- Settings, dictation history, and related runtime information are stored in the local user data directory. Whether history is retained, and for how long, follows your settings. The app does not require a RaperB account, and the project does not operate a dictation cloud service. Processed content alone cannot guarantee anonymity; outputs may contain personal information, so protect them accordingly.
- The v1.0.1 GitHub Release provides an existing unsigned MSI installer and an existing unsigned lightweight portable ZIP, each with its matching `.sha256` checksum file. CI separately builds an unsigned MSI for inspection; it does not publish automatically when tags are pushed. The app does not automatically upload recordings, dictation history, or device information for code signing or verification.

## Network access that you initiate

- **Component downloads:** When you choose to install an engine or model in the app, it requests the corresponding files from the URLs listed in the [resource manifest](../resources/manifest.json). These currently include the `audio.cpp` inference engine from GitHub Releases and models from `hf-mirror.com`, as well as any mirrors or resumption requests specified by the manifest. Recipients can see your IP address and standard HTTP/TLS request information. Downloads may be large; the app checks the sizes and SHA-256 hashes listed in the manifest.
- **Optional translation:** If you enter an HTTP(S) endpoint and model in settings and enable translation, the text to be translated is sent to that endpoint. The default points to your local machine; when you choose an external address, the service you select and its privacy rules govern further processing. Confirm that you trust the operator before using an external address.
- **Development and releases:** GitHub Actions is used for builds and tests and does not receive runtime recordings or dictation history. When you download release files or CI artifacts from GitHub, GitHub handles access information under its own rules.

The app does not require you to sign in to a third-party dictation service; leave translation disabled if you do not need it. The app does not upload local history as usage analytics to a project-operated server. If your network, operating system, extensions, or self-modified builds add telemetry or synchronization, the people who enable those additions are responsible for them.

## Your choices and cleanup

- You can change the history retention period or delete history in settings. For a complete cleanup, you can also delete the app's local data directory, including settings, history, and downloaded models and engines. Uninstalling may leave this user data behind, so exit the app before deleting it.
- With either the installed edition or the lightweight portable edition, dictation is unavailable until you download an engine and model. The portable edition stores app-managed data under its own `userdata` folder when extracted into a writable directory. If you do not configure an external translation service, you can still use a local translation service.
- When providing feedback through GitHub Issues, include only the information needed. Do not publish recordings, history, tokens, or other sensitive content. For privacy-related questions, start by describing only the conditions needed to reproduce the issue.

## Third-party terms and changes

The `audio.cpp` inference engine comes from an upstream open-source repository. Quantized models come from third-party publishers and use their own model licenses. Models and engines are not tracked by this source repository. Questions about the software's local storage or network features can be raised in [repository Issues](https://github.com/chichi233/Raper-B/issues). When features or data flows change materially, this notice will be updated with the corresponding version and material changes will be noted in the release notes.
