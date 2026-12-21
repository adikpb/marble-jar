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

fn main() {
    #[cfg(not(target_arch = "wasm32"))]
    {
        rune::set_app_id(app::APP_ID);
        rune::url_schemes([app::URL_SCHEME]);
    }
    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    if !rune::is_headless() && !rune::single_instance(app::APP_ID) {
        return;
    }
    app::start();
}
