# Marble Jar — agent notes

Marble Jar is a private trust ledger drawn as a kitchen shelf at dusk: one person's
small kept and broken promises are marbles in a jar with a fixed capacity of 20.
The app is built once in **Rune** (anomalyco/rune, Rust) and runs on macOS, Windows,
Linux, iOS, Android and the web/PWA. The previous Expo/React Native app was retired
in place and exists only in git history.

## Product and design sources of truth

- `PRODUCT.md` — product intent, voice and scope.
- `DESIGN.md` — the Lamplight Enamel design system: palette, typography, spacing,
  components, copy rules and interaction language. Do not invent a new visual
  language; implement tokens in `src/theme.rs` and shared elements in
  `src/components.rs`.
- Fixed brand copy (e.g. "Whose jar are you filling?", "Small moments, collected.",
  BRAVING tag names) lives in the UI modules and `src/braving.rs`. Preserve it.
- No new product features: sync, sharing, reminders, multi-device, tunable capacity
  and redesigns beyond adapting to Rune are out of scope.

## Toolchain and pinned dependencies

- Rust `1.99.1` via `rust-toolchain.toml` (includes `wasm32-unknown-unknown` and the
  mobile targets in CI). The Rune revision is pinned by rev in `Cargo.toml`,
  `Cargo.lock`, `.rune-pin.json` and the image of the `rune` CLI.
- **Do not run bare `rune pins sync`** — upstream `dev` moves and that would silently
  move the pin. If a pin change is intended, update all four places with an explicit
  `--rev`, then run `rune check --pins-only --wasm-bindgen-cli 0.2.129`.
- `wasm-bindgen-cli` must exactly match the locked `wasm-bindgen` (`0.2.129`).
- `scripts/install-rune-cli.sh` installs `rune` at the pinned rev; invoke `rune` from
  `$HOME/.cargo/bin` in non-interactive shells if needed.
- Rune helper scripts used by the app are vendored in `scripts/` (`web-build.sh`,
  `wasm-size-report.*`, `web-chunk-loader.mjs`, `ios-app`) from the pinned checkout.
  `ios-app` is extended locally with `--url-scheme` so iOS registers `marblejar`.
- Never pull `jspi` or `embedded-fonts` into the wasm build; keep the wasm feature
  list in `Cargo.toml` explicit (`json` is required by `rune::prefs`).

## Commands

```bash
# checks
cargo check --all-targets
cargo fmt --check
cargo clippy --workspace --all-targets
~/.cargo/bin/rune check --pins-only --wasm-bindgen-cli 0.2.129
RUNE_STRICT_KEYS=1 RUNE_VERIFY_MEMO=panic cargo test --workspace --all-targets

# headless snapshots / scene smoke (debug builds always include headless tooling)
cargo run -- --list-scenes
cargo run -- --scene shelf --snap /tmp/shelf.png --settle --size 1180x820
cargo run -- --scene room --snap /tmp/room.png --settle --size 420x860

# web build + browser smoke (dist/ uses relative URLs for /marble-jar/)
./scripts/build-web.sh dist
node scripts/smoke-web.mjs dist   # needs Playwright + Chromium; see CI for setup

# release metadata: Cargo.toml version and AndroidManifest versionName must agree
./scripts/version.sh
./scripts/version.sh --build-number

# iOS Simulator .app (macOS with Xcode)
./scripts/ios-app -p marble-jar --target sim --release --name "Marble Jar" \
  --display-name "Marble Jar" --bundle-id com.marblejar.app \
  --version "$(./scripts/version.sh)" --build-number "$(./scripts/version.sh --build-number)" \
  --icon assets/images/icon.png --url-scheme marblejar --out dist-ios

# Desktop bundles (host-bound: run each format on its own OS)
~/.cargo/bin/rune bundle --package marble-jar --bin marble-jar \
  --name "Marble Jar" --id com.marblejar.app --version "$(./scripts/version.sh)" \
  --icon assets/AppIcon.icns --format app-zip --out-dir dist-macos

# Android APK (needs Android SDK/NDK + aarch64-linux-android; ubuntu-latest CI provides them)
~/.cargo/bin/rune android build --release --abi arm64-v8a --out-dir dist-android
```

Run `cargo fmt` and the checks above before declaring any task done. There is no
Biome/TypeScript/npm app build and no Maestro harness.

## Code map

- `src/main.rs` — desktop/iOS binary entrypoint: sets app id/scheme, desktop
  single-instance guard, calls `app::start()`. `src/lib.rs` — cdylib/staticlib/rlib
  entrypoint: wasm `wasm_bindgen(start)` wrapper + `rune::android_main!`.
- `src/app.rs` — `AppSpec`, embedded fonts, all `State`, UI state machines, undo
  timers, web hash/deep-link hooks, Escape/Android predictive-back hooks, quit /
  visibility / rest persistence hooks, demo scenes, and headless tests.
