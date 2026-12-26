# RaperB download and file verification

Last updated: December 26, 2026. Applies to the RaperB v1.0.1 assets attached to GitHub Releases.

## Current release status

- Official downloads are available only from the `v1.0.1` entry on [GitHub Releases](https://github.com/chichi233/Raper-B/releases/tag/v1.0.1). The source repository stores only source code and build configuration, not large models, inference engines, or installers.
- This release provides only the existing Windows x64 MSI installer and its matching checksum file; the installer is **unsigned**. Its Authenticode status on Windows is `NotSigned`.
- No portable version or split archives are published. On first use, the installed app downloads inference engines and models on demand through an in-app entry point.
- The project does not use a cloud code signing service and has no signing credentials or signed artifacts. Information about publisher names, HSMs, or timestamps for free signing services does not apply to this release.
- Because the installer is unsigned, Windows cannot verify its publisher identity and may display a SmartScreen or "Unknown publisher" warning when it is downloaded or run. SHA-256 lets you check that a downloaded file matches the published value. Checksums and digital signatures are different; neither is a security audit or guarantee.

## v1.0.1 release files

The release page has only two attachments: one installer and one checksum file containing only the installer's SHA-256 hash.

| File | Bytes | Purpose / SHA-256 |
| --- | ---: | --- |
| `RaperB-1.0.1-Windows-x64.msi` | 4,268,032 | Windows x64 installer; SHA-256: `81a3a96c66b38c4444dbf108f6f268c439c3d909092623fe476b6e90a4038ffb` |
| `RaperB-1.0.1-Windows-x64.msi.sha256` | 95 | Plain-text checksum file containing the hash from the row above and the installer filename. |

## Verification on Windows

Open PowerShell in the download directory and compute the installer's SHA-256 hash (case-insensitive):

```powershell
Get-FileHash .\RaperB-1.0.1-Windows-x64.msi -Algorithm SHA256
```

The `Hash` value must match `81a3a96c66b38c4444dbf108f6f268c439c3d909092623fe476b6e90a4038ffb` and the contents of the `.sha256` file attached to the release. You can check the installer's signature status with the following command; `v1.0.1` currently reports `NotSigned`:

```powershell
Get-AuthenticodeSignature .\RaperB-1.0.1-Windows-x64.msi | Format-List Status, StatusMessage
```

## Build and release process

`.github/workflows/release.yml` runs tests and builds an unsigned x64 MSI on GitHub-hosted `windows-latest` runners. The result is retained for 7 days as a temporary CI artifact for inspection. It does not submit signing requests or automatically publish or overwrite GitHub Releases when a tag is pushed. The maintainer checks the file size and SHA-256 hash before attaching official assets to GitHub Releases.

`pack/sign.ps1` in the repository is an optional local signing helper that reads only a certificate supplied through the caller's environment. This project does not include a certificate or private key, and this release did not use the helper. Files repackaged independently by other individuals or third parties are not among the release files listed above.

## Reporting issues

Questions about build provenance or verification can be raised through repository Issues. Do not paste tokens, private keys, personal identification documents, or unredacted recordings or transcripts into public Issues.
