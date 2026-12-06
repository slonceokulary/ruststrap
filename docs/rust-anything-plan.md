# Rust migration plan: Bloxstrap (C#)

1 package, 271 source files (19264 lines), 0 test files, 0 UI files, grouped into 72 units.

| Ready | Caution | Blocked | Keep in source language |
| ---: | ---: | ---: | ---: |
| 56 | 16 | 0 | 0 |

## Start here

Best first ports: safe to port (readiness) and worth porting (loops and string work, tests, size).

| # | Unit | Lines | Priority | Readiness | Tests | Bridge | Main risks |
| ---: | --- | ---: | ---: | ---: | ---: | --- | --- |
| 1 | `UI/Utility/` | 117 | 52 | 83 | 0 | P/Invoke (C ABI) | Pointers and manual memory (1); Dynamic typing (4); Callback-shaped APIs (1) |
| 2 | `Distributions.cs` | 43 | 49 | 86 | 0 | P/Invoke (C ABI) | Dynamic typing (2); Null references (2); Callback-shaped APIs (1) |
| 3 | `RobloxInterfaces/` | 323 | 38 | 56 | 0 | P/Invoke (C ABI) | String offsets and slicing (1); Async and promises (27); Null references (10) |

### `UI/Utility/`

117 lines in 3 files, wave 0, priority 52, readiness 83, bridge **P/Invoke (C ABI)**.

- Leaf: imports no other unit.
- No tests found: write characterization tests against the original code first.
- Pointers and manual memory x1: `UI/Utility/WindowScaling.cs:12`
- Dynamic typing x4: `UI/Utility/TaskbarProgress.cs:60`, `UI/Utility/TaskbarProgress.cs:87`, `UI/Utility/WindowScaling.cs:12`
- Callback-shaped APIs x1: `UI/Utility/TaskbarProgress.cs:60`
- Division and modulo x1: `UI/Utility/WindowScaling.cs:8`
- Exceptions x1: `UI/Utility/TaskbarProgress.cs:71`

### `Distributions.cs`

43 lines in 1 file, wave 0, priority 49, readiness 86, bridge **P/Invoke (C ABI)**.

- 1 NuGet dependency not in the crate table: check it by hand.
- Leaf: imports no other unit.
- No tests found: write characterization tests against the original code first.
- Dynamic typing x2: `Distributions.cs:29`, `Distributions.cs:41`
- Null references x2: `Distributions.cs:29`, `Distributions.cs:41`
- Callback-shaped APIs x1: `Distributions.cs:15`

### `RobloxInterfaces/`

323 lines in 2 files, wave 0, priority 38, readiness 56, bridge **P/Invoke (C ABI)**.

- Leaf: imports no other unit.
- No tests found: write characterization tests against the original code first.
- String offsets and slicing x1: `RobloxInterfaces/Deployment.cs:101`
- Async and promises x27: `RobloxInterfaces/ApplicationSettings.cs:24`, `RobloxInterfaces/ApplicationSettings.cs:29`, `RobloxInterfaces/ApplicationSettings.cs:46`
- Null references x10: `RobloxInterfaces/ApplicationSettings.cs:62`, `RobloxInterfaces/ApplicationSettings.cs:65`, `RobloxInterfaces/ApplicationSettings.cs:89`
- Dynamic typing x2: `RobloxInterfaces/ApplicationSettings.cs:92`, `RobloxInterfaces/Deployment.cs:296`
- Generators x1: `RobloxInterfaces/Deployment.cs:93`
- Reflection and prototypes x1: `RobloxInterfaces/Deployment.cs:22`
- Integer width and overflow x1: `RobloxInterfaces/Deployment.cs:50`
- Concurrency x1: `RobloxInterfaces/ApplicationSettings.cs:116`
- Exceptions x26: `RobloxInterfaces/ApplicationSettings.cs:30`, `RobloxInterfaces/ApplicationSettings.cs:44`, `RobloxInterfaces/ApplicationSettings.cs:48`

## Order by package

Packages come after the workspace packages they use. Inside a package, port by wave: a unit's imports are in earlier waves.

