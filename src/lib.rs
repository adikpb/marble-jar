#![forbid(unsafe_code)]

mod app;
mod braving;
mod components;
mod dates;
mod model;
mod room;
mod shelf;
mod storage;
mod theme;
mod view;

pub use app::{State, URL_SCHEME};

#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen(start))]
pub fn start() {
    app::start();
}

rune::android_main!(app::start);
