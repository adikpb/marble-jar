# Rune verification, packaging, CI and Pages deployment

Research for the Marble Jar → Rune port (ticket 05). Rune is pre-release; every Rune fact below was
read from the upstream checkout at commit `f85b8761abf261c819c10afff7b62bea31266841` (shallow
clone, 2026-12-22). **The map's charted head (`6b4adab…`) is stale — re-pin and re-check when the
skeleton lands.** Paths below are relative to the Rune repo root
(<https://github.com/anomalyco/rune>) unless marked `marble-jar`.

What exists vs. what does not, at a glance:

- Exists: `rune` CLI (`check`, `pins`, `bundle`, `android build/run`, `inspect`, `split`), headless
  CLI flags + `App::headless_runtime`, `scripts/web-build.sh`, `scripts/ios-app` / `scripts/ios-lib`,
  `scripts/check_rune_pins.py`, `scripts/web-smoke.mjs`.
- Does **not** exist: a `rune web`/`rune android`-style web command (web build is the script only),
  PWA manifest/service-worker/icon generation, an iOS CLI subcommand (`ios-app` script only), a
  cross-OS desktop bundle (each OS is built on its own host), an installable device iOS build
  without Apple signing, Play Store/AAB or notarization without paid credentials.
- Rune's own CI builds the iOS Simulator `.app`/`.ipa` on macOS but never boots a Simulator, installs,
  launches, or runs `rune inspect` (`Rune .github/workflows/ios.yml:91-142`).

---

## 1. Verification

### 1.1 Headless CLI

Debug builds of any `rune::run` / `App::run` binary always include the headless flags; release builds
include them only with Rune's `tooling` feature (`crates/rune/README.md:427-433`,
`examples/README.md:5`, `crates/rune/Cargo.toml:149-155`):

```sh
S=target/debug/marble-jar
$S --list-scenes
$S --snap out.png --scene <name> [--at 0.4] [--settle] [--size 620x520] [--scale 2]
$S --tree tree.json [--settle]          # elements, layout/drawn rects, styles, a11y tree
$S --script test.json --frames 24 --every 3 --strip strip.png
$S --trace run.jsonl                    # frame-by-frame motion trace
$S --window KEY --list-windows
```

- Headless runs use the real renderer/layout on a deterministic virtual clock with no display
  server; on Linux no Vulkan driver is needed (`crates/rune/README.md:433-441`, `79-82`).
- `--script FILE.json` replays `[{"t":…,"type":"tap"|"click"|"type"|"key"|…}]`; `"type"` needs a
  focused field first (`tap`/`focus_key`); `cmd` is the portable primary-modifier flag
  (`crates/rune/README.md:452-487`).
- `--keys` / `--pointer` screencast overlays need `keys-overlay` in both debug and release builds
  (`crates/rune/README.md:427-430`).
- `--html out.html` writes a static first frame (for web/no-GPU readability) (`crates/rune/README.md:427-442`,
  `WEB.md:539-573`).

### 1.2 Headless integration tests

`App::headless_runtime` / `App::headless_runtime_with_on_ready` drive clicks, keys, text input,
timers, layout and accessibility in `cargo test` without opening a window; `Runtime` exposes
`accessibility_json()`, `find`, `click`, `key`, `help_regions`, `verify_memos`, etc.
(`crates/rune/README.md:444-447`; `examples/react-port/tests/port.rs:1-62, 100-140`;
`examples/react-port/README.md`). The reference pattern is `examples/react-port`: `cargo test -p
react-port` is the whole test suite, asserting on the a11y JSON tree rather than private view state.
`on_ready` is skipped by default in `headless_runtime`; use `headless_runtime_with_on_ready` or the
CLI's `--realtime` when startup work matters (`crates/rune/README.md:444-447`).

### 1.3 Strict keys and memo verification (debug-only checks)

- Duplicate sibling keys are silently renamed (`key#dupN`) with a warning by default. Panic on
  collisions with `App::strict_keys(true)`, `Runtime::strict_keys(true)`, or `RUNE_STRICT_KEYS=1`
  (alias `RUNE_KEYS_STRICT=1`) (`REACT.md:107`, `crates/rune-runtime/src/runtime/api/motion.rs:82-115`).
- `memo` has no exhaustive-deps lint. Set `RUNE_VERIFY_MEMO=1|warn|panic|strict|N` (or
  `Runtime::verify_memos(MemoVerifyMode::STRICT)`); a memo cache hit re-runs its closure in a probe
  and compares the rebuilt `El` tree, panicking on mismatch in strict mode. Compiled out in release
  builds (`REACT.md:109`, `crates/rune-el/src/memo/verify.rs:1-58`,
  `crates/rune-runtime/src/runtime/api/motion.rs:293-315`).

CI check command: `RUNE_STRICT_KEYS=1 RUNE_VERIFY_MEMO=panic cargo test --workspace` (debug test
profile), plus targeted headless snapshot runs.

### 1.4 Rune pins: `rune check`, `.rune-pin.json`, `scripts/check_rune_pins.py`

Two supported mechanisms validate a downstream workspace's Rune pin without relying on drift:

- `rune check` (`rune-cli/src/args/help.rs:198-210`, `crates/rune-cli/README.md:23-25`): verifies
  every Rune git line uses one URL + `rev`, the `[patch.crates-io]` set matches Rune's expected
  patches, `Cargo.lock` resolves all Rune crates to that one commit/URL, optionally
  `--wasm-bindgen-cli <version>` matches the locked `wasm-bindgen`, then runs `cargo check` (or
  `--pins-only`). With `.rune-pin.json` beside the workspace `Cargo.toml` and no `--rune-manifest`,
  the expected rev and required patches come from that file so **CI checks need no network and do
  not depend on the CLI's own build rev** (`crates/rune-cli/src/pins.rs:398-472`).
- `.rune-pin.json` schema written by `rune pins sync`: `{ "repo": "https://github.com/anomalyco/rune",
  "rev": "<40-hex>", "required_patches": [...] }` (`crates/rune-cli/src/pins.rs:26-95`).
  `rune pins sync [--rev <sha> | --rune-manifest <checkout>]` rewrites all member manifests, patches,
  pin file and lockfile (`crates/rune-cli/src/pins_sync/mod.rs:1-18`).
- `scripts/check_rune_pins.py --rune-manifest rune-Cargo.toml [--wasm-bindgen-cli 0.2.129]` is the
  copy-into-app script form; it needs Python 3.11+, no network (`scripts/check_rune_pins.py:1-17`,
  `crates/rune/README.md:56-62`).
- At the pinned rev, Rune's root `Cargo.toml` has **no `[patch.crates-io]` entries**
  (`Cargo.toml`, grep for `[patch`), so `required_patches` is empty at this rev; re-run
  `check_rune_pins.py` / `rune pins sync` at the actual pin.
