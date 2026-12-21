# Lamplight design system on Rune

Research note for ticket `02-lamplight-design` (Marble Jar → Rune port).
Sources are primary: the Rune checkout at `f85b8761abf261c819c10afff7b62bea31266841`
(`anomalyco/rune`, shallow checkout used for this ticket) and the repo's `DESIGN.md`,
`components/lamplight.tsx`, `constants/lamplight.ts`, `constants/braving.ts`. Paths below
without a prefix are relative to the Rune checkout; `DESIGN.md` etc. are repo paths.

## 1. Fonts — Bricolage Grotesque, Karla, Caveat

### What Rune supports

- **Static bytes for all targets:** `AppSpec::fonts: &'static [&'static [u8]]` and
  `AppSpec::families: (&'static str, &'static str)` (sans, mono slots). Defaults:
  `("Inter", "ui-monospace")` on native, `("Inter", "IBM Plex Mono")` on web
  (`crates/rune-host/src/app/spec.rs:26-36`). Font bytes may be TTF, OTF, TTC, WOFF2, or a
  variable font (`crates/rune-text/src/system/config.rs:312-327`;
  `crates/rune-runtime/src/runtime/font_families.rs:15-23`).
- **Web URL fetching:** `.font_url("fonts/x.ttf" | ".woff2")` (fetched relative to the page
  alongside GPU setup; first frame waits), `.font_url_later(url)` (after first frame),
  `.font_url_on_demand(family, url)`, `.font_url_for(url, &[0x2010..=0x2027])` (unicode-range
  fetch), `.font_url_on_demand_with(LazyFont::for_family(...).with_weight_range(...))`;
  `rune::web::font_url_now(url)` (`crates/rune-host/src/app/web.rs:347-424`; `WEB.md:640-714`).
  On native `font_url*` reads a path or `file:` URL (`web.rs:360-363`).
- **Family style selection:** `TextStyle::new(size, weight).family(Family::Named("..."))`,
  `.lh(points)`, `.tracking(points)`, `.variations("'opsz' 14")`, `.features(...)`,
  `.optical_size(...)`, `.italic()` (`crates/rune-core/src/tok.rs:93-192`). `Family::Named`
  takes a CSS family list (`"Inter, sans-serif"`) and falls back to the sans slot
  (`crates/rune-text-fonts/src/fonts/state.rs:640-662`). `Family::Sans` reads the sans slot;
  `Family::intern(name)` interns dynamic names (`tok.rs:32-79`).
- **Whole-theme pattern (upstream example):** the OpenCode theme ships
  `pub const FONTS: &[&[u8]]` built from `include_bytes!` (including a variable
  `InterVariable.ttf`), `pub const FAMILIES: (&str, &str) = ("Inter", "IBM Plex Mono")`, and
  resolves tokens via `Theme::from_json` (`themes/opencode/src/lib.rs:72-100`). That is the
  closest first-party precedent for Marble Jar's token/font module.

### Recommended Marble Jar setup

Copy the needed TTFs out of `node_modules/@expo-google-fonts/*` before node_modules removal
(ticket map note). Only five weights are used by the old app
(`constants/lamplight.ts:26-32`):

| Face                    | File                             | Internal family / subfamily (name table) | Size   |
| ----------------------- | -------------------------------- | ---------------------------------------- | ------ |
| Bricolage Grotesque 700 | `BricolageGrotesque_700Bold.ttf` | `Bricolage Grotesque` / `Bold`           | 91 KB  |
| Karla 400               | `Karla_400Regular.ttf`           | `Karla` / `Regular`                      | 44 KB  |
| Karla 600               | `Karla_600SemiBold.ttf`          | **`Karla SemiBold`** / `Regular`         | 44 KB  |
| Karla 700               | `Karla_700Bold.ttf`              | `Karla` / `Bold`                         | 44 KB  |
| Caveat 600              | `Caveat_600SemiBold.ttf`         | **`Caveat SemiBold`** / `Regular`        | 258 KB |

Family names above were read from each TTF's `name` table (ID 1/2) with a small SFNT parser.
All are static (no `fvar` table). **Gotcha:** Rune registers each face under its typographic
family (ID 16), else legacy family (ID 1) — there is no "family + weight suffix" splitting
(`crates/rune-text-fonts/src/fonts/aliases.rs:3-6, 63-95`; `state.rs:673-693`). So
`Karla_600SemiBold.ttf` registers as `Karla SemiBold` with default weight, not as a 600 face of
`Karla`. Options, in order of least surprise:

1. Use upstream **variable fonts** (Bricolage Grotesque, Karla and Caveat are all variable on
   Google Fonts) — one face per family, `TextStyle::new(16.0, 600.0).family(Family::Named("Karla"))`
   picks `wght` from the face's axis (collection matching reads the `wght` axis:
   `crates/rune-text-fonts/src/fonts/collection/matching.rs:2, 466-468`; variable fonts are
   accepted per `font_families.rs:15-23`).
2. Keep the Expo static files and reference the 600 faces by their real family names:
   `Family::Named("Karla SemiBold")` and `Family::Named("Caveat SemiBold")`, with the rest of
   their styles (`weight: 400`, etc.) matching the face's own weight metadata.
3. Avoid relying on "nearest weight" within `Karla` to find the 600 file — it will not, the
   600 face is in another family.

Sketch:

```rust
use rune::tok::{Family, TextStyle};
use rune::{AppSpec, Cx, El, text};

pub const DISPLAY: TextStyle = TextStyle::new(44.0, 700.0)
    .family(Family::Named("Bricolage Grotesque")).lh(46.0).tracking(-0.44);
pub const BODY: TextStyle = TextStyle::new(16.0, 400.0).family(Family::Named("Karla")).lh(22.0);
pub const HAND: TextStyle = TextStyle::new(20.0, 600.0).family(Family::Named("Caveat SemiBold")).lh(24.0);
```

`tracking` is in points, so `-0.01em` at 44 px is `-0.44` (not `-0.01`). `tok::type_` only has
five small default presets (`BODY=13/400`, `LABEL=12/500`, `SECTION`, `TITLE`, `MONO_CAPTION`;
`tok.rs:194-201`) and `tok::space`/`tok::radius` only a handful of stops (`tok.rs:17-28`), so
define Lamplight's full `TextStyle`, spacing and radius constants in the app (or a
`Theme::from_json` token table; `crates/rune-core/src/theme.rs:204-292`).

