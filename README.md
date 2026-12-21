# Codex Tracker

**See how much Codex allowance you have left and when it resets.** Codex Tracker is a compact, always-on-top desktop overlay by [Heavymask](https://heavymask.com). It reads live quota and account information from the Codex CLI you already use.

[Download the Windows installer](https://github.com/SpeedyNabz/Codex-Tracker/releases/latest) · [Get started](#get-started) · [Theme gallery](docs/gallery.md) · [Build from source](docs/building.md) · [Full guide](DESKTOP-GUIDE.md)

<p align="center">
  <img src="docs/assets/overlay-dark.png" alt="Dark Codex Tracker overlay with quota bars and reset countdowns" width="310">
  <img src="docs/assets/overlay-light.png" alt="Light Codex Tracker overlay showing usage details and controls" width="310">
</p>

*Example data in dark and light mode.*

## Get started

| Platform | How to run it |
| --- | --- |
| Windows x64 | Download the `_x64-setup.exe` installer from [Releases](https://github.com/SpeedyNabz/Codex-Tracker/releases/latest), then open **Codex Tracker**. |
| macOS or Linux | Use the [native build guide](docs/building.md). The current GitHub release provides a Windows installer. |

1. Install the [Codex CLI](https://github.com/openai/codex) for your platform.
2. Open Codex Tracker. If discovery cannot find Codex, use the executable picker. If Codex needs authentication, follow the browser sign-in flow.
3. Read **remaining** and the reset countdown for each allowance window. Expand the overlay to see available usage totals, credits, theme controls and checkpoint settings.
4. Add a usage checkpoint to receive a notification when the remaining percentage crosses it. Close the window to leave the tracker in the tray, or use **Quit** in the tray menu to stop it.

## Read the overlay

| Field | Meaning |
| --- | --- |
| **Remaining and reset** | The percentage left in each allowance window and when that window resets. The CLI does not supply an absolute token capacity for the percentage. |
| **Token activity** | Today, lifetime, and peak daily token totals when available. These describe activity separately from the allowance bars. |
| **Credits** | Additional credits, unlimited status, balance and spend controls when reported by Codex. |
| **Stale state** | The last in-memory snapshot is displayed while the tracker tries to reconnect. Use **Refresh** or check the selected Codex executable if it stays stale. |

The overlay can be dragged by its header. Dark and light modes, five colour palettes, refresh interval, and checkpoint thresholds are configurable. Use **Start at login** in the tray menu to control autostart.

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

Codex handles authentication. The tracker talks to the local CLI, keeps user preferences locally, and preserves large token totals without converting them to JavaScript floating point.

## Troubleshooting

- **Codex executable missing:** make sure `codex --version` works, or select the executable in the tracker. An app started at login can see a different PATH from your terminal.
- **Sign-in requested:** complete the browser flow opened by Codex, then refresh.
- **No quota or credit field:** these fields appear when Codex supplies them for the account. An interrupted connection shows the last snapshot as stale.
- **Overlay seems to disappear:** open it from the system tray. The close control hides the window.

## Develop

See the [build and release guide](docs/building.md) for prerequisites, development, native installers and verification commands. The [theme gallery](docs/gallery.md) shows the available palettes. The [full guide](DESKTOP-GUIDE.md) documents every feature, both palette galleries, safety and data handling, and the packaging and signing workflow in depth.

[Apache 2.0 license](LICENSE) · [Brand and attribution notices](NOTICE)
