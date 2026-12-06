<div align="center">

<img src="assets/logo.png" width="112" alt="Ruststrap logo">

# Ruststrap

A Roblox bootstrapper for Windows. A full rewrite of [Fishstrap](https://github.com/fishstrap/fishstrap)
in Rust, with a Potato mode that gets the most FPS out of low-end PCs.

**[Download the latest version](https://github.com/slonceokulary/ruststrap/releases/latest)** ·
[Website](https://slonceokulary.github.io/ruststrap-site/) ·
[Potato mode](#potato-mode) ·
[FAQ](#faq) ·
[Building](#building)

</div>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/benchmarks-dark.png">
  <img alt="Benchmarks. First window on screen: Ruststrap 42 ms, Fishstrap 716 ms. Memory: 8.0 MB vs 73.5 MB. Updating Roblox: 3.52 s vs 7.13 s. Download: 10.6 MB vs 15.7 MB." src="docs/images/benchmarks-light.png">
</picture>

> [!WARNING]
> Ruststrap is in **beta**. It works, but it hasn't been tested on many PCs yet, so expect
> rough edges and please [report anything that breaks](https://github.com/slonceokulary/ruststrap/issues).
> All of its code was written by Claude (Anthropic's AI model) through Claude Code.

## Quick start

1. Download `Ruststrap-v….exe` from the [latest release](https://github.com/slonceokulary/ruststrap/releases/latest).
2. Run it and press **Install**. If you used Fishstrap or Bloxstrap, your mods and Fast Flags
   come with you.
3. Play from the Roblox website like you always do. Roblox now opens through Ruststrap.

That's it. Ruststrap updates itself when a new version comes out. Open it from the Start menu
to launch Roblox or Studio, or to change settings.

Needs Windows 10 or newer, nothing else.

## What's different from Fishstrap

Everything Fishstrap does is here: installing and updating Roblox and Studio, channels, mods,
the Fast Flag editor, Discord Rich Presence, the tray menu, window tweaks, game shortcuts, the
cleaner and the uninstaller. On top of that:

- **Lighter.** One 10.6 MB exe instead of a .NET 6 app. Its windows are drawn without the
  graphics driver, which alone saves 60 to 500 MB on laptops with two GPUs.
- **Faster Roblox updates.** Files that didn't change are reused instead of extracted again.
- **Faster launches.** The update check and the Roblox version lookup run at the same time.
- **Better matchmaking.** Joins the datacenter closest to you and never sends you to another
  continent.
- **Potato mode** (below).
- **Racing wheel support.** Drive Roblox cars with a wheel and pedals, like the Thrustmaster TX.
- **7 languages.** English, Polski, Deutsch, Español, Français, Português (Brasil) and Русский,
  following your Windows language.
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

One switch in Settings → Performance that turns on everything below. You can also pick
individual options on the same page.

| Where | What changes |
| --- | --- |
| **Roblox** | Lowest graphics level, render quality, mesh detail and textures. No anti-aliasing, grass or sky. Frozen lighting updates, reduced motion, Direct3D 11, FPS cap 240. |
| **NVIDIA driver** | A driver profile for Roblox, like NVIDIA Profile Inspector makes: textures turn into flat colors (LOD bias +15), maximum performance power mode, low latency, V-Sync off. |
| **Windows**, while you play | High CPU and GPU priority, kept on performance cores, no power throttling, best power plan, Game Bar recording off, dedicated GPU on laptops, Roblox kept in RAM. |

Everything on the Roblox side uses Fast Flags from Roblox's
[official allowlist](https://devforum.roblox.com/t/allowlist-for-local-client-configuration-via-fast-flags/3966569),
so it all takes effect. Turning Potato mode off puts everything back, including the exact
driver settings you had before.

<p align="center"><img src="docs/images/settings-nvidia.png" width="80%" alt="NVIDIA driver settings"></p>

## FAQ

**Can this get me banned?**<br>
Ruststrap never injects anything into Roblox or touches it while it runs. It only writes the
settings files and allowlisted Fast Flags that Roblox reads on its own, plus Windows and driver
settings.

**Windows says "Windows protected your PC".**<br>
The exe isn't code-signed yet, so SmartScreen doesn't know it. Click **More info → Run anyway**.

**Can I get more than 240 FPS?**<br>
No. Roblox caps the frame rate at 240 and ignores the old unlock flag. Going past it needs
tools Roblox's anti-cheat blocks.

**How do I use a racing wheel?**<br>
Install the wheel's own drivers (for Thrustmaster, from their support site). In Settings → Mods,
turn on **Use a racing wheel** and press **Set up** for the gas and brake pedals. That's all:
the wheel drives with the W, A, S and D keys, pressed as far as you turn and push, and only
while Roblox is the active window. For smoother analog steering, also install the free
[ViGEmBus](https://github.com/nefarius/ViGEmBus/releases/latest) driver; Ruststrap then shows
the wheel to Roblox as an Xbox controller instead.

**I don't have an NVIDIA graphics card.**<br>
The Roblox and Windows parts of Potato mode work on every PC. The NVIDIA options are greyed out.

**Where are my files?**<br>
In `%LocalAppData%\Ruststrap`. Settings → Shortcuts has a button that opens the folder.

**How do I uninstall?**<br>
Settings → About → Uninstall, or Windows' installed apps list. Roblox goes back to its own
launcher, and you can keep your settings and mods in case you come back.

## Building

You need Rust (stable, edition 2024) and the Visual Studio C++ build tools.

```powershell
cargo build --release              # target\release\ruststrap.exe
cargo test                         # offline tests
cargo test -- --ignored            # live tests: Roblox CDN, Discord, NVIDIA driver
ruststrap.exe -benchmark <folder>  # Roblox install and update benchmark
```

| Folder | What's in it |
| --- | --- |
| `src/bootstrap` | installing, updating and launching Roblox, mods, cleaner |
| `src/roblox` | Roblox deployments, Fast Flags and config files |
| `src/integrations` | game activity, Discord, tray menu, matchmaking |
| `src/performance` | Potato mode, Windows tweaks, NVIDIA driver profile |
| `src/ui` | the windows, translations, icons and renderer |
| `src/platform` | Windows API and registry helpers |

See [CONTRIBUTING.md](CONTRIBUTING.md) to help out, and [docs/PORTING.md](docs/PORTING.md) for
how the port from Fishstrap was done.

## Credits

Ruststrap is based on [Fishstrap](https://github.com/fishstrap/fishstrap), which is based on
[Bloxstrap](https://github.com/bloxstraplabs/bloxstrap). Icons are
[CodeX Icons](https://github.com/davidabou/icons).

MIT licensed, see [LICENSE](LICENSE) and [LICENSE.Bloxstrap](LICENSE.Bloxstrap). Not affiliated
with Roblox Corporation or NVIDIA.