- `src/model.rs` — serde ledger schema and all pure domain rules: people, chapters,
  marbles, 20-marble add-only chapter close, negative jars allowed, search/sort,
  weekly trend, tag breakdown, split. `src/dates.rs` — local Monday-week logic and
  date labels (English-only today). `src/braving.rs` — tags, glosses, guide/why copy.
- `src/storage.rs` — persistence adapter over `rune::prefs::Prefs::open("com.marblejar.app")`:
  one versioned JSON document under key `ledger`; fresh start on missing/corrupt/
  unknown schema; no import of legacy Expo keys (`mj:*`) or SQLite files.
- `src/theme.rs` — Lamplight colours, fonts (Bricolage Grotesque, Karla, Caveat
  SemiBold, Space Mono; embedded via `include_bytes!`), text styles and shadows.
  `src/components.rs` — marble dots, paper slips, tag field, meanings, field chrome.
- `src/shelf.rs` and `src/room.rs` — the two screens, each with a narrow (mobile/web)
  and wide (desktop, width >= 960) composition sharing the same state/handlers.
  `src/view.rs` — safe-area/keyboard-inset root and screen dispatch.
- `AndroidManifest.xml` + `android/res/` — Android package identity (`com.marblejar.app`),
  version code/name, launcher/adaptive icons, `marblejar` VIEW intent, Rune providers.
- `rune.toml` — dev patch paths, Android resources, bundle identity (`Marble Jar`,
  `com.marblejar.app`, icon/scheme). `web/index.html` + `public/` — hand-authored
  PWA shell (manifest, icons, dark palette, storage persistence request).
- `.github/workflows/` — `ci.yml` (checks/tests/web smoke + all-platform builds on
  main/dispatch), `pages.yml` (web deploy to GitHub Pages), `release.yml` (versioned
  bundles/APK attached to GitHub Releases). `docs/release.md` is the release guide.

## Behaviour rules worth remembering

- `JAR_CAPACITY = 20` (`src/model.rs`), `PAGE_SIZE = 20`, `UNDO_SECONDS = 5`.
- Negative counts are allowed (`− Broke one` at 0 never clamps); percentages clamp to 0.
- Chapters close **add-only**: only a `+1` marble that brings the live count to >= 20
  closes the current chapter and opens the next; removals/edits never close or reopen.
  The 20th marble flips the jar room to the new live chapter immediately.
- Undo is hide-then-cancel for 5 seconds (persist only after the deadline; leaving the
  screen abandons deletion). `Tx::wake_after_key` + the `poll` hook drive the countdown.
- Search changes the quick-composer target list; a sole filtered row auto-targets.
  Mandatory trimmed reason + BRAVING tag on adding/editing; untagged legacy rows only
  display. Seen flags and `last_tag` persist through Rune Prefs on every target.
- Web URLs use hash routes only: `#/` (shelf) and `#/person/<id>` (room), so reloads
  work under the Pages subpath `/marble-jar/`. Native deep links use
  `marblejar://person/<id>`. Android system Back arrives as Escape; keep both
  `on_key` and `on_back_gesture` wired.
- Desktop layout is adaptive, not a letterboxed phone column: the shelf pairs a
  utility rail with a two-column board grid; the jar room pairs a stage column with
  a stream column.

## Release and packaging rules

- Version source: bump `Cargo.toml` `[package].version` **and**
  `AndroidManifest.xml` `android:versionName` + `android:versionCode` together;
  `scripts/version.sh` asserts the two files agree. Android only upgrades in place
  when `versionCode` strictly increases.
- Keep app identity: name `Marble Jar`, id `com.marblejar.app`, URL scheme `marblejar`,
  web path `/marble-jar/`.
- Existing GitHub secrets (and only these) sign Android releases:
  `ANDROID_KEYSTORE_BASE64`, `KEYSTORE_PASSWORD`, `KEY_ALIAS`, `KEY_PASSWORD`,
  mapped to `RUNE_ANDROID_KEYSTORE`, `RUNE_ANDROID_STORE_PASS`,
  `RUNE_ANDROID_KEY_ALIAS`, `RUNE_ANDROID_KEY_PASS` in `release.yml`.
- Android ships `arm64-v8a` only: the pinned Rune rev fails to compile 32-bit
  `armeabi-v7a` (`rune-staging` buffer-size assertion), so do not re-add that ABI
  without moving the Rune pin and re-verifying all targets.
- No notarization, App Store/Play Store listings, or paid signing accounts. macOS
  bundles are ad-hoc signed; Windows ZIPs are unsigned; Linux ships tar.gz + deb.
- Web `dist` assets are relative-path and must stay compatible with Pages subpath
  serving; `web/index.html` is hand-written (no generated-by marker) and is copied in
  by `scripts/build-web.sh`.
