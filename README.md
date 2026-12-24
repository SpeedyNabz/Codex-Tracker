# Codex Tracker

**See what each Codex turn used and when your allowance resets.** Codex Tracker is a compact, always-on-top desktop overlay by [Heavymask](https://heavymask.com) that resizes to fit its content. It reads live quota from the Codex CLI and token usage from local Codex session history.

[Download Codex Tracker](https://github.com/SpeedyNabz/Codex-Tracker/releases/latest) · [Get started](#get-started) · [Theme gallery](docs/gallery.md) · [Build from source](docs/building.md) · [Full guide](DESKTOP-GUIDE.md)

<p align="center">
  <img src="docs/assets/overlay-dark.png" alt="Dark Codex Tracker overlay with quota bars and reset countdowns" width="310">
  <img src="docs/assets/overlay-light.png" alt="Light Codex Tracker overlay showing usage details and controls" width="310">
</p>

*Example data in dark and light mode.*

## Get started

The v0.2.1 release targets Windows and Linux. A signed macOS build will follow separately.

| Platform | How to run it |
| --- | --- |
| Windows x64 | Download the `_x64-setup.exe` installer from [Releases](https://github.com/SpeedyNabz/Codex-Tracker/releases/latest), then open **Codex Tracker**. |
| macOS | Use the [local build instructions](docs/building.md#build-native-releases). |
| Linux x64 | Use the AppImage or install the Debian package from Releases. |

1. Install the [Codex CLI](https://github.com/openai/codex) for your platform.
2. Open Codex Tracker. If discovery cannot find Codex, use the executable picker. If Codex needs authentication, follow the browser sign-in flow.
3. Expand the overlay and open **Activity** to see the last 30 days of locally recorded turns. Open a turn to see its model requests, exact token counts, and its estimated share of the 5-hour and weekly allowance.
4. Open **Settings** to choose a theme, set allowance checkpoints, or turn on **Start at login**. Close the window to keep the tracker in the tray, or use **Quit** to stop it.

Codex Tracker installs available signed updates at startup and restarts after installation. It also checks every 24 hours while running. Windows and Linux AppImage installs apply updates without further prompts; Linux Debian installs ask for administrator permission through your desktop before applying. Open **Settings → App updates** to check immediately or install an available update. If you use `0.1.0`, download the new installer once to enable future in-app updates.

## Read the overlay

| Field | Meaning |
| --- | --- |
| **Remaining and reset** | The percentage left in each allowance window and when that window resets. The CLI does not supply an absolute token capacity for the percentage. |
| **Token activity** | Today, lifetime, and peak daily token totals when available. These describe activity separately from the allowance bars. |
| **Activity** | Each turn listed by its prompt, exact model-request tokens, and an estimate of its share of the 5-hour and weekly allowance. Estimates show *Unavailable* when readings are missing, stale, or span a reset. Linked agent usage appears where Codex supplies attribution; commands and edits share the cost of the surrounding model request. |
| **Credits** | Additional credits, unlimited status, balance and spend controls when reported by Codex. |
| **Stale state** | The last in-memory snapshot is displayed while the tracker tries to reconnect. Use **Refresh** or check the selected Codex executable if it stays stale. |

Drag the overlay by its header; the window resizes to fit the selected tab and scrolls when its content reaches the height limit. Dark and light modes use opaque surfaces so text remains readable on different backgrounds. Five accent palettes, the refresh interval, and checkpoint thresholds are configurable.

## How it connects

```mermaid
flowchart LR
    CLI["Installed Codex CLI"] <-->|"App-server JSON-RPC over stdio"| Rust["Rust runtime and Tauri bridge"]
    Rust -->|"Usage-state events"| UI["React overlay"]
    UI -->|"Refresh and settings commands"| Rust
    Rust --> Prefs["Local settings"]
    Rust --> Alerts["Desktop notifications"]
    CLI --> SignIn["Codex browser sign-in when required"]
```

Codex handles authentication. Activity reads `sessions` and `archived_sessions` inside `CODEX_HOME` or `~/.codex`. Prompt labels and history remain in memory on your device and usage totals retain integer precision. Partial turns show the counts that could be attributed from the available records.

## Troubleshooting

- **Codex executable missing:** make sure `codex --version` works, or select the executable in the tracker. An app started at login can see a different PATH from your terminal.
- **Sign-in requested:** complete the browser flow opened by Codex, then refresh.
- **No quota or credit field:** these fields appear when Codex supplies them for the account. An interrupted connection shows the last snapshot as stale.
- **Overlay seems to disappear:** open it from the system tray. The close control hides the window.

## Develop

See the [build and release guide](docs/building.md) for prerequisites, development, native installers and verification commands. The [theme gallery](docs/gallery.md) shows the available palettes. The [full guide](DESKTOP-GUIDE.md) documents every feature, both palette galleries, safety and data handling, and the packaging and signing workflow in depth.

[Apache 2.0 license](LICENSE) · [Brand and attribution notices](NOTICE)