### 1. Fishstrap (`.`, portable, 0 test files)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `AssemblyInfo.cs` | ready | 5 | 100 | P/Invoke (C ABI) | - |
| 0 | `Enums/GBSPresets/` | ready | 14 | 100 | P/Invoke (C ABI) | - |
| 0 | `GlobalCache.cs` | ready | 7 | 100 | P/Invoke (C ABI) | - |
| 0 | `Enums/FlagPresets/` | ready | 24 | 99 | P/Invoke (C ABI) | - |
| 0 | `Models/BloxstrapRPC/` | ready | 40 | 97 | P/Invoke (C ABI) | Null references (1) |
| 0 | `HttpClientLoggingHandler.cs` | ready | 20 | 95 | P/Invoke (C ABI) | Dynamic typing (1); Class inheritance (1) |
| 0 | `Models/APIs/` | ready | 14 | 95 | P/Invoke (C ABI) | Null references (4) |
| 0 | `Models/APIs/GitHub/` | ready | 23 | 94 | P/Invoke (C ABI) | Null references (6) |
| 0 | `Paths.cs` | ready | 45 | 93 | P/Invoke (C ABI) | State outside the arguments (globals, environment) (5) |
| 0 | `UI/Elements/About/` | ready | 24 | 93 | P/Invoke (C ABI) | Class inheritance (1) |
| 0 | `Distribution/` | ready | 47 | 91 | P/Invoke (C ABI) | Class inheritance (3) |
| 0 | `Models/Attributes/` | ready | 43 | 91 | P/Invoke (C ABI) | Class inheritance (3); Concurrency (2) |
| 0 | `JsonManager.cs` | ready | 83 | 90 | P/Invoke (C ABI) | Dynamic typing (2); Null references (1) |
| 0 | `Logger.cs` | ready | 110 | 90 | P/Invoke (C ABI) | Async and promises (3); Exceptions (6) |
| 0 | `Models/Persistable/` | ready | 110 | 90 | P/Invoke (C ABI) | Null references (2) |
| 0 | `Resource.cs` | ready | 25 | 90 | P/Invoke (C ABI) | Async and promises (4); Reflection and prototypes (1) |
| 0 | `UI/Elements/About/Pages/` | ready | 70 | 90 | P/Invoke (C ABI) | Dynamic typing (1); Reflection and prototypes (1) |
| 0 | `AppData/` | ready | 75 | 88 | P/Invoke (C ABI) | Class inheritance (3); Null references (3) |
| 0 | `Locale.cs` | ready | 122 | 87 | P/Invoke (C ABI) | Callback-shaped APIs (4); Dynamic typing (2) |
| 0 | `Models/APIs/RoValra/` | ready | 90 | 87 | P/Invoke (C ABI) | Null references (9); Concurrency (3) |
| 0 | `UI/ViewModels/` | ready | 28 | 87 | P/Invoke (C ABI) | Dynamic typing (1); Class inheritance (1) |
| 0 | `Distributions.cs` | ready | 43 | 86 | P/Invoke (C ABI) | Dynamic typing (2); Null references (2) |
| 0 | `Models/Manifest/` | caution | 94 | 86 | P/Invoke (C ABI) | Async and promises (2); Class inheritance (2) |
| 0 | `UI/Elements/Installer/Pages/` | ready | 80 | 85 | P/Invoke (C ABI) | Dynamic typing (6); Callback-shaped APIs (2) |
| 0 | `Enums/` | ready | 314 | 84 | P/Invoke (C ABI) | Concurrency (3) |
| 0 | `GameJoin.cs` | ready | 101 | 84 | P/Invoke (C ABI) | Regexes built at runtime (4); Null references (3) |
| 0 | `Properties/` | ready | 150 | 84 | P/Invoke (C ABI) | Dynamic typing (15); Class inheritance (1) |
| 0 | `RemoteData.cs` | ready | 77 | 84 | P/Invoke (C ABI) | Async and promises (4); Class inheritance (1) |
| 0 | `UI/Utility/` | ready | 117 | 83 | P/Invoke (C ABI) | Pointers and manual memory (1); Dynamic typing (4) |
| 0 | `UI/ViewModels/About/` | ready | 63 | 83 | P/Invoke (C ABI) | Dynamic typing (2); Async and promises (2) |
| 0 | `AppStorageManager.cs` | caution | 130 | 82 | P/Invoke (C ABI) | Dynamic typing (5); Null references (4) |
| 0 | `Models/` | ready | 156 | 82 | P/Invoke (C ABI) | Null references (14); Concurrency (3) |
| 0 | `Models/APIs/Roblox/` | ready | 208 | 82 | P/Invoke (C ABI) | Null references (23); Concurrency (2) |
| 0 | `LaunchSettings.cs` | ready | 154 | 81 | P/Invoke (C ABI) | Dynamic typing (3); Reflection and prototypes (2) |
| 0 | `Models/APIs/Config/` | ready | 124 | 78 | P/Invoke (C ABI) | Hash iteration order (3); Null references (4) |
| 0 | `UI/ViewModels/Editor/` | ready | 66 | 78 | P/Invoke (C ABI) | Reflection and prototypes (2); Null references (2) |
| 0 | `UI/ViewModels/Installer/` | ready | 150 | 78 | P/Invoke (C ABI) | Reflection and prototypes (7); Class inheritance (3) |
| 0 | `Utilities.cs` | ready | 120 | 78 | P/Invoke (C ABI) | String offsets and slicing (1); Dynamic typing (3) |
| 0 | `UI/Elements/Base/` | ready | 121 | 77 | P/Invoke (C ABI) | Dynamic typing (8); Class inheritance (1) |
| 0 | `GlobalSettingsManager.cs` | ready | 155 | 76 | P/Invoke (C ABI) | Hash iteration order (1); Null references (3) |
| 0 | `Exceptions/` | ready | 113 | 74 | P/Invoke (C ABI) | Class inheritance (6); Concurrency (5) |
| 0 | `Models/SettingTasks/Base/` | ready | 132 | 74 | P/Invoke (C ABI) | String offsets and slicing (3); Class inheritance (3) |
| 0 | `UI/Elements/Bootstrapper/Base/` | ready | 152 | 74 | P/Invoke (C ABI) | Reflection and prototypes (6); Callback-shaped APIs (5) |
| 0 | `UI/ViewModels/Dialogs/` | ready | 138 | 74 | P/Invoke (C ABI) | Reflection and prototypes (5); Concurrency (2) |
| 0 | `Watcher.cs` | ready | 114 | 70 | P/Invoke (C ABI) | Dynamic typing (3); Null references (3) |
| 0 | `CookiesManager.cs` | ready | 116 | 69 | P/Invoke (C ABI) | Regexes built at runtime (1); Async and promises (11) |
| 0 | `UI/Converters/` | ready | 91 | 66 | P/Invoke (C ABI) | String offsets and slicing (2); Dynamic typing (12) |
| 0 | `UI/Elements/Installer/` | ready | 85 | 66 | P/Invoke (C ABI) | String offsets and slicing (2); Callback-shaped APIs (2) |
| 0 | `FastFlagManager.cs` | ready | 120 | 65 | P/Invoke (C ABI) | Hash iteration order (3); String offsets and slicing (1) |
| 0 | `GlobalUsings.cs` | ready | 31 | 64 | P/Invoke (C ABI) | Regex features the `regex` crate lacks (1); Concurrency (2) |
| 0 | `UI/ViewModels/Bootstrapper/` | ready | 229 | 64 | P/Invoke (C ABI) | Class inheritance (6); Null references (3) |
| 0 | `App.xaml.cs` | caution | 249 | 62 | P/Invoke (C ABI) | Null references (12); Dynamic typing (9) |
| 0 | `LaunchHandler.cs` | caution | 295 | 62 | P/Invoke (C ABI) | Dynamic typing (7); Null references (7) |
| 0 | `UI/ViewModels/ContextMenu/` | ready | 111 | 61 | P/Invoke (C ABI) | String offsets and slicing (1); Async and promises (4) |
| 0 | `Models/SettingTasks/` | ready | 252 | 60 | P/Invoke (C ABI) | Hash iteration order (1); Class inheritance (6) |
| 0 | `UI/Elements/ContextMenu/` | ready | 148 | 58 | P/Invoke (C ABI) | Dynamic typing (9); Null references (9) |
| 0 | `UI/Elements/Controls/` | ready | 218 | 58 | P/Invoke (C ABI) | Dynamic typing (16); Class inheritance (3) |
| 0 | `RobloxInterfaces/` | ready | 323 | 56 | P/Invoke (C ABI) | String offsets and slicing (1); Async and promises (27) |
| 0 | `Models/Entities/` | caution | 232 | 53 | P/Invoke (C ABI) | Async and promises (10); Null references (8) |
| 0 | `UI/` | ready | 238 | 52 | P/Invoke (C ABI) | Null references (8); Dynamic typing (5) |
| 0 | `UI/Elements/Settings/` | ready | 186 | 52 | P/Invoke (C ABI) | Callback-shaped APIs (8); Dynamic typing (7) |
| 0 | `Extensions/` | caution | 446 | 51 | P/Invoke (C ABI) | Hash iteration order (2); Async and promises (12) |
| 0 | `Installer.cs` | caution | 553 | 48 | P/Invoke (C ABI) | String offsets and slicing (1); Null references (25) |
| 0 | `UI/Elements/Settings/Pages/` | caution | 505 | 38 | P/Invoke (C ABI) | String offsets and slicing (3); Hash iteration order (1) |
| 0 | `UI/Elements/Editor/` | caution | 432 | 35 | P/Invoke (C ABI) | String offsets and slicing (10); Hash iteration order (3) |
| 0 | `Resources/` | caution | 2848 | 27 | P/Invoke (C ABI) | Null references (1) |
| 0 | `UI/Elements/Dialogs/` | caution | 626 | 24 | P/Invoke (C ABI) | Callback-shaped APIs (12); Null references (9) |
| 0 | `Utility/` | caution | 764 | 15 | P/Invoke (C ABI) | Pointers and manual memory (2); Async and promises (30) |
| 0 | `Bootstrapper.cs` | caution | 1362 | 0 | P/Invoke (C ABI) | String offsets and slicing (4); Hash iteration order (1) |
| 0 | `Integrations/` | caution | 1075 | 0 | P/Invoke (C ABI) | Regexes built at runtime (8); String offsets and slicing (3) |
| 0 | `UI/Elements/Bootstrapper/` | caution | 2393 | 0 | P/Invoke (C ABI) | String offsets and slicing (9); Regexes built at runtime (2) |
| 0 | `UI/ViewModels/Settings/` | caution | 1245 | 0 | P/Invoke (C ABI) | String offsets and slicing (9); Regexes built at runtime (1) |

