# Rune scaffolding and cross-platform project structure

**Ticket:** `01-rune-scaffolding` — canonical skeleton for one Rune app that builds and runs on macOS, Windows, Linux desktop, iOS, Android and web, and how the repo should be laid out around it.

**Primary sources inspected (2026-12-21):** upstream checkout `anomalyco/rune` at `f85b8761abf261c819c10afff7b62bea31266841` (read-only shallow checkout at `/private/var/folders/rt/nc3wql1n7_q68f38tb_chvkw0000gn/T/opencode/rune-src`, `dev` at that HEAD). Paths below without a leading `repo:` are relative to that Rune checkout. While researching, `dev` advanced to `f6bb2096449754d227ad8446a5619dc6c21f72a4` (`git ls-remote https://github.com/anomalyco/rune.git refs/heads/dev`, `gh api repos/anomalyco/rune/commits/dev`, 2026-12-21T16:58Z). `dev` is never rewritten, so `f85b8761…` remains valid; pin the exact rev that is validated. Repo paths are relative to this repository root.

## TL;DR recommendation

- **Pin the upstream git rev, not crates.io.** At this rev there is no `rune-ui` crate on crates.io (API returns `crate rune-ui does not exist`), and upstream's README still says pinning a `dev` git rev is the supported path. Use one rev everywhere: `rune = { git = "https://github.com/anomalyco/rune", rev = "f85b8761abf261c819c10afff7b62bea31266841" }`. No `[patch.crates-io]` entries are required at this rev.
- **One single-package Rust crate at the repo root** (`marble-jar`), not a workspace. Start from the `rune new --android` skeleton (`src/app.rs`, `src/view.rs`, `src/main.rs`, `src/lib.rs`, `AndroidManifest.xml`, `rune.toml`), add `staticlib` to `[lib] crate-type`, a `wasm32` `wasm-bindgen(start)` entry, target-specific `rune` feature tables, and vendor the two repo scripts Rune's CLI does **not** install (`scripts/web-build.sh` + `scripts/ios-app`, or invoke them from a pinned Rune checkout).
- **iOS has no `rune new`/CLI command and no committed template beyond `examples/ios-hello`.** Upstream assembles iOS with repo scripts: `scripts/ios-app` (standalone binary → `.app`/`.ipa`, simulator install) and, optionally, `scripts/ios-lib` + `ios/RuneView` Swift package for embedding via `rune::ios::view_app`. Those scripts must be vendored/adapted in this repo.
- **Web works under the `/marble-jar/` Pages subpath without a base-path knob:** `web-build.sh` emits relative `./app.js` / `./app_bg.wasm` URLs. A custom `index.html` (no generated-marker line) is preserved for title, PWA manifest/icons; custom assets/fonts are not copied by the script and need a CI copy step.
- **Repo cleanup:** keep `PRODUCT.md`, `DESIGN.md`, `LICENSE`, icons (`assets/images/*`, `public/*`), `assets/fonts/SpaceMono-Regular.ttf`; copy the Bricolage/Karla/Caveat TTFs out of `node_modules/@expo-google-fonts/*` before removing Expo. Remove `app/`, `components/`, `constants/`, `lib/`, `.maestro/`, `node_modules/`, Expo config/tooling (`app.json`, `package*.json`, `tsconfig.json`, `biome.json`, `eslint.config.js`, `metro.config.js`, `expo-env.d.ts`, `lefthook.yml`), old workflows and `docs/android-release.md` (replace CI/release + docs in later tickets).

---

## 1. Revision, crates, CLI, scaffold and manifests

### 1.1 Revision and crates to pin

- Upstream README: depend on Rune by pinning a `dev` git rev; "Rune is pre-release. Pin a rev of `dev`; `dev` is never rewritten. Rune ships zero vendored crates and requires no `[patch.crates-io]` entries in downstream workspaces" (`README.md:49-62`). CLI install: `cargo install --git https://github.com/anomalyco/rune --rev <dev rev> rune-cli` (`README.md:83-95`, `crates/rune-cli/README.md:5-15`).
- **crates.io `rune-ui`:** README documents maintainers staging/publishing 30-crate `0.0.0-dev.N` snapshots under `rune-ui` (with `[lib] name = "rune"`, 18 `rune-ui-*` internals, 5 vendored forks and six public companion crates `rune-ui-register`/`rune_register`, `rune-ui-highlights`/`rune_highlights`, `rune-ui-headless`/`rune_headless`, `rune-ui-mermaid`/`rune_mermaid`, `rune-ui-kit-core`/`rune_kit_core`, `rune-ui-kit`/`rune_kit`) via `scripts/publish-crates.sh --version <ver> --rev <rev>` (`README.md:72-81`; script header `scripts/publish-crates.sh:1-16`). **However**, README line 74 says "Pinning a `dev` git revision above remains the supported way to use Rune", and on 2026-12-21 `GET https://crates.io/api/v1/crates/rune-ui` returned `{"errors":[{"detail":"crate `rune-ui` does not exist"}]}`. So today there is no crates.io option; even after a snapshot lands, the git rev is the supported/reproducible pin and matches `rune new`/`rune pins sync`.
- At `f85b8761`, root `Cargo.toml` has **no** `[patch.crates-io]` table (checked directly), and `rune-cli`'s `build.rs` derives the default patch list by parsing that table: `FALLBACK_PATCHES: &[&str] = &[]` (`crates/rune-cli/build.rs:12-44`). Therefore `[patch.crates-io]` is empty/omitted in the app manifest.
- Toolchain: Rune's own checkout pins Rust **1.99.1** plus the `wasm32-unknown-unknown` target in `rust-toolchain.toml` (`[toolchain] channel = "1.99.1"`, `targets = ["wasm32-unknown-unknown"]`). This machine's default `stable` is rustc/cargo **1.95.0**, with only `aarch64-apple-darwin` and `x86_64-pc-windows-gnu` installed. Add a `rust-toolchain.toml` pinned to 1.99.1 (or install that toolchain) and the targets needed per platform — do not assume 1.95.0 builds this Rune rev (not verified).

### 1.2 CLI, scaffold choice, and what `rune new` emits

