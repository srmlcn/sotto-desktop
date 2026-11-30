//! Copying the recovery phrase, and taking it back off the clipboard after a while.

use std::time::Duration;

/// How long the phrase may sit on the clipboard before Sotto clears it.
pub const CLEAR_AFTER: Duration = Duration::from_secs(60);

/// Puts `text` on the system clipboard, then clears it after `after` unless the user has
/// copied something else since. Nothing is blocked: this only shortens the window in
/// which other apps (or clipboard history) can read the phrase.
///
/// The background thread also keeps the clipboard alive, which X11 and Wayland need for
/// the copied text to stay available.
pub fn copy_then_clear(text: String, after: Duration) -> Result<(), String> {
    let mut cb = arboard::Clipboard::new().map_err(|e| e.to_string())?;
    cb.set_text(text.clone()).map_err(|e| e.to_string())?;
    std::thread::Builder::new()
        .name("sotto-clipboard".into())
        .spawn(move || {
            std::thread::sleep(after);
            if cb.get_text().is_ok_and(|now| now == text) {
                let _ = cb.clear();
            }
        })
        .map_err(|e| e.to_string())?;
    Ok(())
}
