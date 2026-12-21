//! Lamplight Enamel design tokens (from `DESIGN.md`): one dark espresso world,
//! paper slips, cherry for live actions, honey for reporting, and the seven
//! BRAVING glass hues.

use std::sync::OnceLock;

use rune::tok::Family;
use rune::{Color, Shadow, TextStyle};

use crate::braving::tag_hue_hex;

pub struct Colors {
    pub ground: Color,
    pub board: Color,
    pub hairline: Color,
    pub shelf_edge: Color,
    pub ink: Color,
    pub ink_soft: Color,
    pub ink_faint: Color,
    pub cream: Color,
    pub paper: Color,
    pub paper_deep: Color,
    pub paper_ink: Color,
    pub paper_soft: Color,
    pub cherry: Color,
    pub cherry_deep: Color,
    pub honey: Color,
    pub empty_ring: Color,
    pub struck: Color,
    pub gloss: Color,
    pub tag_boundaries: Color,
    pub tag_reliability: Color,
    pub tag_accountability: Color,
    pub tag_vault: Color,
    pub tag_integrity: Color,
    pub tag_non_judgment: Color,
    pub tag_generosity: Color,
    pub tag_untagged: Color,
}

fn c(s: &str) -> Color {
    rune::hex(s).unwrap_or(Color::BLACK)
}

pub fn colors() -> &'static Colors {
    static COLORS: OnceLock<Colors> = OnceLock::new();
    COLORS.get_or_init(|| Colors {
        ground: c("#211410"),
        board: c("#2C1D14"),
        hairline: c("#503722"),
        shelf_edge: c("#170D08"),
        ink: c("#F5E9D2"),
        ink_soft: c("#D8BE98"),
        ink_faint: c("#A98F6E"),
        cream: c("#FBF3E2"),
        paper: c("#F4E8CF"),
        paper_deep: c("#EAD9B8"),
        paper_ink: c("#2B1E11"),
        paper_soft: c("#6B5638"),
        cherry: c("#BC3F27"),
        cherry_deep: c("#A03420"),
        honey: c("#D9A441"),
        empty_ring: c("#453019"),
        struck: c("#8A6F45"),
        gloss: c("#FFF6E0").alpha(0.75),
        tag_boundaries: c("#BE9A4E"),
        tag_reliability: c("#7C9DB4"),
        tag_accountability: c("#9A7FA8"),
        tag_vault: c("#BB7E5C"),
        tag_integrity: c("#5F9E97"),
        tag_non_judgment: c("#BE8B93"),
        tag_generosity: c("#9AA064"),
        tag_untagged: c("#B9B2A1"),
    })
}

pub fn tag_hue(tag: &str) -> Color {
    let cs = colors();
    match tag_hue_hex(tag) {
        "#BE9A4E" => cs.tag_boundaries,
        "#7C9DB4" => cs.tag_reliability,
        "#9A7FA8" => cs.tag_accountability,
        "#BB7E5C" => cs.tag_vault,
        "#5F9E97" => cs.tag_integrity,
        "#BE8B93" => cs.tag_non_judgment,
        "#9AA064" => cs.tag_generosity,
        _ => cs.tag_untagged,
    }
}

// Shadows: pure black, downward only, generous blur (lamplight falloff).
pub fn shadow_pin() -> Shadow {
    Shadow {
        x: 0.0,
        y: 2.0,
        blur: 3.0,
        spread: 0.0,
        color: Color::BLACK.alpha(0.4),
        inset: false,
    }
}

pub fn shadow_slip() -> Shadow {
    Shadow {
        x: 0.0,
        y: 4.0,
        blur: 10.0,
        spread: 0.0,
        color: Color::BLACK.alpha(0.35),
        inset: false,
    }
}

pub fn shadow_board() -> Shadow {
    Shadow {
        x: 0.0,
        y: 5.0,
        blur: 14.0,
        spread: 0.0,
        color: Color::BLACK.alpha(0.4),
        inset: false,
    }
}

pub fn shadow_composer() -> Shadow {
    Shadow {
        x: 0.0,
        y: 6.0,
        blur: 16.0,
        spread: 0.0,
        color: Color::BLACK.alpha(0.4),
        inset: false,
    }
}

pub fn shadow_vessel() -> Shadow {
    Shadow {
        x: 0.0,
        y: 8.0,
        blur: 18.0,
        spread: 0.0,
        color: Color::BLACK.alpha(0.45),
        inset: false,
    }
}

// Typography — every face is explicit because the static SemiBold TTFs
// register under their own family names (`Karla SemiBold`, `Caveat SemiBold`).

pub fn display(size: f32, lh: f32) -> TextStyle {
    TextStyle::new(size, 700.0)
        .family(Family::Named("Bricolage Grotesque"))
        .lh(lh)
        .tracking(-0.01 * size)
}

pub fn display_44() -> TextStyle {
    display(44.0, 46.0)
}

pub fn display_40() -> TextStyle {
    display(40.0, 42.0)
}

pub fn display_30() -> TextStyle {
    display(30.0, 34.0)
}

pub fn display_22() -> TextStyle {
    display(22.0, 28.0)
}

pub fn display_20() -> TextStyle {
    display(20.0, 26.0)
}

pub fn display_19() -> TextStyle {
    display(19.0, 24.0)
}

pub fn display_18() -> TextStyle {
    display(18.0, 24.0)
}

pub fn body(size: f32, lh: f32) -> TextStyle {
    TextStyle::new(size, 400.0)
        .family(Family::Named("Karla"))
        .lh(lh)
}

pub fn body_16() -> TextStyle {
    body(16.0, 22.0)
}

pub fn body_15() -> TextStyle {
    body(15.0, 22.0)
}

pub fn body_14() -> TextStyle {
    body(14.0, 21.0)
}

pub fn body_13() -> TextStyle {
    body(13.0, 18.0)
}

pub fn semi(size: f32, lh: f32) -> TextStyle {
    // The 600 face is registered as its own family with Regular face weight.
    TextStyle::new(size, 400.0)
        .family(Family::Named("Karla SemiBold"))
        .lh(lh)
}

pub fn semi_14() -> TextStyle {
    semi(14.0, 20.0)
}

pub fn semi_13_5() -> TextStyle {
    semi(13.5, 19.0)
}

pub fn semi_13() -> TextStyle {
    semi(13.0, 18.0)
}

pub fn bold(size: f32, lh: f32) -> TextStyle {
    TextStyle::new(size, 700.0)
        .family(Family::Named("Karla"))
        .lh(lh)
}

pub fn bold_16() -> TextStyle {
    bold(16.0, 22.0)
}

pub fn bold_15() -> TextStyle {
    bold(15.0, 20.0)
}

pub fn hand(size: f32, lh: f32) -> TextStyle {
    // Caveat 600 registers as `Caveat SemiBold` with Regular face weight.
    TextStyle::new(size, 400.0)
        .family(Family::Named("Caveat SemiBold"))
        .lh(lh)
}

pub fn hand_20() -> TextStyle {
    hand(20.0, 24.0)
}

pub fn hand_24() -> TextStyle {
    hand(24.0, 30.0)
}
