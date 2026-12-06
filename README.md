<div align="center">

<img src="assets/logo.png" width="112" alt="Ruststrap logo">

# Ruststrap

A Roblox bootstrapper for Windows. A full rewrite of [Fishstrap](https://github.com/fishstrap/fishstrap)
in Rust, with a Potato mode for getting the most FPS out of low-end PCs.

[Download](https://github.com/slonceokulary/ruststrap/releases) ·
[Potato mode](#potato-mode) ·
[FAQ](#faq) ·
[Building](#building)

</div>

<br>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/benchmarks-dark.png">
  <img alt="Benchmarks. First window on screen: Ruststrap 42 ms, Fishstrap 716 ms. Memory: 8.0 MB vs 73.5 MB. Updating Roblox: 3.52 s vs 7.13 s. Download: 10.6 MB vs 15.7 MB." src="docs/images/benchmarks-light.png">
</picture>

> [!WARNING]
> Ruststrap is in **beta**. It works, but it hasn't been tested on many PCs yet, so expect
> rough edges. Please [report issues](https://github.com/slonceokulary/ruststrap/issues).

> [!NOTE]
> All of the code in this port was written by Claude (Anthropic's AI model) through Claude Code.

## Quick start

1. Download `ruststrap.exe` from [Releases](https://github.com/slonceokulary/ruststrap/releases)
   (or [build it](#building)).
2. Run it and press **Install**. If you used Fishstrap or Bloxstrap, it brings your mods and
   Fast Flags over.
3. Play from the Roblox website like you always do. Roblox now opens through Ruststrap.

Open Ruststrap from the Start menu to get the main menu: launch Roblox, launch Studio, or
change settings. Needs Windows 10 or newer. No .NET or other runtime.

## Differences from Fishstrap

Everything Fishstrap does is here: installing and updating Roblox and Studio, channels, mods,
the Fast Flag editor, Discord Rich Presence, the tray menu, window tweaks, game shortcuts,
the cleaner and the uninstaller. On top of that:

- **Lighter.** One 10.6 MB exe instead of a .NET 6 app. Windows are drawn on the CPU, so no
  GPU driver is loaded into Ruststrap (on laptops with two GPUs that alone saves 60 to 500 MB).
- **Faster Roblox updates.** Files that didn't change since the last version are reused
  instead of extracted again, and downloads are checked while they stream.
- **Faster launches.** The update check and the Roblox version lookup run at the same time
  instead of one after another.
- **Better matchmaking.** Joins a server in the datacenter city closest to you and never
  sends you to another continent.
- **Potato mode and a Performance page** (below).
- **Translated** into Polski, Deutsch, Español, Français, Português (Brasil) and Русский.
  It follows your Windows language.
- **One launch window.** Fishstrap's 10 launch window styles got removed because they looked
  like shit.

<table>
  <tr>
    <td width="50%"><img src="docs/images/menu.png" alt="Main menu"></td>
    <td width="50%"><img src="docs/images/bootstrapper.png" alt="Launch window"></td>
  </tr>
  <tr>
    <td colspan="2"><img src="docs/images/settings-performance.png" alt="Performance settings"></td>
  </tr>
</table>

## Potato mode

One switch on the Performance page that sets everything below. Each part can also be set on
its own.

| Where | What changes |
| --- | --- |
| **Roblox** | Graphics level 1, lowest render quality, mesh detail and textures. No anti-aliasing, grass or sky. Lighting updates frozen, reduced motion, lower render resolution on scaled displays, Direct3D 11, FPS cap 240. |
| **NVIDIA driver** | A driver profile for Roblox, like NVIDIA Profile Inspector makes: texture LOD bias +15 so textures turn into flat colors, maximum performance power mode, low latency, V-Sync off, high-performance texture filtering. |
| **Windows**, while Roblox runs | High CPU and GPU priority, kept on performance cores, no power throttling, best power plan, Game Bar recording off, faster windowed presentation, dedicated GPU on laptops, Roblox kept in RAM, crash handler and Roblox's tray app closed. |

The Roblox part only uses Fast Flags on Roblox's
[official allowlist](https://devforum.roblox.com/t/allowlist-for-local-client-configuration-via-fast-flags/3966569)
and Roblox's own settings file, so every option actually takes effect. Turning Potato mode off
puts everything back, including the exact driver settings you had before.

<p align="center"><img src="docs/images/settings-nvidia.png" width="80%" alt="NVIDIA driver settings"></p>

## FAQ

**Can this get me banned?**
Ruststrap doesn't inject anything into Roblox or touch it while it runs. It writes the same
settings files and allowlisted flags Roblox reads on its own, plus Windows and driver settings.

**Can I get more than 240 FPS?**
No. Roblox caps the frame rate at 240 and ignores the old unlock flag
(`DFIntTaskSchedulerTargetFps`). Getting past it needs tools Roblox's anti-cheat blocks.

**I don't have an NVIDIA GPU.**
The Roblox and Windows parts of Potato mode work on any PC. The NVIDIA section is greyed
out when no NVIDIA driver is found.

**Where are my files?**
`%LocalAppData%\Ruststrap` by default. Settings → Shortcuts has a button to open it.

**How do I uninstall?**
Settings → About → Uninstall, or Windows' installed apps list. Roblox goes back to opening
with its own launcher, and you can keep your settings and mods if you want to come back.

## Building

Needs a recent stable Rust (edition 2024) and the MSVC build tools.

```powershell
cargo build --release               # target\release\ruststrap.exe
cargo test                          # offline tests
cargo test -- --ignored             # live tests: Roblox CDN, Discord, NVIDIA driver
ruststrap.exe -benchmark <folder>   # the Roblox install/update benchmark
```

| Folder | Contents |
| --- | --- |
| `src/bootstrap` | installing, updating and launching Roblox, mods, cleaner |
| `src/roblox` | deployments, Fast Flags, Roblox's config files |
| `src/integrations` | activity tracking, Discord, tray, matchmaking |
| `src/performance` | Potato mode, Windows tweaks, NVIDIA driver profile |
| `src/ui` | windows, translations, icons and the CPU renderer |
| `src/platform` | Win32 and registry helpers |

Notes on how the port was done are in [docs/PORTING.md](docs/PORTING.md).

## Credits

Ruststrap is based on [Fishstrap](https://github.com/fishstrap/fishstrap), which is based on
[Bloxstrap](https://github.com/bloxstraplabs/bloxstrap). Icons are
[CodeX Icons](https://github.com/davidabou/icons).

MIT licensed, see [LICENSE](LICENSE) and [LICENSE.Bloxstrap](LICENSE.Bloxstrap).
Not affiliated with Roblox Corporation or NVIDIA.