- `rune-cli` commands: `rune new`, `rune dev`, `rune check`, `rune pins sync` / `rune pins check`, `rune doctor`, `rune android build|run`, `rune bundle`, `rune --list` (`crates/rune-cli/README.md:17-30`).
- `rune new <path>` writes a ready project pinned to an upstream `dev` rev (resolves `dev` from upstream unless `--rev <sha>`; pass `--rev` explicitly): `Cargo.toml`, `rune.toml`, `src/main.rs`, `src/view.rs`, `.gitignore` (`/target`), `README.md`, and generates `Cargo.lock` unless `--no-lockfile` (`crates/rune-cli/src/new.rs:174-296`, template files `new.rs:303-384`, `new.rs:606-631`; README `crates/rune-cli/README.md:19`). With `--android` it additionally writes `src/app.rs`, `src/lib.rs`, `AndroidManifest.xml` and gives `[lib] crate-type = ["cdylib", "rlib"]` (`new.rs:234-263`, `new.rs:304-318`, `new.rs:473-604`; help `crates/rune-cli/src/args/help.rs:154-168`). There is no `--ios` flag.
- Generated manifest template (`new.rs:304-358`):
  - `[package] name = "<pkg>"`, `version = "0.1.0"`, `edition = "2024"`.
  - `[lib] crate-type = ["cdylib", "rlib"]` only with `--android`.
  - `[features] hot = ["rune/hot"]`.
  - `[dependencies] rune = { git = "https://github.com/anomalyco/rune", rev = "<rev>" }` (or `branch = "dev"` when unpinned).
  - `[patch.crates-io]` only if the Rune rev needs patches (none now).
  - `[profile.rune-hot] inherits = "dev"`, `debug = 0`, `incremental = true`, plus `[profile.rune-hot.package.png] opt-level = 3` and `[profile.rune-hot.package.fdeflate] opt-level = 3` (hot-reload fast path; `new.rs:354-356`).
  - Generated `rune.toml`: `[dev] patch = ["src/view.rs", "src/ui/**/*.rs"]`, `features = []`, `bin = "<pkg>"` (`new.rs:360-364`).
  - Generated app (`--android`): `src/app.rs` owns `pub struct State` and `pub fn start()` calling `rune::run(AppSpec { scenes: ..., ..AppSpec::new("<Title>", (360.0, 220.0), State::default, view::view) })` and an inline headless test (`new.rs:473-525`); `src/view.rs` is the live-patchable pure view with safe-area/keyboard padding (`new.rs:549-604`); `src/main.rs` and `src/lib.rs` both declare `mod app; mod view;` and `lib.rs` ends with `rune::android_main!(app::start);` (`new.rs:527-547`).
  - `display_title` turns package `marble-jar` into `"Marble Jar"` (`new.rs:654-665`); Android package id helper turns it into `dev.rune.marble_jar` and lib stem `marble_jar` (`new.rs:81-148`).
- **Recommendation:** hand-adapt this template in the repo (or run `rune new --android --name marble-jar --rev f85b8761… --force .` after removing Expo files, then immediately edit the generated files because `--force` overwrites `.gitignore` and writes a generic `README.md`, and `rune new` will not delete Expo leftovers). Equivalent hand-built single package is fine; no Cargo workspace is needed for one app, which also avoids resolver feature-unification pitfalls (see §1.3).

### 1.3 Combined manifest for desktop + Android + iOS + web

Canonical shape (extends the `--android` scaffold; comments cite why each part exists):

```toml
[package]
name = "marble-jar"
version = "0.1.0"          # version is also the default bundle/app version
edition = "2024"

[lib]
# cdylib: Android .so + web wasm; staticlib: iOS XCFramework embed; rlib: tests/embed
crate-type = ["cdylib", "staticlib", "rlib"]

[features]
# Enables rune's hot-patching support; rune dev requests this feature.
hot = ["rune/hot"]

# Non-wasm targets keep Rune's default feature set (desktop/Android/iOS).
[target.'cfg(not(target_arch = "wasm32"))'.dependencies]
rune = { git = "https://github.com/anomalyco/rune", rev = "f85b8761abf261c819c10afff7b62bea31266841", default-features = true }

# wasm: disable defaults (notably `jspi`, `hot`, desktop-native modules), re-enable browser-safe features.
# Pattern and feature list from WEB.md:884-916; add css-grid/virtual-list/layer-effects/json/svg/png/animated/web-video as needed.
[target.'cfg(target_arch = "wasm32")'.dependencies]
rune = { git = "https://github.com/anomalyco/rune", rev = "f85b8761abf261c819c10afff7b62bea31266841", default-features = false, features = [
    "a11y-tree",
    "cpu-boot",
    "embedded-fonts",   # omit if AppSpec::fonts supplies all brand fonts (WEB.md:640-656,671-693)
    "partial-damage",
    "retained-paint",
    "text-edit",
    "web-browser",
] }
wasm-bindgen = "0.2"       # only needed for wasm build (wasm_bindgen(start))

# Recommended dev profile split from ANDROID.md:107-119 (avoids ~800 MiB unstripped .so in target/)
[profile.dev]
debug = "line-tables-only"
[profile.dev.package."*"]
debug = false

[profile.rune-hot]
inherits = "dev"
debug = 0
incremental = true
[profile.rune-hot.package.png]
opt-level = 3
[profile.rune-hot.package.fdeflate]
opt-level = 3

# Optional identity/build metadata (all optional at scaffold time; see §3)
[package.metadata.rune.bundle]
name = "Marble Jar"
id = "com.marblejar.app"
icon = "assets/AppIcon.icns"  # generate from assets/images/icon.png (§3.3); use .icon bundle for Icon Composer
# resources = ["assets:assets"]
# schemes = ["marblejar"]
```

