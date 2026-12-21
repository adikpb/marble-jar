//! Pure root view: safe-area frame around the shelf or jar room.

use rune::{Cx, El, col};

use crate::app::{Screen, State};
use crate::theme;
use crate::{room, shelf};

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let [top, right, bottom, left] = cx.safe_area();
    let bottom_pad = bottom.max(cx.keyboard_inset());
    let width = cx.window_size().0;
    let ground = theme::colors().ground;
    let root = col()
        .key("app-root")
        .w_full()
        .h_full()
        .min_h(0.0)
        .fill(ground)
        .pt(top)
        .pr(right)
        .pb(bottom_pad)
        .pl(left);
    match &s.screen {
        Screen::Shelf => root.child(shelf::view(s, width)),
        Screen::Room(id) => root.child(room::view(s, id, width)),
    }
}
