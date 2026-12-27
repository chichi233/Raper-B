# Contributing to RapB

Thank you for reporting issues or helping improve RapB. The project is available under the Apache License 2.0. By submitting a contribution, you agree to release it under the same license; no additional commercial license or copyright assignment is required.

## Issues and changes

- Use GitHub Issues to report reproducible problems. Include your Windows version, app version, steps to reproduce, expected result, and actual result. For dictation issues, provide only a minimal, non-sensitive excerpt where needed; do not publish recordings, personal history, tokens, certificates, or private keys.
- Send external contributions as Pull Requests to `main` where possible. Keep each change focused, explain its purpose, impact, and verification method, and do not submit third-party binaries copied from websites or installers. Build artifacts, models, engines, private keys, and credentials do not belong in the repository.
- Add tests when changing existing behavior. For documentation-only changes, check that links and promises match the actual state. No downloadable CI artifacts or installers are currently published. Local builds must not be labeled as an official or signed release.
- The current public maintainer is [@chichi233](https://github.com/chichi233), who reviews and merges changes and decides on releases. Non-maintainers do not hold release tokens and do not push directly to protected branches.

## Releases and verification

Release status is tracked in [docs/CODE-SIGNING.md](docs/CODE-SIGNING.md). RapB currently publishes no installers, prebuilt executables, signed builds, or downloadable CI artifacts. Previously published packages have been withdrawn from GitHub Releases. GitHub Actions runs tests only; it does not build or upload installer artifacts, submit signing requests, or create Releases.

The [Chinese README](README.md) introduces the app, local builds, and optional upstream model resources. The embedded model addresses and their maintained invariants are documented in [docs/RESOURCES.md](docs/RESOURCES.md). Keep model versions, file names, sizes, and hashes aligned between the manifest and those instructions; a network check alone does not establish that the app can download or transcribe successfully. A fixed upstream revision with a matching hash does not make a third-party mirror reachable or make redirects work in every network environment.

There are currently no project release binaries to verify. Checksums confirm byte integrity; they do not establish a digital signature or authenticate the source. Upstream engines, models, and versions repackaged by third parties are not products of this repository.

## Data and licensing

Changes involving the collection, transmission, or deletion of user data must update the [privacy notice](docs/PRIVACY.md) and any user-facing notices in the same change. New third-party code or resources must include their source and license, and their distribution must be compatible with the project's distribution method. Do not paste secrets in Issues or Pull Requests. If credentials are committed accidentally, contact the maintainer privately and do not spread their contents.

The maintainer uses multi-factor authentication and restricts repository and Actions permissions. To become a long-term maintainer, first agree on code review, release, and verification responsibilities; the existing maintainer will then configure the corresponding access permissions.
