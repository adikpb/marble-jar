# Rune navigation, windows and deep-link mechanics

Research for [04-navigation-and-windows](../../.scratch/port-to-rune/issues/04-navigation-and-windows.md), resolving the
navigation/windows/deep-link questions for the Marble Jar → Rune port.

**Primary source inspected:** shallow, read-only checkout of upstream `anomalyco/rune` at
`f85b8761abf261c819c10afff7b62bea31266841` (the `dev` head). All `path:line` citations below are
relative to that checkout; docs live at repo root (`README.md`, `WEB.md`, `ANDROID.md`, `IOS.md`,
`crates/rune/README.md`). Code in fenced blocks is condensed from the cited docs/source and is
meant as a concrete shape, not compiled here.

## TL;DR — recommendation-shaped facts for Marble Jar

- Rune has **no router and no navigation stack abstraction**. An app is one owned state `S` plus a
  pure `view(&S, &mut Cx<S>) -> El`; "screens" are branches inside `view` (`README.md:26-40`,
  `REACT.md:9-13`). Model shelf → jar room as `enum Screen { Shelf, Room(PersonId) }` on `S` in a
  **single window**, not a second `App::window`/page/route.
- **Back affordances are yours to draw** on all targets (Rune has no built-in nav bar). Map them
  per target:
  - **Web:** browser Back/Forward via history (`Cx::current_url`, `Tx::push_url`,
    `App::on_url_change`) — use a **hash route** (`#/person/<id>`) under GitHub Pages so reload and
    deep links work with the stock generated `index.html` (see Web below).
  - **Android:** system Back reaches Rune as `Key::Escape` first; intercept it (or use predictive
    back `App::on_back_gesture`) to leave the jar room → shelf. If nothing consumes Back on the
    root page, Android itself moves the task to the background (Rune doesn't quit).
  - **iOS:** no system Back; in-app Back button only. `App::on_back_gesture` is Android-only.
  - **Desktop:** in-app Back button and/or `Escape` (via `App::on_key`), plus normal window
    close/quit.
- **Deep links:** `App::on_open_url` covers macOS, Windows, Linux, iOS, Android — **never web**
  (`crates/rune-host/src/app/hooks.rs:373-395`). Web deep links are just the page URL
  (`current_url` / `on_url_change`). Scheme registration is per-platform (see Deep links).
- Single-window lifetime on desktop is the default: closing the only window ends the app; set
  `AppSpec { title: "Marble Jar", size, min_size, .. }` and optionally `App::standard_menus()`
  rather than building custom window chrome.

## 1. Screens: single-window state vs windows / page stacks

- **One owned state, one view** (`crates/rune/README.md:84-108`, `README.md:26-40`). Handlers
  mutate `&mut S`; the view re-runs. No hook instances, no local component state (`REACT.md:11-17`).
- **Multiple windows / pages exist but are a different feature:**
  - `App::window(T: WindowSpec<T>)`, `rune::open_window(WindowSpec<S>)`, `rune::run_windows`:
    multiple **independent-state** windows (`crates/rune/README.md:341-344`,
    `ELECTRON.md:15`, `crates/rune-host/src/window/spec/erased.rs:24`, `crates/rune-host/src/app.rs:582`).
  - `App::shared_window(SharedWindowSpec<S>)`, `Tx::open_shared_window(spec)`,
    `AppHandle::open_shared_window`: secondary windows over the **same** `S`, with their own view
    fn, retained tree, focus, clocks and a11y tree (`crates/rune/README.md:342-345`,
    `crates/rune-el/src/el/tx/window.rs:784-799`, `docs/api-index.md:1950`).
  - `WindowSpec::new(key, AppSpec)` / `SharedWindowSpec::new(key, title, size, view)` are keyed
    (`"main"` is the default key; `Cx::window_key()` tells a shared view which window it is
    building for — `docs/api-index.md:1364`).
- **What `App::window` / `open_window` mean per target:**
  - **Desktop:** real native OS windows (independent state, own retained tree; winit hosts).
  - **Android:** an **in-activity full-screen page stack** — slot 0 is the root window from
    `App::try_run`; `App::window` / `open_window` pages stack full-screen above it, hidden/closed
    slots stay retained (`crates/rune/src/platform/android/stack.rs:67-75`,
    `ANDROID.md:10`). Back pops the top page (see §2).
  - **Web:** in-canvas windows/overlays composited over the main canvas (draggable title bars,
    resize handles, close buttons) — `WEB.md:975-986`, `changelog/unreleased/2026-12-09-web-in-canvas-windows.md:1`.
  - **iOS:** the standalone host is a single full-screen `UIWindow` hosting `RuneView`
    (`IOS.md:30-32,42-243`); no page-stack mention in `IOS.md` or `crates/rune/src/platform/ios/`.
- **Verdict for Marble Jar:** a second window/page would buy nothing, and would force per-target
  Back/close handling (Android page pop + `on_close_request`, web in-canvas window chrome). One
  window + `Screen` state is the idiomatic Rune shape and matches the map's single-column mobile /
  adaptive desktop layout (map notes: "Desktop layout").

## 2. Back affordances and Escape / hardware Back consumption

### Key routing (all targets) — the order that decides who "owns" Escape

`crates/rune/README.md:303-337` ("Key routing") lists the full dispatch order. Relevant steps:

1. Active IME preedit: `Return`/`Escape` stay in the input method.
2. `App::on_key_capture` (window-wide capture, skipped during IME composition).
3. Active `El::key_layer` / `El::key_layer_up`.
4. `El::on_key_preview` (outermost-first to focused).
5. `El::on_key` / `El::on_key_any` (innermost-first bubble from focus; skipped when a text field
   has focus).
6. Default button.
7. Field `on_input_key` and **popovers**: unmodified `Escape` closes the topmost `El::on_escape`
   surface not behind a modal (`crates/rune-el/src/el/focus/modal.rs:85-95`). A focused `TextEdit`
   consumes `Escape` to blur (unless composing, extra carets, popover or modal claims it):
   `crates/rune/README.md:298-301`, `crates/rune-edit/src/input.rs:289-292,340`,
   `crates/rune-edit/src/multi_caret_tests.rs:136-142`.
8. **Unfocused `App::on_key`** (runs when `tx.focused()` is `None`).
9. Built-in focus navigation: **`Escape` dismisses the active modal** (whole-window or
   `.modal_scope(host)`) (`crates/rune-runtime/src/runtime/input/focus/keys.rs:488-498`); Tab /
   Shift+Tab move focus; arrows drive sliders/groups; Space activates; Return activates
   `press_on_return` controls.
10. Focused `TextEdit` editing.
11. Focused `App::on_key` fallback (keys the focused control passed up).
12. Selectable-text copy.
13. PageUp/PageDown/Home/End viewport paging.

**Gotcha:** the documented order puts unfocused `App::on_key` (step 8) _before_ built-in modal
Escape dismissal (step 9). A screen-back handler in `App::on_key` must therefore decline Escape
while one of the app's modals is open (check your own state). When focus is inside a modal or a
text field, their handlers consume Escape before the step-11 `App::on_key` fallback runs. Popover
`El::on_escape` surfaces (step 7) win over `App::on_key` in either focus case.

Modal/popover API: `El::modal(click_outside, dismiss)` / `El::modal_tx(..)` /
`El::modal_trap()` trap focus and make the background inert; `El::on_escape(f)` is the light-dismiss
popover hook (topmost live surface wins; one behind an open modal doesn't hear it); pair with
`El::focus_return(trigger)` / `.autofocus()` (`crates/rune-el/src/el/focus/modal.rs:56-100`,
`REACT.md:25,101`).

### Android hardware Back / predictive back

- System Back **always routes `Key::Escape`** first (`ANDROID.md:51`). Consumed (modal/panel close,
  focused text field blur, drag cancel, or an app `on_key` returning `true`) → stays in the
  Activity; unconsumed → Android leaves the Activity (`RuneActivity.onUnhandledBack`:
  `moveTaskToBack(true)` for a task-root Activity so runtime/state survive launcher re-entry, else
  `finish()` — `crates/rune/android/src/main/java/dev/rune/RuneActivity.kt:613-638`).
- With **stacked pages** (`App::window`/`open_window`), a committed Back that no Escape handler
  consumed consults the page's **`App::on_close_request`** (defer keeps the page), otherwise pops
  the top page and runs `on_close`; root page unconsumed → `BackOutcome::Unhandled` → Android goes
  back (`crates/rune/src/platform/android/stack.rs:448-541`).
- **Predictive back** (Android 14+ `OnBackAnimationCallback`, `Committed` fallback on older):
  `El::on_back_gesture(|s, ev, tx| -> bool)` / `App::on_back_gesture(f)`
  (`BackGestureEvent::{Started { touch_y, edge }, Progressed { progress, touch_y, edge }, Cancelled, Committed}`,
  `BackSwipeEdge::{Left, Right}`). Handlers are walked topmost-first, then the app hook; returning
  `true` consumes and suppresses Escape/page-pop/system-back fallback
  (`crates/rune-core/src/back_gesture.rs:4-51`, `crates/rune-el/src/el/focus/modal.rs:100-150`,
  `crates/rune-host/src/app/hooks.rs:162-186`,
  `crates/rune-runtime/src/runtime/input/focus/back_gesture.rs:1-16`).
- **When Rune intercepts Back at all:** `RuneActivity` only registers `OnBackInvokedCallback` /
  `OnBackAnimationCallback` while `has_back_gesture_handler()` is true — i.e. there is a poppable
  stacked page, an `on_back_gesture` handler (app or enabled element), an active modal, a live
  `El::on_escape` surface, or a focused text input
  (`crates/rune/src/platform/android/stack.rs:412-422`, tests
  `crates/rune/src/platform/android/back_gesture_tests.rs:455-476,487-490`). **A focused button
  does not count**: the tests explicitly show a plain root with a focused button still lets Android
  play its native back-to-home animation. So a state-driven jar room that wants Back → shelf
  **must install a handler** (`App::on_key` Escape branch and/or `App::on_back_gesture`), or
  Android Back will background the app from inside the room.
- Recommended Android mapping for a state view:

  ```rust
  // On the app: Android predictive back (and Committed fallback on older Android).
  .on_back_gesture(|s, ev, _tx| match ev {
      BackGestureEvent::Started { .. } | BackGestureEvent::Progressed { .. } => s.screen.is_room(),
      BackGestureEvent::Cancelled => true,
      BackGestureEvent::Committed if s.screen.is_room() && !s.modal_open => {
          s.screen = Screen::Shelf; // leave the jar room
          true
      }
      BackGestureEvent::Committed => false, // let Escape / system Back proceed
  })
  // Plus an Escape handler so hardware Back (routed as Escape) and desktop Escape share one path.
  // (AppSpec::on_key: fn(&mut S, &KeyEvent, &mut Tx) -> bool; guard modals as noted above.)
  ```

  Note the first Back with a focused text field (quick composer, search) **blurs the field**;
  a second Back leaves the room. With a modal or popover open, Back closes it first.

### iOS

- No system Back button or swipe-back; Rune's back-gesture dispatch is documented as Android 14+
  (`crates/rune-host/src/app/hooks.rs:166-168`). Navigation is whatever the view draws
  (provide an explicit Back control in the jar room; keep touch targets ≥ 44 pt per `IOS.md:179-183`).
- Use `Cx::safe_area()` (top/right/bottom/left) and reserve `bottom.max(cx.keyboard_inset())`
  for the soft keyboard (`IOS.md:179-183`; `examples/ios-hello/src/lib.rs:1-45`).
- Entry point: `rune::run` / `App::run` uses `RuneIosAppDelegate` + `RuneIosSceneDelegate`; embedded
  hosts use `rune::ios::view` / `view_app` (`IOS.md:30-32,115-177`).
- VoiceOver escape dismissal / three-finger paging is wired in the iOS a11y bridge (`IOS.md:26`).

## 3. Web routing, history, and GitHub Pages subpath

### APIs

| API                                                              | Behaviour                                                                                                                                                                                                                                                                                                                       | Source                                                                                                                                                  |
| ---------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `Cx::current_url() -> Option<&str>`                              | `window.location.href` on web, **seeded at startup before frame 1** (deep links), stays in sync across `popstate`, `hashchange`, `Tx::push_url`, `Tx::replace_url`. Views/memos reading it rebuild automatically. `None` on native.                                                                                             | `crates/rune-el/src/runtime/cx/window.rs:115-132`, `WEB.md:824`                                                                                         |
| `rune::web::current_url() -> Option<String>`                     | Same outside a view (e.g. inside `App::init`/state constructor).                                                                                                                                                                                                                                                                | `crates/rune/src/platform/web.rs:126-135`, `WEB.md:824`                                                                                                 |
| `App::on_url_change(fn(&mut S, &str, &mut Tx))`                  | Runs on Back/Forward (`popstate`) or fragment change (`hashchange`) with the new **absolute** URL. Dedups `popstate`+`hashchange` pairs; genuine same-URL `popstate` (history guard entries) **is** forwarded. Ignored on live native; headless: `Runtime::notify_url_change` / `notify_popstate`.                              | `crates/rune-host/src/app/web.rs:443-461`, `crates/rune/src/platform/web/platform.js:699-730`, `WEB.md:825`                                             |
| `Tx::push_url(&str) -> Result<(), OpenUrlError>` / `replace_url` | `history.pushState` / `replaceState` (relative path/query/fragment or same-origin http(s) URL); updates `Cx::current_url()` **without re-firing `on_url_change`**; rejects malformed/non-HTTP/cross-origin. Safe no-op on live native; headless updates `Runtime::current_url` and records in `Runtime::take_history_requests`. | `crates/rune-el/src/el/tx/window.rs:360-395`, `WEB.md:826`, `crates/rune/src/platform/web/platform.js:621-680`                                          |
| `Tx::history_back()` / `rune::web::history_back()`               | `window.history.back()`; headless `Runtime::take_history_back_requests`.                                                                                                                                                                                                                                                        | `crates/rune-el/src/el/tx/window.rs:397-402`, `crates/rune/src/platform/web.rs:164-167`                                                                 |
| `App::same_tab_router(impl Fn(&str) -> bool + 'static)`          | For `Tx::open_url_same_tab` / `rune::web::open_url_same_tab` links only: receives the absolute URL on the page's own origin; return `true` when handled (you pushState + update state), `false`/other origins fall through to `location.assign`.                                                                                | `crates/rune-host/src/app/web.rs:434-441`, `WEB.md:812-821`, `crates/rune/src/platform/web.rs:107-123`                                                  |
| `Tx::open_url_same_tab(url)`                                     | Like `open_url` but on web replaces this page (router first, else `location.assign`); relative URLs resolve against the page; native opens as `open_url`.                                                                                                                                                                       | `crates/rune-el/src/el/tx/window.rs:347-358`                                                                                                            |
| `Runtime` test hooks                                             | `set_current_url`, `notify_url_change`, `notify_popstate`, `take_history_requests`, `take_history_back_requests`, `Runtime::back_gesture`.                                                                                                                                                                                      | `docs/api-index.md:230-233,780-790`, `crates/rune-runtime/src/runtime/api/settings.rs:780-790`, `crates/rune-runtime/src/runtime/api/motion.rs:378-389` |

Headless runs resolve relative history URLs against `Runtime::current_url` using the same
pure-Rust resolver as the web build (`crates/rune-runtime/src/runtime/frame/host_bridge.rs:108-146`,
`crates/rune/src/platform/web_math/history.rs:127-190`).

### Relative URL resolution — the `/marble-jar/` subpath trap

Both the browser shim (`new URL(url, currentUrl)` — `crates/rune/src/platform/web/platform.js:635-647`)
and the Rust resolver follow standard URL semantics (tests at
`crates/rune/src/platform/web_math/history_tests.rs:29-80`):

- `/person/42` resolves against the **origin root** → `https://user.github.io/person/42` — it
  **drops `/marble-jar/`**.
- `?tab=x` / `#frag` keep the current path and query.
- `person/42` resolves relative to the **current directory** (`.../marble-jar/` → `.../marble-jar/person/42`;
  but from `.../marble-jar/person/7` a sibling `person/42` becomes `.../marble-jar/person/person/42`).

So never call `tx.push_url("/person/42")` in a Pages subpath app. Safe shapes:

1. **Hash route (recommended for GitHub Pages):** `tx.push_url("#/person/42")` — fragment-only
   targets keep the document path `/marble-jar/` (`history.rs:152-160`); parse the fragment from
   `current_url()`. Works at any base path, on reload, with the stock generated `index.html`, and
   with no server rewrite.
2. **Query route:** `?person=42` — also keeps `/marble-jar/`.
3. **Path route with an explicit base:** capture the app base (the path directory of the first
   `current_url()`, e.g. `https://user.github.io/marble-jar/`) and push
   `format!("{base}person/{id}")`. This needs a GitHub Pages **404 fallback** plus `<base>` (next).

### Reload and GitHub Pages behavior

- `scripts/web-build.sh PACKAGE` (run from the app workspace; options `--out DIR`, `--no-html`,
  `--split`, `--opt`, `--dev`, `--watch`, … — `scripts/web-build.sh:1-63`) emits **one**
  `index.html` plus `app.js`, `app_bg.wasm`, etc.
- The generated `index.html` references assets **relatively** (`./app.js?v=…`, `./app_bg.wasm?v=…`
  — `scripts/web-build.sh:356-364,386-412`; it has a `<title>Rune</title>` that the runtime
  replaces with `AppSpec::title` — `WEB.md:988`). It carries a marker comment
  `<!-- generated by rune web-build.sh: delete this line to keep your own edits -->`; if you
  replaced `index.html` with your own (marker removed), subsequent builds keep it
  (`scripts/web-build.sh:278,3319-3326`). `--no-html` skips writing it at all.
- GitHub Pages has **no SPA rewrite**: a request for `/marble-jar/person/42` returns the Pages 404
  page unless you ship `404.html` (a copy of `index.html`). Even then, because asset URLs are
  relative, the 404-served document at `/marble-jar/person/42` would request
  `/marble-jar/person/app.js` → 404. A custom `index.html` with `<base href="/marble-jar/">`
  (plus a `404.html` copy, e.g. in the Pages workflow) fixes that — but **hash/query routes avoid
  the whole problem** with the stock page.
- Rune ships no service worker manifest/precache in `web-build.sh`; a `rune::web::service_worker`
  module and `App::on_service_worker_update` exist for opt-in update handling
  (`crates/rune/src/lib.rs:729-733`, `crates/rune-host/src/app/web.rs:463-475`; see the separate
  web PWA shell ticket). Nothing in `web-build.sh` emits a `manifest.webmanifest` or SW file.
- **Reload persistence:** state must live in web storage; `App::on_quit` runs synchronously on
  `pagehide` (tab close, reload, navigation away, bfcache) and on programmatic quit, so flush
  there (`WEB.md:340`, `crates/rune-host/src/app/hooks.rs:255-275`). `Tx::set_confirm_leave(true)`
  / `App::confirm_leave` opt into the browser "Leave site?" prompt if needed
  (`crates/rune-host/src/app/hooks.rs:270-274`; not needed when saves are immediate).

### Concrete web shape (hash route, single source of truth in `S`)

```rust
// Startup: initial URL is already readable on frame 1.
let initial_screen = match rune::web::current_url().as_deref().and_then(parse_hash) {
    Some(id) => Screen::Room(id),
    None => Screen::Shelf,
};

App::new(AppSpec { /* title, size, min_size, .. */ })
    // Browser Back/Forward or manual hash edit:
    .on_url_change(|s, url, tx| {
        s.screen = parse_person_fragment(url)      // "#/person/42" -> Room(42), else Shelf
            .filter(|id| s.people.contains(*id))   // stale/deleted id -> shelf
            .map_or(Screen::Shelf, Screen::Room);
        tx.instant();
    })
    .run();

// Opening jar room from the shelf (button press handler):
fn open_person(s: &mut State, id: PersonId, tx: &mut Tx) {
    s.screen = Screen::Room(id);
    #[cfg(target_arch = "wasm32")]
    { let _ = tx.push_url(&format!("#/person/{id}")); } // does NOT re-fire on_url_change
    #[cfg(not(target_arch = "wasm32"))]
    let _ = tx;
}

// In-app Back control (jar room header):
fn go_back(s: &mut State, tx: &mut Tx) {
    s.screen = Screen::Shelf;
    #[cfg(target_arch = "wasm32")]
    { let _ = tx.replace_url("#/"); } // or tx.history_back() if the entry came from push_url
    #[cfg(not(target_arch = "wasm32"))]
    let _ = tx;
}
```

(For a person that no longer exists, normalize the URL with `replace_url` rather than `push_url` so
Back doesn't re-enter a dead route. `Cx::current_url()` is also usable directly in `view` — the
view rebuilds when it changes — but keeping `screen` in `S` avoids duplicating the selection
logic on desktop/mobile where `current_url` is `None`.)

### `same_tab_router` in one line

Only needed if the app renders actual link elements / calls `Tx::open_url_same_tab(href)`; then
`.same_tab_router(|href| { /* parse href, set state, push/replace, */ true })`. A normal button
calling `tx.push_url` does not involve it (`crates/rune-host/src/app/web.rs:434-441`).

## 4. Deep links and custom scheme (`marblejar://`)

- Handler: `App::on_open_url(fn(&mut S, &str, &mut Tx))`. The string is passed through **raw**;
  parse/validate it yourself (e.g. `marblejar://person/<id>` → check person exists → `Room`, else
  shelf). Runs before the first frame for a launch-time link ("bringing a window forward is up to
  the app" on desktop) and in a normal update transaction while running
  (`crates/rune-host/src/app/hooks.rs:373-395`). Not called on web or headless-native other than
  the listed targets; headless scripts can deliver it (`crates/rune-shell/src/open_url/incoming.rs:1-39`).
- **Desktop (all three OSes):**
  - Call `rune::url_schemes(["marblejar"])` first in `main` so only arguments on your scheme are
    treated as links (Windows/Linux; no-op elsewhere). Then `rune::single_instance(APP_ID)` before
    opening a window; it returns `false` in a secondary launch after forwarding the link (or
    activating the running window) — return immediately. See
    `examples/electron-port/src/main.rs:28-61,96` (`deep-link` scene), `desktop.rs:190-193`,
    `crates/rune-shell/src/open_url/instance.rs:29-90,134-165`.
  - macOS: the `.app` bundle must declare `CFBundleURLTypes`; `scripts/mac-app --scheme <scheme>`
    writes `CFBundleURLSchemes` and registers with `lsregister -f` (`scripts/mac-app.md:40-60`).
    macOS delivers `open`/browser links to the running instance itself.
  - Windows: links arrive as launch arguments and via `single_instance`; the scheme registration
    in `HKEY_CURRENT_USER\Software\Classes\<scheme>` is done by an installer or at runtime with
    `AppHandle::register_url_scheme` / `claim_url_scheme` (supported on bundled macOS 12+ and
    Windows HKCU; `UrlSchemeError::Unsupported` on Linux and unbundled macOS — `ELECTRON.md:60`,
    `crates/rune-host/src/app/handle.rs:398-424`).
  - Linux: launch args, `single_instance` pipe/socket, and `org.freedesktop.Application.Open`
    (`instance.rs:29-60`).
- **Android:** register `App::on_open_url` in Rust and add an `ACTION_VIEW` `<intent-filter>` with
  `<data android:scheme="marblejar" />`, `android:exported="true"`,
  `android:launchMode="singleTask"` (or `singleTop`), on `dev.rune.RuneActivity`
  (`ANDROID.md:177-208`). Cold launch is delivered only when `savedInstanceState == null`
  (rotation doesn't replay); intents with `FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY` are ignored;
  warm launches go through `onNewIntent` (even repeated same URLs). Test:
  `adb shell am start -a android.intent.action.VIEW -d "marblejar://person/7"`.
- **iOS:** custom schemes and universal links are delivered into `App::on_open_url` from
  `RuneIosAppDelegate` / `RuneIosSceneDelegate` / embedded `RuneView`
  (`IOS.md:33-35`). Declare the scheme in `Info.plist` (`CFBundleURLTypes`; `scripts/ios-app`
  supports `--info-plist`, `IOS.md:87`).
- **Naming note:** map note 11 fixes slug/scheme `marble-jar`, while this ticket's example uses
  `marblejar://`. Both are valid URI schemes; the registration mechanics above are identical —
  ticket 09 ("Navigation and history model decision") should pick one string and reuse it
  everywhere (bundle `CFBundleURLSchemes`, Android `<data android:scheme>`, `url_schemes([...])`,
  parser).
- Rune's `open_url` APIs refuse `marblejar:` as an _outbound_ `Tx::open_url` target (only
  `http:`/`https:`/`mailto:`) — custom scheme links are inbound only
  (`crates/rune-el/src/el/tx/window.rs:334-345`).

## 5. Desktop window behaviour

- **Initial window:** `AppSpec { title, size: (w, h), min_size: Option<(f32, f32)>, init, view, .. }`
  — `min_size: None` means the smallest user-resizable window is **420×400 points**; set
  `min_size: Some((w, h))` explicitly for the adaptive desktop layout
  (`crates/rune-host/src/app/spec.rs:9-23`; example `examples/electron-port/src/main.rs:52`
  uses `min_size: Some((560.0, 380.0))`).
- **Portable options:** `App::window_options(WindowOptions::default().resizable(true).min_size((w, h)).max_size(..))`
  — fields: `transparent`, `borderless`, `click_through`, `always_on_top`, `visible`, `position`,
  `physical_size`, `min_size`, `max_size`, `resizable`, plus `.macos(..)`/`.windows(..)`/`.linux(..)`
  (`crates/rune-host/src/window/spec/options.rs:65-167`,
  `crates/rune-host/src/app/options/window_policy.rs:233-238`). `WindowSpec::from_app` inherits the
  app's options (`crates/rune-host/src/window/spec.rs:88-99`).
- **Runtime changes:** `Tx::set_window_size_limits(min, max)`, `Tx::resize_window((w, h))`,
  `Tx::resize_window_instant`, `Tx::center_window`, `Tx::set_title(..)` (`crates/rune-el/src/el/tx/window.rs:149-154,435-455,539-584`;
  `docs/api-index.md:1402,1639,1708,1717`).
- **Title:** starts as `AppSpec.title` ("Marble Jar"); `Tx::set_title` can change it later but
  keep the brand name fixed (map: fixed copy). On web the document title follows `AppSpec::title`
  (`WEB.md:988`).
- **Close / quit:**
  - A single-window app ends when its last main window closes; `App::keep_running()` keeps the
    event loop alive without windows (tray/background apps only — not needed here).
    `App::windowless()` starts with no window (`crates/rune-host/src/app/run.rs:229-254`,
    `crates/rune-host/src/app/hooks.rs:255-265`).
  - `App::on_close_request(|s, tx| -> CloseResponse)` intercepts **user** close (close button,
    Alt+F4, Window › Close, unhandled macOS ⌘W, custom caption close): return
    `CloseResponse::Defer` to keep open, `CloseResponse::Close` to proceed; programmatic
    `Tx::close_window()` bypasses it (`crates/rune-host/src/app/hooks.rs:210-245`,
    `crates/rune-el/src/el/tx/window.rs:74-79`). Not needed if saves are immediate.
  - `App::on_close` runs whenever a window closes; `App::on_quit` runs once in each open window
    when the app starts to quit (last window closing, ⌘Q/Dock, Windows logoff, **and on web** the
    browser `pagehide`) — flush state there (`crates/rune-host/src/app/hooks.rs:250-275`).
  - `App::on_quit_request(|s, tx| -> QuitResponse)` intercepts app-level quits (macOS Dock Quit /
    ⌘Q / logout, Windows/Linux equivalent, programmatic `Tx::request_quit`, web `request_quit*`)
    (`crates/rune-host/src/app/quit_request.rs:70-128`).
  - `Tx::quit()` / `AppHandle::quit()` quit directly (`docs/api-index.md:1587`).
- **Placement persistence (optional):** `App::on_placement(|s, WindowPlacement, tx| -> bool)`
  (coalesced at idle; **native windows only** — never web/headless) + `App::window_placement(saved)`
  to reopen at that spot; `WindowPlacement` carries `position`, `content_position`, `content_size`,
  `scale`, `maximized`, `minimized`, `full_screen`, `restore`, `display`, `work_area`
  (`crates/rune-host/src/window/placement.rs:150-190,246-250`,
  `crates/rune-host/src/window/spec/display.rs:258-283`). `App::centered()` and
  `App::logical_position(..)` set initial placement. Only add if product wants remembered window
  size/position; skip otherwise.
- **Multi-window** is not needed for two screens (see §1). If ever used, note closing one window
  while others remain does not trigger app quit, and `on_quit_request` is skipped for that close
  (`crates/rune-host/src/app/quit_request.rs:77-78`).
- **Menus, shortcuts, focus:**
  - `App::standard_menus()` adds macOS Edit (Undo/Redo/Cut/Copy/Paste/Select All) + Window
    (Minimize ⌘M, Close ⌘W); no Quit item; key equivalents still route to Rune controls/text fields
    first, and unhandled ⌘W/⌘M close/minimize the window (so `on_close_request`/`on_close` apply)
    (`crates/rune-host/src/app/options/window_policy.rs:160-198`). Custom items:
    `App::menu_item(MenuItem::…)`, `Tx::popup_menu` for context menus (`crates/rune/README.md:348-351`,
    `examples/electron-port`).
  - In-window key handlers: `AppSpec::on_key` (unhandled keys), `App::on_key_capture`
    (window-wide before focus), `App::keymap(Keymap)` (declarative, opt-in), `El::on_key` /
    `El::on_key_preview`, `El::key_layer` (`crates/rune-host/src/app/keymap.rs:15`,
    `docs/api-index.md:1885`, `crates/rune/README.md:303-337`).
  - `App::global_shortcut(accelerator, handler)` is for **OS-wide** shortcuts (register at startup;
    `crates/rune-host/src/app/shortcuts.rs:18`, `docs/api-index.md:1816`) — not needed for in-app
    shortcuts like Escape/Back, which use key routing.
  - `App::on_focus(|s, focused, tx|)` fires on native focus transitions
    (`crates/rune-host/src/app/hooks.rs:46`). `App::inhibit_shortcuts` (default `false`) only
    matters for games/consoles that want system shortcuts (`docs/api-index.md:1835`).
  - Adaptive layout: read `cx.window_size()` (available first pass; views/memos rebuild when it
    changes — `crates/rune-el/src/runtime/cx/window.rs:133-161`), or `cx.window_width()` /
    `cx.window_height()` to keep resize on the fast path.
  - Custom titlebar (if the shell prototype wants it): `App::titlebar(Titlebar::..)` draws the
    titlebar in-view; macOS keeps traffic lights, Windows caption buttons are Rune-drawn;
    `Cx::chrome_insets()` reports occupied insets; make the band draggable with
    `.window_drag()` (`crates/rune-host/src/app/options/window_policy.rs:135-142`,
    `docs/api-index.md:1263,1961`).

## 6. Per-target interaction of Back/navigation with modals, popovers, text fields

| Target             | Modal open                                                                                                                                                                                                                                                                                                                                   | Popover open (`El::on_escape`)                           | Text field focused                                               | No overlay, jar room                                                                                                            |
| ------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------- | ---------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------- |
| **Android Back**   | Escape delivered → modal's dismiss runs, stays (`focus/keys.rs:488-498`); `has_back_gesture_handler` true for modals (`stack.rs:412-422`)                                                                                                                                                                                                    | Escape closes topmost `on_escape` surface, stays         | Escape blurs the field, stays (first Back closes keyboard/field) | Your `on_back_gesture`/`on_key` Escape handler must consume to return to shelf; otherwise root page → `moveTaskToBack`/`finish` |
| **Web Back**       | Browser Back is real history navigation — a open modal is just state; if you want Back to close the modal instead, push a history guard entry when opening the modal and handle the same-URL `popstate` in `on_url_change` (`platform.js:699-730` forwards same-URL popstate; `notify_popstate` headless) or keep modal state out of history | same                                                     | same                                                             | History back → previous URL (`#/` or shelf) → `on_url_change` sets `Screen::Shelf`                                              |
| **Desktop Escape** | Same routing as above; unfocused `App::on_key` (step 8) runs before modal dismissal (step 9) — guard it                                                                                                                                                                                                                                      | `on_escape` closes popover before `App::on_key` (step 7) | Escape blurs field (`rune-edit/input.rs:340`)                    | `App::on_key` (or `El::on_key`) consumes Escape to return to shelf                                                              |
| **iOS**            | No system Back; modal/popover dismiss via their own buttons/`on_escape` as designed; Escape only with hardware keyboard                                                                                                                                                                                                                      | same                                                     | keyboard Return/Done per field; no Escape gesture                | Explicit in-app Back button                                                                                                     |

Key takeaway: modals, popovers and focused text fields **already claim Escape/Back** in Rune's
default routing, which matches the expected mobile/desktop convention ("Back closes overlay
first"). Your screen-back handler only needs to act when none of those is open.

## 7. Gotchas checklist

- `App::on_url_change` is not called for the initial page load — read `Cx::current_url()` (or
  `rune::web::current_url()`) on frame 1/startup for the initial deep link (`WEB.md:824,836-841`,
  `crates/rune-el/src/runtime/cx/window.rs:115-132`).
- `Tx::push_url` / `Tx::replace_url` update `Cx::current_url()` but do **not** re-fire
  `App::on_url_change` — set the screen state in the same handler (`WEB.md:826`).
- `push_url("/person/42")` escapes the `/marble-jar/` subpath; use `#/person/42`, `?person=42`, or
  an explicit base (`history.rs:127-190`).
- GitHub Pages doesn't rewrite paths; stock `web-build.sh` `index.html` uses relative `./app.js`
  and has no 404 fallback (`scripts/web-build.sh:359-362,386-412`).
- `Cx::current_url()` is `None` on native; don't branch platform UI on it outside web.
- `App::on_open_url` is never called on web (`hooks.rs:373-395`), and link strings are untrusted —
  validate the person id.
- `App::on_back_gesture` is Android-only (Android 14+ events; `Committed` fallback older); on
  desktop/web/iOS it never fires.
- A plain state-driven root screen with no `on_back_gesture`/`on_escape`/modal/text-field has
  `has_back_gesture_handler() == false`, so Android Back backgrounds the app
  (`back_gesture_tests.rs:455-476`).
- `on_close_request` is bypassed by programmatic `Tx::close_window()`; `on_quit_request` is not
  called when closing one of several windows (`hooks.rs:222-226`, `quit_request.rs:77-78`).
- `WindowOptions::min_size: None` inherits `AppSpec.min_size`, whose `None` default is 420×400
  points (`options.rs:100-102`, `spec.rs:12`).
- `App::on_placement` never fires on web/headless; window placement persistence is desktop-only
  (`placement.rs:155-166`).
- Web in-canvas `open_window`/`App::window` works, but on Android those same calls become
  full-screen stacked pages whose Back runs through `on_close_request`/`on_close`
  (`WEB.md:975-986`, `stack.rs:448-541`).
- On web the app's `App::on_quit` is the synchronous `pagehide` flush; state must be persisted
  there for reload to restore the shelf/room (`WEB.md:340`).

## 8. Open items for ticket 09 (Navigation and history model decision)

- Pick the scheme string (`marble-jar` per map vs `marblejar` per this ticket) and the web URL
  shape (recommended: `#/person/<id>` hash route under `/marble-jar/`; alternative: path route +
  custom `index.html` with `<base href="/marble-jar/">` + `404.html` fallback).
- Decide whether the jar room is linkable/shared on web (per-person history entry) and whether a
  modal can be dismissed with browser Back (requires a same-URL history guard entry).
- Decide whether desktop remembers window placement (`on_placement` / `window_placement`) and
  whether `App::standard_menus()` is used as-is or replaced by custom menus.
- Decide whether the desktop Back affordance is an in-app button, `Escape`, or both.