- **Why target-split `rune` deps:** WEB.md §"All browsers: spawn_local and AppHandle::update" (`WEB.md:849-928`) says browsers without WebAssembly JSPI/exnref fail during `init()` when rune's default `jspi` is compiled in; "Disable default features on `rune` for `wasm32` and keep them on non-wasm targets", listing `a11y-tree, cpu-boot, embedded-fonts, partial-damage, retained-paint, text-edit, web-browser` (`WEB.md:884-916`; `web-browser` implies `text-full`, `icons`, `uber-shaders`, `rune-image/web-browser`, `rune-text/web-browser`; `text-edit` implies `full-runtime`, `text-selection`; add `css-grid`, `virtual-list`, `layer-effects`, `json`, `svg`, `png`, `animated`, `web-video` as needed). Workspaces need `resolver = "2"` or `"3"` so target-inactive features don't unify into wasm (`WEB.md:902-916`); a standalone edition-2024 package uses resolver 3 by default. If the app adds a `[workspace]`, set `resolver = "3"`. Features are additive: any workspace/companion crate enabling `rune` default features or `jspi` turns it back on for wasm (`WEB.md:906-913`). Verify with `cargo tree -e features -i rune-core --target wasm32-unknown-unknown`.
- **Verified locally:** a dummy package with `crate-type = ["cdylib", "staticlib", "rlib"]` and exactly this target-split dependency shape + `[features] hot = ["rune/hot"]` built cleanly for host and `wasm32-unknown-unknown` (produced `.wasm`, `lib*.rlib`, `lib*.a`) under Rust 1.99.1. This exact Rune rev was not compiled.
- **Web build flags alternate path:** `scripts/web-build.sh` forwards `--features LIST` / `--no-default-features` to cargo (`WEB.md:15-20`, `WEB.md:283-288`), so an app can instead expose its own Cargo feature for web builds; the target-split above is the canonical approach shown in WEB.md.
- **Dev-only feature note:** `rune new` puts `hot = ["rune/hot"]`; `rune dev` runs live function-body hot patching on macOS/Linux when Dioxus CLI `dx` 0.7.10 is installed and `[features] hot` exists, otherwise automatically falls back to watch-and-restart `cargo run` (forced on Windows where stock `dx` 0.7.10 has patching bugs) (`crates/rune-cli/README.md:20-22`). Rune's default features do not include `hot`; it is only pulled in when the app's `hot` feature is enabled.
- **Android metadata (`[package.metadata.rune.android]` or `rune.toml [android]`):** build options such as `features`, `no_default_features`, `release`, `strip`, `keep_debug_symbols`, `compress_native_libs`, `minify`, `compact`, `proguard_rules`, `abis`, `manifest`, `res`, `sources`, `rune_kotlin_dir`, `min_sdk`, `compile_sdk`, `out_dir`, `lib_name`, `activity` (`crates/rune-cli/src/android/config/mod.rs:98-128`, `ANDROID.md:121-150`). Precedence: defaults < Cargo.toml metadata < `rune.toml` < env < CLI (`crates/rune-cli/src/android/config/mod.rs:1-2`, `crates/rune-cli/src/bundle/config.rs:1-4`). Activating metadata is optional; example from ANDROID.md:143-150:

  ```toml
  [android]
  res = "android/res"          # compiled via aapt2 compile --dir
  # compact = true
  # proguard_rules = ["android/proguard-rules.pro"]
  ```
- **Bundle metadata (`[package.metadata.rune.bundle]` or `rune.toml [bundle]`):** `name`, `id`, `version`, `build_version`, `icon`, `resources` (`"src[:dst]"` specs), `schemes`, `file_types`, `category`, `copyright`, `min_macos`, `entitlements`, `usage`, `mic`, `camera`, `formats`, `sign`, `notarize`, `publisher`, `shortcut_basename`; secret-looking keys are rejected in TOML (`crates/rune-cli/src/bundle/config.rs:89-121`, `config.rs:614-716`; precedence `crates/rune-cli/README.md:55`).
- **Dev config keys:** `rune.toml [dev]` / `[package.metadata.rune.dev]`: `patch`, `features`, `bin`, `package`, `port`, `mode`, `interactive`; generated defaults `patch = ["src/view.rs", "src/ui/**/*.rs"]`, `bin = "<pkg>"` (`crates/rune-cli/src/config.rs:19-29`, `crates/rune-cli/src/args/help.rs:195-196`, `new.rs:360-364`).
- **`.rune-pin.json` and `Cargo.lock`:** `rune pins sync` aligns every workspace member's Rune git dep/patch/rev, writes `.rune-pin.json`, and refreshes `Cargo.lock`; `rune check` verifies git URL, rev, required patches, and Cargo.lock alignment (plus optional `--wasm-bindgen-cli <version>`) and then runs `cargo check`; with `.rune-pin.json` present, `rune check --pins-only` works offline without network or CLI revision coupling (`crates/rune-cli/README.md:23-24`). Pin file shape (`crates/rune-cli/src/pins.rs:28-80`):

  ```json
  {
    "repo": "https://github.com/anomalyco/rune",
    "rev": "f85b8761abf261c819c10afff7b62bea31266841",
    "required_patches": []
  }
  ```

  Commit both `.rune-pin.json` and `Cargo.lock` (`crates/rune-cli/src/pins.rs:251-...` checks lock consistency; `rune new` generates the lock unless `--no-lockfile`). Because `Cargo.lock` locks `wasm-bindgen` **0.2.129** at this rev (`Cargo.lock:2915-2917`), install the matching CLI: `cargo install wasm-bindgen-cli --version 0.2.129 --locked` (`WEB.md:12-20`).

---

## 2. Crate layout and entrypoints per target

### 2.1 Proposed root layout (single package)

```text
Cargo.toml
Cargo.lock
.rune-pin.json
rune.toml
rust-toolchain.toml            # 1.99.1 (+ target list), matching upstream
src/main.rs                    # desktop binary + iOS standalone binary; calls app::start()
src/lib.rs                     # rlib/cdylib/staticlib; Android, web, iOS-embed entrypoints
src/app.rs                     # State + app()/start() with AppSpec (shared)
src/view.rs                    # pure shared view(s), live-patchable under rune dev
src/...                        # domain/storage/theme modules
AndroidManifest.xml            # com.marblejar.app, label, icon, providers
android/res/...                # launcher mipmaps/adaptive icon, other Android resources
web/index.html                 # custom page shell (title/manifest/icons)
scripts/web-build.sh (+ wasm-size-report.mjs/.py, optional web-chunk-loader.mjs)
scripts/ios-app                # adapted from Rune, root-relative defaults
scripts/ios-lib + ios/RuneView/# only if SwiftUI/UIKit embedding is needed
assets/fonts/                  # SpaceMono-Regular + brand TTFs copied from node_modules
assets/images/                 # existing icons/splash
public/                        # manifest.json + icons for Pages/PWA
```

Why one package: all six targets are Rust targets for the same crate; platform differences live in `Cargo.toml` target tables, `#[cfg]` entrypoint shims and `view` padding (`Cx::safe_area()` / `Cx::keyboard_inset()`). Upstream examples split by target only because they are many separate demo packages, not because an app needs multiple crates.

