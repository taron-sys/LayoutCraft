//! The services the app takes from the machine it runs on, in one place so that the browser build (`docs/71-browser-host.md`) has an
//! equivalent for each and the rest of the app does not ask "which platform?".
//!
//! Stage 2 of that plan. What is here: the wall clock and dropped files. What the other services do in the browser, and why they need no
//! code here yet:
//! - Settings and recent files (`settings.rs`): `settings::file` answers `None` when there is no folder (no `APPDATA`, no `HOME`, no program
//!   path, as in the browser); the app then remembers nothing between runs and says so. Stage 3 stores them in the browser instead.
//! - File dialogs (`main.rs`, `file_dialog`): drawings, stencils and model JSON come through `request_pick`; the other opens cannot be
//!   served in the browser yet and say so through `unavailable` (docs/71, stage 5).
//! - Clipboard and theme: `egui` and `eframe` provide both in the browser.
//! - The title bar: the browser draws the page, so there is no window to draw a title bar or window buttons for (`titlebar::own_title_bar`).
use std::path::PathBuf;
use std::time::SystemTime;

/// The wall clock. `SystemTime::now()` panics in the browser; there the time comes from the page's `Date`.
pub(crate) fn now() -> SystemTime {
    #[cfg(not(target_arch = "wasm32"))]
    {
        SystemTime::now()
    }
    #[cfg(target_arch = "wasm32")]
    {
        SystemTime::UNIX_EPOCH + std::time::Duration::from_millis(js_sys::Date::now().max(0.0) as u64)
    }
}

/// What a file the user brought in is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pick {
    /// A drawing to open (File > Open, or a file dropped on the window).
    Drawing,
    /// A stencil to open in the Shapes pane.
    Stencil,
    /// A LayoutCraft model JSON file to open as a new drawing.
    Model,
}

impl Pick {
    /// The file types the browser's chooser offers.
    #[cfg(target_arch = "wasm32")]
    fn accept(self) -> &'static str {
        match self {
            Pick::Drawing => ".vsdx,.vstx,.vsdm,.vstm,.vsd,.vss,.vst,.vdx,.vsx,.vtx,.excalidraw,.drawio,.bpmn,.bpm,.dxf,.mmd,.mermaid,.dot,.gv,.graphml,.json",
            Pick::Stencil => ".vssx,.vss,.vsx",
            Pick::Model => ".json",
        }
    }
}

/// A file read in the browser: what it is for, its name and its bytes (or why they could not be read).
pub(crate) struct Read {
    pub kind: Pick,
    pub name: PathBuf,
    pub bytes: Result<Vec<u8>, String>,
}

/// The files dropped on the window in this frame. On the desktop they are paths to read. In the browser a path is only a name: the
/// contents are read in the background (the browser reads files asynchronously) and come back through [`finished_reads`], so this list is
/// empty there.
pub(crate) fn dropped_paths(ctx: &eframe::egui::Context) -> Vec<PathBuf> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        ctx.input(|input| input.raw.dropped_files.iter().map(|file| file.path().to_path_buf()).collect())
    }
    #[cfg(target_arch = "wasm32")]
    {
        let dropped = ctx.input(|input| input.raw.dropped_files.clone());
        for file in dropped {
            let ctx = ctx.clone();
            wasm_bindgen_futures::spawn_local(async move {
                let name = file.path().to_path_buf();
                let bytes = file.bytes_async().await;
                READY.with(|ready| ready.borrow_mut().push(Read { kind: Pick::Drawing, name, bytes }));
                ctx.request_repaint();
            });
        }
        Vec::new()
    }
}