## NuGet dependencies

| Package | Units | Rust | Fit | Note |
| --- | ---: | --- | --- | --- |
| `Bloxstrap.UI` | 19 | ? | unknown |  |
| `Wpf.Ui` | 11 | ? | unknown |  |
| `Bloxstrap.AppData` | 9 | ? | unknown |  |
| `Bloxstrap.RobloxInterfaces` | 8 | ? | unknown |  |
| `CommunityToolkit.Mvvm` | 8 | ? | unknown |  |
| `Bloxstrap.Integrations` | 6 | ? | unknown |  |
| `Bloxstrap.Models` | 6 | ? | unknown |  |
| `Bloxstrap.Resources` | 6 | ? | unknown |  |
| `Windows.Win32` | 6 | ? | unknown |  |
| `Bloxstrap.Enums` | 5 | ? | unknown |  |
| `DiscordRPC` | 4 | ? | unknown |  |
| `Bloxstrap.Distribution` | 3 | ? | unknown |  |
| `Bloxstrap.Extensions` | 3 | ? | unknown |  |
| `ICSharpCode.SharpZipLib` | 3 | ? | unknown |  |
| `Bloxstrap` | 1 | ? | unknown |  |
| `Bloxstrap.Exceptions` | 1 | ? | unknown |  |
| `Bloxstrap.Utility` | 1 | ? | unknown |  |
| `DiscordRPC.Message` | 1 | ? | unknown |  |
| `ICSharpCode.AvalonEdit` | 1 | ? | unknown |  |
| `Markdig` | 1 | ? | unknown |  |
| `Markdig.Syntax` | 1 | ? | unknown |  |
| `SharpVectors.Converters` | 1 | ? | unknown |  |
| `Newtonsoft.Json` | 2 | serde_json | good |  |