### 2.2 Shared state and view

- Rune's model is one owned state `S` and one pure `fn view(&S, &mut Cx<S>) -> El`; handlers mutate `&mut S` directly; retained identity lives on `.key(..)` (`REACT.md:7-12`, `crates/rune/README.md:86-107`).
- Keep `State` + `pub fn app() -> App<State>` / `pub fn start()` in `src/app.rs`, and `pub fn view(s: &State, cx: &mut Cx<State>) -> El` in `src/view.rs` (generated by `rune new --android`, `new.rs:473-604`). Every entrypoint delegates to this one `start()`/`app()`.
- Mobile/web layout must read `cx.safe_area()` (`[top,right,bottom,left]`) and pad bottom by `bottom.max(cx.keyboard_inset())` (`ANDROID.md:37-50`, `ANDROID.md:153-175`, `examples/android-hello/src/lib.rs:24-75`, `examples/ios-hello/src/lib.rs:31-36`). `rune new --android`'s `view.rs` already demonstrates this (`new.rs:549-604`).
- Desktop can be adaptive/resizable; window `size` is initial size on desktop and ignored/irrelevant on full-screen mobile/web (see §3.1). Headless tests use `Runtime::new(state, view, (w, h), Env {..})` (`new.rs:386-417`), and CLI flags `--snap` / `--tree` / `--script` work in debug builds (`crates/rune/README.md:425-450`).

### 2.3 Desktop (macOS, Windows, Linux)

- Entry: `src/main.rs` calls `rune::run(AppSpec::new("Marble Jar", (w, h), State::default, view))` or `app::start()` (`examples/hello/src/main.rs:33-38`; generated scaffold `new.rs:366-384`).
- Run: `rune dev` (hot patch if `dx` 0.7.10 available, else watch-restart) or `cargo run`; verify with `cargo test` and `cargo run -- --snap preview.png --scene on` (`new.rs` README template `new.rs:622-630`).
- Package: `rune bundle` outputs macOS `.app`/`.app.zip`/`.dmg`, Windows portable dir/`.zip`/`.msix` (`win-setup` also available), Linux FHS dir/`.tar.gz`/`.deb`/`.AppImage`; default formats per host are `[App, AppZip]` macOS, `[WinDir, WinZip]` Windows, `[LinuxDir, TarGz, Deb]` Linux (`crates/rune-cli/README.md:29`, `crates/rune-cli/src/bundle/mod.rs:229-235`, help `crates/rune-cli/src/bundle/cli.rs:1-70`). Defaults read from `[package.metadata.rune.bundle]`/`rune.toml [bundle]`; CLI flags `--name`, `--id`, `--version`, `--build-version`, `--icon`, `--resource`, `--format` (repeatable).
- Desktop prerequisites: Linux runtime needs `libxkbcommon.so.0` and `libwayland-client.so.0` at runtime (dlopen); Windows MSVC works with default rustup toolchain, Windows GNU needs MinGW binutils (`dlltool`) on PATH (`crates/rune/README.md:63-82`, `README.md:64-70`).

### 2.4 Android

- Crate must have `cdylib` in `[lib] crate-type` and export the entry with `rune::android_main!(start);` (`ANDROID.md:153-175`; scaffold `new.rs:539-547`; `examples/android-hello/src/lib.rs:77-81`).
- `AndroidManifest.xml` (root, default path `<crate>/AndroidManifest.xml`): declare `dev.rune.RuneActivity` with `android:theme="@android:style/Theme.DeviceDefault.NoActionBar"`, `android:windowSoftInputMode="adjustNothing"`, the config-changes list, `<meta-data android:name="dev.rune.lib_name" android:value="marble_jar" />`, launcher intent-filter, and the clipboard/share providers (`ANDROID.md:153-175`, scaffold template `new.rs:95-148`, `examples/android-hello/AndroidManifest.xml`). For our identity edit `package="com.marblejar.app"`, `android:label="Marble Jar"`, provider authorities `com.marblejar.app.rune.clipboard` / `com.marblejar.app.rune.share`, `versionCode`/`versionName`, and add `android:icon="@mipmap/ic_launcher"` (scaffold does not include an icon; `new.rs:102-145`).
- Launcher icons/resources: put Android `res/` under e.g. `android/res/` and point `rune android build --res android/res` or `[android] res = "android/res"` (`crates/rune-cli/src/android/cli.rs:32-38`, `ANDROID.md:141-150`, `ANDROID.md:236`). Adapt existing `assets/images/android-icon-background.png` (512), `android-icon-foreground.png` (512), `android-icon-monochrome.png` (432) into `mipmap-anydpi-v26/ic_launcher.xml` + density buckets.
- Build/run: `rune android build --abi arm64-v8a,armeabi-v7a` (multiple ABIs pack one universal APK by default; `x86_64` for emulator), `rune android run` (supports `--inspect-socket`, `--serial`); prerequisites: Rust targets `aarch64-linux-android`, `armv7-linux-androideabi`, `x86_64-linux-android`; Android SDK (`ANDROID_HOME`) with platform + build-tools (`aapt2`, `d8`, `zipalign`, `apksigner`), NDK (`ANDROID_NDK_LATEST_HOME` or `$ANDROID_HOME/ndk/*`), `kotlinc` and `keytool` on PATH (`ANDROID.md:53-78`, `crates/rune-cli/src/android/cli.rs:1-70`). Release signing via `--keystore/--store-pass/--key-alias/--key-pass` or `RUNE_ANDROID_*` env (`crates/rune-cli/src/android/config/mod.rs:21-35`, `cli.rs:45-50`). Default packaging strips debug sections from a staged `.so` copy and 16 KiB-aligns uncompressed native libs; `--compact` opts into compressed libs + R8 minify (`ANDROID.md:96-150`).

### 2.5 iOS

