# RapB build and signing status

Last updated: December 27, 2026. This page replaces the earlier download and checksum instructions. The [README](../README.md) covers features, building from source, and optional upstream model resources.

## Current availability

- RapB currently publishes no installers, portable archives, prebuilt executables, signed builds, or downloadable CI artifacts. There are no project binaries available from this repository's Releases or Actions.
- Previously published packages and their checksum files have been removed from GitHub Releases. Old installers, archives, or checksum values are not current downloads, and the project does not point to third-party mirrors of them.
- No cloud signing service is currently configured for this repository. The project has not published a signed binary and makes no publisher, timestamp, or signature claim.
- Source code, build scripts, and documentation remain available for inspection and local builds. An executable built locally by a contributor or user is not an official signed release.

## Continuous integration

The [Windows build and tests workflow](../.github/workflows/release.yml) runs Rust workspace tests only. It does not build installers, upload artifacts, submit signing requests, or modify Releases. The workflow does not offer a downloadable product.

The optional [local signing helper](../pack/sign.ps1) runs only with a certificate supplied by the caller. No private key, certificate, PFX file, or API token is included in the repository.

## Feedback

Questions about build status can be raised through repository Issues. Do not paste tokens, private keys, personal identification documents, or unredacted recordings or transcripts into public Issues.