## Risk guide

- **String offsets and slicing** (High): Rust slices strings at UTF-8 byte offsets that fall on character boundaries. Convert offsets from the source's indexing units as needed and test with non-ASCII text.
- **Regex features the `regex` crate lacks** (High): Lookaround, backreferences and the `y` flag are not in the `regex` crate. Use `fancy-regex` for those patterns, or rewrite them, and test them on non-ASCII text: `\w`, `\b` and case-insensitive matching differ between engines even where a pattern compiles. JS `/i` without `u` never matches a non-ASCII letter to an ASCII one, Rust `(?i)` does (`ſ` matches `s`, the Kelvin sign `K` matches `k`): write `(?i-u)` or compare with `eq_ignore_ascii_case`.
- **Regexes built at runtime** (High): Patterns come from data or config, in the original language's regex syntax. Rust regex syntax differs, so user-visible behavior can change. Pin it with tests on real patterns.
- **Dynamic typing** (Medium): Values whose shape is checked at runtime need an explicit Rust enum or `serde_json::Value`.
- **Exceptions** (Low): Represent source exceptions with `Result`. Preserve the original exception type and message when errors cross the bridge.
- **Async and promises** (Medium): Promises become futures. Bridge with napi-rs `async fn` or `wasm-bindgen-futures`, or keep the async shell in JS and port the sync core.
- **Generators** (Medium): Lazy generators become iterators, or return a collected Vec across the bridge.
- **Class inheritance** (Medium): Class hierarchies become traits plus composition; `instanceof` checks become enums.
- **Reflection and prototypes** (Medium): Proxy, Reflect, Symbol and prototype tricks need a redesign, not a translation.
- **Callback-shaped APIs** (Medium): Function-typed parameters and methods cross the bridge on every call. Keep boundaries coarse: pass data in, get data out.
- **Integer width and overflow** (Medium): Python ints never overflow; C, Go and Java ints wrap or are undefined on overflow. Pick i64, i128 or a bignum crate deliberately, and use wrapping_* where the source wraps.
- **Division and modulo** (Medium): Python `//` and `%` floor toward negative infinity (the remainder takes the sign of the divisor); Rust `/` and `%` truncate. `div_euclid` and `rem_euclid` equal the floor forms only for a positive divisor (`7.div_euclid(-2)` is -3, Python's `7 // -2` is -4): write `q = a / b; if a % b != 0 && (a < 0) != (b < 0) { q - 1 }` and `r = a % b; if r != 0 && (r < 0) != (b < 0) { r + b }`, and record negative divisors. C division by zero is undefined.
- **Hash iteration order** (High): Set and map iteration order comes from the source language's hash function. A port cannot reproduce it: sort before output, or make the order part of the contract.
- **Pointers and manual memory** (High): Pointer arithmetic and manual memory become slices, indices and owned types. Code that exposes pointers across the boundary needs `unsafe`, isolated and explained.
- **Concurrency** (Medium): Threads, goroutines and locks need a design in Rust (channels, Send/Sync), not a line-by-line translation; keep concurrency in the caller where possible.
- **Null references** (Medium): Any reference may be null in the source: decide per parameter whether it is `Option` and what null means, instead of mapping every value to `Option`.
- **Clock and random numbers** (Low): Results that depend on the time or on random numbers differ on every run, so a plain recording cannot pin them down. Record with `record --pin-clock` (TS/JS with the napi bridge, Python): `Date.now()`, `new Date()` and `Math.random` (`time.time`, `datetime.now` and `random`) then return fixed values during record, diff and gate, and the port reads the same ones from `src/port/pinned.rs` (`now_ms()`, `random()`, a documented mulberry32). Or pass the time and the seed in as parameters.
- **State outside the arguments (globals, environment)** (Medium): A function that reads or changes a module, package or global variable, or reads the environment, does not depend on its arguments alone: a port owns a second copy of the variable (other code of the source module no longer sees its changes) and a recording holds this machine's value. `bridge` keeps such an export in the source language; port it together with the state, or pass the state in as a parameter.

## Whole app

Shape: **library**.

| Entry point | Kind | Found from |
| --- | --- | --- |
| Fishstrap: `.` | library | no main and no server: the package's public API |

### Every dependency

| Dependency | Declared | Used by | Rust | Fit | Note |
| --- | --- | --- | --- | --- | --- |
| `Bloxstrap.UI` | no | 19 | ? | unknown |  |
| `Wpf.Ui` | no | 11 | ? | unknown |  |
| `Bloxstrap.AppData` | no | 9 | ? | unknown |  |
| `Bloxstrap.RobloxInterfaces` | no | 8 | ? | unknown |  |
| `CommunityToolkit.Mvvm` | yes | 8 | ? | unknown |  |
| `Bloxstrap.Integrations` | no | 6 | ? | unknown |  |
| `Bloxstrap.Models` | no | 6 | ? | unknown |  |
| `Bloxstrap.Resources` | no | 6 | ? | unknown |  |
| `Windows.Win32` | no | 6 | ? | unknown |  |
| `Bloxstrap.Enums` | no | 5 | ? | unknown |  |
| `DiscordRPC` | no | 4 | ? | unknown |  |
| `Bloxstrap.Distribution` | no | 3 | ? | unknown |  |
| `Bloxstrap.Extensions` | no | 3 | ? | unknown |  |
| `ICSharpCode.SharpZipLib` | no | 3 | ? | unknown |  |
| `Bloxstrap` | no | 1 | ? | unknown |  |
| `Bloxstrap.Exceptions` | no | 1 | ? | unknown |  |
| `Bloxstrap.Utility` | no | 1 | ? | unknown |  |
| `DiscordRPC.Message` | no | 1 | ? | unknown |  |
| `ICSharpCode.AvalonEdit` | no | 1 | ? | unknown |  |
| `Markdig` | yes | 1 | ? | unknown |  |
| `Markdig.Syntax` | no | 1 | ? | unknown |  |
| `SharpVectors.Converters` | no | 1 | ? | unknown |  |
| `AvalonEdit` | yes | 0 | ? | unknown |  |
| `DiscordRichPresence` | yes | 0 | ? | unknown |  |
| `SharpVectors.Wpf` | yes | 0 | ? | unknown |  |
| `SharpZipLib` | yes | 0 | ? | unknown |  |
| `System.Resources.ResourceManager` | yes | 0 | ? | unknown |  |
| `XamlAnimatedGif` | yes | 0 | ? | unknown |  |
| `securifybv.ShellLink` | yes | 0 | ? | unknown |  |
| `Newtonsoft.Json` | no | 2 | serde_json | good |  |

### Pieces, in port order

- wave 0: `App.xaml.cs` (249 lines)
- wave 0: `AppData/` (75 lines)
- wave 0: `AppStorageManager.cs` (130 lines)
- wave 0: `AssemblyInfo.cs` (5 lines)
- wave 0: `Bootstrapper.cs` (1362 lines)
- wave 0: `CookiesManager.cs` (116 lines)
- wave 0: `Distribution/` (47 lines)
- wave 0: `Distributions.cs` (43 lines)
- wave 0: `Enums/` (314 lines)
- wave 0: `Enums/FlagPresets/` (24 lines)
- wave 0: `Enums/GBSPresets/` (14 lines)
- wave 0: `Exceptions/` (113 lines)
- wave 0: `Extensions/` (446 lines)
- wave 0: `FastFlagManager.cs` (120 lines)
- wave 0: `GameJoin.cs` (101 lines)
- wave 0: `GlobalCache.cs` (7 lines)
- wave 0: `GlobalSettingsManager.cs` (155 lines)
- wave 0: `GlobalUsings.cs` (31 lines)
- wave 0: `HttpClientLoggingHandler.cs` (20 lines)
- wave 0: `Installer.cs` (553 lines)
- wave 0: `Integrations/` (1075 lines)
- wave 0: `JsonManager.cs` (83 lines)
- wave 0: `LaunchHandler.cs` (295 lines)
- wave 0: `LaunchSettings.cs` (154 lines)
- wave 0: `Locale.cs` (122 lines)
- wave 0: `Logger.cs` (110 lines)
- wave 0: `Models/` (156 lines)
- wave 0: `Models/APIs/` (14 lines)
- wave 0: `Models/APIs/Config/` (124 lines)
- wave 0: `Models/APIs/GitHub/` (23 lines)
- wave 0: `Models/APIs/RoValra/` (90 lines)
- wave 0: `Models/APIs/Roblox/` (208 lines)
- wave 0: `Models/Attributes/` (43 lines)
- wave 0: `Models/BloxstrapRPC/` (40 lines)
- wave 0: `Models/Entities/` (232 lines)
- wave 0: `Models/Manifest/` (94 lines)
- wave 0: `Models/Persistable/` (110 lines)
- wave 0: `Models/SettingTasks/` (252 lines)
- wave 0: `Models/SettingTasks/Base/` (132 lines)
- wave 0: `Paths.cs` (45 lines)
- wave 0: `Properties/` (150 lines)
- wave 0: `RemoteData.cs` (77 lines)
- wave 0: `Resource.cs` (25 lines)
- wave 0: `Resources/` (2848 lines)
- wave 0: `RobloxInterfaces/` (323 lines)
- wave 0: `UI/` (238 lines)
- wave 0: `UI/Converters/` (91 lines)
- wave 0: `UI/Elements/About/` (24 lines)
- wave 0: `UI/Elements/About/Pages/` (70 lines)
- wave 0: `UI/Elements/Base/` (121 lines)
- wave 0: `UI/Elements/Bootstrapper/` (2393 lines)
- wave 0: `UI/Elements/Bootstrapper/Base/` (152 lines)
- wave 0: `UI/Elements/ContextMenu/` (148 lines)
- wave 0: `UI/Elements/Controls/` (218 lines)
- wave 0: `UI/Elements/Dialogs/` (626 lines)
- wave 0: `UI/Elements/Editor/` (432 lines)
- wave 0: `UI/Elements/Installer/` (85 lines)
- wave 0: `UI/Elements/Installer/Pages/` (80 lines)
- wave 0: `UI/Elements/Settings/` (186 lines)
- wave 0: `UI/Elements/Settings/Pages/` (505 lines)
- wave 0: `UI/Utility/` (117 lines)
- wave 0: `UI/ViewModels/` (28 lines)
- wave 0: `UI/ViewModels/About/` (63 lines)
- wave 0: `UI/ViewModels/Bootstrapper/` (229 lines)
- wave 0: `UI/ViewModels/ContextMenu/` (111 lines)
- wave 0: `UI/ViewModels/Dialogs/` (138 lines)
- wave 0: `UI/ViewModels/Editor/` (66 lines)
- wave 0: `UI/ViewModels/Installer/` (150 lines)
- wave 0: `UI/ViewModels/Settings/` (1245 lines)
- wave 0: `Utilities.cs` (120 lines)
- wave 0: `Utility/` (764 lines)
- wave 0: `Watcher.cs` (114 lines)

### Decisions for the user

**D1** (shape): The app is a library, entered through Fishstrap (.). Port every entry point, in that shape?

> Yes: the Rust crate's public API becomes the library's front door

**D2** (dependency Bloxstrap.UI): Which crate replaces Bloxstrap.UI (used by 19 units)?

> Research it against primary sources into rust/research/Bloxstrap.UI.md before porting what uses it

**D3** (dependency Wpf.Ui): Which crate replaces Wpf.Ui (used by 11 units)?

> Research it against primary sources into rust/research/Wpf.Ui.md before porting what uses it

**D4** (dependency Bloxstrap.AppData): Which crate replaces Bloxstrap.AppData (used by 9 units)?

> Research it against primary sources into rust/research/Bloxstrap.AppData.md before porting what uses it

**D5** (dependency Bloxstrap.RobloxInterfaces): Which crate replaces Bloxstrap.RobloxInterfaces (used by 8 units)?

> Research it against primary sources into rust/research/Bloxstrap.RobloxInterfaces.md before porting what uses it

**D6** (dependency CommunityToolkit.Mvvm): Which crate replaces CommunityToolkit.Mvvm (used by 8 units)?

> Research it against primary sources into rust/research/CommunityToolkit.Mvvm.md before porting what uses it

**D7** (dependency Bloxstrap.Integrations): Which crate replaces Bloxstrap.Integrations (used by 6 units)?

> Research it against primary sources into rust/research/Bloxstrap.Integrations.md before porting what uses it

**D8** (dependency Bloxstrap.Models): Which crate replaces Bloxstrap.Models (used by 6 units)?

> Research it against primary sources into rust/research/Bloxstrap.Models.md before porting what uses it

**D9** (dependency Bloxstrap.Resources): Which crate replaces Bloxstrap.Resources (used by 6 units)?

> Research it against primary sources into rust/research/Bloxstrap.Resources.md before porting what uses it

**D10** (dependency Windows.Win32): Which crate replaces Windows.Win32 (used by 6 units)?

> Research it against primary sources into rust/research/Windows.Win32.md before porting what uses it

**D11** (dependency Bloxstrap.Enums): Which crate replaces Bloxstrap.Enums (used by 5 units)?

> Research it against primary sources into rust/research/Bloxstrap.Enums.md before porting what uses it

**D12** (dependency DiscordRPC): Which crate replaces DiscordRPC (used by 4 units)?

> Research it against primary sources into rust/research/DiscordRPC.md before porting what uses it

**D13** (dependency Bloxstrap.Distribution): Which crate replaces Bloxstrap.Distribution (used by 3 units)?

> Research it against primary sources into rust/research/Bloxstrap.Distribution.md before porting what uses it

**D14** (dependency Bloxstrap.Extensions): Which crate replaces Bloxstrap.Extensions (used by 3 units)?

> Research it against primary sources into rust/research/Bloxstrap.Extensions.md before porting what uses it

**D15** (dependency ICSharpCode.SharpZipLib): Which crate replaces ICSharpCode.SharpZipLib (used by 3 units)?

> Research it against primary sources into rust/research/ICSharpCode.SharpZipLib.md before porting what uses it

**D16** (dependency Bloxstrap): Which crate replaces Bloxstrap (used by 1 unit)?

> Research it against primary sources into rust/research/Bloxstrap.md before porting what uses it

**D17** (dependency Bloxstrap.Exceptions): Which crate replaces Bloxstrap.Exceptions (used by 1 unit)?

> Research it against primary sources into rust/research/Bloxstrap.Exceptions.md before porting what uses it

**D18** (dependency Bloxstrap.Utility): Which crate replaces Bloxstrap.Utility (used by 1 unit)?

> Research it against primary sources into rust/research/Bloxstrap.Utility.md before porting what uses it

**D19** (dependency DiscordRPC.Message): Which crate replaces DiscordRPC.Message (used by 1 unit)?

> Research it against primary sources into rust/research/DiscordRPC.Message.md before porting what uses it

**D20** (dependency ICSharpCode.AvalonEdit): Which crate replaces ICSharpCode.AvalonEdit (used by 1 unit)?

> Research it against primary sources into rust/research/ICSharpCode.AvalonEdit.md before porting what uses it

**D21** (dependency Markdig): Which crate replaces Markdig (used by 1 unit)?

> Research it against primary sources into rust/research/Markdig.md before porting what uses it

**D22** (dependency Markdig.Syntax): Which crate replaces Markdig.Syntax (used by 1 unit)?

> Research it against primary sources into rust/research/Markdig.Syntax.md before porting what uses it

**D23** (dependency SharpVectors.Converters): Which crate replaces SharpVectors.Converters (used by 1 unit)?

> Research it against primary sources into rust/research/SharpVectors.Converters.md before porting what uses it

**D24** (dependency AvalonEdit): Which crate replaces AvalonEdit (declared, no unit imports it)?

> Research it against primary sources into rust/research/AvalonEdit.md before porting what uses it

**D25** (dependency DiscordRichPresence): Which crate replaces DiscordRichPresence (declared, no unit imports it)?

> Research it against primary sources into rust/research/DiscordRichPresence.md before porting what uses it

**D26** (dependency SharpVectors.Wpf): Which crate replaces SharpVectors.Wpf (declared, no unit imports it)?

> Research it against primary sources into rust/research/SharpVectors.Wpf.md before porting what uses it

**D27** (dependency SharpZipLib): Which crate replaces SharpZipLib (declared, no unit imports it)?

> Research it against primary sources into rust/research/SharpZipLib.md before porting what uses it

**D28** (dependency System.Resources.ResourceManager): Which crate replaces System.Resources.ResourceManager (declared, no unit imports it)?

> Research it against primary sources into rust/research/System.Resources.ResourceManager.md before porting what uses it

**D29** (dependency XamlAnimatedGif): Which crate replaces XamlAnimatedGif (declared, no unit imports it)?

> Research it against primary sources into rust/research/XamlAnimatedGif.md before porting what uses it

**D30** (dependency securifybv.ShellLink): Which crate replaces securifybv.ShellLink (declared, no unit imports it)?

> Research it against primary sources into rust/research/securifybv.ShellLink.md before porting what uses it