```rust
static FONTS: &[&[u8]] = &[
    include_bytes!("../assets/fonts/BricolageGrotesque_700Bold.ttf"),
    include_bytes!("../assets/fonts/Karla_400Regular.ttf"),
    include_bytes!("../assets/fonts/Karla_600SemiBold.ttf"),
    include_bytes!("../assets/fonts/Karla_700Bold.ttf"),
    include_bytes!("../assets/fonts/Caveat_600SemiBold.ttf"),
];
let spec = AppSpec { fonts: FONTS, families: ("Karla", "ui-monospace"), ..AppSpec::new(..) };
```

Setting `families = ("Karla", ...)` makes `TextStyle::new(size, weight)` default to Karla
without `Family::Named`; Bricolage and Caveat stay `Family::Named(...)`. On native this ships
all bytes in the binary. On web, either keep `include_bytes!` (bytes inside the wasm) or put
WOFF2 files under the served root and register them with `.font_url(...)` / `.font_url_later`
(they are URLs relative to the page, so `/marble-jar/` hosting works as long as the files are
inside the published output; `WEB.md:12-28, 640-714`).

### Feature flags & size on web

- Default `rune` features include `embedded-fonts` (= subsetted Inter Regular/Medium/SemiBold +
  IBM Plex Mono; `crates/rune/Cargo.toml:10, 87-97`; `WEB.md:642`). To drop bundled Inter/Plex
  when `AppSpec::fonts` supplies our own, build wasm with `default-features = false` plus an
  explicit feature list — the official example list is `a11y-tree`, `cpu-boot`,
  `partial-damage`, `retained-paint`, `text-edit`, `web-browser` (omit `embedded-fonts`), plus
  optional `css-grid`, `virtual-list`, `layer-effects`, `json`, `svg`, `png`, `animated`,
  `web-video` (`WEB.md:885-900`). Native can keep `default-features = true` via a target
  dependency block (`WEB.md:899-900`). Workspace needs resolver 2/3 (`WEB.md:902-904`).
