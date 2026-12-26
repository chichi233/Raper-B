# RaperB 下载说明与 Code signing policy

**Current status: source is public; SignPath Foundation approval and signing are not complete.** There is no signed official installer yet. The unsigned MSI produced by GitHub Actions is a temporary CI artifact for testing and signing hand-off, not an official release. Please do not redistribute an unsigned build as an official RaperB package.

## Intended official downloads

Official releases will be published only in [GitHub Releases](https://github.com/chichi233/Raper-B/releases). At present that page does not contain a signed installer. The repository cannot supply a certificate, private key, API token, or a fake signed package on the user's behalf; those are provided only through SignPath after review.

## Application purpose and source

RaperB (话痨熊) is an open-source Windows voice dictation application. The user speaks through a microphone and receives editable text at the cursor; optional translation can use a user-configured, OpenAI-compatible service. The source is written in Rust and the UI uses Tauri 2. It runs a local inference engine and GGUF models derived from upstream releases. The inference engine and models are downloaded on demand and are not bundled in the repository or our signed MSI. Their upstream licenses and providers are listed in the repository README and `resources/manifest.json`. The project is available under the OSI-approved Apache License 2.0. No commercial dual license is offered by the RaperB maintainers.

The build workflow is public in the repository at `.github/workflows/release.yml`. After the project is approved, signing will use SignPath's hosted service and the SignPath Foundation certificate. The certificate and private key remain under SignPath's control. SignPath Foundation is the publisher shown on a successful signature, not a claim that the Foundation authored the application.

## Code signing policy

**Free code signing provided by SignPath.io, certificate by SignPath Foundation.** This is the policy the project intends to adopt once approved; it does not describe an active signing entitlement today.

- **Authors and reviewers:** [@chichi233](https://github.com/chichi233) is currently the sole public maintainer, responsible for changes, review, and release decisions. Contributions from other people should arrive as pull requests and receive maintainer review before merge. See [CONTRIBUTING.md](../CONTRIBUTING.md).
- **Approvers:** [@chichi233](https://github.com/chichi233). Every release signing request requires manual review of the source commit, GitHub-hosted build, and artifacts in the SignPath console before approval.
- **Built from this project:** Signing is limited to RaperB artifacts built from this repository by its trusted workflow. Upstream engines, third-party models, user-modified builds, or independent repackages are not signed under this project's request.
- **Signing hand-off:** Proposed artifact configuration: [`.signpath/artifact-configuration-msi.xml`](../.signpath/artifact-configuration-msi.xml). It requests a signature on the MSI and the embedded `RaperB.exe`. This is a prepared configuration, not proof that either signature exists. Actual slugs, policy, origin, and acceptance of the configuration must come from the SignPath console after approval.
- **Release checks:** A successful signing request must be followed by checks on the downloaded Windows artifact. We intend to confirm the outer MSI and embedded executable chains, publisher, timestamps, and checksums before publishing a tag build to GitHub Releases. No step is claimed as passed until a real signed artifact is available for verification.
- **Privacy:** See [PRIVACY.md](PRIVACY.md). The app uses local microphone processing and user-configured network endpoints; see its policy for details.

## Third-party components

The runtime inference engine is `audio.cpp` v0.9.4 from `0xShug0/audio.cpp`. The project source says it is Apache-2.0; that upstream project controls and signs its own releases. Model files come from external publishers under separate terms, not under this project's signature. The README identifies the current model sources and license. Microsoft WebView2 is a system/OS runtime prerequisite; installation instructions do not replace a Microsoft-signed runtime with a self-signed binary.

Questions about build provenance or the signing policy can be raised through repository Issues. Do not post API tokens, private keys, or personal identity documents in a public issue.
