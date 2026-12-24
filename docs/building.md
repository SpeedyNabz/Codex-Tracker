# Build and release Codex Tracker

[Back to the project overview](../README.md)

## How to build

### Run locally

```powershell
npm.cmd ci
npm.cmd run tauri dev
```

Use Node.js 22 and the stable Rust toolchain. Run the commands from the repository root. On macOS and Linux, use npm in place of npm.cmd. Windows
also requires the Visual C++ build tools and WebView2. macOS requires Xcode
Command Line Tools plus both Apple Rust targets:

```bash
rustup target add aarch64-apple-darwin x86_64-apple-darwin
```

Linux requires Tauri's WebKit and tray build dependencies. On Ubuntu 22.04:

```bash
sudo apt-get update
sudo apt-get install -y libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf
```

### Build native releases

Each command runs the frontend tests, performs a release-mode Tauri build, and
copies the finished installer bundles into `artifacts/`.

```powershell
# Windows
npm.cmd run build:exe
```

```bash
# macOS: universal Apple Silicon + Intel DMG
npm run build:macos

# Linux x64: AppImage + Debian package
npm run build:linux
```

Run macOS and Linux builds on their respective operating systems. The local
macOS build uses ad-hoc signing. Distribution through the GitHub workflow
requires Developer ID signing and notarization.

The GitHub macOS release requires an Apple Developer ID Application certificate
and notarization credentials. Add these repository secrets before rerunning the
macOS workflow: `APPLE_CERTIFICATE` (base64 `.p12`),
`APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY`, `KEYCHAIN_PASSWORD`,
`APPLE_ID`, `APPLE_PASSWORD` (an app-specific password), and `APPLE_TEAM_ID`.
The workflow refuses to publish an ad-hoc-only DMG.

### Stage and publish a signed release

1. Set the same version in `package.json`, `package-lock.json`, `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, and `src-tauri/tauri.conf.json`. Commit and push to `main` and push a matching `vX.Y.Z` tag.
2. Provision the persistent Tauri updater key with `npm run tauri -- signer generate`. Keep a secure backup of the private key and password. Set the repository variable `TRACKER_UPDATER_PUBLIC_KEY` and repository secrets `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. Use the same key for subsequent releases.
3. Run **Build signed desktop release** with the pushed tag. The default builds the Windows NSIS installer, Linux AppImage, and Debian package. Enable **Include notarized macOS builds** and configure the Apple secrets listed above when ready to ship macOS as part of a subsequent version. The workflow stages a draft with `latest.json`, signatures, and SHA-256 checksums once every selected native job passes.
4. In disposable native environments, verify fresh installation, launch, and in-app upgrade between two signed builds for every supported package. Verify update progress, signature rejection, offline retry, and retained preferences. For pre-publication tests, `TRACKER_UPDATE_TEST_ORIGIN=http://127.0.0.1:<port>` and `TRACKER_UPDATE_TEST_VERSION` build QA packages with a disposable key. Serve `latest.json` at the test origin and place that version’s signed package at `/releases/download/vX.Y.Z/<asset>`.
5. Publish the completed draft as latest and verify that `releases/latest/download/latest.json` and all manifest downloads return the assets for the tagged version. Leave the historical `heavymask` release in place. Ship fixes as a newer version so installed updaters can apply them.

Local unsigned builds provide a link to GitHub Releases in Settings. Updater signatures verify the published packages, and macOS distribution also requires Apple signing and notarization.

## Verification

Run the frontend tests and production build, validate the native code, and
run the visual checks. If Playwright requests browser binaries, install
Chromium with `npx playwright install chromium`.

```powershell
npm.cmd test
npm.cmd run build
cargo check --manifest-path src-tauri/Cargo.toml
npm.cmd run test:playwright -- --workers=1
```

With the Codex CLI installed, run `npm.cmd run test:live-codex` to check the live
response shape of the local CLI.
