# RapBear Privacy Notice

Last updated: December 27, 2026. Applies to RapBear source code and its release packages. The v1.0.2 binaries are unsigned; see the [release and signing notes](CODE-SIGNING.md). Third-party inference engines, models, and services you choose separately are governed by their own rules.

## What is processed on your device

- Microphone audio, dictation text, and optional text for translation are used for the features you start. The Windows version uses local microphones, hotkeys, and input integration; dictation inference is processed by an inference engine that the app launches on your device. The default translation URL is the local address `http://127.0.0.1:1234/v1/chat/completions`.
- Settings, dictation history, and related runtime information are stored in the local user data directory; the installed edition defaults to `%LOCALAPPDATA%\RapBear`, and the portable edition uses its own `userdata`. Whether history is retained, and for how long, follows your settings. The app does not require a RapBear account, and the project does not operate a dictation cloud service. Processed content alone cannot guarantee anonymity; outputs may contain personal information, so protect them accordingly.
- Installers and portable archives are distributed through GitHub Releases. Installing or extracting them, and downloading models or engines through the app, require network access to the corresponding service. The repository's GitHub Actions tests do not upload build output. No SignPath cloud-signing request is configured for this project, and the app does not automatically upload recordings, dictation history, or device information for code signing or verification.

## Network access that you initiate

- **Component downloads:** When you choose to install an engine or model in the app, it requests the corresponding files from the URLs listed in the [resource manifest](../resources/manifest.json). These currently include the `audio.cpp` inference engine from GitHub Releases and models from `hf-mirror.com`, as well as any mirrors or resumption requests specified by the manifest. Recipients can see your IP address and standard HTTP/TLS request information. Downloads may be large; the app checks the sizes and SHA-256 hashes listed in the manifest.
- **Optional translation:** If you enter an HTTP(S) endpoint and model in settings and enable translation, the text to be translated is sent to that endpoint. The default points to your local machine; when you choose an external address, the service you select and its privacy rules govern further processing. Confirm that you trust the operator before using an external address.
- **Development and distribution:** GitHub Actions runs tests, but the v1.0.2 packages were built locally and uploaded through GitHub Releases; the current public source is not an exact snapshot of that release. Neither path automatically sends runtime recordings, dictation history, or device information to the maintainer or a code-signing service. GitHub handles access information when you browse the repository or workflow logs under its own rules.

The app does not require you to sign in to a third-party dictation service; leave translation disabled if you do not need it. The app does not upload local history as usage analytics to a project-operated server. If your network, operating system, extensions, or self-modified builds add telemetry or synchronization, the people who enable those additions are responsible for them.

## Your choices and cleanup

- You can change the history retention period or delete history in settings. For a complete cleanup, you can also delete the app's local data directory, including settings, history, and downloaded models and engines. Uninstalling may leave this user data behind, so exit the app before deleting it.
- In an installed, portable, or locally built copy, dictation is unavailable until you prepare an engine and model. A portable build stores app-managed data under its own `userdata` folder when run from a writable directory. Translation is optional and disabled by default; a local translation service is still a separate service that you configure.
- When providing feedback through GitHub Issues, include only the information needed. Do not publish recordings, history, tokens, or other sensitive content. For privacy-related questions, start by describing only the conditions needed to reproduce the issue.

## Third-party terms and changes

The `audio.cpp` inference engine comes from an upstream open-source repository. Quantized models come from third-party publishers and use their own model licenses. Models and engines are not tracked by this source repository. Questions about the software's local storage or network features can be raised in [repository Issues](https://github.com/chichi233/Raper-B/issues). When features or data flows change materially, this notice will be updated with a new date; changes remain visible in the repository history.