#[cfg(target_arch = "wasm32")]
thread_local! {
    static READY: std::cell::RefCell<Vec<Read>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Files whose contents have been read since the last call. Always empty on the desktop, where dialogs and drops give paths.
pub(crate) fn finished_reads() -> Vec<Read> {
    #[cfg(target_arch = "wasm32")]
    {
        READY.with(|ready| std::mem::take(&mut *ready.borrow_mut()))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        Vec::new()
    }
}

/// Asks the person for a file of `kind`. In the browser this opens the browser's file chooser and the answer comes back through
/// [`finished_reads`]; the desktop's dialogs answer at once, so this does nothing there.
pub(crate) fn request_pick(ctx: &eframe::egui::Context, kind: Pick) {
    #[cfg(target_arch = "wasm32")]
    {
        use wasm_bindgen::JsCast;
        let Some(document) = web_sys::window().and_then(|window| window.document()) else {
            return;
        };
        let Some(input) = document.create_element("input").ok().and_then(|element| element.dyn_into::<web_sys::HtmlInputElement>().ok()) else {
            return;
        };
        input.set_type("file");
        input.set_accept(kind.accept());
        let chosen = input.clone();
        let ctx = ctx.clone();
        let on_change = wasm_bindgen::closure::Closure::once(move || {
            let Some(file) = chosen.files().and_then(|files| files.get(0)) else {
                return;
            };
            wasm_bindgen_futures::spawn_local(async move {
                let name = PathBuf::from(file.name());
                let bytes = match wasm_bindgen_futures::JsFuture::from(file.array_buffer()).await {
                    Ok(buffer) => Ok(js_sys::Uint8Array::new(&buffer).to_vec()),
                    Err(_) => Err("the browser could not read the file".to_string()),
                };
                READY.with(|ready| ready.borrow_mut().push(Read { kind, name, bytes }));
                ctx.request_repaint();
            });
        });
        input.set_onchange(Some(on_change.as_ref().unchecked_ref()));
        on_change.forget();
        input.click();
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (ctx, kind);
    }
}

/// Writes `bytes` as the file `path`. On the desktop that is a crash-safe write; in the browser there is no folder to write to, so the
/// file name of `path` becomes a download (the browser decides where it goes, and may ask).
pub(crate) fn write_file(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        craft_atomic::atomic_write(path, bytes)
    }
    #[cfg(target_arch = "wasm32")]
    {
        use wasm_bindgen::JsCast;
        let name = path.file_name().map_or_else(|| "drawing".to_string(), |name| name.to_string_lossy().to_string());
        let failed = |what: &str| std::io::Error::other(format!("the browser could not start the download ({what})"));
        let parts = js_sys::Array::new();
        parts.push(&js_sys::Uint8Array::from(bytes));
        let blob = web_sys::Blob::new_with_u8_array_sequence(&parts).map_err(|_| failed("blob"))?;
        let url = web_sys::Url::create_object_url_with_blob(&blob).map_err(|_| failed("address"))?;
        let anchor = web_sys::window()
            .and_then(|window| window.document())
            .and_then(|document| document.create_element("a").ok())
            .and_then(|element| element.dyn_into::<web_sys::HtmlAnchorElement>().ok())
            .ok_or_else(|| failed("link"))?;
        anchor.set_href(&url);
        anchor.set_download(&name);
        anchor.click();
        let _ = web_sys::Url::revoke_object_url(&url);
        Ok(())
    }
}

/// The page's local storage (where the browser build keeps the settings), if the browser gives it.
#[cfg(target_arch = "wasm32")]
pub(crate) fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_clock_is_after_the_year_2020_and_does_not_go_backwards() {
        let first = super::now();
        let second = super::now();
        assert!(second >= first);
        let seconds = first.duration_since(std::time::UNIX_EPOCH).expect("after 1970").as_secs();
        assert!(seconds > 1_577_836_800, "the clock reads {seconds} s");
    }
}

std::thread_local! {
    static UNAVAILABLE: std::cell::RefCell<Option<&'static str>> = const { std::cell::RefCell::new(None) };
}

/// A command asked for something the browser build cannot do yet (a file dialog other than the drawing and stencil choosers). The words
/// name the command; the app shows them in the status line through `take_unavailable` (AGENTS rule 7: no silent "nothing chosen").
#[cfg(target_arch = "wasm32")]
pub(crate) fn unavailable(what: &'static str) {
    UNAVAILABLE.with(|slot| *slot.borrow_mut() = Some(what));
}

/// The command that could not be served since the last call, if any.
pub(crate) fn take_unavailable() -> Option<&'static str> {
    UNAVAILABLE.with(|slot| slot.borrow_mut().take())
}
