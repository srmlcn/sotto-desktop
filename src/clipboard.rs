//! Copying the recovery phrase, and taking it back off the clipboard after a while.

use std::sync::Mutex;
use std::time::Duration;

/// How long the phrase may sit on the clipboard before Sotto clears it.
pub const CLEAR_AFTER: Duration = Duration::from_secs(120);

/// The text Sotto last put on the clipboard. Holding the `Clipboard` keeps the copy
/// available on X11 and Wayland, where the copying app has to serve it.
struct Held {
    cb: arboard::Clipboard,
    text: String,
    /// Bumped on every copy, so a timer from an earlier copy can't clear a later one.
    generation: u64,
}

static HELD: Mutex<Option<Held>> = Mutex::new(None);

/// Puts `text` on the system clipboard, asking clipboard history and cloud sync to skip
/// it, then clears it after `after` unless the user has copied something else since.
/// Copying again restarts the countdown. Nothing is blocked: this only shortens the
/// window in which other apps can read the phrase.
pub fn copy_then_clear(text: String, after: Duration) -> Result<(), String> {
    let mut held = HELD.lock().unwrap_or_else(|e| e.into_inner());
    let (mut cb, generation) = match held.take() {
        Some(h) => (h.cb, h.generation + 1),
        None => (arboard::Clipboard::new().map_err(|e| e.to_string())?, 0),
    };
    let set = private(cb.set());
    if let Err(e) = set.text(text.clone()) {
        *held = Some(Held {
            cb,
            text: String::new(),
            generation,
        });
        return Err(e.to_string());
    }
    *held = Some(Held {
        cb,
        text,
        generation,
    });
    drop(held);

    std::thread::Builder::new()
        .name("sotto-clipboard".into())
        .spawn(move || {
            std::thread::sleep(after);
            clear(Some(generation));
        })
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// Copies ordinary, non-secret text (an account ID). Any pending phrase clear is
/// cancelled, since the phrase is no longer on the clipboard.
///
/// If the copy fails, nothing changes: a phrase still on the clipboard keeps its
/// pending clear.
pub fn copy_plain(text: String) -> Result<(), String> {
    let mut held = HELD.lock().unwrap_or_else(|e| e.into_inner());
    if held.is_none() {
        *held = Some(Held {
            cb: arboard::Clipboard::new().map_err(|e| e.to_string())?,
            text: String::new(),
            generation: 0,
        });
    }
    let h = held.as_mut().expect("set above");
    h.cb.set_text(text).map_err(|e| e.to_string())?;
    // The phrase is gone from the clipboard: forget it and cancel its timer.
    h.text.clear();
    h.generation += 1;
    Ok(())
}

/// Clears the phrase now if it's still on the clipboard. Call on shutdown: on Windows
/// and macOS the clipboard outlives the app, so a pending timer would never fire.
pub fn clear_now() {
    clear(None);
}

/// Clears the clipboard if it still holds what Sotto copied, and (when `generation` is
/// given) no newer copy has been made since.
fn clear(generation: Option<u64>) {
    let mut held = HELD.lock().unwrap_or_else(|e| e.into_inner());
    let Some(h) = held.as_mut() else { return };
    if generation.is_some_and(|g| g != h.generation) || h.text.is_empty() {
        return;
    }
    if h.cb.get_text().is_ok_and(|now| now == h.text) {
        let _ = h.cb.clear();
    }
    h.text.clear();
}

/// Marks the copy as sensitive, where the platform has a way to say so.
#[cfg(target_os = "windows")]
fn private(set: arboard::Set<'_>) -> arboard::Set<'_> {
    use arboard::SetExtWindows;
    // Skips both clipboard history and cloud clipboard sync.
    set.exclude_from_monitoring()
}

#[cfg(target_os = "macos")]
fn private(set: arboard::Set<'_>) -> arboard::Set<'_> {
    use arboard::SetExtApple;
    set.exclude_from_history()
}

#[cfg(all(unix, not(target_os = "macos")))]
fn private(set: arboard::Set<'_>) -> arboard::Set<'_> {
    use arboard::SetExtLinux;
    set.exclude_from_history()
}

#[cfg(not(any(unix, target_os = "windows")))]
fn private(set: arboard::Set<'_>) -> arboard::Set<'_> {
    set
}
