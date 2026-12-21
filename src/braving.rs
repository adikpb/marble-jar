//! BRAVING taxonomy and fixed product copy facts.

pub const BRAVING_TAGS: [&str; 7] = [
    "Boundaries",
    "Reliability",
    "Accountability",
    "Vault",
    "Integrity",
    "Non-judgment",
    "Generosity",
];

pub const TAG_GLOSSES: [(&str, &str); 7] = [
    ("Boundaries", "What's okay and what's not — stated clearly."),
    ("Reliability", "Do what you say, again and again."),
    ("Accountability", "Own mistakes, make amends."),
    ("Vault", "Keep confidences; don't share what isn't yours."),
    ("Integrity", "Choose right over easy, even unseen."),
    ("Non-judgment", "Listen without ranking or shaming."),
    ("Generosity", "Assume the best possible motive first."),
];

pub const UNTAGGED_LABEL: &str = "Untagged";
pub const UNTAGGED_HUE: &str = "#B9B2A1";

pub const BRAVING_GUIDE: &str =
    "BRAVING is seven plain words for what trust is made of — tap one to see what it means.";
pub const WHY_HINT: &str =
    "Give the moment a few words and a BRAVING tag — every marble has a why.";

pub fn valid_tag(tag: &str) -> bool {
    BRAVING_TAGS.contains(&tag)
}

pub fn gloss(tag: &str) -> Option<&'static str> {
    TAG_GLOSSES
        .iter()
        .find_map(|(name, gloss)| (*name == tag).then_some(*gloss))
}

pub fn tag_label(tag: &str) -> String {
    let trimmed = tag.trim();
    if trimmed.is_empty() {
        UNTAGGED_LABEL.to_owned()
    } else {
        trimmed.to_owned()
    }
}

pub fn tag_hue_hex(tag: &str) -> &'static str {
    match tag.trim() {
        "Boundaries" => "#BE9A4E",
        "Reliability" => "#7C9DB4",
        "Accountability" => "#9A7FA8",
        "Vault" => "#BB7E5C",
        "Integrity" => "#5F9E97",
        "Non-judgment" => "#BE8B93",
        "Generosity" => "#9AA064",
        _ => UNTAGGED_HUE,
    }
}
