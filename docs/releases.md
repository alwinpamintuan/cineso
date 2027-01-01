# Windows releases

[Project home](../README.md) / [Build and test](development.md) / [User update guide](guide.md#future-updates)

## Versioning

Keep **Cineso** as the product name and **Cineso.exe** as the executable name. The package version in [Cargo.toml](../Cargo.toml) supplies the Settings version, Windows file metadata, add-on manifest and catalog client identifier. Preserve the add-on ID so existing installations can keep using their private links.

Use stable `X.Y.Z` versions. During pre-1.0 development, increment the patch for fixes and the minor for features. A source-only change on `main` can land independently of a binary release.

## Prepare and publish

1. Update the package version in `Cargo.toml` and the Cineso entry in `Cargo.lock` together. Run the [UI and Windows checks](development.md).
2. From the repository root, run `./scripts/release.ps1` in PowerShell 7 on the Windows signing account. The [script](../scripts/release.ps1) verifies the signing identity, rebuilds and writes `Cineso.exe` and `Cineso.update.json` under `dist/vX.Y.Z/`. It leaves publication to the maintainer.
3. Tag the tested commit `vX.Y.Z`. Create a GitHub release draft and attach both files. Publish the draft as the latest stable release once both uploads are complete.
4. On an older test build, check **Settings → Updates**. Confirm the release can be staged while sharing and the restart action appears only after sharing stops. A current installation should report that it is up to date.

## Signing and installation

The [updater](../src/updates) reads public GitHub Releases over HTTPS without a GitHub token. It checks the release version, signed manifest, file size, SHA-256 digest and Windows image before installation. The update manifest signature is separate from Windows Authenticode.

The release script uses the signing account’s non-exportable Windows CNG key `Cineso.Desktop.ReleaseSigning.P256.v1`. Only the [public verification key](../resources/update-public.hex) belongs in source control. Losing access to the signing key requires a manual transition to a new trusted build. Forks should configure their own key pair and default repository.

The installer retains `Cineso.previous.exe` for recovery. See [updating and rollback](guide.md#future-updates) for the user-facing process.
