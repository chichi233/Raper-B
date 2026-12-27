# Contributing to RapBear

Thank you for reporting issues or helping improve RapBear. The project is available under the Apache License 2.0. By submitting a contribution, you agree to release it under the same license; no additional commercial license or copyright assignment is required.

## Issues and changes

- Use GitHub Issues to report reproducible problems. Include your Windows version, app version, steps to reproduce, expected result, and actual result. For dictation issues, provide only a minimal, non-sensitive excerpt where needed; do not publish recordings, personal history, tokens, certificates, or private keys.
- Send external contributions as Pull Requests to `main` where possible. Keep each change focused, explain its purpose, impact, and verification method, and do not submit third-party binaries copied from websites or installers. Build artifacts, models, engines, private keys, and credentials do not belong in the repository.
- Add tests when changing existing behavior. For documentation-only changes, check that links and promises match the actual state. The v1.0.2 releases are published with checksum files; matching checksums do not establish a digital signature. Keep the documented status consistent with the actual packages.
- The current public maintainer is [@chichi233](https://github.com/chichi233), who reviews and merges changes and decides on releases. Non-maintainers do not hold release tokens and do not push directly to protected branches.

## Releases and verification

Release status is tracked in [docs/CODE-SIGNING.md](docs/CODE-SIGNING.md). RapBear v1.0.2 provides an x64 MSI installer and a lightweight portable ZIP on the [release page](https://github.com/chichi233/Raper-B/releases/tag/v1.0.2), with separate checksum files. The packages are unsigned and were uploaded manually after a local build. GitHub Actions runs tests only; it does not build release packages, submit signing requests, or create Releases. The current public source is not an exact snapshot of that release; documented features, paths, and default shortcuts follow the actual packages.

The [Chinese README](README.md) introduces the app, local builds, and optional upstream model resources. The embedded model addresses and their maintained invariants are documented in [docs/RESOURCES.md](docs/RESOURCES.md). Keep model versions, file names, sizes, and hashes aligned between the manifest and those instructions; a network check alone does not establish that the app can download or transcribe successfully. A fixed upstream revision with a matching hash does not make a third-party mirror reachable or make redirects work in every network environment.

To verify a download, check its SHA-256 against the corresponding file on the v1.0.2 release page. Checksums confirm byte integrity; they do not establish a digital signature or authenticate the source. See [release and signing notes](docs/CODE-SIGNING.md) for the exact signature status. Upstream engines, models, and versions repackaged by third parties are not products of this repository.

## Data and licensing

Changes involving the collection, transmission, or deletion of user data must update the [privacy notice](docs/PRIVACY.md) and any user-facing notices in the same change. New third-party code or resources must include their source and license, and their distribution must be compatible with the project's distribution method. Do not paste secrets in Issues or Pull Requests. If credentials are committed accidentally, contact the maintainer privately and do not spread their contents.

The maintainer uses multi-factor authentication and restricts repository and Actions permissions. To become a long-term maintainer, first agree on code review, release, and verification responsibilities; the existing maintainer will then configure the corresponding access permissions.
