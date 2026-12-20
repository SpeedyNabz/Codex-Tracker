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

### Publish macOS and Linux bundles

The `Release macOS and Linux` GitHub Actions workflow builds on native runners,
records SHA-256 checksums, and uploads the DMG, AppImage, and Debian package to
the existing `heavymask` release. It can also be run manually with a different
existing release tag. An immutable release must be replaced with a new draft
release before assets can be uploaded.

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
