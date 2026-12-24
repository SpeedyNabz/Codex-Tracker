# Codex Tracker

Made by [Heavymask](https://heavymask.com).

Codex Tracker is a lightweight Windows, macOS, and Linux desktop overlay for monitoring live
Codex allowance windows, reset times, token activity, and account credits. It
connects to the installed Codex CLI through its supported `app-server` JSON-RPC
interface and keeps authentication in Codex rather than reading local
authentication files.

## At a glance

![Codex Tracker in dark mode](docs/assets/overlay-dark.png)

The compact overlay stays above normal windows, resizes to fit its content,
and can be dragged from its header. It is designed to make the most important
account information visible without requiring a full dashboard or a browser tab.

## Features and functionality

| Feature | What it does | Why it matters |
| --- | --- | --- |
| Live allowance tracking | Displays every allowance window returned for the main Codex quota bucket. | Shows the current account state without guessing an absolute token capacity. |
| Remaining percentages | Presents used and remaining percentages with clear visual progress bars. | Makes quota consumption easy to scan at a glance. |
| Reset countdowns | Shows the time remaining until each allowance window resets. | Helps plan work around the next available quota window. |
| Token activity | Overview shows today’s and lifetime totals when Codex supplies them. Activity shows locally recorded turns, their model-request token counts, and each turn’s estimated share of the 5-hour and weekly allowance. | Lets you measure the work in an individual turn and its allowance impact. |
| Credits and spend controls | Displays additional credits, unlimited status, balance, and spend-control information when supplied by Codex. | Keeps paid usage information in the same monitoring surface. |
| Codex discovery | Searches supported install locations and PATH, or lets the user choose the Codex executable directly. | Works with common Windows, macOS, and Linux installations while retaining a manual fallback. |
| Browser sign-in | Opens Codex authentication in the system browser when sign-in is required. | Keeps credential handling inside the official Codex flow. |
| Reconnection handling | Supervises the private Codex app-server process and retains the last snapshot as stale while reconnecting. | Avoids turning a temporary connection problem into an empty dashboard. |
| Refresh controls | Supports manual refresh plus a configurable automatic refresh interval. | Lets users balance freshness and background activity. |
| Usage checkpoints | Accepts configurable percentage thresholds and notifies the user when remaining usage crosses them downward. | Provides an early warning before a quota window is exhausted. |
| Themes and palettes | Includes dark/light modes and HeavyMask, Ocean, Orchid, Ember, and Forest palettes. | Supports different environments while preserving readable contrast. |
| Tray behavior | Closing the overlay hides it to the system tray; tray actions can show or quit the app. | Keeps the tracker available without occupying taskbar or dock space. |
| Adaptive window sizing | The overlay resizes to fit the selected tab and expanded turns, and scrolls when its content reaches the height limit. | Keeps the overlay compact while revealing detail when needed. |
| Start at login | Fresh installs opt in through Settings or the tray. Upgrades retain the previous preference. | Makes monitoring available after login without manual relaunching. |
| App updates | Installs verified updates at startup and restarts the tracker. It also checks every 24 hours while running. | Keeps installed packages current from one release channel. |
| Native desktop packaging | Builds a Windows NSIS installer, universal macOS DMG, Linux AppImage, and Debian package with HeavyMask branding. | Provides native distributable applications rather than only a development build. |

## Demonstrations

The screenshots below show the original overlay and palette artwork.

### Dark-mode monitoring

![Dark-mode Codex Tracker demonstration](docs/assets/overlay-dark.png)

This capture demonstrates the main monitoring view with:

- a five-hour allowance at 72% remaining;
- a weekly allowance at 57% remaining;
- reset countdowns for both windows;
- today and lifetime token totals;
- additional credits;
- active HeavyMask branding;
- theme palette choices; and
- three active usage checkpoints.

#### Dark-mode palette gallery

In dark mode, the selected palette drives the progress gradients, remaining
percentage emphasis, controls, borders, and other accent details while the
opaque dark surface keeps the current overlay independent of the desktop background.

<table>
  <tr>
    <td><img src="docs/assets/overlay-dark-heavymask.png" alt="Dark mode with HeavyMask palette" width="180"></td>
    <td><img src="docs/assets/overlay-dark-ocean.png" alt="Dark mode with Ocean palette" width="180"></td>
    <td><img src="docs/assets/overlay-dark-orchid.png" alt="Dark mode with Orchid palette" width="180"></td>
    <td><img src="docs/assets/overlay-dark-ember.png" alt="Dark mode with Ember palette" width="180"></td>
    <td><img src="docs/assets/overlay-dark-forest.png" alt="Dark mode with Forest palette" width="180"></td>
  </tr>
  <tr>
    <td align="center"><strong>HeavyMask</strong><br>Yellow + mint</td>
    <td align="center"><strong>Ocean</strong><br>Blue + aqua</td>
    <td align="center"><strong>Orchid</strong><br>Violet + pink</td>
    <td align="center"><strong>Ember</strong><br>Amber + coral</td>
    <td align="center"><strong>Forest</strong><br>Mint + green</td>
  </tr>
</table>

### Light-mode monitoring

![Light-mode Codex Tracker demonstration](docs/assets/overlay-light.png)

The same information remains readable on a light host background. The palette
and controls adapt while the quota data, reset times, token totals, credits,
and checkpoint status remain consistent.

#### Light-mode palette gallery

Light mode uses the same five palettes with lighter surfaces and adjusted text
contrast. This makes the accent choice visible without sacrificing readability
on bright desktop backgrounds.

<table>
  <tr>
    <td><img src="docs/assets/overlay-light-heavymask.png" alt="Light mode with HeavyMask palette" width="180"></td>
    <td><img src="docs/assets/overlay-light-ocean.png" alt="Light mode with Ocean palette" width="180"></td>
    <td><img src="docs/assets/overlay-light-orchid.png" alt="Light mode with Orchid palette" width="180"></td>
    <td><img src="docs/assets/overlay-light-ember.png" alt="Light mode with Ember palette" width="180"></td>
    <td><img src="docs/assets/overlay-light-forest.png" alt="Light mode with Forest palette" width="180"></td>
  </tr>
  <tr>
    <td align="center"><strong>HeavyMask</strong><br>Yellow + mint</td>
    <td align="center"><strong>Ocean</strong><br>Blue + aqua</td>
    <td align="center"><strong>Orchid</strong><br>Violet + pink</td>
    <td align="center"><strong>Ember</strong><br>Amber + coral</td>
    <td align="center"><strong>Forest</strong><br>Mint + green</td>
  </tr>
</table>

All palettes are selectable from **Settings → Themes**. The choice is
stored locally, so the preferred palette is restored the next time the overlay
opens.

### Measure a turn

Open **Activity** and expand a turn. The breakdown shows each recorded request, its model when available, and input, cached input, output, and reasoning tokens when Codex reports them. Cached input and reasoning output are subsets of their respective counts. Commands and edits share the tokens of the surrounding model request.

The 5-hour and weekly figures estimate the share of each full allowance used from nearby account readings in the session log. Concurrent Codex work can affect those readings. An estimate is unavailable when the readings are missing, stale, or span a reset. A displayed 0% means there was no visible change at Codex’s reporting precision. The overlay resizes to fit the selected tab and scrolls when its content reaches the window height limit.

Activity reads the last 30 days of session and archived session history under `CODEX_HOME` or `~/.codex`. It groups expressly linked agent requests into the initiating turn. Partial turns show the usage that can be attributed from the available events. Quotas and account credits appear in **Overview**. Prompt labels stay in memory and the Tracker leaves source logs untouched.

### Typical user flow

```text
Launch Codex Tracker
        |
        v
Find the Codex executable and start Codex app-server
        |
        +--> Codex needs authentication? --> Open browser sign-in
        |
        v
Read allowance, usage, and credit snapshots
        |
        v
Render compact overlay and refresh on schedule
        |
        +--> Threshold crossed? --> Show in-app and desktop notification
        |
        +--> Connection interrupted? --> Keep stale snapshot and reconnect
```

## How to build

### Install prerequisites

```powershell
npm.cmd install
npm.cmd run tauri dev
```

All release builds require Node.js 22 and the stable Rust toolchain. Windows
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

The macOS and Linux commands run on their native operating systems. The [signed release workflow](docs/building.md#stage-and-publish-a-signed-release) stages Windows and Linux packages with signatures and checksums. It can also include notarized macOS packages when Apple signing is configured.

At startup, Codex Tracker automatically downloads and installs an available signed update, then restarts. If GitHub is unreachable or an update fails, the installed tracker remains available. Windows and Linux AppImage installs apply updates without further prompts; Linux Debian installs ask for administrator permission through your desktop's polkit prompt before applying. Open **Settings → App updates**, or use the tray’s **Check for updates**, to check manually. **Update** applies the signed package for your installation. Standalone and unsigned local builds link to GitHub Releases. Install a newer version from GitHub if you are upgrading from v0.1.0.

## Project architecture

```mermaid
flowchart LR
    UI[React overlay\nApp.tsx] --> API[Tauri bridge\napi.ts]
    API --> COMMANDS[Tauri commands]
    COMMANDS --> RUNTIME[AppRuntime\nRust]
    RUNTIME --> PROTOCOL[RpcClient\nJSON-RPC]
    PROTOCOL --> CODEX[Codex CLI\napp-server --stdio]
    RUNTIME --> SETTINGS[Persisted settings]
    RUNTIME --> EVENTS[usage-state-changed events]
    EVENTS --> UI
```

The frontend is responsible for presentation, interaction, formatting, and
theme state. The Rust backend owns native window/tray behavior, process
supervision, settings persistence, Codex communication, notifications, and
the typed state sent back to React.

## Safety and data handling

- Codex authentication remains managed by Codex and the system browser.
- The app communicates with the Codex CLI through `codex app-server --stdio`.
- Large token values are preserved as decimal strings/`BigInt`-compatible data
  instead of being forced through JavaScript `Number` precision.
- If a connection drops, the last in-memory snapshot is marked stale while
  the runtime attempts to reconnect.

## Verification

The project includes frontend unit tests, a TypeScript/Vite build, Rust checks,
live Codex response-shape smoke testing, and Playwright visual coverage:

```powershell
npm.cmd test
npm.cmd run build
cargo check --manifest-path src-tauri\Cargo.toml
npm.cmd run test:playwright -- --workers=1
```

## License

Codex Tracker is licensed under the [Apache License, Version 2.0](LICENSE).
HeavyMask names, logos, and other brand assets remain subject to the notices
in [NOTICE](NOTICE).

Made by [Heavymask](https://heavymask.com).
