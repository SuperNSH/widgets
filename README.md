# nsh-widgets

Home-screen widgets for [Native Shell](https://nsh.dev) apps, in Rust and in TSX. The app describes each widget once, as a tree of primitives (Widget Tree IR v1), and feeds it data. A generic renderer draws that tree natively:

- iOS and macOS: SwiftUI in a WidgetKit extension, built by `nsh-widgets build`.
- Android: RemoteViews from Java in the crate's AAR.
- KDE Plasma: a generated plasmoid whose QML renderer draws the same tree.
- GNOME Shell and Cinnamon: a generated extension and desklet, drawn with St.
- X11 desktops and Wayland compositors with layer-shell: a generated GTK 3 window that stays under other windows.
- Windows: a desktop widget window that ships with the app, and the Widgets Board for MSIX packages.
- Terminals and Waybar: `nsh-widgets show` prints a widget as text or JSON.

The same trees drive iOS Live Activities. Widgets can offer a choice of values, draw lists, and add iOS 18 Control Center controls and Android Quick Settings tiles bound to a widget's data. Widget buttons change the data without the app; the app drains the presses later or listens for them.

`docs/ir.md` defines the tree, `docs/capabilities.md` lists what each renderer draws, and `docs/decisions.md` says why it is built this way.

## Install

In the app's directory:

```sh
nsh add nsh-widgets
```

Needs NSH 0.11.1 or later. The TSX imports are `nsh-widgets`, `nsh-widgets/base` and `nsh-widgets/kit`.

The `nsh-widgets` command builds the extensions and the per-app Android library:

```sh
cargo install nsh-widgets-cli
nsh-widgets doctor
```

## Try the demo

The demo in `examples/demo` has eight kinds (Counter, Dashboard, Focus timer, Tasks, Steps, Icons, Agenda, Weather), the Order Live Activity and two controls. Open it on the web at https://supernsh.github.io/widgets/, or download a build of the latest `master`:

| Platform | Download |
|---|---|
| macOS (Apple silicon) | [widgets-demo-macos-arm64.zip](https://github.com/SuperNSH/widgets/releases/latest/download/widgets-demo-macos-arm64.zip) |
| macOS (Intel) | [widgets-demo-macos-x86_64.zip](https://github.com/SuperNSH/widgets/releases/latest/download/widgets-demo-macos-x86_64.zip) |
| Linux x86_64 | [widgets-demo-linux-x86_64.tar.gz](https://github.com/SuperNSH/widgets/releases/latest/download/widgets-demo-linux-x86_64.tar.gz) |
| Linux arm64 | [widgets-demo-linux-arm64.tar.gz](https://github.com/SuperNSH/widgets/releases/latest/download/widgets-demo-linux-arm64.tar.gz) |
| Windows x86_64 | [widgets-demo-windows-x86_64.zip](https://github.com/SuperNSH/widgets/releases/latest/download/widgets-demo-windows-x86_64.zip) |
| Windows arm64 | [widgets-demo-windows-arm64.zip](https://github.com/SuperNSH/widgets/releases/latest/download/widgets-demo-windows-arm64.zip) |
| iOS simulator | [widgets-demo-ios-simulator.zip](https://github.com/SuperNSH/widgets/releases/latest/download/widgets-demo-ios-simulator.zip) |
| Android (arm64) | [widgets-demo-android.apk](https://github.com/SuperNSH/widgets/releases/latest/download/widgets-demo-android.apk) |
| Web (static site) | [widgets-demo-web.tar.gz](https://github.com/SuperNSH/widgets/releases/latest/download/widgets-demo-web.tar.gz) |

- **macOS:** the app is signed ad hoc, not notarized. Clear the browser quarantine before opening it: `xattr -dr com.apple.quarantine <the unzipped .app>`.
- **iOS simulator:** an arm64 simulator build, so it needs Xcode with an iOS simulator runtime on an Apple silicon Mac. Unzip and install it on a booted simulator with `xcrun simctl install booted <the unzipped .app>`.

## Install and use it in Rust

Add the crate to `Cargo.toml`:

```toml
[dependencies]
nsh-widgets = "0.8"
serde_json = "1"
```

```rust
use nsh_widgets::{WidgetError, configure, set_data, set_ui, take_actions};

fn publish() -> Result<(), WidgetError> {
    configure("group.com.example.app");
    set_ui(
        "Counter",
        &serde_json::json!({
            "v": 1,
            "root": {
                "t": "col",
                "children": [
                    { "t": "text", "text": "{count}" },
                    { "t": "button", "action": "inc:count", "text": "+1" }
                ]
            }
        }),
    )?;
    set_data("Counter", &serde_json::json!({ "count": 0 }))?;
    for action in take_actions()? {
        println!("{action}");
    }
    Ok(())
}
```

On Apple platforms `configure` sets the App Group; an app packaged by `nsh-widgets build` can also read it from its Info.plist, and a Windows app from the widget files the build puts beside it. Elsewhere, `NSH_WIDGETS_DIR` names the store root, and the default is the user's data directory. `Store` exposes the same store directly when an app wants its own path.

## Install and use it in TSX

After `nsh add nsh-widgets`, import as below. From a local checkout instead, add a path dependency in the app's `nsh.json`:

```json
{
  "name": "My app",
  "id": "com.example.app",
  "version": "0.1.0",
  "build": 1,
  "entry": "App.tsx",
  "dependencies": {
    "nsh-widgets": { "path": "path/to/widgets" }
  }
}
```

A widget in TSX, from `examples/demo/widgets/counter.ts`:

```ts
import { setTheme } from "nsh-widgets/base";
import { ActionButton, ButtonRow, Card, Gap, Header, LinkButton, Stat, kitTheme } from "nsh-widgets/kit";

export function counterWidget(platform: string) {
  setTheme(kitTheme);
  return Card(
    Header("NSH WIDGETS", platform),
    Gap(),
    Stat("{count}", "{label}"),
    Gap(),
    ButtonRow(
      [ActionButton("+1", "inc:count"), ActionButton("−1", "dec:count", { variant: "secondary" })],
      LinkButton("Open", "nshwidgets://widget/Counter", { hide: "small:hidden" }),
    ),
  );
}
```

Published and fed from the app (`examples/demo/App.tsx`):

```ts
import { Widgets } from "nsh-widgets";

Widgets.setUi("Counter", counterWidget(here), { url: "nshwidgets://widget/Counter" });
Widgets.update("Counter", { count: 0, label: "tap +1 in the widget" });
Widgets.onChange("Counter", (data) => {
  if (typeof data.count === "number") count.set(data.count);
});
```

`examples/tsx-app` holds the TSX example and the pure `nsh test` suite. `examples/rust-app` is the Rust example and its headless test.

## Layout

- `src/`: the Rust crate and native module: the store, the public API, `NativeWidgets`, and platform bridges.
- `tsx/`: the TypeScript modules the root `nsh.json` exports: `base` (primitives and the class resolver), `kit` (styled components built from base), and the `Widgets` API.
- `tests/`: Rust integration tests for the store.
- `crates/nsh-widgets-cli/`: the `nsh-widgets` command, the Swift renderer and Live Activity sources it compiles into each app, the KDE Plasma QML, the GNOME/Cinnamon/window JavaScript, the shared JS renderers, and in `src/win/` the Windows widget window and Widgets Board provider (`nsh-widgets-host.exe`).
- `examples/demo/`: the user-facing demo packaged for all nine targets.
- `examples/tsx-app/`: the TSX example and `nsh test` suite.
- `examples/rust-app/`: the Rust example and `nsh_testing::Headless` test.
- `android/`, `swift/`, `build.rs`: the committed AAR, its Java sources and resources, the Swift bridge, and the Apple build hook.
- `scripts/`: `build-aar.sh`, `check-aar.sh`, `check-nsh-add.sh`, `publish-crates.sh`, `release.sh`, `widgets-bindings.sh`, the `check-windows-*.ps1` and `check-linux-window.sh` CI checks, and `gnome-probe/`.
- `docs/`: `brief.md`, `getting-started.md`, `ir.md`, `capabilities.md`, `decisions.md`, `status.md`, and `evidence/`.

## Platform support

| Platform | Widget host |
|---|---|
| iOS 15+ / macOS 11+ | WidgetKit extension; lock-screen families and Live Activities on iOS 16.2+; Control Center controls on iOS 18+ |
| Android API 26+ | RemoteViews; switches, light and dark colours, corner radius, icon sizing and scrolling lists need API 31 |
| KDE Plasma 5 or 6 | generated plasmoid, desktop and panel forms |
| GNOME Shell 45 to 51 | generated extension: `accessory` tree in the top bar, `root` in the popup |
| Cinnamon 6 | generated desklet, on the GNOME renderer |
| X11 and layer-shell Wayland | generated GTK 3 window kept under other windows |
| Windows 10 1809 and later | desktop widget window, opened by the app |
| Windows 11 | Widgets Board, for an MSIX package made with `nsh-widgets msix` |
| Other Wayland compositors | no widget host; `nsh-widgets show` for terminals and Waybar |
| Web | no widget host: browsers give a page no home-screen widget |

On Windows, CI draws the window, presses its buttons, drags it and closes it, and has Windows start the Widgets Board provider from the installed package. Nobody has looked at the Widgets Board itself or tried either on a real PC.

Verified on the iOS 27 simulator, an Android 17 (API 37) emulator, KDE Plasma 5.27 and 6.3, GNOME Shell 45 to 51, Cinnamon 6.0/6.4/6.6, Xfce and sway. Physical iPhone and Android devices are not tested, and the macOS rendering of options and lists is unverified. Details and screenshots are in [docs/status.md](docs/status.md).

## Tests and CI

`cargo test --workspace` runs the store and CLI tests; `nsh test` in `examples/tsx-app` runs the TypeScript tests. Output is in `docs/evidence/tests/`. The store and TSX suites were each seen to fail once against deliberately broken code.

CI runs on every push to `master` and on pull requests:

- **Format**: `cargo fmt --all -- --check` for the root and `examples/rust-app`.
- **Rust** on Linux, macOS and Windows: Clippy with `-D warnings`, the workspace tests, and the `examples/rust-app` clippy and test run.
- **Package**: `scripts/publish-crates.sh verify` and `scripts/check-nsh-add.sh`, which installs the packaged crate into a fresh TSX app with `nsh add --path` and checks all three exports.
- **Cross-check** for iOS, the iOS simulator, Android and wasm: Clippy for each target.
- **Android library**: `scripts/check-aar.sh` rebuilds the AAR from its sources and compares it with the committed one; a stale AAR is uploaded as an artifact.
- **Apple extension**, in the macOS Rust job: builds and checks the demo's iOS simulator and macOS widget extensions with `nsh-widgets build`, and checks both hold arm64 and x86_64.
- **Windows widgets**, on x64 and arm64: `scripts/check-windows-window.ps1` draws, presses, drags and closes the desktop window; `scripts/check-windows-widgets.ps1` installs the MSIX and has Windows start the widget provider.
- **TypeScript**: `nsh check`, `nsh build` with no warnings, and `nsh test` in `examples/tsx-app`, plus `nsh check` in `examples/demo`.
- **Linux renderers**: generates a Plasma 5 and Plasma 6 plasmoid, a GNOME extension, a Cinnamon desklet and a desktop window, syntax-checks the JavaScript, and presses the GTK window on a virtual X server.
- **Demo**, on `master` only (or manual dispatch with `demo: true`): packages `examples/demo` for macOS, Linux and Windows (x86_64 and arm64), the iOS simulator, Android and web, then replaces the `latest` release with those builds. The macOS and iOS simulator builds are added when their jobs finish; until then the release keeps the previous ones.
- **Pages**, on `master` only: deploys the web build to https://supernsh.github.io/widgets/.

Nothing here builds on a developer's machine. Compile, test and package in CI, and read the results with `gh run`. `cargo fmt` is the only local command the repo expects.

## Requirements

- NSH 0.11.1 or later, with `ios.extensions`, `macos.extensions` and `android.libraries` support.
- For Apple targets: macOS with Xcode 26 or later, including `appintentsmetadataprocessor`.
- For Windows: Windows, to build `nsh-widgets-host.exe` into the app; `nsh-widgets msix` also needs the Windows SDK, and the PC the Windows App Runtime 2.
- KDE Plasma 5 or 6 with `kpackagetool5` or `kpackagetool6`, GNOME Shell 45 to 51, Cinnamon 6, or GJS with GTK 3 and gtk-layer-shell on Wayland. Each host needs the `nsh-widgets` binary on the machine it runs on.

## License

MIT, as in [LICENSE](LICENSE).
