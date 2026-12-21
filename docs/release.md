# Releasing Marble Jar

Marble Jar ships from one Rune codebase to six targets: macOS, Windows and Linux
desktop bundles, Android APK, an iOS Simulator build, and the web/PWA on GitHub
Pages at `https://adikpb.github.io/marble-jar/`. There is no EAS, no OTA, no
notarization, no App Store / Play Store listing, and no paid signing account.

## Versioning

The version lives in two places and must stay in sync:

1. `Cargo.toml` → `[package].version`
2. `AndroidManifest.xml` → `android:versionName` and `android:versionCode`

`./scripts/version.sh` verifies the two `versionName` values match and prints
the release version (`./scripts/version.sh --build-number` prints the Android
`versionCode`, also used as the iOS `CFBundleVersion`).

Before cutting a release, bump **both** fields. Android refuses to install an
APK whose `versionCode` is not higher than the installed build, so always
increment `versionCode` when shipping Android. Keep the Git tag equal to
`v<version>` (for example `v1.4.0`).

Bundle identity used everywhere: name **Marble Jar**, id **com.marblejar.app**,
URL scheme **marblejar** (`marblejar://person/<id>`), web path **/marble-jar/**.

## Automated workflows

- **`ci.yml`** — runs on pull requests, pushes to `main`, and manual dispatch.
  Checks formatting, pins, clippy, unit/headless tests (`RUNE_STRICT_KEYS=1`,
  `RUNE_VERIFY_MEMO=panic`), headless scene snapshots, the web release build with
  Playwright smoke, and on `main`/dispatch also builds the Android APK, the iOS
  Simulator `.app`, and desktop bundles on macOS, Windows and Linux.
- **`pages.yml`** — on pushes to `main`/dispatch, builds the web release with
  `scripts/build-web.sh dist` and deploys it to GitHub Pages. The app uses only
  relative asset URLs and hash routes, so it works under `/marble-jar/`.
- **`release.yml`** — runs on tags matching `v*` and on manual dispatch. It
  verifies the tag matches `scripts/version.sh`, builds every artifact, and
  creates (or updates) the GitHub Release for `v<version>`, attaching:
  - `marble-jar-macos-aarch64.app.zip` — ad-hoc-signed macOS app
  - `marble-jar-windows-x86_64.zip` — portable Windows app
  - `marble-jar-linux-x86_64.tar.gz` and `marble-jar_<version>_x86_64.deb`
  - `marble-jar-arm64-v8a.apk` — signed release APK (arm64-v8a)
  - `marble-jar-ios-simulator.zip` — iOS Simulator `.app` (no device signing)
  - `marble-jar-web.zip` — static web build

### Android signing secrets

`release.yml` uses the four repository secrets that have always signed Marble Jar
(decoded and mapped to Rune's environment variables in the workflow):

| Repository secret         | Rune environment variable                        |
| ------------------------- | ------------------------------------------------ |
| `ANDROID_KEYSTORE_BASE64` | `RUNE_ANDROID_KEYSTORE` (decoded to a temp file) |
| `KEYSTORE_PASSWORD`       | `RUNE_ANDROID_STORE_PASS`                        |
| `KEY_ALIAS`               | `RUNE_ANDROID_KEY_ALIAS`                         |
| `KEY_PASSWORD`            | `RUNE_ANDROID_KEY_PASS`                          |

The keystore is the stable release key: keeping the same key and a higher
`versionCode` lets existing installs upgrade in place (fresh Rune storage uses a
new `rune.prefs.com.marblejar.app` entry and ignores the old Expo data). Back up
the keystore: losing it forces a new application id or an uninstall. The CI-only
Android job builds a debug-signed release APK for verification and is not a
release artifact.

### Desktop notes

`rune bundle` is host-bound — each OS package is built on its own runner:

- **macOS** (`macos-latest`, arm64): `--icon assets/AppIcon.icns --format app-zip`,
  ad-hoc signed by default. Downloaders may need right-click → Open or to remove
  the quarantine attribute; no notarization is configured.
- **Windows** (`windows-latest`): `--icon assets/images/icon.png --format win-zip`,
  unsigned (SmartScreen may warn).
- **Linux** (`ubuntu-24.04`): `--icon assets/images/icon.png --format tar-gz,deb`;
  runtime needs `libxkbcommon0` and `libwayland-client0`. Build needs
  `libxkbcommon-dev` and `libwayland-dev`.

## Local builds

Versions of the exact commands are in `AGENTS.md`. Quick reference:

```sh
# Checks and tests
./scripts/install-rune-cli.sh
~/.cargo/bin/rune check --pins-only --wasm-bindgen-cli 0.2.129
RUNE_STRICT_KEYS=1 RUNE_VERIFY_MEMO=panic cargo test --workspace --all-targets

# Web (relative URLs; serve dist/ under /marble-jar/)
./scripts/build-web.sh dist

# iOS Simulator .app (macOS + Xcode; URL scheme registered via --url-scheme)
./scripts/ios-app -p marble-jar --target sim --release \
  --name "Marble Jar" --display-name "Marble Jar" --bundle-id com.marblejar.app \
  --version "$(./scripts/version.sh)" --build-number "$(./scripts/version.sh --build-number)" \
  --icon assets/images/icon.png --url-scheme marblejar --out dist-ios

# Desktop bundle on the host OS
~/.cargo/bin/rune bundle --package marble-jar --bin marble-jar \
  --name "Marble Jar" --id com.marblejar.app --version "$(./scripts/version.sh)" \
  --icon assets/AppIcon.icns --format app-zip --out-dir dist-macos

# Android release APK (SDK/NDK required; CI provides them)
~/.cargo/bin/rune android build --release --abi arm64-v8a --out-dir dist-android
```

To build a signed Android APK locally, export the same four `RUNE_ANDROID_*`
variables listed above and pass `--keystore`/credentials or rely on the env vars.
Without them `rune android build` falls back to a generated debug keystore.

## Rolling a release

1. Bump `Cargo.toml` version and `AndroidManifest.xml` `versionName`/`versionCode`.
2. Run `./scripts/version.sh` and the local checks; ensure CI is green on `main`.
3. Tag and push `git tag v<version> && git push origin v<version>`, or dispatch
   the **Release** workflow (which creates the tag at the dispatched commit when
   it does not exist yet).
4. Confirm the GitHub Release has all six artifact groups attached, and the
   **Deploy web to GitHub Pages** workflow has published `/marble-jar/`.

## Platform-specific notes

- **Web/PWA**: `web/index.html` is hand-authored (no generated-by marker);
  `scripts/build-web.sh` copies it plus `public/manifest.json` and `public/icons/`
  into `dist/` after `scripts/web-build.sh` produces `app.js`/`app_bg.wasm`.
  `scripts/smoke-web.mjs` serves `dist/` under `/marble-jar/` and runs the
  Playwright flow. The page requests persistent storage at startup.
- **iOS**: standalone `.app` via `scripts/ios-app` (no Xcode project). The vendored
  script adds `--url-scheme` to emit `CFBundleURLTypes` for `marblejar`. Only
  Simulator builds are verified/bundled; no device signing or TestFlight.
- **Android**: package/version/icon/intent filter live in `AndroidManifest.xml`;
  adaptive icon resources live in `android/res/` (passed via `rune.toml [android]`).
  The APK targets `arm64-v8a` only: the pinned Rune rev's `rune-staging` has a
  compile-time buffer-size assertion that fails on 32-bit ARM (`armeabi-v7a`), so
  shipping 64-bit ARM is the supported Android target.
- **Desktop menus/windows**: `App::standard_menus()` provides standard Edit/Window
  shortcuts; single-instance and URL scheme are set in `src/main.rs`; window is
  1180×820 with 720×520 minimum and adapts at 960px width.
