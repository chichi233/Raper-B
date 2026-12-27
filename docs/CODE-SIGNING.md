# RaperB download and file verification

Last updated: December 27, 2026. Applies to the RaperB v1.0.1 assets attached to GitHub Releases. The [Chinese download guide](../README.md) covers first use, engine selection, and manual model downloads.

## Current release status

- Official downloads are available only from the `v1.0.1` entry on [GitHub Releases](https://github.com/chichi233/Raper-B/releases/tag/v1.0.1). The source repository stores only source code and build configuration, not large models, inference engines, or installers.
- This release provides an existing Windows x64 MSI installer and a lightweight Windows x64 portable ZIP, each with its matching `.sha256` checksum file. Both packages are **unsigned**. The MSI and the `RaperB.exe` extracted from the portable ZIP report `NotSigned` to Authenticode.
- The portable ZIP contains the application, portable marker, default configuration, and documentation. It does not contain the WebView2 runtime, inference engines, CUDA libraries, or speech models. Extract the complete archive into an ordinary writable folder and launch `RaperB.exe`; it uses the system-installed Microsoft Edge WebView2 Runtime. The app downloads engines and models on demand through its in-app entry point.
- The project does not use a cloud code signing service and has no signing credentials or signed artifacts. Information about publisher names, HSMs, or timestamps for free signing services does not apply to this release.
- Because the packages are unsigned, Windows cannot verify the publisher identity and may display a SmartScreen or "Unknown publisher" warning when they are downloaded or run. SHA-256 lets you check that a downloaded file matches the published value. Checksums and digital signatures are different; neither is a security audit or guarantee.

## v1.0.1 release files

The release page has four attachments: two packages and one checksum file for each package. Each checksum file is plain text containing its package's SHA-256 hash and filename.

| File | Bytes | Purpose / SHA-256 |
| --- | ---: | --- |
| `RaperB-1.0.1-Windows-x64.msi` | 4,268,032 | Windows x64 installer; SHA-256: `81a3a96c66b38c4444dbf108f6f268c439c3d909092623fe476b6e90a4038ffb` |
| `RaperB-1.0.1-Windows-x64.msi.sha256` | 95 | Checksum file for the MSI. |
| `RaperB-Portable-v1.0.1-win-x64.zip` | 4,936,564 | Lightweight portable ZIP; SHA-256: `ce7627156892cbac6e5cdf50ab73feb53977a9d18ea29c7ae0bc394e39e65004` |
| `RaperB-Portable-v1.0.1-win-x64.zip.sha256` | 101 | Checksum file for the portable ZIP. |

## Verification on Windows

Download a package and its matching checksum file into the same folder. Open PowerShell in that folder and compute the SHA-256 hash of the package you downloaded (comparison is case-insensitive):

```powershell
Get-FileHash .\RaperB-1.0.1-Windows-x64.msi -Algorithm SHA256
Get-FileHash .\RaperB-Portable-v1.0.1-win-x64.zip -Algorithm SHA256
```

Compare the `Hash` for the MSI with `81a3a96c66b38c4444dbf108f6f268c439c3d909092623fe476b6e90a4038ffb` and the `Hash` for the ZIP with `ce7627156892cbac6e5cdf50ab73feb53977a9d18ea29c7ae0bc394e39e65004`. Each must also match the contents of its attached `.sha256` file.

You can check the MSI and, after extracting the entire portable ZIP, the main executable with the following command. Both currently report `NotSigned`:

```powershell
Get-AuthenticodeSignature .\RaperB-1.0.1-Windows-x64.msi | Format-List Status, StatusMessage
Get-AuthenticodeSignature .\RaperB-Portable-v1.0.1-win-x64\RaperB.exe | Format-List Status, StatusMessage
```

## Build and release process

`.github/workflows/release.yml` runs tests and builds an unsigned x64 MSI on GitHub-hosted `windows-latest` runners. The result is retained for 7 days as a temporary CI artifact for inspection. It does not submit signing requests or automatically publish or overwrite GitHub Releases when a tag is pushed. The maintainer checks the files and attaches verified release assets to GitHub Releases.

The v1.0.1 MSI, lightweight portable ZIP, and their checksum files are existing artifacts uploaded manually by the maintainer. Neither package was signed through a cloud signing service. This publication does not claim that the attached packages were rebuilt by CI from the release tag; the workflow above describes what the current CI builds.

On December 27, 2026, the source manifest was updated to pin the two model mirror URLs to explicit Hugging Face revisions while retaining the existing file names, sizes, and hashes. The Q4 revision also corrects the renamed upstream repository. The change is tested in source and does not change the manifest or binaries inside the existing v1.0.1 assets. See [the resource guide](RESOURCES.md) for source and manual-download details.

`pack/sign.ps1` in the repository is an optional local signing helper that reads only a certificate supplied through the caller's environment. This project does not include a certificate or private key, and this release did not use the helper. Files repackaged independently by other individuals or third parties are not among the release files listed above.

## Reporting issues

Questions about build provenance or verification can be raised through repository Issues. Do not paste tokens, private keys, personal identification documents, or unredacted recordings or transcripts into public Issues.
