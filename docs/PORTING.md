# How Ruststrap was ported from Fishstrap

The C# codebase was mapped with [rust-anything](https://github.com/erkamyaman/rust-anything)
(`rust-anything analyze --whole-app`) and then ported module by module. The behaviour of the pure parts (package manifest parsing,
launch-argument parsing, join-URI parsing, the log-based activity state machine, Fast Flag
presets, appStorage patching) is pinned by tests modelled on the original C#.

| Fishstrap (C#) | Ruststrap (Rust) |
| --- | --- |
| `App.xaml.cs`, `LaunchHandler.cs` | `src/main.rs`, `src/common/app.rs` |
| `Bootstrapper.cs` | `src/bootstrap/bootstrapper.rs` |
| `RobloxInterfaces/Deployment.cs` | `src/roblox/deployment.rs` |
| `LaunchSettings.cs` | `src/common/launch_settings.rs` |
| `GameJoin.cs` | `src/roblox/game_join.rs` |
| `Integrations/ActivityWatcher.cs` | `src/integrations/activity.rs` |
| `Integrations/DiscordRichPresence.cs` | `src/integrations/rpc.rs` |
| `Watcher.cs`, `Integrations/WindowManipulation.cs` | `src/integrations/watcher.rs`, `src/platform/win.rs` |
| `FastFlagManager.cs` | `src/roblox/fastflags.rs` |
| `GlobalSettingsManager.cs` | `src/roblox/global_settings.rs` |
| `AppStorageManager.cs` | `src/roblox/roblox_storage.rs` |
| `Installer.cs` | `src/bootstrap/installer.rs` |
| `Integrations/Cleaner.cs` | `src/bootstrap/cleaner.rs` |
| `Utility/WindowsRegistry.cs` | `src/platform/registry.rs` |
| `Models/SettingTasks/*` | `src/bootstrap/mods.rs` |
| WPF UI (`UI/*`) | `src/ui/*` (egui, drawn on the CPU) |
| `CookiesManager.cs` | `src/roblox/cookies.rs` |
| `Integrations/DiscordInvites.cs` | `src/integrations/discord_invites.rs` |
| `NotifyIconWrapper`, `UI/Elements/ContextMenu/*` | `src/integrations/tray.rs` |
| `Utility/GameShortcut.cs` | `src/integrations/game_shortcut.rs` |
| *(new)* | `src/performance/optimizer.rs` (Potato mode, Windows tweaks), `src/performance/nvidia.rs` (NVIDIA driver profile), `src/integrations/matchmaking.rs` rewrite, `src/bootstrap/bootstrapper/benchmark.rs`, `src/ui/sdf.rs` (smooth rounded shapes) |

Bugs found and fixed during the port (present in the original):

- Better matchmaking walked countries with no distance limit, so players could be sent to
  another continent when RoValra knew no servers nearby.
- Discord Rich Presence could be disabled by a stale `WatcherRunning` flag in `State.json`
  written by another process of the app.

Dropped on purpose: Fishstrap's 10 launch window styles and its XML custom launch-window
theme editor. There is one launch window. Translations are rewritten: Ruststrap's own UI text
in 7 languages (`assets/i18n`), looked up by the English string at runtime.