- Also disable Rune's default `jspi` feature for all-browser web builds (`WEB.md:150-153,
  906-918`) and use the `spawn_local` + `AppHandle::update` pattern if fetch is ever needed
  (`WEB.md:855-884`).
- `scripts/web-build.sh` copies Inter files beside `app.js` only for the embedded Inter
  fallback; own fonts fetched by `font_url` should live in the output folder (preload with
  `<link rel="preload" as="font" type="font/woff2" href="fonts/…" crossorigin>` on a custom
  `index.html`; `WEB.md:666-714`).
- Subsetting: `hb-subset --layout-features='*' --layout-scripts='*' --name-IDs='*' …` to WOFF2,
  first-frame subset via `font_url` and full face via `font_url_later`; or
  `font_url_on_demand` / `font_url_for` for secondary sets (`WEB.md:666-714`).
- Raw sizes of the five TTFs: ~481 KB; WOFF2 + subsetting will cut this substantially. No
  first-paint fallback flash on web when using `font_url` (first frame waits) or
  `include_bytes!` (bytes already in wasm).

### Missing-glyph boxes on web (`‹`, `▸`, …)

- The web target has **no system-font discovery**; uncovered glyphs either fall through to the
  browser-drawn `"Rune Platform"` face using the resolved CSS stack (`WEB.md:642-655`) or show
  as fallback boxes for symbol glyphs that only desktop system fonts carry (`⌘`, `✕`, `▸`, `↻`);
  the documented fix is to bundle a covering font or draw them as vector `Shape`/SVG `Icon`
  (`REACT.md:122`).
- Checked `cmap` coverage of the bundled Lamplight TTFs (all weights checked):

  | Glyph                               | Codepoint   | Bricolage 700 / Karla / Caveat |
  | ----------------------------------- | ----------- | ------------------------------ |
  | `‹` `›`                             | U+2039/203A | all present                    |
  | `−` (minus)                         | U+2212      | all present                    |
  | `·` `…` `—` `–` `’` `“` `”` `×` `±` | common      | all present                    |
  | `▸` `▾` `✕` `↻` `✓` `→` `⌘`         | symbols     | **missing from all three**     |

- The current app uses `‹` (back control, 34 px in Bricolage/Karla; `app/person/[id].tsx:106`,
  `app/index.tsx` strings) plus `−`, `·`, `…`, `—`, `’`, `“ ”`. All are covered by the bundled
  fonts, so once the fonts load they cannot box on web. `▸` is not used in app source; if a
  disclosure/chevron glyph is wanted, draw it with `Shape`/`canvas` (e.g. the rune-kit triangle
  icon path in `crates/rune-kit-core/src/tokens/glyphs.rs:27-30`) rather than relying on font
  fallback. For any symbol that must be text, add a font covering it via `font_url_for(url,
  &[range])` or `AppSpec::fonts`.
- Test on web with a missing-glyph check (headless Chromium screenshot or `--snap` not
  available for web; use Playwright per `WEB.md:934-1047`).

## 2. Visual primitives for Lamplight

### Colour tokens

- `rune::Color { r, g, b, a }` is **linear sRGB with straight alpha** (`crates/rune-core/src/color.rs:1-12`);
  `rune::hex("#BC3F27") -> Option<Color>` converts CSS sRGB hex to linear
  (`color.rs:526`; re-exported at `crates/rune/src/lib.rs:307`), `.alpha(a)` multiplies alpha
  (`color.rs:338`). `oklch(...)`/`oklcha(...)` available too.
- Windows blend in sRGB by default (`theme::blends_srgb() == true`; `theme.rs:1-19, 49-53`), so
  CSS-authored translucent values (`rgba(245,233,210,0.05)`, gloss `rgba(255,246,224,0.75)`)
  composite as authored. `Theme::from_json` understands `blend`, `palette`, light/dark token
  maps and `numbers`, plus `color("name")` / `num("name")` (`theme.rs:1-16, 204-292`). Using a
  Lamplight `theme.json` parsed once into a static `Theme` mirrors the DESIGN.md token block and
  the first-party OpenCode theme pattern (`themes/opencode/src/lib.rs:88-100`).
- No theme switching: Lamplight is dark-only; ignore `cx.system_dark()` for tokens.

### Typography, radii, spacing, borders

- Text: `text("…").font(style).color(c)`; `.wrap()` (text-only) is required for wrapping,
  `.single_line()`, `.truncate()`, `.truncate_fade()`, `.max_lines(n)`
  (`crates/rune-el/src/el/text/wrap.rs:38, 191, 377, 485`; `REACT.md:117`). Strikethrough for
  removed slips:
  `text(reason).strike(0, reason.len(), Some(warm_brown))` — byte offsets
  (`crates/rune-el/src/el/text/spans.rs:311-313`), or `text_decoration(TextDecoration)`
  (`spans.rs:421`). `El::align(Align)` / `align_y` align text inside the text node only
  (`crates/rune/README.md:197-198`).
- Radii: `.radius(r)` uniform, `.corners([tl, tr, br, bl])` per corner, `.continuous_corners()`
  for Apple continuous corners, `.clip_rounded(r)` to clip children (`paint.rs:9, 53, 550`).
  DESIGN.md radii (6 slip, 14 field, 20 board, 26 vessel, 99 pill, 10 bar) are all direct
  `f32` points.
- Spacing: `.padding(...)`, `.px()`, `.py()`, `.gap()`, `.mt()`… all in points. **Flex
  wrapping is `.flex_wrap()`** (`crates/rune-el/src/el/layout/spacing.rs:43`) — e.g. the
  marble row is `row().w_full().gap(7.0).flex_wrap()`; **`.wrap()` is text-only** and on a
  container it logs a debug warning and does nothing (`crates/rune-el/src/el/text/wrap.rs:27-45`).
  Text itself needs `.wrap()` to wrap at the element width.
- Borders: `.border(width, color)` draws **inside** the box with zero layout width
  (`paint.rs:17-21`; `crates/rune/README.md:155-160`); `.border_sides([t,r,b,l], color)` for
  asymmetric widths; `.outline(width, offset, color)` for outside rings. For the shelf board's
  1 px hairline plus 5 px `shelf-edge` bottom lip, note `border_sides` **replaces** `border`
  (`paint.rs:340-360`), so draw either a uniform hairline border plus a 5 px child strip clipped
  by `.clip_rounded(20)` (simplest), or two layers.

### Shadows, gradients, gloss

- `Shadow { x, y, blur, spread, color, inset }` is a CSS-style box shadow; `blur` is CSS blur
  radius (`blur = 2σ`), outer shadows draw behind, `inset` inside
  (`crates/rune-el/src/el/visuals/mod.rs:24-47`). Builders: `El::shadow(y, blur, color)`
  shorthand, `El::box_shadow(Shadow)`, `El::drop_shadow(x, y, blur, color)` for alpha-cast
  shadows (`paint.rs:112-135`). First four shadows spring on layout/colour springs; Reduce
  Motion lands geometry immediately (`paint.rs:113-121`). DESIGN.md's five shadows map 1:1:
  `Shadow { x: 0.0, y: 4.0, blur: 10.0, spread: 0.0, color: Color::BLACK.alpha(0.35), inset: false }`
  (slip), etc. `Color::BLACK` is `{0,0,0,1}` (`color.rs:303`). Shadows keep circular corners
  even with `continuous_corners` (`paint.rs:41-48`).
- Gradients exist though Lamplight uses none: `El::gradient(top, bottom)`,
  `El::linear_gradient(angle_rad, stops)`, `El::radial_gradient(center_norm, radius, stops)`,
  `El::conic_gradient(...)`, `El::border_gradient`, `El::border_linear_gradient`
  (`paint.rs:144-205, 375-405`). Up to 16 stops, interpolated in premultiplied Oklab.
- Marble gloss highlight: no gradient needed. Inside a filled dot
  `el().size(s, s).radius(s / 2.0).fill(hue).clip_rounded(s / 2.0)` place
  `el().absolute(s * 0.16, s * 0.12).size(s * 0.34, s * 0.34).radius(s * 0.17).fill(hex("#FFF6E0").alpha(0.75))`
  (`El::absolute(left, top)` at `crates/rune-el/src/el/layout/place.rs:388`). Unfilled slots:
  transparent fill + `.border(1.5, empty_ring)`. Row: `row().gap(7.0).flex_wrap()`; bottom-up
  vessel order: reverse the slot iteration and fill from the bottom (same algorithm as
  `components/lamplight.tsx:24-57`).

### Vector shapes — `Shape`, `Path`, `canvas`

- `Shape::new().fill(points, color).stroke(points, width, color).line(a, b, width, cap, color)
  .fill_path(&Path, color).fill_path_with(&Path, FillRule::EvenOdd, color)
  .stroke_path(&Path, width, LineCap, color).fill_svg(d, color).stroke_svg(d, width, LineCap,
  color).view_box(w, h)` (`crates/rune-shape/src/lib.rs:182-510`). `Path::new().move_to(..)
  .line_to(..).cubic_to(..).quad_to(..).close()`, `Path::from_svg(...)` (`path.rs`).
  `Shape::rect` / `rounded_rect` / `rounded_rect_corners` snap to device pixels
  (`lib.rs:356-372`).
- Elements: `canvas(shape)` (an image-role element),
  `canvas_with(|[w, h], scale| Shape)`, `canvas_live(&LiveShape)` (`crates/rune-el/src/el.rs:530-560`);
  `el().shape(shape)` or `.shape_with(|[w, h], scale| Shape)` / `.shape_with_rev(rev, ...)`
  (re-build from laid-out size, no one-frame lag; `paint.rs:199-240, 456-470`);
  `El::cutout_circles([([x, y], r, steps), ...])` for punched holes (`paint.rs:589-625`).
- Examples of everything: `examples/shapes/src/main.rs` (waveform, compound fills, SVG path
  data, cutouts, pixel sprites, `Shape::view_box`).
- Lamplight uses: week chart bars (20 px wide, 10 px corner, 120 px floor) as plain rounded
  `el()`s or `Shape::rounded_rect`; tag split as a `row()` pill with `.grow(count as f32)`
  segments inside a `.radius(99).clip_rounded(99)` track (flex proportion is exact enough; or
  compute widths from `cx.window_size().0` and draw a `Shape`); jar vessel as
  `el().w(208.0).radius(26.0).border(3.0, ink).fill(ink.alpha(0.05))` with a 120 px neck bar
  using `.corners(...)`/`.radius`, and shadow `Shadow{ x:0, y:8, blur:18, color: black.alpha(0.45) }`.
  Paper slips as `el()` rounded 6 with `Shadow{ x:0, y:4, blur:10, color: black.alpha(0.35) }`,
  pin as a 13 px `el()` circle with pin shadow. No SVG/icon-font assets needed anywhere;
  DESIGN.md's "no SVG glyphs" rule is compatible with Rune vector `Shape`s because `Shape` draws
  geometric marks directly (or keep the typographic `‹` text glyph, covered by all three fonts).

### Images: `ImageCache`, `Image`, `Pixels`

- Static images: `ImageCache::new(waker)`; `.file(path, size_pt, scale)` reads disk on native
  and fetches a URL relative to the page on web, one call for both
  (`crates/rune-image/src/cache/load.rs:430-465`; `WEB.md:589-601`); `.url(url, ...)`,
  `.load(bytes)`, `.load_scaled(bytes, size_pt, scale)`, `.svg(bytes, size_pt, scale)`,
  `.rgba(w, h, bytes)` return an `Image` handle (`load.rs:77, 253, 389`; `cache.rs:402`).
  Draw with `el().pixels(image.pixels())` / `.pixels_fit(image.pixels(), SurfaceFit::Fit |
  Fill)`; `Image::intrinsic_size()` / `wait()` / `is_ready()` (`crates/rune-image/src/image.rs:46,
  99, 212`; examples in `examples/kit-gallery/src/stories/images.rs:54-100`). Web
  `web_image` is only for cross-origin no-CORS images and sits in a DOM layer above overlays
  (`WEB.md:624-632`) — not needed.
- Dynamic pixel buffers: `Pixels::new()`, `Pixels::from_rgba(w, h, rgba)`, `.set(...)` (see
  `examples/shapes/src/main.rs:250-270` for `px.set(4, 4, rgba)`), `El::pixels(&px)`,
  `.pixels_fit`, `.pixels_tint(color)`, `.pixels_tile(&px, [w, h])`, `.pixels_wrap(...)`,
  `.image_filter(ImageFilter::Nearest)` (`crates/rune-el/src/el/visuals/image.rs:11-130`;
  `crates/rune-image/src/pixels.rs:359-368`). Pixels from a background thread update the next
  frame without rebuilding the view (`rune-el/src/el/visuals/image.rs:5-10`; `Live` docs in
  `crates/rune/README.md:96-100`).
- Marble Jar needs no runtime pixel buffers for the Lamplight UI; `ImageCache::file` covers
  any bundled raster mark/icon assets if the web PWA shell ticket adds them.

### Opacity, blur, backdrop

- `El::opacity(o)` (animated layer opacity), `El::layer_opacity(o)` (static subtree layer),
  `El::dim(a)` (per-leaf static alpha) (`paint.rs:22, 473-510`). Removed slip: `fill(paper_deep)`
  - `.layer_opacity(0.82)` (or `.opacity(0.82)`).
- `El::blur(sigma)` Gaussian subtree blur (σ points, capped at 64 device px; `paint.rs:300-310`),
  `El::backdrop_blur(impl Into<BackdropBlur>)` in-window content blur (`backdrop.rs:230-262`),
  `El::system_material(SystemMaterial::Glass | Popover | Sidebar)` native OS materials
  (`crates/rune/README.md:260-266`). `Cx::system_reduced_transparency()` disables backdrop
  blur (`backdrop.rs:242-243`). Lamplight uses none of these; pressed/removed opacity is the
  only alpha effect.

## 3. Interaction & layout

### Text inputs (single / multiline, submit, IME, paste)

- State holds a `TextEdit` (`pub text: String`, caret/selection, undo, marks; `crates/rune-edit/src/lib.rs:97-117`);
  bind with `text_input(&s.field, STYLE).on_edit(|s| &mut s.field)`. Plain helper:
  `text_input(edit, style)` (`crates/rune-el/src/el/input.rs:101`).
  - `TextEdit` defaults to **multi-line layout**; call `.single_line()` for the add-person and
    search fields (long text scrolls sideways; `crates/rune-el/src/el/text/wrap.rs:479-506`).
  - Return: default submits (`on_submit`) or presses `El::default_button`; Shift/Option+Return
    inserts `\n`. Document-style editors opt into `.return_inserts_newline(true)` (plain Return
    newlines, `⌘/Ctrl+Return` submits) (`input.rs:75-99, 235`; `crates/rune/README.md:285-296`).
    The quick composer's reason field is a single-paragraph note, so default submit-on-Return is
    what we want; add `.on_submit(|s, tx| …)`.
  - Builder hooks: `.placeholder("…", ink_faint)`, `.placeholder_font(style)`, `.on_edit`,
    `.on_submit`, `.on_input_change`, `.on_input_paste`, `.secure()`, `.autofocus()`,
    `.label("…")`, `.required(true)`, `.invalid(bool)`, `.described_by("hint-key")`
    (`input.rs:235-355`; `text/selection/field.rs:74-190`).
  - IME, clipboard, selection, undo are built in: native IME bridges on macOS/Windows/Wayland/
    Android/web, bounded undo, HTML clipboard import/export (`crates/rune/README.md:277-284`);
    web composition uses a hidden `<textarea>` with mirrored context, commit-replace handling,
    and mobile Enter rules (`WEB.md:745-762`). No custom IME code needed.
  - Styling: `.color(ink)` text, `.caret(ink, accent)` caret, `.placeholder(text, ink_faint)`,
    plus `.fill/ .border / .radius / .px / .py / .h` for the Lamplight field box; Lamplight's
    "no glow, no border shift, caret + ink text are the entire focus language" can be achieved
    with `.no_focus_ring()` on the input (default text fields normally show no ring anyway per
    `focus/ring.rs:144-156`; set `Cx::focus_ring` or `El::no_focus_ring` explicitly to be
    certain). Validation hint: `text(WHY_HINT).color(honey).role("alert")` (assertive live
    region by role; `a11y.rs:22-23`) plus `.described_by("why-hint")` on the field.
- `rune-kit` alternative: `TextInput::new(&edit)` (single-line) / `TextArea::new(&edit)`
  (multi-line, 80 pt min, wraps long tokens; `.rows(n)`, `.auto_grow(min_rows, max_rows)`,
  `.return_inserts_newline(true)`, `.plain()`, `.wrap_anywhere()`), `Field::new().label(..)
  .control(..).suffix(..).error(..)`, shared setters `.label`, `.placeholder`, `.on_edit`,
  `.on_submit`, `.on_change`, `.invalid`, `.required`, `.read_only`,
  `.reveal_caret_on_focus` (`crates/rune-kit/README.md:64-71`;
  `crates/rune-kit-core/src/controls/text_input/{input,area,field}.rs`). They draw through
  `Kit` tokens (shell, elevation, focus ring). For exact Lamplight fields, raw `text_input`
  is fewer moving parts; use rune-kit's `TextArea::auto_grow` only if you adopt a Lamplight
  `Kit` (see §5).

### Scrolling and `virtual_rows`

- Vertical page: `.scroll(ScrollSpec { stick_bottom: false })`; content-aware
  `ScrollSpec::stick_bottom()` for chat/log-like lists (`crates/rune-el/src/el/scroll.rs:485-506`).
  Needs a bounded height (`.grow(1.0)`/`.h(..)`) and `.min_h(0.0)` on every intermediate flex
  column (`crates/rune/README.md:162-165`; `REACT.md:114-119`; `examples/react-port/src/lib.rs`
  lines ~403-410).
- Horizontal chapter strip: `El::scroll_x()` (`scroll.rs:57-65`); the web mirror already hides
  the horizontal scrollbar via CSS (`crates/rune/src/platform/web/bridge.js:510`). Optional
  `El::scroll_edge_fade(width)` (`scroll.rs:464`), `rune-kit` `ScrollBarStyle` if custom bars
  are ever wanted (`crates/rune-kit-core/src/scroll_bar.rs:38-152`). No snap/scroll indicator
  needed for Lamplight.
- Long lists: `El::virtual_rows(count, estimated_row_height, key, build)` /
  `El::virtualize(estimated_height)` on a `col().growth(GrowthSpec::default())` inside a
  `.scroll(..)` viewport (`crates/rune-el/src/el/virtual_rows/builders.rs:38-117`;
  `crates/rune/README.md:105-107`). Handlers in virtual rows must capture stable item ids, not
  indices (`builders.rs:77-95`). A jar's history feed is unbounded over time, so
  `virtual_rows` is worth using for long-lived jars; shelf boards are at most 20 current
  marbles per jar and can stay unvirtualized. `Tx::scroll_into_view(key)` reveals a keyed row
  in either mode (`REACT.md:24`).

### Anchored popovers, modals, and inline overlays

- Anchoring: `.anchored(trigger_key, Side::Bottom, Align::Start, gap)` / `.anchored_fit(...)`
  flips and clamps in the window; `.anchored_in(boundary_key)`, `.anchored_margin(px)`,
  `.anchored_backdrop(key)` (`crates/rune-el/src/el/anchor.rs:107-298`;
  `crates/rune/README.md:168-171`). Mount the popover element above the page (or in a layer).
- Modals: `.modal(click_outside, dismiss)` / `.modal_tx(..)`, `.on_escape(..)`,
  `.focus_return(trigger)`, `.autofocus()`, `.modal_scope(host)` trap/restore focus and prune
  the background from accessibility (`crates/rune-el/src/el/focus/modal.rs:71-233`;
  `REACT.md:25, 99-101`). `examples/react-port/src/lib.rs` is the complete validated dialog +
  live-region pattern.
- For Marble Jar, DESIGN.md has no modal dialogs: the quick composer, confirm box, undo queue
  and meanings expander are inline. Anchored composer (`index.tsx` "anchored composer") can be
  an inline element in flow (Lamplight currently expands directly below the log row) or
  `.anchored` if it should float over the shelf. Keep `El::hidden(true)` for display-none style
  retention of focus/scroll/field state when toggling (`REACT.md:29, 111`), or keyed
  conditional children; omitting unmounts retained state (`REACT.md:111`).

### Focus, keys

- `.focusable(true)` + `.role(..)` + `.label(..)` on every control; `.key("…")` is retained
  identity and automation id (`crates/rune/README.md:88-90, 375-376`). Buttons: `.role("button")`,
  `.press_on_return()` for Return activation (Rune defaults to AppKit: Space presses focused
  button, Return presses `.default_button()`), or window-wide `Cx::press_on_return()`;
  `Cx::web_focus()` gives web-style Tab stops / click-to-focus (`cx.rs:472-548`; `REACT.md:120`).
- Groups: `.focus_group()` (+ `.focus_follows()` for selection-follows-focus) on listbox/row
  sets (`crates/rune-el/src/el/focus/group.rs:60-113`; `examples/react-port/src/lib.rs` inbox
  list). `Tx::focus(key, ring)`, `Tx::return_focus`, `Tx::focus_when_shown`.
- Key routing order (IME → `App::on_key_capture` → active `key_layer` → `on_key_preview` →
  `on_key` → `default_button` → field `on_input_key`/Escape → unfocused `App::on_key` → focus
  nav → focused editor → fallback) is documented in `crates/rune/README.md:303-338`; focused
  text fields swallow plain `.on_key`, so shortcuts that must win while typing go in
  `.on_key_preview(..)` or `App::on_key_capture` (`REACT.md:121`). `Escape` dismisses the
  topmost `on_escape` surface; `Tab`/arrows/Home/End navigate.
- Focus visuals: `.focus_fill(c)`, `.focus_border(c)`, `.focus_ring(width, offset, color)`,
  `.no_focus_ring()`, `Cx::focus_ring(width, offset, color)` for the window default
  (`focus.rs:504-530`; `focus/ring.rs:13-160`). Lamplight's fields suppress focus glow via
  `.no_focus_ring()`; chips/buttons can use a subtle ink focus fill or ring for keyboard users
  (DESIGN.md lists no focus ring but accessibility requires visible keyboard focus; keep a
  hairline/ink ring rather than a glow).

### Springs, transitions, reduced motion

- `Spring::new(duration, bounce)` (0 = critically damped; `crates/rune-motion/src/spring.rs:22-55`);
  `El::motion(spring)` sets the layout + colour spring for the subtree
  (`crates/rune-el/src/el/motion.rs:340`). Tokens: `tok::motion::{INSTANT=0.1, SNAP=0.25,
  SETTLE=0.3, REFLOW=0.4, GLIDE=0.32, POP=0.25/0.15, …}` (`crates/rune-motion/src/tokens.rs:10-45`).
- Presence: `.transition(Transition::opacity() | offset(x, y) | scale(s) | blur(σ) | reveal(edge)
  | draw())` and `.combined(...)`, `.springs(SpringPair)`,
  `.transition_motion(enter_curve, exit_curve)`; `Transition::none()` for no motion
  (`crates/rune-motion/src/transition.rs:243-341`; `crates/rune-el/src/el/motion.rs:440-490`).
  Stagger with `.enter_delay(seconds)` + `Stagger::new(0.06).delay(i, n)`; cap at the sixth
  board in app code (`crates/rune-el/src/el/enter_delay.rs:1-40`).
  - Shelf board FadeInDown 420 ms staggered 60 ms:
    `.transition(Transition::offset(0.0, 8.0).combined(Transition::opacity())).enter_delay((i.min(5) as f32) * 0.06)`
    with a 0.42 s enter curve (spring or `Curve::tween(0.42, Easing::EASE_OUT)`).
  - Just-logged marble ZoomIn 380 ms: `.transition(Transition::scale(0.92).combined(Transition::opacity()))`
    with a ~0.38 s curve.
  - Sign-off fade down over 400 ms: `Transition::opacity()` + `.transition_motion(Curve::tween(0.4, …), …)`.
- **Motion has a cause:** an entrance/exit transition only plays on a commit caused by input in
  that window; unprompted commits (poll, data arrival, app launch frames) mount/unmount at
  once. Call `Tx::animated()` in a handler that means the motion anyway (`motion.rs:440-455`).
  So board entrances at cold start will not play unless triggered by a user action; that suits
  "arrival, not celebration" and avoids launch flicker, but the prototype should decide.
- **Reduce Motion is automatic:** spatial travel is replaced with a short fade (`REDUCED_FADE`,
  0.18 s; `crates/rune/README.md:249-253`; `crates/rune-motion/src/props.rs:42-95`), timed
  curves reduce to a crossfade, `Anim::INSTANT` stays instant. `Cx::is_reduced_motion()` for
  branching; `Cx::reduced_motion(on)` overrides per commit (`cx.rs:620, 770`).

### Responsive layout, safe area, keyboard, appearance

- `Cx::window_size() -> (w, h)` is read-tracked: views/memos that read the axes rebuild when
  they change (`crates/rune-el/src/runtime/cx/window.rs:37-60, 161`). Layout cap:
  `col().w_full().max_w(880.0).self_center()` inside a scrolling root; desktop adaptive layout
  branches on `cx.window_size().0` (e.g. wider composition above a breakpoint), mobile/web
  keep the single column. Breakpoints are ordinary Rust `if`s — there is no CSS media-query
  API beyond window width; `Cx::display_features()` exists for foldables/occlusion.
- `Cx::safe_area() -> [top, right, bottom, left]` in points (zero on desktop; browser insets on
  web; iOS/Android real insets) — apply inside a full-canvas root so backgrounds extend to the
  edges (`cx.rs:640-643`; `WEB.md:826-828`). `Cx::keyboard_inset()` is the on-screen keyboard
  bottom overlap (`0.0` when closed); combine with `cx.safe_area()[2].max(cx.keyboard_inset())`
  for bottom padding (`cx.rs:645-651`). On web, focused fields are shifted into the visible
  band (`WEB.md:820-828`).
- `Cx::system_dark()` reports OS appearance (`cx.rs:638`) — Lamplight ignores it; the app is
  dark by construction. `Cx::hover_none()` / `Cx::touch_controls()` distinguish touch-only
  pointers from a narrow mouse window (`cx.rs:659-667`) — relevant for whether hover-peek hints
  are discoverable on mobile (long-press is the touch path in `TagField`).
- `Cx::system_text_scale()` is OS text scaling; if honored, scale the type ramp or
  `Cx::zoom(k)` (`cx.rs:701`; `rune-kit` has `Kit::with_text_scale`).
- Layout traps from `REACT.md:114-119`: default `flex-shrink: 0` (call `.shrink()` / `.grow()`
  / `.truncate()` / `.max_w_full()`), text does not wrap without `.wrap()`, borders consume
  `0 pt`, and `center_y()`/`items_center()` are cross-axis (vertical in a row, horizontal in a
  column; `crates/rune/README.md:184-219`). `El::hidden(true)` hides while preserving state.

### Hover and press styling

- Paint-only, zero view commits: `.hover(color)` / `.press(color)` overlays, `.hover_fill`,
  `.press_fill`, `.hover_border`, `.press_border`, `.hover_radius`, `.hover_brightness`,
  `.press_brightness`, `.press_color` (text/icon colour on press), `.press_scale` /
  `.press_offset`; default hover enter instant / exit 0.1 s ease-out, press down instant / up
  SNAPPY can be overridden with `.hover_motion(...)` / `.press_motion(...)` (`interaction.rs:8-180,
  413`; `REACT.md:112`). Groups: `.hover_group()` + `.group_fill` / `.group_color` /
  `.group_opacity(rest, hovered)` / `.group_scale`, and `.press_group()` + `.group_press` for
  inner faces (`interaction.rs:223-390`).
- Lamplight "pressed: opacity 0.75 everywhere (0.8 on tag fields)": Rune has **no direct
  pressed-opacity** builder (`group_opacity` is hover/focus only). Workarounds: precompute the
  pressed fill/label as a 0.75-opacity blend toward the ground (exact, no view commits) and
  apply via `.press_fill(...)` / `.press_color(...)` / `.press_border(...)`; or overlay
  `.press(surface.alpha(0.25))` for filled surfaces. Anything needing real subtree opacity on
  press must be state-driven (view commit) — avoid; the blended-token approach matches
  DESIGN.md's token philosophy.
- Tag-field peek (long-press / hover / keyboard focus shows gloss without selecting):
  `.on_long_press(|s, ev, tx| …)`, `.long_press_delay(Duration::from_millis(…))`,
  `.on_hover_change(|s, hovered, tx| …)`, `.on_focus_change(|s, focused, tx| …)`
  (`handlers/long_press.rs:23-70`; `layout/pointer.rs:253-275`; `focus.rs:553-570`). These are
  state changes (view rebuild) because the gloss line under the row changes; cheap for a
  handful of pills. `El::help(text)` gives a tooltip without state, but Lamplight wants the
  gloss line below the row, so state is the right call. Long-press suppresses the tap press on
  release, so "long-press peeks, tap selects" works naturally (`long_press.rs:13-20`).

## 4. Accessibility

- Roles/labels/states: `.role("button" | "list" | "listitem" | "status" | "alert" | "heading"
  | "region" | "dialog" | "textbox" | …)`, `.label(text)`, `.label_static(&'static str)`,
  `.description(text)`, `.labelled_by(key)`, `.described_by(key)`, `.checked(bool)` (checked
  on checkbox/switch/radio; **aria-pressed** on button; selected on option/tab), `.expanded(bool)`,
  `.level(u32)`, `.required(bool)`, `.invalid(bool)`, `.busy(bool)`, `.disabled(bool)` /
  `.aria_disabled(bool)`, `.position_in_set(pos, size)`, `.a11y_value(text)`, `.a11y_hidden()`,
  `.live_region(LiveRegion::Polite | Assertive | Off)` (`crates/rune-el/src/el/a11y/properties.rs:12-270`;
  `crates/rune-el/src/el/a11y.rs:22-40`). Role `"status"` is polite and `"alert"` assertive by
  default (`a11y.rs:22-23`), matching the old app's validation line `accessibilityRole="alert"`.
- Dynamic announcements: `Tx::announce(text, LiveRegion::Polite | Assertive)` in handlers
  (`crates/rune-el/src/el/tx/window.rs:310-333`); `examples/react-port` uses it for
  deleted/added/validation messages. `El::live_region` covers persistent status text that
  changes; `Tx::announce` covers imperatives without a visible node.
- Composite controls: `.focus_group()` + `.focus_follows()` / `.no_focus_follows()`,
  `.focus_selected(bool)`, `El::on_a11y_action` for custom listbox/tree/grid/menu/tablist
  actions; virtual rows automatically carry `aria-posinset`/`aria-setsize`
  (`properties.rs:232-245`; `crates/rune/README.md:365-382`).
- **Web semantic DOM mirror:** every app maintains a `[data-rune-a11y]` subtree with the
  semantic containers (`main`, `region`, `navigation`, `banner`, `list`, `listitem`, `dialog`,
  `status`, `alert`, `log`, …, headings with levels, links as real `<a href>`, paragraphs,
  images) and controls (button, checkbox, switch, radio, tab, option, combobox, slider, …)
  with ARIA states; text is real transparent text so selection/copy and crawlers work; keys
  become element `id`s (`WEB.md:496-522`; `bridge.js:5737`). `El::href(url)` yields a real
  link on web and opens in the same tab on plain click; Tab moves through mirror links/buttons
  and presses run handlers (`WEB.md:517-519`). `RUNE_AUTOMATION` / `App::web_automation(true)`
  opts into Playwright-friendly inputs and pointer-events; otherwise use `getByRole`/`toHaveText`
  and `click({ force: true })` (`WEB.md:1000-1047`). Mirror patches do not rewrite app text
  unless HTML changes (translators are blocked with `translate="no"`, `WEB.md:524-537`).
- **Test keys:**
  - `.key("id")` is the retained identity and the automation id (UIA AutomationId; resolved by
    `Runtime::find`/`click` in headless tests). Keys are per-sibling unique; duplicates are
    renamed `key#dupN` with a warning — use `App::strict_keys(true)` in tests (`REACT.md:107`).
  - `.test_id("id")` (`a11y_more_str(test_id)`) emits a test-selector attribute (default
    `data-testid`, configurable with `App::test_id_attribute("data-my-test")`) on web mirror
    nodes, `--html` exports, and active focused text-input proxies, and is reported as
    `ElementInfo::test_id` / `"testId"` in `--tree` JSON (`a11y/properties.rs:246-258`;
    `crates/rune-host/src/app/web.rs:508-527`; `bridge.js:648-672, 5748-5752`). Duplicates are
    allowed for repeated rows. This is the direct replacement for RN `testID`/`nativeID`.
  - On web, mirror elements also carry `id="<key>"` (`bridge.js:5737`; `WEB.md:514-516`), so
    `#key` CSS/Playwright selectors work too.
  - `El::getByTestId`-style queries: Playwright's default `data-testid` works untouched.
- Headless verification: `Runtime::new`/`App::headless_runtime`, `rt.click(key)`,
  `rt.accessibility_json()`, `rt.accessibility_action(key, …)`, `--snap`, `--tree`, `--script`
  (`crates/rune/README.md:425-487`; `REACT.md:31`).

## 5. `rune-kit` vs custom — shortlist and workarounds

### What `rune-kit` is

Generic, themable `@opencode/ui`-shaped components that read one semantic `Kit` token struct
(`Palette`, `Elevation`, `Type`, `Radius`, `Motion`, `Glyphs`, `Metrics`); they know nothing
about Lamplight (`crates/rune-kit/README.md:1-20`; `crates/rune-kit-core/src/tokens/kit.rs:28-563`).
`Kit::from_palette(PaletteSeed { bg, fg, accent })` derives an OKLab palette (units fit
approximately), or build a custom `Kit` by struct update from `Kit::neutral(true)`;
`KitTheme::new(|env| Kit)` + `KitCx::with_kit` / `cx.kit()` scopes it per view
(`palette.rs:10-15, 97-109`; `tokens/theme.rs:144-304`). App-specific tokens (the seven tag
hues, paper, cherry, honey) are not in `Palette`; `KitExt` adds typed extension tokens
(`crates/rune-kit/README.md:113-121`; `tokens/ext.rs`). `Kit`'s `Type` has only fixed roles
(`ui`, `ui_medium`, `ui_compact`, `small`, `small_medium`, `body`, `body_medium`,
`text_small`, `text_small_medium`, `text_xsmall`, `text_xsmall_medium`, `mono`;
`tokens/kit.rs:175-207`) — no display/hand slots, so Lamplight's Bricolage/Caveat styles stay
custom `TextStyle`s either way. Overlay components return a trigger and push overlays into a
`layer: Vec<El>` mounted via `rune_kit::root(body, layer)` (= `rune_headless::root`,
`crates/rune-headless/src/lib.rs:681-688`). Default `rune-kit` features `["syntax", "studio"]`
pull in 190-language syntax highlighting and studio widgets; set `default-features = false` for
this app (`crates/rune-kit/Cargo.toml:11-13`; README line 18).

### Shortlist

| Area                                                          | Recommendation                                                                                  | Why / Rune primitive                                                                                                                                                                                                                                                  |
| ------------------------------------------------------------- | ----------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Tokens, type, spacing, shadows                                | **Custom** `lamplight` module (or `Theme::from_json`)                                           | Palette roles don't match Lamplight; `TextStyle`/`Color`/`Shadow` cover everything directly.                                                                                                                                                                          |
| Marble dots, jar vessel, marble grid, board lip               | **Custom** `el()`/`Shape`/`canvas`                                                              | Rounded rects + borders + shadows + absolute gloss circle + clip; `Shape`/`cutout_circles` if needed.                                                                                                                                                                 |
| Paper slip (+ removed/struck)                                 | **Custom**                                                                                      | `box_shadow(Shadow)`, `.strike(0, len, Some(color))`, `.layer_opacity(0.82)`; no kit equivalent.                                                                                                                                                                      |
| Tag field pills (peek, carried, confirm chip)                 | **Custom**                                                                                      | Needs `.on_long_press` + `.on_hover_change` + `.on_focus_change`, per-hue flooded state; rune-kit has no tag/pill component matching Lamplight.                                                                                                                       |
| Buttons (cherry / hairline / quiet), pill toggles, sort chips | **Custom** (or skinned `rune_kit::Button`)                                                      | `ButtonSkin` can override fill/ink/shadows/hover/pressed (`controls/actions/skin.rs:42-57`) but `rune-kit::Button` brings kit metrics/focus ring and no pressed-opacity token; custom `el().role("button").focusable(true).press_on_return()` is ~15 lines and exact. |
| Text fields (add person, reason, search, edit)                | **Custom `rune::text_input`** (or `rune-kit::TextInput`/`TextArea` + `Field` if adopting a Kit) | `text_input` has IME/paste/undo/.single_line/.on_submit/.return_inserts_newline; exact Lamplight 14 px radius/hairline ground/board fields without kit shell/elevation. `rune_kit::TextArea::auto_grow` is the only feature worth mimicking if you stay custom.       |
| Composer, undo queue, meanings expander, beginnings checklist | **Custom** `El` trees + app state                                                               | Inline design, no modal; `El` transition/enter_delay, `Tx::announce`, `El::hidden`.                                                                                                                                                                                   |
| Week chart                                                    | **Custom** (`el()` bars or `Shape`)                                                             | `rune-kit::BarChart` is single-colour, axis/frame styled, no per-bar honey/cherry/empty-week treatment (`crates/rune-kit-core/src/chart/bar.rs:1-140`).                                                                                                               |
| Tag split track + legend                                      | **Custom** `row()` with `.grow(count)` segments / `Shape`                                       | Simple flex split; no kit component.                                                                                                                                                                                                                                  |
| Real dialogs / popovers / toasts (if ever added)              | `rune-kit::{Dialog, Popover, Toast}` with a Lamplight `Kit`, mounted with `rune_kit::root`      | They carry focus trapping, dismissal, ARIA; or use raw `El::modal_tx`/`.anchored` directly (`examples/react-port`).                                                                                                                                                   |
| Overlay/scroll bars                                           | `rune-kit::ScrollBarStyle` optional; default Rune scroll is fine                                | Chapter strip scrollbar hidden on web mirror; native overlay bars follow system pref.                                                                                                                                                                                 |
| Icons                                                         | **Custom** `Shape`/`Icon` or text glyphs                                                        | rune-kit `Glyph` slots are SVG `Icon { name, view, body }` shapes (`tokens/glyphs.rs:1-30`; `rune-text-types/src/icon/mod.rs:26-30`); we need almost none (only `‹`, `+`, `−`, circles).                                                                              |

### Capabilities needing new code / workarounds / watch-outs

1. **Expo TTF family names for SemiBold faces** (`Karla SemiBold`, `Caveat SemiBold`): use
   variable fonts, use `Family::Named("Karla SemiBold")`, or re-generate the static TTF so its
   family is `Karla`/`Caveat` (see §1). Verify with a headless snapshot that weight 600 renders
   the intended face.
2. **Pressed opacity (0.75 / 0.8)**: no pressed-opacity builder; blend fill/label tokens toward
   the ground and use `.press_fill/.press_color/.press_border`, or state if truly needed.
3. **Shelf-edge bottom lip + uniform hairline**: `.border_sides` replaces `.border`; use a
   clipped child strip or nested elements.
4. **Web font features/size**: disable `embedded-fonts` via `default-features = false` on
   wasm, also disable `jspi` for Safari/Firefox; `font_url` paths are page-relative (must live
   under the `/marble-jar/` output). `include_bytes!` works cross-platform but puts font bytes
   in wasm.
5. **Missing symbol glyphs** (`▸`, `✕`, `↻`, `⌘`, `✓`, `→`): absent from all three fonts; draw
   with `Shape`/`Icon` or add a covering font. `‹`, `−`, `·`, `…`, `—`, quotes are covered.
6. **Text/layout defaults:** text single-line unless `.wrap()` (text-only; containers need
   `.flex_wrap()`); flex children don't shrink unless `.shrink()`/`.truncate()`; scroll
   containers need bounded height + `.min_h(0.0)`; `center_y()` is cross-axis. These differ
   from React Native/Web CSS habits (`REACT.md:114-119`).
7. **Entrance motion requires an input cause:** board entrance stagger won't play on cold
   launch/first frame or data-arrival commits (motion lands instantly); `Tx::animated()` forces
   it. Reduce Motion replaces travel with a 0.18 s fade automatically.
8. **`rune-kit` palette mismatch:** if adopting rune-kit, the Lamplight palette and tag hues
   must be mapped through `Palette` + `KitExt`; `Type` has no display/hand slots. For this
   product a custom token module + custom `El` builders is smaller and more faithful than
   bending a full `Kit`.

## Source index

- Rune checkout `f85b8761abf261c819c10afff7b62bea31266841`: `README.md`, `REACT.md`, `WEB.md`,
  `crates/rune/README.md`, `crates/rune-kit/README.md`, `examples/{hello,todo,shapes,react-port,kit-gallery}`,
  `crates/rune-host/src/app/{spec.rs,web.rs}`, `crates/rune-el/src/**`, `crates/rune-core/src/{tok.rs,color.rs,theme.rs}`,
  `crates/rune-text/src/**`, `crates/rune-text-fonts/src/fonts/**`, `crates/rune-image/src/**`,
  `crates/rune-kit-core/src/**`, `crates/rune-motion/src/**`.
- Repo: `DESIGN.md`, `components/lamplight.tsx`, `constants/lamplight.ts`,
  `constants/braving.ts`, `node_modules/@expo-google-fonts/{bricolage-grotesque,karla,caveat}/**`.
- Upstream repo: https://github.com/anomalyco/rune (pinned rev above; web/React guides as
  rendered in the checkout).
