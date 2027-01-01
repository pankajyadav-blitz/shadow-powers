use std::sync::atomic::{AtomicBool, Ordering};

const ADVICE: &str = "Install the newest graphics driver (Windows Update, Optional updates), restart the computer and try again.\n\nIf it still does not start, send a picture of this message to the friend who gave you the game.";

/// A Windows game has no terminal, so without this a game that cannot start would close without a word.
pub fn show_trouble_in_a_window() {
    let print_trouble = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |trouble| {
        static IS_SHOWN: AtomicBool = AtomicBool::new(false);
        print_trouble(trouble);
        if !IS_SHOWN.swap(true, Ordering::SeqCst) {
            show_message(&format!("Rise of Fighters {} had to stop.\n\n{ADVICE}\n\n{trouble}", env!("CARGO_PKG_VERSION")));
        }
    }));
}

#[cfg(windows)]
fn show_message(message: &str) {
    const ERROR_ICON_IN_FRONT: u32 = 0x10 | 0x1_0000;
    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBoxW(owner: *mut std::ffi::c_void, text: *const u16, title: *const u16, style: u32) -> i32;
    }
    let as_windows_text = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (text, title) = (as_windows_text(message), as_windows_text("Rise of Fighters"));
    // SAFETY: both texts end with a zero and live until the window is closed.
    unsafe {
        MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), ERROR_ICON_IN_FRONT);
    }
}

#[cfg(not(windows))]
fn show_message(_message: &str) {}