- Installing the CLI: `cargo install --git https://github.com/anomalyco/rune --rev <rev> rune-cli`
  (`README.md:87-95`, `crates/rune-cli/README.md:5-15`). It builds only a small dependency set
  (`crates/rune-cli/Cargo.toml`), but caching helps in CI.

### 1.5 Web smoke (Playwright)

Rune's functional browser proof is `node scripts/web-smoke.mjs target/web target/web-proof`
(`WEB.md:993-1014`, `scripts/web-smoke.mjs:1-28, 179-230`). It needs Playwright + Chromium
(`npm i playwright && npx playwright install chromium`), and on Linux passes SwiftShader WebGPU
flags. `PLAYWRIGHT_MODULE`, `CHROMIUM_PATH`, `WEB_ENGINE=webkit` are supported
(`WEB.md:1000-1004`, `scripts/web-smoke.mjs:14-28`).

**Caveat:** `web-smoke.mjs` is hard-wired to `examples/web-hello`'s proof fixtures (`window.__proof`,
`?input-proof`, `?image-proof`, textarea/composition/link/layout assertions,
`scripts/web-smoke.mjs:211-347`). It cannot be pointed at Marble Jar as-is. Reuse its helpers
(`chromiumArgs`, `inspectPngUniformity`, `assertRenderedPng`) and write a small app-specific
Playwright suite. Notes for that suite:

- Locate the app canvas as `canvas[data-rune-canvas]` (a second `data-rune-cpu` canvas can exist
  during startup), `WEB.md:364-395`.
- For standard Playwright actions/assertions, opt into `RUNE_AUTOMATION=true` before wasm loads, or
  set `App::web_automation(true)`. Without it, the DOM a11y mirror is `pointer-events: none` and
  clicks need `{ force: true }` or `dispatchEvent`; read assertions on the mirror still work
  (`WEB.md:1016-1042`).
- Rune's own GitHub workflows do **not** run `web-smoke.mjs` (no workflow reference); `www.yml`
  only builds/deploys the site. So the smoke job is ours to own.

---

## 2. Web build, PWA and GitHub Pages (`/marble-jar/`)

### 2.1 Toolchain and exact command

Rune has no `rune` CLI web subcommand; the web build is `scripts/web-build.sh` run from the app's
Cargo workspace (`WEB.md:12-49, 266-296`; `scripts/web-build.sh:1-5`).

Required at the pinned rev:

- Rust with `wasm32-unknown-unknown` (`WEB.md:14-19`). Rune pins Rust `1.99.1` in
  `rust-toolchain.toml`; use at least that for the app workspace.
- Python 3.11+ (`tomllib`; used for `Cargo.lock`/metadata parsing, `scripts/web-build.sh:273,
  451, 593`). Bash is required; on Windows run under Git Bash/WSL.
- `wasm-bindgen` CLI **exact match** to the locked `wasm-bindgen` crate. The script refuses any
  mismatch: `cargo install wasm-bindgen-cli --version <lock version> --locked`. Rune's own
  `Cargo.lock` locks `wasm-bindgen 0.2.129` (`scripts/web-build.sh:273-277`, `Cargo.lock`), and
  `www.yml:201-208` extracts the version from `Cargo.lock` and installs it with
  `taiki-e/install-action@v2` (`tool: wasm-bindgen@${{ steps.bindgen.outputs.version }}`).
- Optional: binaryen's `wasm-opt` (needed for `--opt`, `--opt-by`, `--size`, `--split`; absent is
  just a note for default builds) and `esbuild` (JS minification under `--size`/`--split`).
- `node` is optional inside the script (uses `scripts/wasm-size-report.mjs` if present, else the
  Python helper) (`scripts/web-build.sh:775-797`).

Typical release build:

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.129 --locked
/path/to/rune/scripts/web-build.sh marble-jar --out dist
# smaller: --size (opt-level=z, fat LTO, panic=abort, wasm-opt guard) or --opt
# code-splitting: --split (release-only; needs rune CLI `rune split` or workspace rune-cli)
```

The app crate needs a `cdylib` target and a `wasm32` entrypoint (`#[cfg_attr(target_arch = "wasm32",
wasm_bindgen::prelude::wasm_bindgen(start))]`, `WEB.md:266-296`). The script discovers the app's
workspace via `cargo metadata` and uses its own `script_dir` for helper files
(`scripts/web-build.sh:146-205, 244, 3299`), so **CI must have the Rune scripts available**:
either check out `anomalyco/rune` at the same pinned rev (recommended; also supplies `ios-app` and
`check_rune_pins.py`) or vendor `scripts/web-build.sh` plus the helpers it references
(`web-loader.mjs`, `web-chunk-loader.mjs`, `wasm-size-report.mjs`, `wasm-size-report.py`). It
resolves embedded Inter fonts even when `rune`/`rune-text-fonts` come from a git dependency
(`scripts/web-build.sh:415-552`).

Rune's own site uses the same script with a Vite front-end: `www/scripts/build.ts:33` runs
`scripts/web-build.sh rune-www --out www/src/wasm --no-html --opt`, and
`www/scripts/build.ts:43` builds `kit-gallery` under a `/rune/components/` subpath. That is the
closest official precedent for a custom page + subpath deployment.

### 2.2 Output layout and subpath hosting (`/marble-jar/`)

`web-build.sh` writes a static folder with relative URLs (default `target/web`):

- `index.html` (unless a custom unmarked page exists), `app.js`, `app_bg.wasm`, `app.d.ts`,
  `snippets/` content-addressed dirs, `assets.json`, full `Inter-*.ttf` faces, plus optional
  `math/`, `i18n/`, `highlights.wasm`, `mermaid.wasm`, `spell.wasm` (`scripts/web-build.sh:376-412,
  3031-3069`). Generated `index.html` imports `./app.js?v=<hash>` and loads
  `./app_bg.wasm?v=<hash>` (relative paths, cache-busted) (`scripts/web-build.sh:376-412`).
- All paths are relative, so serving the folder at `https://<owner>.github.io/marble-jar/` works
  with no base-path setting — GitHub Pages project sites already serve from `/<repo>/`
  (the existing `marble-jar` repo path). Upload the `dist` directory root with
  `actions/upload-pages-artifact@v3`, exactly like `marble-jar .github/workflows/pages.yml:35-47`.
- Host requirements: `.wasm` served as `application/wasm`; **no** SharedArrayBuffer, COOP or COEP
  headers required; HTTPS (or localhost) for WebGPU (`WEB.md:22-24, 81-83`). GitHub Pages satisfies
  this (and current `pages.yml` works there).