- **No `rune new --ios` and no `rune ios` CLI subcommand** exist (CLI command list: `crates/rune-cli/README.md:17-30`; `rune-cli` sources have no iOS build command). Upstream ships `examples/ios-hello` as the reference template (`examples/ios-hello/{Cargo.toml,src/lib.rs,src/main.rs,README.md}`) and repo scripts (`scripts/ios-app`, `scripts/ios-lib`, `ios/RuneView` Swift package).
- **Standalone iOS app (simulator/device, no Xcode project):**
  - Crate: binary `src/main.rs` calling `app::start()` suffices for the standalone path. For optional embed also expose a C factory: `#[cfg(target_os = "ios")] #[unsafe(no_mangle)] pub extern "C" fn ios_hello_create_view() -> *mut std::ffi::c_void { rune::ios::view_app(app()) }` and `[lib] crate-type = ["staticlib", "rlib"]` (`examples/ios-hello/src/lib.rs:111-127`, `examples/ios-hello/Cargo.toml:7-8`).
  - Build: `scripts/ios-app [options]` builds the package's binary for iOS (`--target sim` → `aarch64-apple-ios-sim`, `sim-x86_64` → `x86_64-apple-ios-sim`, `device` → `aarch64-apple-ios`), generates `Info.plist` (including `CADisableMinimumFrameDurationOnPhone`, `UISceneConfigurations` referencing `RuneIosSceneDelegate`, supported orientations, `MinimumOSVersion` default 15.0) and `PrivacyInfo.xcprivacy`, copies the executable/PkgInfo, optionally scales a `--icon` PNG via `sips` or compiles `.xcassets` via `xcrun actool`, ad-hoc signs on simulator, packages `.ipa` with `--ipa`, and installs/launches on the booted simulator with `--install` via `xcrun simctl` (`IOS.md:52-87`, `IOS.md:42-50`, script `scripts/ios-app:1-34`, `scripts/ios-app:527-620`, `scripts/ios-app:629-795`). Example:

    ```sh
    rustup target add aarch64-apple-ios aarch64-apple-ios-sim
    scripts/ios-app --package marble-jar --target sim --install \
      --name "Marble Jar" --bundle-id com.marblejar.app \
      --icon assets/images/icon.png --version 1.4.0 --build-number 7
    ```

    Defaults: `--name` = bin, `--display-name` = name, `--bundle-id` = `dev.rune.<pkg>` (so pass `com.marblejar.app`), deploy target 15.0; override `--info-plist` to lock portrait if desired (script's generated plist supports portrait + both landscapes + iPad). Build output goes to `target/ios/<pkg>/<target>/<profile>/<Name>.app` (`scripts/ios-app:544-556`).
  - Caution: `scripts/ios-app` defaults `MANIFEST_PATH` to `<ROOT>/Cargo.toml` where `ROOT` is its own repo root (`scripts/ios-app:38-42`). Vendored into this repo at `scripts/ios-app` it will pick our root manifest; pass `--package marble-jar`. It is **not** installed by `cargo install rune-cli` — vendor/adapt it (795 lines shell; needs python3/plutil/xcrun).
- **SwiftUI/UIKit embedding (optional):** `rune::ios::view` / `view_app` return an owned `+1` `RuneView *` backed by `CAMetalLayer`/`LayerHost` (`IOS.md:30-36`, `IOS.md:109-177`). `scripts/ios-lib` compiles a `staticlib` crate for device/simulator slices and packages an XCFramework; the `ios/RuneView` Swift package wraps `CRuneView` and supplies `RuneHostView` (`UIViewControllerRepresentable`) / `RuneViewController` (`IOS.md:89-107`, `IOS.md:109-171`; `ios/RuneView/Package.swift`, `ios/RuneView/Sources/RuneView/*.swift`). `scripts/ios-lib` requires a lib target with `staticlib` crate-type (`scripts/ios-lib:148-159`). Only needed if we choose an Xcode/SwiftUI wrapper instead of standalone `ios-app`; the standalone path is the lower-friction six-target story.
- Local gap: Xcode 27.3 is installed, but Rust iOS targets are not installed in the default 1.95.0 toolchain, and no iOS app bundle has been built/run yet.

### 2.6 Web

- Entry: `[lib] crate-type = ["cdylib", "rlib"]` (adding `staticlib` is harmless, verified) and a wasm-only start export (`WEB.md:266-291`):

  ```rust
  // src/lib.rs
  pub use app::State;

  #[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen(start))]
  pub fn start() { app::start(); }

  rune::android_main!(start); // Android entry; same start fn
  ```

  (Or a separate wrapper calling `app::start()`; `examples/web-hello/src/lib.rs:98`, `examples/web-showcase/src/lib.rs:150-151`; `examples/web-hello/Cargo.toml:7-15` shows target-scoped `wasm-bindgen` dependency.) The scaffold's `lib.rs` already has `pub use app::{State, start};` + `rune::android_main!(app::start);` (`new.rs:539-547`) — replace with the wrapper above so one function serves Android and `wasm-bindgen(start)`.
- Build: `scripts/web-build.sh marble-jar --out dist` (release) or `--dev --watch` for fast rebuilds; flags `--size` (smaller release preset), `--opt`, `--split`, `--no-html`, `--no-default-features`, `--features LIST` (`WEB.md:12-65`). Requirements: `wasm32-unknown-unknown` target, Python ≥ 3.11, `wasm-bindgen-cli` matching lock (`0.2.129`), optional `wasm-opt`/esbuild for size optimizations (`WEB.md:12-20`, `WEB.md:26-47`). Serve the whole output folder over HTTP(S) (localhost fine); `.wasm` must be `application/wasm`; **no COOP/COEP or SharedArrayBuffer needed** (`WEB.md:22-24`).
- Output: `index.html`, `app.js`, `app_bg.wasm`, `snippets/`, optional split/files and embedded font faces beside `app.js` (`WEB.md:22-32`, `scripts/web-build.sh:3260-3330`). `web-build.sh` uses its own `script_dir` for helpers (`wasm-size-report.mjs/.py` for size reports, `web-chunk-loader.mjs` if `--split`, `web-loader.mjs` only for deprecated `--dual-gpu`; `scripts/web-build.sh:4`, `:776-787`, `:3299-3313`) — if vendored, copy those helper files too (minimally `web-build.sh` + `wasm-size-report.{mjs,py}`; `--split` needs `web-chunk-loader.mjs`). Running it directly from a pinned Rune checkout also works.
- **Subpath `/marble-jar/`:** generated HTML and loader URLs are relative (`./app.js?v=...`, `./app_bg.wasm?v=...`; `scripts/web-build.sh:374-386`, split path `:352-366`), and wasm-bindgen snippets import relative to `app.js`. No absolute base path is baked in, so GitHub Pages serving the `dist/` artifact at `/marble-jar/` works without configuration. If we later add custom HTML, reference assets relatively (`./manifest.json`, `./icons/...`) or with `/marble-jar/...` as the existing `public/manifest.json` does.
- **Custom page and assets:** `web-build.sh` writes `index.html` only if absent or if it still contains `<!-- generated by rune web-build.sh: delete this line to keep your own edits -->`; a custom `index.html` without that marker is kept (`scripts/web-build.sh:278`, `:3319-3329`; `WEB.md:258-264`). Generated page has `<title>Rune</title>` and no manifest/favicon/theme-color meta (`scripts/web-build.sh:384-412`), so a custom `web/index.html` is required for "Marble Jar" title, PWA manifest, theme-color, apple-touch-icon and preloads. The build preserves custom files in the out dir and prunes only build-managed artifacts (`WEB.md:77-88`), but does **not** copy arbitrary app assets/fonts/images or create a service worker/PWA manifest — copy `public/manifest.json`, `public/icons/`, `assets/` and any `fonts/` into `dist/` in the build step (PWA shell is a later ticket). The page's `<html lang="en">` etc. from old `app/+html.tsx` can inform the custom template.

---

## 3. App identity, chrome, fonts and images

### 3.1 `AppSpec` title, size, min size, window chrome

`AppSpec<S>` fields (`crates/rune-host/src/app/spec.rs:9-62`; re-exported as `rune::AppSpec`):

| Field                          | Meaning                                                                                                                                                                              |
| ------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `title: Cow<'static, str>`     | Window title; sets `document.title` on web in whole-page/full-viewport mode (`crates/rune-host/src/app/web.rs:245-250`).                                                             |
| `size: (f32, f32)`             | Initial window size in points on desktop; headless scene size; mobile/web fill screen/viewport.                                                                                      |
| `min_size: Option<(f32, f32)>` | Smallest desktop window the user can resize to; `None` falls back to `DEFAULT_MIN_SIZE = (420.0, 400.0)` (`spec.rs:12-13`, `crates/rune-host/src/window/spec/options.rs:8,243,252`). |
| `init`, `view`                 | Stateless initial-state constructor and pure view fn.                                                                                                                                |
| `scenes`                       | Named states for headless snapshots/tests (`&[("on",                                                                                                                                 | s   | ...)]`). |
| `fonts`, `families`            | Custom font byte slices and sans/mono family names; empty keeps bundled Inter (`spec.rs:25-31`).                                                                                     |
| `setup`, `poll`, `on_key`      | Startup waker hook, per-frame poll (return `true` only on visible change), unhandled key hook (`spec.rs:33-55`).                                                                     |

- Desktop window is resizable by default (`WindowOptions`/`WindowSpec::resizable: true`, `crates/rune-host/src/window/spec/options.rs:106-122`). Set an initial desktop size and explicit `min_size` for the adaptive layout (numbers illustrative pending the shell prototype ticket):

  ```rust
  AppSpec::<State> {
      min_size: Some((720.0, 520.0)),
      ..AppSpec::new("Marble Jar", (1080.0, 760.0), State::default, view::view)
  }
  ```
- On iOS/Android/web the window fills the screen/browser viewport; use `cx.safe_area()` and `cx.keyboard_inset()` in `view` rather than `AppSpec::min_size` (`IOS.md:179-183`, `ANDROID.md:153-175`).
- Runtime chrome helpers: `rune::set_app_id("com.marblejar.app")` sets the default desktop app id reported to Wayland `app_id` / X11 `WM_CLASS` so compositors match the `.desktop` entry/icon/window rules (call before `run`; `crates/rune-host/src/app/app_args.rs:91-112`). `rune::set_app_icon(bytes)` / `set_app_icon_choice(AppIcon::{Bundle,Image,Pair})` sets the Dock icon on macOS, window/taskbar icon on Windows/Linux at runtime (`crates/rune-host/src/platform/app_icon.rs:55-72`; exported from `rune`, `crates/rune/src/lib.rs:690`). For a desktop app built as a bundle, the bundled icon still matters (see below).

### 3.2 App / bundle / package ids

- **Shipped identity (repo + map):** name `"Marble Jar"`, slug/scheme `marble-jar`, app id `com.marblejar.app`, web path `/marble-jar/`.
- **Desktop `rune bundle`:** set `--id com.marblejar.app` / `[bundle] id = "com.marblejar.app"` and `--name "Marble Jar"`; defaults are `dev.rune.<package>` (`crates/rune-cli/src/bundle/config.rs:597-604`) and `name = package`, so both must be set explicitly. Same `app_id` drives macOS `CFBundleIdentifier`, Linux `.desktop` filename/`StartupWMClass`/icon name, MSIX identity, etc. (`crates/rune-cli/src/bundle/macos.rs:96-108`, `crates/rune-cli/src/bundle/linux.rs:98-150`). Version defaults to Cargo package version (`crates/rune-cli/src/bundle/config.rs:255-270`); set `Cargo.toml` version and bump it for releases.
- **Android:** identity lives only in `AndroidManifest.xml` (`package="com.marblejar.app"`; CLI validates package attribute `crates/rune-cli/src/android/manifest.rs:38-55,313-342`), plus `android:label="Marble Jar"`, `versionCode`, `versionName` (scaffold has `com.marblejar.app` only after editing; default is `dev.rune.marble_jar`, `new.rs:82-148`). `dev.rune.lib_name` must equal the crate's lib stem (`marble_jar`).
- **iOS:** `scripts/ios-app --bundle-id com.marblejar.app` writes `CFBundleIdentifier`; `--name`/`--display-name` set `CFBundleName`/`CFBundleDisplayName`; version/build via `--version`/`--build-number`; default bundle id is `dev.rune.<pkg>` (`scripts/ios-app:520-543`, `:629-700`). No Cargo metadata keys are read by these scripts (`grep` over `scripts/ios-app`, `scripts/ios-lib`, `crates/rune-cli` confirms no iOS metadata table exists); identity lives in our build script/CI invocation.
- **Web:** title/manifest/short name live in the custom `web/index.html` and `public/manifest.json` (existing manifest already has `start_url`/`scope: "/marble-jar/"`, `theme_color: "#1E1B16"`, `background_color: "#FAF8F3"`, icons at `/marble-jar/icons/...`; `public/manifest.json:1-30`). Note old `app/+html.tsx` theme-color is `#211410` (Lamplight ground) while `public/manifest.json` says `#1E1B16`; pick one per `DESIGN.md` in the web ticket.

### 3.3 Icons

- Existing tracked assets: `assets/images/icon.png` (1024×1024 RGB), `assets/images/android-icon-{background,foreground}.png` (512), `android-icon-monochrome.png` (432), `favicon.png` (48), `splash-icon.png` (1024); `public/icons/{icon-192,icon-512,apple-touch-icon}.png`. Reuse these rather than redrawing (map: keep existing icons).
- **Desktop bundle icon:** `rune bundle --icon <path>` accepts `.icon` (Apple Icon Composer bundle, macOS only, compiled with `xcrun actool`), `.icns`, `.ico`, `.png`, or `.svg` (`crates/rune-cli/src/bundle/cli.rs:31`; `.icon` handling `crates/rune-cli/src/bundle/macos.rs:45-63,224-245,385-425`). For non-`.icon` values it simply copies the file into the bundle resources and writes its filename as `CFBundleIconFile` on macOS (`macos.rs:108-117,473-479`), stages it into Linux hicolor paths (`linux.rs:379-390,419-421`), or copies it to `Assets/` for Windows portable dir and uses it as MSIX `<Logo>` (`windows/mod.rs:95-99`, `windows/msix.rs:149,265-285`). **Caveat:** macOS expects a real `.icns` (or `.icon` bundle) for the Finder/Dock bundle icon — convert `assets/images/icon.png` to `assets/AppIcon.icns` with `iconutil` (or supply `.icon`); a raw `.png` named in `CFBundleIconFile` is not guaranteed to display. Windows executable resource embedding/installer icon did not turn up in `bundle/windows` (only `Assets` copy + MSIX logo); cover that in the release-workflow ticket. Run `rune::set_app_icon(include_bytes!("../assets/images/icon.png"))` before `run` for runtime Dock/window/taskbar icon on desktop.
- **Android:** no icon in scaffold manifest; add `android:icon="@mipmap/ic_launcher"` (and optionally `roundIcon`) in our manifest, create `android/res/mipmap-anydpi-v26/ic_launcher.xml` adaptive icon + density PNGs from the existing background/foreground/monochrome assets, and pass `--res android/res` or `[android] res = "android/res"` (`rune-cli/src/android/cli.rs:32-38`, `ANDROID.md:121-150`).
- **iOS:** `scripts/ios-app --icon assets/images/icon.png` downsizes via `sips` into `AppIcon60x60@2x/3x`, `AppIcon76x76@2x`, `AppIcon83.5x83.5@2x` PNGs and adds `CFBundleIcons` to Info.plist; or pass a `.xcassets` dir compiled with `xcrun actool` (`scripts/ios-app:560-603`).
- **Web:** custom `index.html` links favicon/apple-touch-icon/manifest from copied `public/` assets (old `app/+html.tsx` used `/marble-jar/...` paths and manifest link); `web-build.sh` itself emits none.

### 3.4 Fonts and images: where they live and how each target loads them

- **Fonts to preserve now (before deleting `node_modules`):** `constants/lamplight.ts:26-32` defines the brand families:
  - Display: BricolageGrotesque_700Bold → `node_modules/@expo-google-fonts/bricolage-grotesque/700Bold/BricolageGrotesque_700Bold.ttf`
  - Body: Karla_400Regular, Karla_600SemiBold, Karla_700Bold → `node_modules/@expo-google-fonts/karla/{400Regular,600SemiBold,700Bold}/...ttf`
  - Hand: Caveat_600SemiBold → `node_modules/@expo-google-fonts/caveat/600SemiBold/Caveat_600SemiBold.ttf`
  - Mono: already tracked `assets/fonts/SpaceMono-Regular.ttf`.
    Copy these into `assets/fonts/` (commit them) before removing `node_modules`.
- **Native/all targets (simplest):** `AppSpec::fonts: &'static [&'static [u8]]` accepts static bytes (via `include_bytes!`) replacing the built-in Inter fallback; `AppSpec::families = ("Karla", "Space Mono")` declares sans/mono family names (`crates/rune-host/src/app/spec.rs:25-31`; example embedding `examples/showreel/src/main.rs:68-72`; `examples/kit-gallery/src/lib.rs:414`). `include_bytes!` also works in wasm builds, so one code path covers all six targets; to avoid bundling Rune's default Inter/IBM Plex Mono on web, omit `embedded-fonts` from the wasm feature list (`WEB.md:640-656,671-693`).
- **Web URL-loading alternative:** `App::font_url("fonts/brand.ttf")` fetches a TTF/OTF/WOFF2 file relative to the page during GPU setup before frame 1 on web, and reads the same path from disk on native (`crates/rune-host/src/app/web.rs:355-365`; `WEB.md:640-656`). `font_url_later` fetches after first frame, `font_url_on_demand`/`font_url_for` fetch lazily by family/Unicode range (`web.rs:368-432`; `WEB.md:693-716`). Custom fonts are **not** copied by `web-build.sh`; place them in `dist/fonts/` yourself (plus optional `<link rel="preload" as="font" ...>` in the custom page; `WEB.md:666-692`). On native this path is relative to process cwd unless absolute / `file:` URL — same caveat as images.
- **Images:** `ImageCache::file(path, size_pt, scale)` is the one cross-target call: on native it reads/decodes a disk file; on web it fetches the path as a URL relative to the page (`crates/rune-image/src/cache/load.rs:425-462`; `WEB.md:589-606`). So `cache.file("assets/logo.webp", 48.0, env.scale)` works in both only if `assets/logo.webp` exists both on disk and in `dist/assets/`. For tiny icons/decoration prefer compile-time bytes (`ImageCache::load(include_bytes!(...))` / `.rgba`, or vector `Shape`/SVG) so bundles need no filesystem resolution; for larger images loaded dynamically, note **native path resolution is the process cwd**, not the bundle resources dir — Rune has no resource-dir lookup API found in this rev. Compute a path from `std::env::current_exe()` on desktop or stage assets via `rune bundle --resource src:dst` (`[bundle] resources = ["assets:assets"]`, parsed as `src[:dst]` in `crates/rune-cli/src/bundle/config.rs:529-554`): macOS lands in `<Name>.app/Contents/Resources/<dst>` (`crates/rune-cli/src/bundle/macos.rs:452-482`), Windows portable dir `<dst>` beside the exe (`crates/rune-cli/src/bundle/windows/mod.rs:95-102`), Linux deb/FHS under `usr/share/<package>/<dst>` and AppImage copies the Linux dir (`crates/rune-cli/src/bundle/linux.rs:392-425,465-500`). On web, assets must be copied into `dist/`.

---

## 4. Repo cleanup: what to keep and remove at the root

Tracked files today (`git ls-files`, excluding `node_modules`): Expo app `app/`, `components/lamplight.tsx`, `constants/{braving,lamplight}.ts`, `lib/{store.ts,store-shared.ts,impl.native.ts,impl.web.ts,impl.ts}`, `.maestro/add-marble.yml`, Expo/Metro/TS/Biome config and lockfiles, `.github/workflows/{ci,android,pages}.yml`, `docs/android-release.md`, design/product docs, assets/public, and tooling dirs (`.opencode/`, `.impeccable/`, `.scratch/` local-only).

**Keep and reuse**

- `PRODUCT.md`, `DESIGN.md`, `LICENSE` — product/design sources of truth (and licence).
- `assets/images/*` — existing app/Android/adaptive/favicon/splash icons (§3.3).
- `assets/fonts/SpaceMono-Regular.ttf` — existing mono font; add copied Bricolage/Karla/Caveat TTFs (§3.4).
- `public/manifest.json`, `public/icons/*` — reuse as web PWA shell assets (paths already `/marble-jar/`; adjust theme-color per design).
- `commitlint.config.mjs` (if keeping conventional commits), `.opencode/` tooling (prune Expo-specific `skills/expo-*` later if desired), `.impeccable/` design record (not a build input; can prune old critique references to removed TSX later).
- `docs/` — add `docs/research/` notes; `AGENTS.md` and `docs/android-release.md` are rewritten in the docs/release ticket, not deleted blindly here without replacement.
- `.git/info/exclude` entry for `.scratch/` stays local (already excluded).

**Remove (Expo/React Native stack)**

- Source: `app/`, `components/`, `constants/`, `lib/`, `.maestro/`.
- Dependencies/build/metadata: `node_modules/`, `.expo/`, `dist/` (stale Expo export; gitignored), `package.json`, `package-lock.json`, `app.json`, `tsconfig.json`, `biome.json`, `eslint.config.js`, `metro.config.js`, `expo-env.d.ts`, `lefthook.yml`, `commitlint.config.mjs` only if dropping commitlint.
- Workflows: `.github/workflows/ci.yml`, `.github/workflows/android.yml`, `.github/workflows/pages.yml` — replaced by Rune CI (lint/check/test, web export, Android APK, desktop bundles, iOS simulator build) in the CI/release ticket.
- `docs/android-release.md` — Expo/EAS/CNG release source of truth; replace with Rune release docs in the release ticket.
- `.gitignore` — rewrite: drop Expo/Metro blocks, keep macOS/secrets/keystore ignores, add `/target`, `/dist`, web build artifacts as needed; note `rune new --force` would overwrite it with just `/target`, so restore/merge intentionally.
- `.opencode/skills/expo-*` — obsolete for the Rune codebase; remove when rewriting `AGENTS.md`.

**Add at root:** `Cargo.toml`, `Cargo.lock`, `rune.toml`, `.rune-pin.json`, `rust-toolchain.toml`, `src/`, `AndroidManifest.xml`, `android/res/`, `web/`, `scripts/`, optional `ios/` only if embedding.

---

## 5. Unknowns / gaps to verify or decide in later tickets

1. **Rev choice & RW/network:** checkout was `f85b8761…`; upstream `dev` moved to `f6bb209…` at 2026-12-21T16:58Z during research. Re-check head and run `rune pins sync`; do not use the stale map charting rev `6b4adab…`. Nothing from this Rune rev has been compiled in a real app yet.
2. **Toolchain/tooling not installed locally:** no `rune` CLI, no `dx`, no `wasm-bindgen-cli` 0.2.129, `ANDROID_HOME`/NDK unset, Rust default 1.95.0 has only host + windows-gnu targets (missing `wasm32-unknown-unknown`, iOS and Android targets). Upstream checkout pins Rust 1.99.1 (`rust-toolchain.toml`); decide whether to add our own `rust-toolchain.toml` at 1.99.1 and install per-platform targets in CI/local setup. Python 3.15.3 and Xcode 27.3 are present.
3. **iOS automation is shell-script-based, not CLI-integrated:** vendor `scripts/ios-app` (and `ios-lib`/`ios/RuneView` only if embedding) and wire CI; no Cargo/bundle metadata exists for iOS identity. Verify simulator build/run on this machine after installing iOS targets. The generated plist allows landscape too; pass custom `--info-plist` if portrait lock is desired.
4. **Web build script/assets:** `web-build.sh` (3423 lines) and its helpers are not shipped by `cargo install rune-cli`; vendor them or call from a pinned Rune checkout. It does not copy our `assets/`/fonts into `dist`, generate manifest/favicon/service worker, or set a custom page title — the web/PWA ticket owns the custom `web/index.html` + copy step and Pages workflow. Generated relative URLs are subpath-safe.
5. **Desktop bundle icons/resources:** `rune bundle` copies non-`.icon` icons as-is; generate a proper `.icns` for macOS (or use an `.icon` bundle) and verify Windows exe icon/installer branding (only `Assets/` copy + MSIX logo were found in bundle code). Resource staging paths differ per OS and Rune has no resource-dir API; decide embed-vs-resource per asset (fonts/images) or add exe-relative path resolution.
6. **AppSpec chrome:** no max-size field in `AppSpec`; only `size` and `min_size` (default 420×400). Exact desktop dimensions/min size and adaptive layout belong to the shell prototype ticket. Runtime `set_app_icon`/`set_app_id` should be called before `run`.
7. **Crate-type/final manifest verification:** dummy `cdylib+staticlib+rlib` + target-split deps build verified on 1.99.1, but a real Rune `cargo check` for host/wasm/Android/iOS should be the first build task after scaffolding; watch `cargo tree -e features -i rune-core --target wasm32-unknown-unknown` for accidental `jspi` re-enable.
8. **Fonts weight/family mapping:** `AppSpec::fonts`/`families` carry bytes + family names; mapping Bricolage/Karla/Caveat weights into Rune's text/theme system is the theme/design-system ticket's job. Ensure the TTFs are copied out of `node_modules` before deleting it.