- `.next` staging and managed-file pruning mean rebuilding into an existing folder is safe; only
  Rune's managed names/dirs (`app.js`, `app_bg.wasm`, `snippets/`, `math/`, `i18n/`, Inter faces,
  split chunks, …) are pruned, other files are preserved (`scripts/web-build.sh:3031-3115,
  3316-3325`; `WEB.md:85-88`).

### 2.3 Custom `index.html`, PWA, assets and fonts

- **Custom page:** write `index.html` without the marker
  `<!-- generated by rune web-build.sh: delete this line to keep your own edits -->`; the script
  keeps it and prints "Kept … it has no generated-by marker."
  (`scripts/web-build.sh:278, 3316-3325`; `WEB.md:258-264`). `--no-html` never writes it. A custom
  page must load `./app.js` and `./app_bg.wasm` itself (or replicate the generated module script),
  include `viewport-fit=cover`, and for `--watch` include `<script src="reload.js"></script>`.
- **PWA:** Rune generates no manifest, service worker, or icons, and `WEB.md` has no PWA section
  (grep for `manifest.webmanifest`/`service worker`/`pwa` returns nothing). Feasibility is fine via
  the custom page: ship `manifest.webmanifest`, icons, and a service worker in `dist` (the script
  preserves unmanaged files and cache-busts via content-addressed names/`?v=`), link them from the
  custom `index.html`. Use **relative** `start_url: "./"` and `scope: "./"` (the current
  `app.json:39-40` has absolute `/marble-jar/` values, which only work because the repo is named
  `marble-jar`; relative values survive renaming/forks). Metadata to carry over:
  `name`/`short_name` "Marble Jar", `themeColor #1E1B16`, `backgroundColor #FAF8F3`,
  `display: standalone`, `lang: en`, icons from `assets/images/icon.png` (192/512 PNGs to generate).
  Cache `./app.js`, `./app_bg.wasm`, `snippets/*`, `Inter-*.ttf`, brand fonts; the app shell is
  fully offline-capable once cached (fresh local storage only). No COOP/COEP needed. Untested by
  Rune — our own Playwright/browser check must cover installability and SW update.
- **Static first frame:** optional; `App::web_document()` + `--html out.html --html-template` emits
  a readable HTML/CSS first frame that the live canvas replaces; or `Runtime::snapshot_static_html`
  at runtime (`WEB.md:490-573`).
- **Fonts:** Rune bundles subsetted Inter; full Inter faces are fetched beside `app.js` after frame
  1 (`WEB.md:640-664`, `scripts/web-build.sh:419-552`). Brand fonts (Bricolage Grotesque, Karla,
  Caveat from `node_modules/@expo-google-fonts/*` per map, copied out before removing Node) are
  **not** copied by `web-build.sh`: copy TTF/WOFF2 into `dist/fonts/` in CI (or a wrapper script)
  and register them with `App::font_url("fonts/brand.woff2")` / `font_url_later` /
  `font_url_on_demand` (+ optional `<link rel=preload>` in the custom page)
  (`WEB.md:640-714`). Same for icons/images: `ImageCache::file("assets/logo.png")` resolves
  relative to the page on web; assets must be copied into `dist/` (the script has no `--resource`
  flag).
- **Some API limits under a subpath:** `Tx::push_url` / `replace_url` take absolute `/path` URLs;
  there is no base-path prefixing, so avoid history routing (or keep links hash/relative). Marble
  Jar's single-screen flow needs none (`WEB.md:823-842`).
- **Fetch/JSPI:** if any HTTP is added later, on web use `spawn_local` + `AppHandle::update` with
  `rune` `default-features = false` (disable `jspi` for non-Chromium browsers) or JSPI entrypoints
  on Chromium-family only (`WEB.md:849-957`). Marble Jar is fresh local data only, so likely not
  needed.

### 2.4 Pages workflow shape

Replace the Expo export step in `marble-jar .github/workflows/pages.yml:17-47`:

1. `actions/checkout@v4` (app), plus a second checkout of `anomalyco/rune` at the pinned rev into
   `.rune-src` (or a repo with the vendored `scripts/`), `actions/setup-node@v4` only if your
   custom page build needs Node/Playwright.
2. Rust toolchain (e.g. `dtolnay/rust-toolchain@stable` with `targets: wasm32-unknown-unknown`, or
   `rustup toolchain install` from the app's `rust-toolchain.toml`, Rune pin `1.99.1`), plus
   `Swatinem/rust-cache@v2`.
3. Install `wasm-bindgen-cli` at the locked version (read from `Cargo.lock` like `www.yml:201-208`,
   or pin `0.2.129`).
4. `.../.rune-src/scripts/web-build.sh marble-jar --out dist` then copy `assets/web/*` (manifest,
   icons, SW, fonts, app images) into `dist/`.
5. `actions/configure-pages@v5` → `actions/upload-pages-artifact@v3 { path: dist }` →
   `actions/deploy-pages@v4`, with `permissions: contents: read, pages: write, id-token: write`
   (unchanged from current `pages.yml`). Trigger on `main` + `workflow_dispatch` as today.

Pages serves the artifact at `https://<owner>.github.io/marble-jar/`; if the custom server worker
or `start_url` needs to know the base, derive it from `location` at runtime rather than hardcoding.

---

## 3. Desktop packaging (`rune bundle`)

`rune bundle` compiles (unless `--bin-path` is given) with `cargo build --release -p <pkg> --bin
<bin>` and packages host-OS artifacts with pure-Rust archives plus native signing/notarization
commands when requested; it writes deterministic archives and a `<stem>.bundle.json` receipt with
SHA-256/BLAKE3 hashes (`crates/rune-cli/README.md:29`; `crates/rune-cli/src/bundle/cli.rs:9-78`;
`crates/rune-cli/src/bundle/pipeline.rs:1-140, 175-240`; `scripts/mac-app.md` is the separate
dev-installer).

Concrete command (values align with the map/repo identity):

```sh
rune bundle \
  --package marble-jar --bin marble-jar \
  --name "Marble Jar" --id com.marblejar.app --version 1.4.0 \
  --icon packaging/<os-icon> \
  --format <os formats>
```

Everything above can also live in `[package.metadata.rune.bundle]` or `rune.toml [bundle]`
(precedence defaults < Cargo.toml < rune.toml < env < CLI; secret keys are rejected in TOML;
`crates/rune-cli/src/bundle/cli.rs:65-78`, `config.rs:1-3, 25-32, 90-121, 188-330, 643-662`).
Default output dir is `<workspace>/target/bundle`; default version is the crate version
(`config.rs:246-260`).

### 3.1 Formats, default sets and artifact names

Defaults when `--format` is omitted (`bundle/mod.rs:229-235`; planned paths in
`bundle/macos.rs:374-382`, `bundle/windows/mod.rs:44-58`, `bundle/linux.rs:362-375`):

| Host / target | Default formats                                                                                                 | Optional formats                                                                       |
| ------------- | --------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------- |
| macOS         | `app` (`<Name>.app/`), `app-zip` (`<stem>-macos-<arch>.app.zip`)                                                | `dmg` (`<stem>-macos-<arch>.dmg`)                                                      |
| Windows       | `win-dir` (`<stem>-windows-<arch>/`), `win-zip` (`<stem>-windows-<arch>.zip`)                                   | `win-setup` (`<stem>-windows-<arch>-setup.exe`), `msix` (`<stem>-windows-<arch>.msix`) |
| Linux         | `linux-dir` (`<stem>-linux-<arch>/`), `tar-gz` (`<stem>-linux-<arch>.tar.gz`), `deb` (`<pkg>_<ver>_<arch>.deb`) | `appimage` (`<stem>-linux-<arch>.AppImage`)                                            |

Architectures allowed: `x86_64` / `aarch64`; host arch is chosen by default
(`bundle/mod.rs:130-155`). A `macos-latest` GitHub runner is arm64, so default macOS bundles are
arm64; Intel needs `--target x86_64-apple-darwin` (target installed on the same macOS runner) or a
separate job.

### 3.2 Host limits and tool requirements (what can run where)

- **macOS:** `rune bundle` on macOS defaults to ad-hoc signing (`codesign --force --deep --sign -`)
  when no identity is configured; building `.app`/`.app.zip` works on macOS hosts with no secrets.
  An explicit `--sign-identity`/`APPLE_SIGN_IDENTITY` uses `codesign` with
  `--options runtime --timestamp`; `--notarize` requires `xcrun notarytool` + `stapler` and
  credentials (`APPLE_NOTARY_PROFILE`, or `APPLE_NOTARY_KEY`+`APPLE_NOTARY_KEY_ID`+
  `APPLE_NOTARY_ISSUER_ID`). Non-macOS hosts refuse `codesign`/notarization, and `.dmg` requires a
  macOS host with `hdiutil` (`bundle/macos.rs:20-30, 188-221, 252-276, 499-579`).
- **Windows:** `win-dir`/`win-zip`/`win-setup` are pure Rust and work on the Windows host; `.msix`
  requires a **Windows host with `makeappx`** (`bundle/windows/mod.rs` package_windows,
  `bundle/windows/msix.rs:264-285`). `--sign` requires `WINDOWS_SIGN_CMD`, `WINDOWS_SIGN_PFX`+pass,
  `WINDOWS_SIGN_SHA1`, or `WINDOWS_SIGN_DLIB`+`DMDF` (Azure Trusted Signing); `signtool` only runs
  on Windows, while `WINDOWS_SIGN_TOOL=osslsigncode|jsign` or `WINDOWS_SIGN_CMD` can sign from
  Linux/macOS (`bundle/windows/sign.rs:1-4, 14-38, 425-505`). Unsigned default needs no secrets.
- **Linux:** `linux-dir`/`tar-gz`/`deb` are pure Rust (any host, but build the Linux binary on a
  Linux runner); `.deb` is assembled in Rust (no `dpkg-deb`). `appimage` requires a **Linux host
  with `appimagetool` on PATH** (`APPIMAGETOOL`/`RUNE_APPIMAGETOOL`, optional
  `--appimage-runtime-file`) (`bundle/linux.rs:191-210, 335-375, 515-565`). `appimagetool` is not
  part of Rune CI and is not guaranteed on `ubuntu-latest`; skip or install it.
- **Build step:** `--bin-path` packages an existing binary without cargo; otherwise `cargo build`
  runs on the host with its default target unless `--target` is passed. `rune bundle` does not
  cross-compile toolchains for you.

### 3.3 Signing/notarization vs. this project's scope

The map explicitly excludes notarized public distribution and paid signing accounts. Therefore:

- macOS: ship ad-hoc-signed `.app.zip` (default) — fine for a GitHub Release download; recipients
  must bypass Gatekeeper (right-click → Open / `xattr -dr com.apple.quarantine`). `--notarize` and
  Developer ID signing stay unconfigured and require no new secrets.
- Windows: ship unsigned `win-zip` (SmartScreen warning expected) and/or `win-setup` (pure-Rust
  self-extracting installer). Skip `msix` unless we add Authenticode credentials (MSIX is intended
  to be signed and needs `makeappx`).
- Linux: `.tar.gz` + `.deb` (`.deb` installs via `dpkg -i`; AppImage optional if `appimagetool` is
  available).
- Attach packages to the same GitHub Release tag the Android workflow uses (`v<version>`) with
  `gh release upload ... --clobber` or `softprops/action-gh-release` (`marble-jar
  .github/workflows/android.yml:325-342`).

### 3.4 Icons and metadata

- `--icon` accepts `.icon` (Icon Composer bundle — compiles via `xcrun actool`, macOS host only),
  `.icns`, `.ico`, `.png`, or `.svg` (`bundle/cli.rs:31`; `bundle/macos.rs:394-420`).
- macOS copies the icon file into `Contents/Resources/` and sets `CFBundleIconFile`; Windows copies
  it to `Assets/` and MSIX references `Assets\<filename>` (use a **PNG** for MSIX; if omitted a 1×1
  transparent PNG is staged); Linux installs `.svg` under `hicolor/scalable/apps/<app-id>.svg` or
  other formats under `hicolor/256x256/apps/<app-id>.<ext>`, with a fallback icon when omitted
  (`bundle/macos.rs:460-487`; `bundle/windows/mod.rs:82-97`; `bundle/windows/msix.rs:21-22,
  140-160, 264-285`; `bundle/linux.rs:65-75, 380-420`).
- Repo icons today are `assets/images/icon.png` (393 KB) + Android adaptive layers; no `.icns` or
  `.ico` exist yet — generate them (e.g. `iconutil`/`png2icns`, ImageMagick) in the packaging
  ticket and commit under `packaging/` or generate in CI.
- Bundle metadata fields: `--name` ("Marble Jar"), `--id` (`com.marblejar.app`), `--version` /
  `--build-version`, `--category`, `--copyright`, `--scheme`, `--min-macos` (default 13.0),
  `--entitlements`, `--resource`, `--usage`. `Info.plist`, `AppxManifest.xml`, and `.desktop`
  entries are generated deterministically from these (`bundle/config.rs:50-165`,
  `bundle/macos.rs:86-180`, `bundle/linux.rs:100-190`). The map names the URL scheme `marble-jar`
  while `app.json:11` currently has `marblejar` — pick one when packaging.

---

## 4. Android

### 4.1 Command and prerequisites

`rune android build` is the cross-platform CLI (Windows/macOS/Linux) that builds, packages, aligns
and signs an APK without Gradle or Bash (`crates/rune-cli/README.md:27`,
`crates/rune-cli/src/android/cli.rs:9-55`):

```sh
rune android build --release --abi arm64-v8a,armeabi-v7a --out-dir dist-android
# universal APK by default; --split-per-abi for per-ABI APKs
# optional: --compact (--compress-native-libs + --minify), --strip <mode>, --min-sdk/--compile-sdk
```

Prerequisites (`ANDROID.md:53-61`, `crates/rune-cli/src/android/toolchain.rs:1-90, 160-210,
240-330`):

- Rust targets: `aarch64-linux-android`, `armv7-linux-androideabi` (+ `x86_64-linux-android`
  only if emulator/x86 support is wanted; default abis in `AndroidBuildArgs` are resolved from
  `--abi`; the map's shipping targets are arm64 + armv7 as in today's workflow).
- Android SDK at `ANDROID_HOME`/`ANDROID_SDK_ROOT` with a platform (`android.jar`) and
  build-tools providing `aapt2`, `d8`, `zipalign` (**must support `-P 16`** → build-tools 35+),
  `apksigner`; NDK at `ANDROID_NDK_LATEST_HOME` / `ANDROID_NDK_HOME` / `$ANDROID_HOME/ndk/*`.
- `kotlinc` + `kotlin-stdlib.jar` (`KOTLIN_HOME` or PATH), JDK `javac`/`keytool` when needed.
- The app crate must be `crate-type = ["cdylib", "rlib"]` (or `cdylib`) and export the entrypoint
  with `rune::android_main!(start)` (`ANDROID.md:153-171`). Rune's Kotlin host
  (`dev.rune.RuneActivity`, `RuneView`, providers) is located from the pinned `rune` git dependency
  via `cargo metadata` (`--rune-kotlin-dir` override), so no Rune files need copying
  (`crates/rune-cli/README.md:27`, `android/metadata.rs:1-40`).
- On `ubuntu-latest`, the GitHub runner image already ships SDK (`ANDROID_HOME=/usr/local/lib/android/sdk`),
  build-tools 34–37, platforms through android-36/37, NDK 27.3/29/30, Kotlin 2.4.21 and JDK 17
  default (actions/runner-images `Ubuntu2404-Readme.md`), so the existing workflow's custom
  `sdkmanager` provisioning block (`marble-jar .github/workflows/android.yml:85-109`) is
  unnecessary; keep only `rustup target add`. Note the image note that `ubuntu-latest` moves to
  26.04 in Nov 2026 — pin `ubuntu-24.04` if you want stability.

### 4.2 Release signing with the repo's existing four secrets

`rune android build` signs with `apksigner` using credentials from env or flags; passwords reach
`apksigner` via `env:RUNE_APKSIGNER_KS_PASS` / `env:RUNE_APKSIGNER_KEY_PASS` so they never appear in
argv (`android/sign.rs:86-138`, `android/config/mod.rs:15-105`):

| Flag                  | Environment variable                                           |
| --------------------- | -------------------------------------------------------------- |
| `--keystore <file>`   | `RUNE_ANDROID_KEYSTORE`                                        |
| `--store-pass <pass>` | `RUNE_ANDROID_STORE_PASS` (alias `RUNE_ANDROID_KEYSTORE_PASS`) |
| `--key-alias <alias>` | `RUNE_ANDROID_KEY_ALIAS`                                       |
| `--key-pass <pass>`   | `RUNE_ANDROID_KEY_PASS` (defaults to store-pass)               |

Map the existing repo secrets (`marble-jar docs/android-release.md:14-16, 45-46`,
`.github/workflows/android.yml:122-140, 156-168`) directly:

```sh
umask 077
echo "$ANDROID_KEYSTORE_BASE64" | base64 --decode > "$RUNNER_TEMP/release.keystore"
export RUNE_ANDROID_KEYSTORE="$RUNNER_TEMP/release.keystore"
export RUNE_ANDROID_STORE_PASS="$KEYSTORE_PASSWORD"
export RUNE_ANDROID_KEY_ALIAS="$KEY_ALIAS"
export RUNE_ANDROID_KEY_PASS="$KEY_PASSWORD"
# keep the fail-fast secret presence check from android.yml:122-141
rune android build --release --abi arm64-v8a,armeabi-v7a --out-dir dist-android
```

No keystore env means a debug keystore is generated under `target/android/debug.keystore` — never
use that for releases. `--release` is only the Cargo profile; release signing is selected by the
presence of a keystore + credentials (`android/config/mod.rs:57-105`). Output defaults to
`target/android/<package>/<package>-universal.apk` (or `--split-per-abi` →
`<package>-<abi>.apk`) (`android/plan.rs:29-60`, `android/pipeline.rs:200-212`). Verify with
`apksigner verify` and/or `aapt2 dump badging` (existing workflow does the latter at
`android.yml:305-315`).

### 4.3 Manifest, package id, version, icon

- The scaffold at `rune new --android` renders `AndroidManifest.xml` with `package="dev.rune.<pkg>"`,
  `versionCode="1"`, `versionName="0.1.0"`, `minSdkVersion="26"`, `targetSdkVersion="35"`, the
  `dev.rune.RuneActivity` launcher activity with `dev.rune.lib_name`, and Rune's clipboard/share
  providers (`crates/rune-cli/src/new.rs:80-145`; `ANDROID.md:153-175`).
- **Package id and versions come from the committed `AndroidManifest.xml`** — `rune android build`
  parses `package`, `minSdkVersion` and launcher activity, but does not rewrite `versionCode` or
  `versionName` from `Cargo.toml` (`android/manifest.rs:1-60`; `android/pipeline.rs:150-180`).
  So use `package="com.marblejar.app"`, `android:label="Marble Jar"`, and bump
  `android:versionCode` (must exceed the installed build's; current is `6` in `app.json:19`) and
  `android:versionName` (currently `1.4.0` in `app.json:5`) by hand alongside the Cargo/desktop
  version and Release tag `v<version>`. A mismatch between manifest version and Cargo version is
  the main versioning trap to solve in the implementation ticket.
- Icon/theme: add `res/mipmap-*/ic_launcher.png` (or adaptive XML using the existing foreground/
  background/monochrome PNGs) declared on `<application android:icon/android:roundIcon>`, pass the
  resources dir via `--res android/res` or `rune.toml [android] res = "android/res"`. `aapt2
  compile --dir`/`link` handles it (`android/pipeline.rs:300-345`, `cli.rs:33`). Default template
  uses the platform `Theme.DeviceDefault.NoActionBar`; keep the `dev.rune.*` provider entries and
  `android:windowSoftInputMode="adjustNothing"` / `configChanges` list from the template.
- `--compact` reduces APK download at the cost of install-time extraction; default packages `.so`
  uncompressed 16 KiB-aligned for `mmap` (`ANDROID.md:94-151`). Keep defaults unless APK size
  matters.
- If the existing keystore is reused with the same `com.marblejar.app` id, an in-place upgrade over
  the old Expo APK is possible once `versionCode > 6`; the old app's SQLite/localStorage files stay
  on disk (ignored by the fresh Rune store). Use a new versionCode and document, or accept the
  one-time uninstall.

---

## 5. iOS

### 5.1 How a Rune iOS app is built/run today

Rune ships a native UIKit host (`crates/rune/src/platform/ios/`, `CAMetalLayer` + `CADisplayLink`)
and two script paths (`IOS.md:1-50`, `52-177`):

- **Standalone app — `scripts/ios-app`** (no Xcode project needed): builds the app crate binary
  with `cargo build --target aarch64-apple-ios-sim` (or `aarch64-apple-ios` for device, or
  `x86_64-apple-ios-sim`), assembles `<Name>.app` (`Contents`-less iOS bundle: binary, `PkgInfo`,
  `Info.plist`, `PrivacyInfo.xcprivacy`, optional icon PNG / `.xcassets` compiled via `xcrun
  actool`), signs it on the Simulator with ad-hoc `codesign --force --sign - --timestamp=none`
  (skipped for device unless `--sign <identity>`), optionally zips `Payload/<Name>.app` into
  `<Name>.ipa` (`--ipa`), and with `--install` runs `xcrun simctl install booted` +
  `xcrun simctl launch booted <bundle-id>` (`scripts/ios-app:2-34, 500-560, 744-795`;
  `examples/ios-hello/README.md`).
- **Embedded (SwiftUI/UIKit) — `scripts/ios-lib` + `ios/RuneView` Swift package:** builds
  `RuneView.xcframework` slices and stages headers/modulemap (`IOS.md:89-177`;
  `scripts/ios-lib:2-19`; `ios/RuneView/Package.swift:1-45`). Not needed for a standalone
  Marble Jar unless a native shell is added later.

Prerequisites (`IOS.md:42-50`): macOS + Xcode + iOS SDK (`xcodebuild`, `codesign`, `xcrun simctl`),
Python 3 (for metadata inspection), Rust targets `aarch64-apple-ios`, `aarch64-apple-ios-sim`
(optional `x86_64-apple-ios-sim`). No signing secrets are needed for Simulator builds (ad-hoc
signing). Device builds/`.ipa` for real devices need an Apple Development identity + provisioning
profile + entitlements — out of scope per the map.

### 5.2 Can GitHub-hosted runners build it? What does "iOS Simulator build verified" mean?

- Yes for Simulator builds: standard `macos-15`/`macos-latest` runners are arm64 (Apple M1, 3 CPU,
  7 GB RAM) with Xcode preinstalled (macOS 15 image default Xcode 16.4, plus 26.x), plus the iOS
  SDK (`simctl`, `codesign`). GitHub docs: standard runner table at
  <https://docs.github.com/en/actions/reference/runners/github-hosted-runners>; runner image
  contents at
  <https://github.com/actions/runner-images/blob/main/images/macos/macos-15-Readme.md>.
- Rune's own `.github/workflows/ios.yml:91-142` runs on `blacksmith-6vcpu-macos-15` (a faster
  third-party macOS runner) and performs: `cargo check --target aarch64-apple-ios` across Rune
  crates + `ios-hello`, `swift test` in `ios/RuneView`, `scripts/ios-lib --target sim --debug`,
  `xcodebuild build -scheme RuneView -destination "generic/platform=iOS Simulator"
  CODE_SIGNING_ALLOWED=NO`, `scripts/ios-app --target sim --debug --ipa`, `cargo build
  --release --target aarch64-apple-ios -p ios-hello --lib --bin ios-hello`, and Apple private-API
  audit. **It never boots or installs on a Simulator, and never launches or inspects the app.**
- For Marble Jar, "iOS Simulator build verified" can concretely be: on `macos-latest`, install the
  two Rust targets, then run `ios-app` release for the Simulator and verify the result:

  ```sh
  rustup target add aarch64-apple-ios aarch64-apple-ios-sim
  /path/to/rune/scripts/ios-app \
    --manifest-path "$GITHUB_WORKSPACE/Cargo.toml" -p marble-jar \
    --target sim --release \
    --name "Marble Jar" --display-name "Marble Jar" \
    --bundle-id com.marblejar.app --version "$VERSION" \
    --icon assets/images/icon.png --ipa --out dist-ios
  # scripts/ios-app runs `codesign --verify --strict` on the ad-hoc-signed .app
  ```

  Pass `--manifest-path`/`-p` because the script's default manifest root is the Rune repo itself
  (`scripts/ios-app:38-40, 180-280`); it is another reason to check out Rune at the pin (same as
  `web-build.sh`).
- Optional stronger verification (not in Rune CI): boot a Simulator (`xcrun simctl boot
  "iPhone 16"` / `simctl bootstatus booted -b`), install the `.app` (`ios-app --install` or
  `xcrun simctl install booted ...`), launch it, and drive it with `rune inspect`:
  - Build with debug/tooling a debug build or `--features rune/tooling`; the inspect socket is
    opt-in (not enabled in release by default, loopback only).
  - Simulator shares the macOS loopback: `SIMCTL_CHILD_RUNE_INSPECT_SOCKET=127.0.0.1:9222 xcrun
    simctl launch booted com.marblejar.app`, then `rune inspect --socket tcp://127.0.0.1:9222
    hello|tree|input --file scenario.json|snap ...` (`ANDROID.md:438-500`, especially 485-500).
  - `rune inspect` also works on Android via `adb forward` with the same JSON-RPC vocabulary
    (`ANDROID.md:449-483`). This is documented and feasible on a macOS runner but adds simulator
    boot time and flakiness; keep it opt-in/nightly if adopted.
- Gaps: Simulator `.ipa` is **not** device-installable; a real device build needs Apple signing
  (out of scope / no paid account); no TestFlight/App Store distribution. `.ipa` from `ios-app` for
  Simulator is still a reasonable artifact for the GitHub Release.

---

## 6. CI layout for marble-jar (runners, jobs, artifacts)

### 6.1 GitHub-hosted runner reality

- Standard hosted runners (public and private repos): `ubuntu-latest` 4 vCPU / 16 GB x64,
  `windows-latest` 4 vCPU / 16 GB x64, `macos-latest`/`macos-15` 3 vCPU (Apple M1) / 7 GB arm64,
  14 GB SSD (<https://docs.github.com/en/actions/reference/runners/github-hosted-runners>).
- Billing: standard runners are **free and unlimited on public repositories**; on private repos,
  per-minute rates are Linux 2-core $0.006, Windows 2-core $0.010, macOS 3/4-core $0.062; GitHub
  Free/Pro/Team include monthly compute credit ($12/$18/$18) shared across usage; artifacts 500 MB
  Free / 1 GB Pro / 2 GB Team storage, Actions cache 10 GB per repo (rates and included usage as
  of Dec 2026, <https://docs.github.com/en/billing/concepts/product-billing/github-actions>).
  A macOS job costs ~10× a Linux job in billable terms, so gate it.
- Rune's own repo uses `ubuntu-latest`/`windows-latest` for checks/tests and `blacksmith-*` macOS
  runners for macOS/iOS jobs (`Rune .github/workflows/check.yml:31-111`,
  `ios.yml:94`, `macos-tests.yml:56-188`), but standard `macos-latest` has everything needed
  (Xcode, codesign, simctl).
- `ubuntu-latest` includes Android SDK/NDK/Kotlin/JDK 17 (see §4.1), Node 22, Python 3.12
  (Ubuntu 24.04 runner readme).
- Costs/limits to design around: cold Rune build is the bulk of time; use `Swatinem/rust-cache@v2`
  with shared keys per target, keep job timeouts 20–45 min, and avoid running macOS/Windows/iOS
  on every PR unless the repo is public (or use path filters / `workflow_dispatch`).

### 6.2 Proposed workflow/job matrix

Keep the repo's current shape (separate small workflows, `main` + PR + `workflow_dispatch`), but
replace each Expo step. Rune helper scripts come from a second checkout of `anomalyco/rune` at the
pinned rev (call it `.rune-src`), or from vendored `scripts/`; the pin must match `Cargo.toml` rev
and `.rune-pin.json`.

| Job (workflow)                                    | Runner                                            | Trigger                                                              | Steps / commands                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      | Artifact / output                                                                                       |
| ------------------------------------------------- | ------------------------------------------------- | -------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------- |
| `pins-and-check` (`ci.yml`)                       | ubuntu-latest                                     | PR, push main, dispatch                                              | checkout repo + Rune at pin → rust toolchain 1.99.1 → `python3 .rune-src/scripts/check_rune_pins.py --rune-manifest .rune-src/Cargo.toml --wasm-bindgen-cli <lock>` (or `rune check --pins-only` with `rune` installed) → `cargo check --workspace --all-targets` → `RUNE_STRICT_KEYS=1 RUNE_VERIFY_MEMO=panic cargo test --workspace` → headless scenes (`cargo run -p marble-jar -- --scene … --snap … --tree …`)                                                                                   | none (or PNG/tree artifacts on failure)                                                                 |
| `web-build-smoke` (`ci.yml` and/or `pages.yml`)   | ubuntu-latest                                     | PR, push main                                                        | checkout repo + Rune at pin → `rustup target add wasm32-unknown-unknown` → install `wasm-bindgen-cli` at locked version (as `www.yml:201-208`) → `.rune-src/scripts/web-build.sh marble-jar --out dist` → copy `web/` custom files (`index.html`, `manifest.webmanifest`, icons, SW, fonts, images) into `dist` → serve `dist` under `/marble-jar/` (like `ci.yml:85-136`) → `npx playwright test` (own test; Chromium installed) → upload `dist` artifact                                            | `web-dist` artifact; on main deploy Pages (`pages.yml`)                                                 |
| `android` (`android.yml`)                         | ubuntu-latest                                     | push main, `workflow_dispatch` (or PR build w/o release)             | rust targets `aarch64-linux-android`, `armv7-linux-androideabi`; fail-fast check 4 signing secrets → decode keystore to `$RUNNER_TEMP` → export `RUNE_ANDROID_KEYSTORE`, `RUNE_ANDROID_STORE_PASS`, `RUNE_ANDROID_KEY_ALIAS`, `RUNE_ANDROID_KEY_PASS` → install/run `rune android build --release --abi arm64-v8a,armeabi-v7a --out-dir dist-android` → verify `aapt2 dump badging` / `apksigner verify` → upload artifact → on main `gh release upload v<version> ... --clobber` (`contents: write`) | `marble-jar-apk` / `marble-jar-universal.apk` attached to Release `v<version>`                          |
| `desktop` matrix (`desktop.yml` or `release.yml`) | `macos-latest`, `windows-latest`, `ubuntu-latest` | main + dispatch (optionally PR build only)                           | each host: rust toolchain + cache → `rune bundle --package marble-jar --bin marble-jar --name "Marble Jar" --id com.marblejar.app --version <v> --icon <os icon> --out-dir dist-<os>`: macOS `--format app,app-zip` (optionally `dmg`), Windows `--format win-dir,win-zip` (optionally `win-setup`), Linux `--format linux-dir,tar-gz,deb` → upload per-OS artifacts; on main attach zips/tar.gz/deb/dmg to Release                                                                                   | macos arm64 `.app.zip` (+ `.dmg` optional), windows `.zip` (+ setup optional), linux `.tar.gz` + `.deb` |
| `ios-sim` (new `ios.yml`)                         | `macos-latest`                                    | main + dispatch (and PR if public repo budget allows; path-filtered) | `rustup target add aarch64-apple-ios aarch64-apple-ios-sim` → `.rune-src/scripts/ios-app --manifest-path $GITHUB_WORKSPACE/Cargo.toml -p marble-jar --target sim --release --name "Marble Jar" --bundle-id com.marblejar.app --version <v> --icon assets/images/icon.png --ipa --out dist-ios` → upload `dist-ios/` (`.app.zip`? zip the `.app`, plus `.ipa`) → optional `simctl boot` + `--install` + `rune inspect` job                                                                             | Simulator `.app`/`.ipa` build-verified artifact                                                         |

Notes:

- The current `pages.yml` keeps permissions `pages: write`, `id-token: write` and
  `actions/deploy-pages@v4`; only the export step changes (`marble-jar
  .github/workflows/pages.yml:8-47`). The current `android.yml` keeps its four secrets and Release
  attach behavior (`android.yml:18-21, 325-342`); its custom SDK provisioning and Gradle-signing
  injection steps disappear with Rune.
- Existing Expo checks (`npm ci`, Biome, `tsc`, Maestro) are dropped with the stack. `npm` only
  remains if the web page tooling uses it (e.g. Playwright, Vite); Rune itself needs no Node.
- Version single-source: today `app.json:5,19` drives tag and Android versionName/versionCode
  (`docs/android-release.md:131-144`). With Rune, the tag should come from one place; Android's
  manifest, desktop `Cargo.toml`/`rune.toml` bundle metadata, and iOS `--version` must agree.
  Recommend a small `scripts/version.sh`/`RELEASE_VERSION` env or CI step that reads one file and
  asserts all artifacts/receipts match; include this in the CI/release task ticket.
- Cost control: run `ios-sim`, `desktop` macOS, and Android release attach only on `main` /
  `workflow_dispatch`; PRs can run `pins-and-check`, `web-build-smoke`, a debug Android build
  (optional), and Linux `rune bundle` smoke. If the repo is public, all standard runner minutes are
  free, but macOS still has slower queue/time; path filtering still helps latency.
- Artifact retention: set `retention-days` (current workflows use 7 for web/Maestro, 30 for APK,
  `ci.yml:60-65`, `android.yml:317-323`); GitHub Release assets are long-lived.

---

## 7. Gaps, risks and open items to carry into implementation tickets

1. **No Rune web CLI / no PWA generator / no base-path prefixing.** Web build requires
   `scripts/web-build.sh` + exact `wasm-bindgen-cli` + Python 3.11+ + wasm target; custom
   `index.html`, manifest, service worker, brand fonts, icons and images are hand-managed and must
   use relative URLs for `/marble-jar/`. `Tx::push_url` absolute paths don't fit a project Pages
   subpath (not needed for Marble Jar).
2. **Rune web smoke is example-specific.** `scripts/web-smoke.mjs` cannot test Marble Jar; write
   our own Playwright test (use `RUNE_AUTOMATION=true`, `canvas[data-rune-canvas]`), and note Rune
   CI doesn't run its smoke either.
3. **Rune helpers live in the Rune repo.** `web-build.sh` (+ its `scripts/*.mjs|py` helpers),
   `ios-app`, `ios-lib`, `check_rune_pins.py` are not published separately. CI must check out
   `anomalyco/rune` at the pinned rev (or vendor them); the pin must match `Cargo.toml`,
   `Cargo.lock`, and `.rune-pin.json`.
4. **Rune is pre-release and the charted rev is stale.** Pin a fresh `dev` rev (current shallow
   checkout `f85b8761abf261c819c10afff7b62bea31266841`), re-run `check_rune_pins.py` /
   `rune pins sync`, and re-check CLI flags/script options after pinning. At this rev Rune has no
   `[patch.crates-io]` entries and `wasm-bindgen 0.2.129`; toolchain pinned `1.99.1`.
5. **Desktop packaging is host-bound.** macOS bundle/dmg/codesign needs `macos-latest`; Windows
   `.msix` needs Windows + `makeappx`; `.AppImage` needs Linux + `appimagetool` (not preinstalled);
   `signtool` needs Windows (use osslsigncode/jsign/CMD to cross-sign). Unsigned/ad-hoc artifacts
   work for GitHub Releases but trigger Gatekeeper/SmartScreen; no notarization or paid signing is
   in scope. Icons must be prepared per format (`.icns`, `.ico`/PNG, Linux PNG/SVG); MSIX logo
   expects PNG. macOS runner is arm64 → Intel build needs `--target x86_64-apple-darwin` or is
   omitted.
6. **iOS only verifies Simulator builds in CI.** Rune's own CI does not boot a Simulator or launch
   the app; we can add `--install`/`simctl`/`rune inspect` as optional stronger verification. No
   device-signed `.ipa`, TestFlight, or App Store; no Apple account required for Simulator.
7. **Android versioning/signing drift.** `rune android build` reads `package`, `versionCode`,
   `versionName` from the committed `AndroidManifest.xml` and does not sync from `Cargo.toml`
   (current `app.json` has `version 1.4.0`, `versionCode 6`). Keep the four keystore secrets,
   decode the keystore in CI, and single-source the release version; reusing `com.marblejar.app` +
   existing key allows in-place upgrades only with a higher versionCode and leaves old Expo app
   data on device (fresh Rune store ignores it). No Play Store/AAB.
8. **No secret additions required for the scoped deliverables.** Only the existing four Android
   secrets are needed. Notarization/Authenticode/Apple device signing credentials are absent and
   out of scope; do not add `--notarize`/`--sign` to default CI.
9. **Cost guardrails.** macOS runners cost ~10× Linux on private repos ($0.062 vs $0.006/min) and
   are slower/3-core 7 GB; standard runners are free on public repos. Cache Rust targets, gate
   macOS/iOS jobs to `main`/dispatch, and use `ubuntu-24.04` explicitly if runner-image drift
   matters (Ubuntu 26.04 roll in Nov 2026).
10. **Naming/identity nits:** map says scheme `marble-jar`, current `app.json:11` has `marblejar`;
    reconcile when writing `rune.toml`/bundle metadata and `AndroidManifest.xml`. PWA metadata
    should move from abs `startUrl`/`scope` `/marble-jar/` to relative `./` unless the repo name is
    frozen.

---

### Primary sources used

- Rune checkout at `f85b8761abf261c819c10afff7b62bea31266841` (`/private/var/.../rune-src`):
  `README.md`, `WEB.md`, `ANDROID.md`, `IOS.md`, `REACT.md`, `crates/rune/README.md`,
  `crates/rune-cli/README.md`, `examples/README.md`, `examples/react-port/*`, `examples/ios-hello/*`,
  `scripts/web-build.sh`, `scripts/web-smoke.mjs`, `scripts/check_rune_pins.py`,
  `scripts/ios-app`, `scripts/ios-lib`, `scripts/mac-app.md`,
  `crates/rune-cli/src/{bundle,android,pins,pins_sync,args,new}*`,
  `crates/rune-cli/src/inspect*`, `crates/rune-runtime/src/runtime/api/{motion,config,frame}.rs`,
  `crates/rune-el/src/memo/verify.rs`, `.github/workflows/{check,ios,android,www,linux-windows-tests,macos-tests}.yml`,
  `www/scripts/build.ts`, `Cargo.lock`, `Cargo.toml`, `rust-toolchain.toml`.
- marble-jar repo: `.github/workflows/{ci,pages,android}.yml`, `docs/android-release.md`,
  `app.json`, `assets/images/*`, `.scratch/port-to-rune/map.md`.
- GitHub docs/runner images:
  <https://docs.github.com/en/actions/reference/runners/github-hosted-runners>,
  <https://docs.github.com/en/billing/concepts/product-billing/github-actions>,
  <https://github.com/actions/runner-images/blob/main/images/ubuntu/Ubuntu2404-Readme.md>,
  <https://github.com/actions/runner-images/blob/main/images/macos/macos-15-Readme.md>,
  <https://github.com/actions/runner-images/blob/main/images/windows/Windows2025-Readme.md>.
