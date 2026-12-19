//! The editing engine (docs/34-desktop-build.md, step N1): the open drawing with its undo and redo history, the
//! clipboard and the opened stencils, behind a safe Rust API. The desktop app and the browser build (the same app
//! compiled to wasm, docs/71) use it directly, and so does the MCP server. Every method returns `Result<_, String>`, so every host reports
//! errors the same way.
pub mod borders;
mod builtin_templates;
pub mod layout;
pub mod data_link;
pub use builtin_templates::BUILTIN_TEMPLATES;
pub mod check;
pub mod compare;
pub mod drawio_edges;
pub mod drawio_export;
pub mod drawio_import;
pub mod dxf_import;
pub mod drawio_shapes;
pub mod dxf;
pub mod stencil_build;
pub mod svg_points;
pub mod excalidraw_export;
mod filled;
pub mod excalidraw_import;
pub mod inventory;
mod not_a_drawing;
mod painter;
pub mod pdf;
pub mod review;
pub mod sharefile;
pub mod bpmn;
pub mod mermaid;
pub mod mermaid_export;
pub mod dot;
pub mod graphml;
pub mod pptx;
pub mod table_import;
pub mod svgpdf;
pub mod ttf;
pub mod svgutil;
mod tidy;
pub mod webpage;
mod webpage_template;

/// A page's grid spacing and grid and ruler origins (`Engine::ruler_grid`, page op 42).
pub use layoutcraft_vsdx::pageops::RulerGrid;
/// The glue settings' bits, for hosts that show them.
pub use layoutcraft_vsdx::gluesettings;
/// A layer's Active / Snap / Glue switches (`Engine::layer_switches`).
pub use layoutcraft_vsdx::pageops::LayerSwitches;
use std::collections::BTreeMap;

pub use layoutcraft_vsdx::groupedit::EndTarget;
use layoutcraft_model::Document;
use layoutcraft_render::{render_png, scene_from_document_with_options, to_svg, Scene, SceneOptions};
use layoutcraft_vsdx::groupedit::GroupEditor;
use layoutcraft_vsdx::{import_document, media_bytes, Package};

/// Where on the page a neighbour of a shape goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Right,
    Left,
    Up,
    Down,
}

impl Direction {
    /// The unit step (x right, y up).
    pub fn step(self) -> (f64, f64) {
        match self {
            Direction::Right => (1.0, 0.0),
            Direction::Left => (-1.0, 0.0),
            Direction::Up => (0.0, 1.0),
            Direction::Down => (0.0, -1.0),
        }
    }
}

/// The line ends a new connector gets, as the file stores them (`BeginArrow`, `EndArrow`, `BeginArrowSize`,
/// `EndArrowSize`): the arrowhead numbers of `docs/43-ui-parity.md` (0 none, 1 open V, 4 filled triangle, ...) and the
/// sizes 0 (very small) to 6 (colossal). The session keeps the choice; it is not part of the drawing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ConnectorEnds {
    pub begin: u32,
    pub end: u32,
    pub begin_size: u32,
    pub end_size: u32,
}

impl Default for ConnectorEnds {
    /// What a connector gets without a choice: no arrowhead at the start, a filled triangle at the end, both medium.
    fn default() -> Self {
        Self { begin: 0, end: 4, begin_size: 2, end_size: 2 }
    }
}

/// A quick style: a name and the look it gives a shape, in the words of `Engine::edit` op 10. The colours and names are
/// LayoutCraft's own (docs/52, "Shape Styles: quick style gallery").
pub struct QuickStyle {
    pub name: &'static str,
    pub fill: &'static str,
    pub line: &'static str,
    pub text: &'static str,
    pub shadow: bool,
}

/// The quick styles the Shape Styles gallery offers, in the order it shows them.
pub const QUICK_STYLES: [QuickStyle; 7] = [
    QuickStyle { name: "Plain", fill: "#ffffff", line: "#4a5a70", text: "#1f2933", shadow: false },
    QuickStyle { name: "Soft fill", fill: "#e8eef7", line: "#7b8aa3", text: "#1f2933", shadow: false },
    QuickStyle { name: "Blue accent", fill: "#dbeafe", line: "#1d4ed8", text: "#1e3a8a", shadow: false },
    QuickStyle { name: "Green accent", fill: "#dcfce7", line: "#15803d", text: "#14532d", shadow: false },
    QuickStyle { name: "Orange accent", fill: "#ffedd5", line: "#c2410c", text: "#7c2d12", shadow: false },
    QuickStyle { name: "Shadow", fill: "#ffffff", line: "#111827", text: "#111827", shadow: true },
    QuickStyle { name: "Dark", fill: "#1f2933", line: "#0b1220", text: "#ffffff", shadow: false },
];

/// What an SVG file can become (`Engine::svg_choice`).
pub struct SvgChoice {
    /// The picture, drawn as PNG, for a preview.
    pub png: Vec<u8>,
    /// What neither form can keep.
    pub notes: Vec<String>,
    /// For editable shapes: what they cannot keep, or why the file cannot become shapes.
    pub shapes: Result<Vec<String>, String>,
}

/// The open page batch: its page, the package bytes before it (for undo), and the builder that collects shapes and
/// connectors until the batch ends and writes the page once.
struct BatchState {
    page: usize,
    before: Vec<u8>,
    builder: layoutcraft_vsdx::batch::PageBatch,
}

/// What a batch did:
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchSummary {
    pub page: usize,
    pub operations: usize,
    pub shapes: usize,
    pub connectors: usize,
}

impl BatchSummary {
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({"page": self.page, "operations": self.operations, "shapes": self.shapes, "connectors": self.connectors})
    }
}

/// The open drawing and everything an edit session keeps next to it. The fields are public while the wasm crate
/// still holds functions that have not moved into methods yet (they go away as the methods arrive).
#[derive(Default)]
pub struct Engine {
    pub document: Option<Document>,
    /// See `take_picture_notice`.
    picture_notice: Option<String>,
    /// What the last import numbered (media), so that an edit re-imports only the pages it changed.
    pub import_state: Option<layoutcraft_vsdx::ImportState>,
    pub package: Option<Package>,
    /// The package bytes behind `package` (what `export` returns).
    pub bytes: Vec<u8>,
    /// The model of the BPMN file the drawing was made from (`bpmn.rs`); an export merges what the page cannot say back in.
    pub(crate) bpmn_source: Option<bpmn::BpmnSource>,
    /// A review of a batch of changes that is going on (`review.rs`).
    pub(crate) review: Option<review::ReviewState>,
    /// Earlier package bytes, most recent last (`undo`).
    pub history: Vec<Vec<u8>>,
    /// Undone states for `redo`: (fingerprint of the bytes the undo led to, the bytes that were undone). An entry
    /// only counts while the document still is the state it led to, so any new edit makes it stale.
    pub redo: Vec<(u64, Vec<u8>)>,
    /// Copied shapes (their XML) for paste.
    pub clipboard: Vec<String>,
    /// For `drop_targets`: of one page in one state of the drawing, the shapes that call themselves containers.
    declared: Option<(usize, u64, BTreeMap<String, bool>)>,
    /// The last `edit` change (fingerprint before, fingerprint after, page, changed shape IDs, connects unchanged): lets
    /// `undo` and `redo` of that edit import only the changed shapes like the edit did.
    edit_hint: Option<(u64, u64, usize, Vec<String>, bool)>,
    /// External stencils opened next to the drawing (`None` = closed); they survive `open`.
    pub stencils: Vec<Option<Package>>,
    /// For stencils that were changed: the earlier states (to undo) and the undone ones (to redo).
    stencil_history: std::collections::BTreeMap<usize, (Vec<Package>, Vec<Package>)>,
    /// The index of the built-in "Basic shapes" stencil in `stencils`, once it was opened.
    pub builtin_stencil: Option<usize>,
    /// The other shipped stencils (`layoutcraft_vsdx::builtin::bundled_names`) by name, once opened: read only, like the built-in one.
    bundled_stencils: std::collections::BTreeMap<String, usize>,
    /// A setting of the host: a route edited by hand leaves the connector automatic instead of keeping it (off by default; `docs/66-connector-reroute.md`).
    leave_edited_routes: bool,
    /// Route connectors round the other shapes of the page (`set_avoid_shapes`, docs/66). Off by default until the conformance gate has been run.
    avoid_shapes: bool,
    /// `Connect` rows (old ids) of the connectors on the clipboard whose ends stay glued.
    pub clipboard_connects: Vec<String>,
    /// The move preview: the page, the fingerprint of the bytes, the editor of that page and its `Connect` rows.
    pub preview: Option<(usize, u64, GroupEditor, Vec<layoutcraft_vsdx::Connect>)>,
    /// The line ends new connectors get (see `set_connector_ends`); the session keeps it, the drawing does not.
    connector_ends: ConnectorEnds,
    /// Set when the open drawing was converted from an old Visio format (`.vsd`, `.vdx`, ...): what the user has to know.
    /// The drawing is a new `.vsdx` package from then on; the old file is never written.
    pub conversion: Option<Conversion>,
    /// While a master is edited: the session put aside, the stencil and the master.
    master_view: Option<Box<(Engine, usize, String)>>,
    /// An open page batch (issue #325): shapes, text and connectors collect until `end_batch` writes the page once.
    batch: Option<BatchState>,
}

/// How the open drawing came out of an old format.
#[derive(Debug, Clone)]
pub struct Conversion {
    /// The format of the file that was opened.
    pub format: &'static str,
    /// What was left behind or is only approximate.
    pub notes: Vec<String>,
}

impl Conversion {
    /// One paragraph for the host to show.
    pub fn message(&self) -> String {
        let mut text = format!("Converted from the {} to a new .vsdx drawing; the original file is not changed.", self.format);
        if !self.notes.is_empty() {
            text.push_str(&format!(" Please check: {}.", self.notes.join("; ")));
        }
        text
    }
}

/// The bytes of a `.vsdx` package: `bytes` themselves, or the conversion of a drawing in an old format.
fn as_package_bytes(bytes: Vec<u8>) -> Result<(Vec<u8>, Option<Conversion>), String> {
    let Some(kind) = layoutcraft_vsdx::legacy::detect(&bytes) else {
        return Ok((bytes, None));
    };
    let converted = layoutcraft_vsdx::legacy::convert(&bytes).map_err(|error| error.to_string())?;
    Ok((converted.vsdx, Some(Conversion { format: kind.describe(), notes: converted.notes })))
}

/// `seconds` since 1970-01-01 (UTC) as the date a comment carries, `YYYY-MM-DDTHH:MM:SS`. The host reads the clock (this
/// crate also runs as WebAssembly, where it may not) and passes the seconds in.
pub fn comment_date(seconds: i64) -> String {
    let (days, rest) = (seconds.div_euclid(86_400), seconds.rem_euclid(86_400));
    // days to a civil date (Howard Hinnant's public-domain algorithm)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}", rest / 3600, rest % 3600 / 60, rest % 60)
}

/// A hash of the package bytes: what ties an undone state to the document it came from.
pub fn fingerprint(bytes: &[u8]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    bytes.len().hash(&mut hasher);
    bytes.hash(&mut hasher);
    hasher.finish()
}

/// The stencil index that names the masters of the open drawing itself (the document's own shapes, listed by `masters_json`) in
/// `stencil_thumb`, `stencil_drop` and `connect_new_neighbour`: a host shows them as one more group in its Shapes pane.
pub const DOCUMENT_STENCIL: usize = usize::MAX;

impl Engine {
    pub fn new() -> Self {
        Self::default()
    }

    /// Open a VSDX / VSTX from its bytes: the undo history, redo states and the clipboard are cleared (opened stencils stay).
    /// A drawing in an old format (binary or XML) is converted first; [`Engine::conversion`] then says so.
    pub fn open(&mut self, bytes: Vec<u8>) -> Result<(), String> {
        self.not_while_editing_a_master()?;
        let (bytes, conversion) = as_package_bytes(bytes)?;
        // Same path as the wasm build always used for a first import (a package without `source`).
        let package = Package::from_reader(std::io::Cursor::new(bytes.clone())).map_err(|error| not_a_drawing::unreadable(&bytes, &error.to_string()))?;
        if let Some(reason) = not_a_drawing::other_package(&package) {
            return Err(reason);
        }
        let (document, import_state) = layoutcraft_vsdx::import_document_with(&package, None).map_err(|error| error.to_string())?;
        self.install(bytes, package, document, import_state);
        self.conversion = conversion;
        Ok(())
    }

    /// Open a document model's JSON (LayoutCraft's own model file) as a new drawing. The model does not carry the package:
    /// picture bytes, master definitions and parts a drawing keeps only in its package are not loaded. The returned notice
    /// says what was left out.
    pub fn open_model_json(&mut self, bytes: &[u8]) -> Result<String, String> {
        self.not_while_editing_a_master()?;
        let document = Document::from_slice(bytes).map_err(|error| format!("This is not a LayoutCraft model file: {error}"))?;
        document.validate().map_err(|error| error.to_string())?;
        let (pages, pictures) = (document.pages.len(), document.media.len());
        let package = layoutcraft_vsdx::fresh::write_fresh_document(&document).map_err(|error| error.to_string())?;
        self.open(package)?;
        let mut notice = format!("The model file kept {pages} page(s)");
        if pictures > 0 {
            notice.push_str(&format!("; its {pictures} picture reference(s) have no image bytes"));
        }
        notice.push_str("; master definitions and package-only parts are not in the model file.");
        Ok(notice)
    }

    /// What a model JSON file cannot carry from the open drawing: `(pictures, masters)`, the references it keeps but the
    /// bytes and definitions it does not. `None` when no drawing is open.
    pub fn model_json_losses(&self) -> Option<(usize, usize)> {
        let document = self.document.as_ref()?;
        let pictures = document.media.len();
        let masters = self
            .masters_json()
            .ok()
            .and_then(|json| serde_json::from_str::<serde_json::Value>(&json).ok())
            .and_then(|value| value.as_array().map(Vec::len))
            .unwrap_or(0);
        Some((pictures, masters))
    }

    /// The words a host shows after saving the model JSON, naming what the file left behind; None when nothing was.
    pub fn model_json_loss_notice(&self) -> Option<String> {
        let (pictures, masters) = self.model_json_losses()?;
        let missing: Vec<String> = [(pictures, "picture(s)"), (masters, "master definition(s)")]
            .into_iter()
            .filter(|(count, _)| *count > 0)
            .map(|(count, what)| format!("{count} {what}"))
            .collect();
        (!missing.is_empty()).then(|| format!("The model file does not carry {}; Save as .vsdx keeps those.", missing.join(" and ")))
    }

    /// What the user has to know about the drawing just opened, for the host to show: that it was converted from an old
    /// format, which shapes could not be read, and which pages had to be given a height.
    pub fn open_notice(&self) -> Option<String> {
        let mut notes: Vec<String> = self.conversion.iter().map(Conversion::message).collect();
        let left_out = self.import_state.as_ref().map(layoutcraft_vsdx::ImportState::left_out).unwrap_or_default();
        if let Some(first) = left_out.first() {
            let (count, shapes) = (left_out.len(), if left_out.len() == 1 { "shape" } else { "shapes" });
            notes.push(format!("{count} {shapes} could not be read and will not be shown; the file keeps what it holds. First: {first}."));
        }
        let unsized_pages = self.import_state.as_ref().map(layoutcraft_vsdx::ImportState::pages_without_height).unwrap_or_default();
        if !unsized_pages.is_empty() {
            let named = unsized_pages.iter().map(|name| format!("\"{name}\"")).collect::<Vec<_>>().join(", ");
            notes.push(format!("No page height in the file for {named}: {} in is assumed.", layoutcraft_vsdx::ASSUMED_PAGE_HEIGHT));
        }
        (!notes.is_empty()).then(|| notes.join(" "))
    }

    /// Start a new, empty drawing: one page of `width` x `height` inches (shown in millimetres when `metric`) called `name`.
    pub fn new_blank(&mut self, width: f64, height: f64, metric: bool, name: &str) -> Result<(), String> {
        self.not_while_editing_a_master()?;
        let options = layoutcraft_vsdx::BlankOptions { width_in: width, height_in: height, metric, name: name.to_string() };
        let bytes = layoutcraft_vsdx::write_blank_document(&options).map_err(|e| e.to_string())?;
        let package = Package::from_bytes(&bytes).map_err(|e| e.to_string())?;
        let (document, import_state) = layoutcraft_vsdx::import_document_with(&package, None).map_err(|e| e.to_string())?;
        self.install(bytes, package, document, import_state);
        Ok(())
    }

    /// Start a new drawing from a template's bytes (`.vstx`, or a drawing used as a model; old formats are converted first). The new
    /// drawing has the template's pages, styles and shapes, is saved as a drawing and not as a template, and belongs to no file: the
    /// template is only read.
    pub fn new_from_template(&mut self, bytes: Vec<u8>) -> Result<(), String> {
        self.not_while_editing_a_master()?;
        let (bytes, conversion) = as_package_bytes(bytes)?;
        let drawing = layoutcraft_vsdx::template::template_as_drawing(&bytes).map_err(|error| error.0)?;
        self.open(drawing)?;
        self.conversion = conversion;
        Ok(())
    }

    fn install(&mut self, bytes: Vec<u8>, package: Package, document: Document, import_state: layoutcraft_vsdx::ImportState) {
        self.import_state = Some(import_state);
        self.document = Some(document);
        self.package = Some(package);
        self.bytes = bytes;
        self.history.clear();
        self.bpmn_source = None;
        self.review = None;
        self.redo.clear();
        self.clipboard.clear();
        self.clipboard_connects.clear();
        self.conversion = None;
        self.edit_hint = None;
        self.batch = None;
    }

    /// Is a page batch open (shapes, text and connectors collecting until `end_batch`)?
    pub fn batch_active(&self) -> bool {
        self.batch.is_some()
    }

    /// Open a page batch (issue #325): many shapes, their text and connectors are collected in memory and written to
    /// the page once in `end_batch`, which is ONE undo step. Inside a batch `draw`, `add_connector`/`connect_shapes`/
    /// `add_connector_between` and `edit` op 8 (text) work; other commands are refused until the batch ends.
    pub fn begin_batch(&mut self, page: usize) -> Result<(), String> {
        self.not_while_editing_a_master()?;
        if self.batch.is_some() {
            return Err("a batch is already open: end or cancel it first".to_string());
        }
        let package = self.package.as_ref().ok_or("no document")?;
        let pages = package.pages().map_err(|error| error.to_string())?;
        if page >= pages.len() {
            return Err(format!("page {page} is out of range"));
        }
        if self.layer_switches(page)?.iter().any(|layer| layer.active) {
            return Err("a page with active layers cannot be batched yet: turn off the active layer switches or add shapes one at a time".to_string());
        }
        let mut builder = layoutcraft_vsdx::batch::PageBatch::new(package, page).map_err(|error| error.to_string())?;
        builder.set_avoid_shapes(self.avoid_shapes);
        self.batch = Some(BatchState { page, before: self.bytes.clone(), builder });
        Ok(())
    }

    /// End the open batch: write every shape and connector it collected onto the page in one package write, as ONE
    /// undo step. Returns what the batch did.
    pub fn end_batch(&mut self) -> Result<BatchSummary, String> {
        let Some(state) = self.batch.take() else {
            return Err("no batch is open".to_string());
        };
        let counts = state.builder.counts();
        if counts.operations == 0 {
            return Ok(BatchSummary { page: state.page, operations: 0, shapes: 0, connectors: 0 });
        }
        let package = self.package.as_ref().ok_or("no document")?;
        let (bytes, counts) = state.builder.finish(package).map_err(|error| error.to_string())?;
        let package_new = Package::from_written_bytes(&bytes).map_err(|error| error.to_string())?;
        self.adopt_package_edit(bytes, package_new, None)?;
        self.history.push(state.before);
        self.edit_hint = None;
        Ok(BatchSummary { page: state.page, operations: counts.operations, shapes: counts.shapes, connectors: counts.connectors })
    }

    /// Drop the open batch without writing anything. Returns how many operations it had collected.
    pub fn cancel_batch(&mut self) -> Result<usize, String> {
        let Some(state) = self.batch.take() else {
            return Err("no batch is open".to_string());
        };
        Ok(state.builder.counts().operations)
    }

    /// Re-open `bytes` as the current document and make it the export source.
    pub fn adopt(&mut self, bytes: Vec<u8>) -> Result<(), String> {
        let package = Package::from_bytes(&bytes).map_err(|error| error.to_string())?;
        self.adopt_package(bytes, package)
    }

    /// `adopt` for bytes that were parsed already (the edit path parses its result once for the connector check).
    pub fn adopt_package(&mut self, bytes: Vec<u8>, package: Package) -> Result<(), String> {
        self.adopt_package_edit(bytes, package, None)
    }

    /// `adopt_package`, with `edit` naming the shape IDs the page edit changed: the importer then parses and resolves only
    /// those shapes and takes the rest of the page from the previous import.
    pub fn adopt_package_edit(&mut self, bytes: Vec<u8>, package: Package, edit: Option<&layoutcraft_vsdx::EditHint>) -> Result<(), String> {
        if self.batch.is_some() {
            return Err("a batch is open: end or cancel it first".to_string());
        }
        let previous = match (&self.package, &self.document, &self.import_state) {
            (Some(old_package), Some(old_document), Some(old_state)) => Some((old_package, old_document, old_state)),
            _ => None,
        };
        let (document, import_state) = layoutcraft_vsdx::import_document_with_edit(&package, previous, edit).map_err(|error| error.to_string())?;
        self.import_state = Some(import_state);
        self.document = Some(document);
        self.package = Some(package);
        self.bytes = bytes;
        Ok(())
    }

    /// The current document as VSDX bytes (`None` when nothing is open).
    pub fn export(&self) -> Option<&[u8]> {
        if self.bytes.is_empty() {
            None
        } else {
            Some(&self.bytes)
        }
    }

    pub fn document(&self) -> Option<&Document> {
        self.document.as_ref()
    }

    /// Number of pages of the open drawing (`None` when nothing is open).
    pub fn page_count(&self) -> Option<usize> {
        self.document.as_ref().map(|document| document.pages.len())
    }

    /// The imported document model as JSON (the web shell's `model()`).
    pub fn json(&self) -> Option<String> {
        self.document.as_ref().and_then(|document| serde_json::to_string(document).ok())
    }

    /// One page as SVG; `print` leaves out shapes on non-printing layers. `None` when nothing is open.
    pub fn svg(&self, page: usize, print: bool) -> Option<Result<String, String>> {
        self.page_scene(page, print).map(|scene| scene.map(|scene| to_svg(&scene)))
    }

    /// The SVG file to hand out (an export): `svg` with the document's description (its properties) as the `<desc>` of the picture, so that a viewer can say what the drawing is about.
    pub fn svg_described(&self, page: usize, print: bool) -> Option<Result<String, String>> {
        self.svg(page, print).map(|svg| svg.map(|svg| self.with_description(svg)))
    }

    fn with_description(&self, svg: String) -> String {
        let description = self.package.as_ref().map(|package| layoutcraft_vsdx::docprops::read_doc_props(package).description).unwrap_or_default();
        let description = description.trim();
        if description.is_empty() {
            return svg;
        }
        let escaped = description.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
        let svg = svg.replacen("aria-labelledby=\"vl-title\"", "aria-labelledby=\"vl-title\" aria-describedby=\"vl-desc\"", 1);
        match svg.find("</title>") {
            Some(at) => {
                let at = at + "</title>".len();
                format!("{}<desc id=\"vl-desc\">{escaped}</desc>{}", &svg[..at], &svg[at..])
            }
            None => svg,
        }
    }

    /// The page as a PNG, `scale` pixels for each of the 96 per inch of the page. `None` when no document is open.
    pub fn png(&self, page: usize, scale: f64) -> Option<Result<Vec<u8>, String>> {
        self.page_scene(page, false).map(|scene| scene.and_then(|scene| render_png(&scene, scale)))
    }

    fn page_scene(&self, page: usize, print: bool) -> Option<Result<Scene, String>> {
        self.document.as_ref().map(|document| {
            let mut media = BTreeMap::new();
            if let Some(package) = self.package.as_ref() {
                for (id, record) in &document.media {
                    if let Some(bytes) = media_bytes(package, record) {
                        media.insert(id.clone(), bytes);
                    }
                }
            }
            scene_from_document_with_options(document, page, &media, SceneOptions { print, fit_text: true })
                .map_err(|error| error.to_string())
        })
    }

    /// Undo the last edit. `Ok(false)` when there is nothing to undo.
    pub fn undo(&mut self) -> Result<bool, String> {
        if self.batch.is_some() {
            return Err("a batch is open: end or cancel it first".to_string());
        }
        let Some(previous) = self.history.pop() else {
            return Ok(false);
        };
        let undone = self.bytes.clone();
        let (current, target) = (fingerprint(&undone), fingerprint(&previous));
        self.redo.push((target, undone));
        let edit = self.edit_hint_for(current, target);
        self.adopt_with_hint(previous, edit)?;
        Ok(true)
    }

    /// The recorded change when the drawing is one of the two states of the last `edit` (in either direction).
    fn edit_hint_for(&self, current: u64, target: u64) -> Option<(usize, Vec<String>, bool)> {
        let (before, after, page, changed, connects) = self.edit_hint.as_ref()?;
        ((*before == current && *after == target) || (*before == target && *after == current)).then(|| (*page, changed.clone(), *connects))
    }

    /// Adopt `bytes` as the current document, using the recorded change for a fast import when there is one.
    fn adopt_with_hint(&mut self, bytes: Vec<u8>, edit: Option<(usize, Vec<String>, bool)>) -> Result<(), String> {
        let package = Package::from_bytes(&bytes).map_err(|error| error.to_string())?;
        match edit {
            Some((page, changed, connects_unchanged)) => {
                let hint = layoutcraft_vsdx::EditHint { page, changed_shapes: &changed, connects_unchanged };
                self.adopt_package_edit(bytes, package, Some(&hint))
            }
            None => self.adopt_package(bytes, package),
        }
    }

    /// Redo the last undone edit (`Ok(false)` when there is nothing to redo; a new edit after the undo makes the undone states stale and drops them).
    pub fn redo(&mut self) -> Result<bool, String> {
        if self.batch.is_some() {
            return Err("a batch is open: end or cancel it first".to_string());
        }
        let current = fingerprint(&self.bytes);
        let Some((led_to, bytes)) = self.redo.pop() else {
            return Ok(false);
        };
        if led_to != current {
            self.redo.clear();
            return Ok(false);
        }
        let previous = self.bytes.clone();
        let target = fingerprint(&bytes);
        let edit = self.edit_hint_for(current, target);
        self.adopt_with_hint(bytes, edit)?;
        self.history.push(previous);
        Ok(true)
    }

    /// Number of edits that can be redone.
    pub fn redo_depth(&mut self) -> usize {
        let current = fingerprint(&self.bytes);
        while self.redo.last().is_some_and(|(led_to, _)| *led_to != current) {
            self.redo.clear();
        }
        self.redo.len()
    }

    /// Number of edits that can be undone.
    pub fn undo_depth(&self) -> usize {
        self.history.len()
    }

    /// Merge the edits made since the undo depth was `depth` into one undo step. Returns the new depth.
    pub fn collapse_history(&mut self, depth: usize) -> usize {
        let keep = depth + 1;
        if self.history.len() > keep {
            self.history.truncate(keep);
        }
        self.history.len()
    }
}

/// Parse the points text "x,y;x,y;..." (inches, y up) of the freeform tools.
pub fn parse_points(text: &str) -> Result<Vec<(f64, f64)>, String> {
    text.split(';')
        .filter(|s| !s.trim().is_empty())
        .map(|pair| {
            let mut it = pair.split(',');
            let x = it.next().and_then(|v| v.trim().parse::<f64>().ok());
            let y = it.next().and_then(|v| v.trim().parse::<f64>().ok());
            match (x, y, it.next()) {
                (Some(x), Some(y), None) => Ok((x, y)),
                _ => Err(format!("{pair} is not a point x,y")),
            }
        })
        .collect()
}

// --- drawing tools: each is ONE undo step and returns the new shape's id ---------------------------------
impl Engine {
    fn package_ref(&self) -> Result<&Package, String> {
        self.package.as_ref().ok_or_else(|| "no document".to_string())
    }

    /// Make `bytes` the current document as one undo step (the previous bytes go onto the history).
    pub fn commit(&mut self, bytes: Vec<u8>) -> Result<(), String> {
        let previous = self.bytes.clone();
        self.adopt(bytes)?;
        self.history.push(previous);
        Ok(())
    }

    /// Draw a shape from scratch: `kind` 0 rectangle, 1 rounded rectangle, 2 ellipse, 3 diamond, 4 triangle, 5 text box, 6 line, in the box (x0,y0)-(x1,y1) in page inches (y up).
    pub fn draw(&mut self, page: usize, kind: i32, x0: f64, y0: f64, x1: f64, y1: f64) -> Result<String, String> {
        if let Some(batch) = self.batch.as_mut() {
            if batch.page != page {
                return Err(format!("a batch is open on page {}: end or cancel it first", batch.page));
            }
            let kind = layoutcraft_vsdx::draw::DrawKind::from_code(kind).ok_or_else(|| format!("unknown shape kind {kind}"))?;
            let package = self.package.as_ref().ok_or("no document")?;
            return batch.builder.draw(package, kind, x0, y0, x1, y1).map_err(|error| error.to_string());
        }
        let package = self.package_ref()?;
        let kind = layoutcraft_vsdx::draw::DrawKind::from_code(kind).ok_or_else(|| format!("unknown shape kind {kind}"))?;
        let (bytes, id) = layoutcraft_vsdx::draw::draw_shape(package, page, kind, x0, y0, x1, y1).map_err(|e| e.to_string())?;
        self.commit(bytes)?;
        self.onto_active_layers(page, &id)?;
        Ok(id)
    }

    /// Put a picture file on `page` at its own size (96 pixels to the inch, smaller if the page needs it), centred on
    /// (`x`, `y`) in page inches (y up). ONE undo step; returns the new shape's ID.
    pub fn place_picture(&mut self, page: usize, data: &[u8], x: f64, y: f64) -> Result<String, String> {
        let (width, height) = if layoutcraft_render::svgfile::is_svg(data) {
            let picture = layoutcraft_render::svgfile::load(data)?;
            (picture.width.ceil() as u32, picture.height.ceil() as u32)
        } else {
            layoutcraft_vsdx::draw::picture_size(data).ok_or("the file is not a PNG, JPEG, GIF, BMP or SVG picture that can be read")?
        };
        let [x0, y0, x1, y1] = self.placed_box(page, width, height, x, y)?;
        self.insert_picture(page, data, x0, y0, x1, y1)
    }

    /// `insert_svg_shapes` at the file's own size, centred on (`x`, `y`), as `place_picture` does for the picture.
    pub fn place_svg_shapes(&mut self, page: usize, data: &[u8], x: f64, y: f64) -> Result<String, String> {
        let picture = layoutcraft_render::svgfile::load(data)?;
        let [x0, y0, x1, y1] = self.placed_box(page, picture.width.ceil() as u32, picture.height.ceil() as u32, x, y)?;
        self.insert_svg_shapes(page, data, x0, y0, x1, y1)
    }

    /// What an SVG file can become, for the question asked before it is brought in. `Err`: it cannot be brought in at all.
    pub fn svg_choice(&self, data: &[u8]) -> Result<SvgChoice, String> {
        if !layoutcraft_render::svgfile::is_svg(data) {
            return Err("the file is not an SVG picture".to_string());
        }
        let picture = layoutcraft_render::svgfile::load(data)?;
        let shapes = layoutcraft_render::svgart::art(&picture.svg).map(|art| art.notes);
        Ok(SvgChoice { png: picture.png, notes: picture.notes, shapes })
    }

    /// The box of a picture of `width` x `height` pixels centred on (`x`, `y`).
    fn placed_box(&self, page: usize, width: u32, height: u32, x: f64, y: f64) -> Result<[f64; 4], String> {
        let package = self.package_ref()?;
        let pages = package.pages().map_err(|e| e.to_string())?;
        let size = pages.get(page).ok_or("no such page")?;
        let (page_width, page_height) = (size.width.unwrap_or(8.5), size.height.unwrap_or(11.0));
        // its pixels at 96 to the inch, made smaller when that would not fit well on the page
        let (w, h) = (f64::from(width) / 96.0, f64::from(height) / 96.0);
        let scale = (page_width * 0.8 / w).min(page_height * 0.8 / h).min(1.0);
        // a tiny picture is still large enough to pick up
        let (w, h) = ((w * scale).max(0.1), (h * scale).max(0.1));
        Ok([x - w / 2.0, y - h / 2.0, x + w / 2.0, y + h / 2.0])
    }

    /// An SVG file as editable shapes in the box (x0,y0)-(x1,y1): one shape for each path, grouped when there are several.
    /// Returns the top shape's id; `take_picture_notice` says what could not be carried over (then the picture may be better).
    pub fn insert_svg_shapes(&mut self, page: usize, data: &[u8], x0: f64, y0: f64, x1: f64, y1: f64) -> Result<String, String> {
        if !layoutcraft_render::svgfile::is_svg(data) {
            return Err("only an SVG file can be inserted as editable shapes".to_string());
        }
        let picture = layoutcraft_render::svgfile::load(data)?;
        let art = layoutcraft_render::svgart::art(&picture.svg)?;
        let package = self.package_ref()?;
        let (bytes, id) = layoutcraft_vsdx::artwrite::insert_art(package, page, &art, x0, y0, x1, y1).map_err(|e| e.to_string())?;
        let notes: Vec<String> = picture.notes.into_iter().chain(art.notes).collect();
        self.picture_notice = (!notes.is_empty()).then(|| notes.join(" "));
        self.commit(bytes)?;
        self.onto_active_layers(page, &id)?;
        Ok(id)
    }

    /// What had to be left out of the last SVG picture that was inserted, once; `None` when it came in whole.
    pub fn take_picture_notice(&mut self) -> Option<String> {
        self.picture_notice.take()
    }

    /// Insert a picture (PNG, JPEG, GIF, BMP or SVG bytes) in the box (x0,y0)-(x1,y1). An SVG is cleaned first (nothing outside
    /// the file is loaded), kept as SVG and also drawn as PNG for other programs; see `take_picture_notice`.
    pub fn insert_picture(&mut self, page: usize, data: &[u8], x0: f64, y0: f64, x1: f64, y1: f64) -> Result<String, String> {
        let svg = layoutcraft_render::svgfile::is_svg(data).then(|| layoutcraft_render::svgfile::load(data)).transpose()?;
        let package = self.package_ref()?;
        let (bytes, id) = match &svg {
            Some(picture) => layoutcraft_vsdx::draw::insert_svg_picture(package, page, &picture.png, &picture.svg, x0, y0, x1, y1),
            None => layoutcraft_vsdx::draw::insert_picture(package, page, data, x0, y0, x1, y1),
        }
        .map_err(|e| e.to_string())?;
        self.picture_notice = svg.filter(|picture| !picture.notes.is_empty()).map(|picture| picture.notes.join(" "));
        self.commit(bytes)?;
        self.onto_active_layers(page, &id)?;
        Ok(id)
    }

    /// Draw a smooth curve (a spline) through the points (4 to 200).
    pub fn draw_curve(&mut self, page: usize, points: &[(f64, f64)]) -> Result<String, String> {
        let package = self.package_ref()?;
        let (bytes, id) = layoutcraft_vsdx::draw::draw_curve(package, page, points).map_err(|e| e.to_string())?;
        self.commit(bytes)?;
        self.onto_active_layers(page, &id)?;
        Ok(id)
    }

    /// Draw a freeform curve from a stroke the pointer drew (page inches, y up): the stroke is thinned to 4 to 40 well
    /// spread points (Douglas-Peucker, starting at 0.03 in and widening while more than 40 are left; topped up along the
    /// stroke when fewer than 4), which `draw_curve` joins with a spline. A stroke shorter than 0.15 in is refused.
    pub fn draw_stroke(&mut self, page: usize, stroke: &[(f64, f64)]) -> Result<String, String> {
        let mut points: Vec<(f64, f64)> = Vec::with_capacity(stroke.len());
        for &point in stroke {
            if points.last().is_none_or(|last: &(f64, f64)| (last.0 - point.0).hypot(last.1 - point.1) > 1e-6) {
                points.push(point);
            }
        }
        let length: f64 = points.windows(2).map(|pair| (pair[1].0 - pair[0].0).hypot(pair[1].1 - pair[0].1)).sum();
        if points.len() < 2 || length < 0.15 {
            return Err("drag a longer stroke to draw a curve".to_string());
        }
        self.draw_curve(page, &stroke_to_curve_points(&points))
    }

    /// Draw a circular arc from `from` to `to`, bowed by `bow` inches (positive = to the right of the direction).
    pub fn draw_arc(&mut self, page: usize, from: (f64, f64), to: (f64, f64), bow: f64) -> Result<String, String> {
        let package = self.package_ref()?;
        let (bytes, id) = layoutcraft_vsdx::draw::draw_arc(package, page, from, to, bow).map_err(|e| e.to_string())?;
        self.commit(bytes)?;
        self.onto_active_layers(page, &id)?;
        Ok(id)
    }

    /// Draw a freeform shape through the points: a polygon when `closed`, else an open polyline.
    pub fn draw_polyline(&mut self, page: usize, points: &[(f64, f64)], closed: bool) -> Result<String, String> {
        let package = self.package_ref()?;
        let (bytes, id) = layoutcraft_vsdx::draw::draw_freeform(package, page, points, closed).map_err(|e| e.to_string())?;
        self.commit(bytes)?;
        self.onto_active_layers(page, &id)?;
        Ok(id)
    }
}

// --- the edit dispatcher (one undo step) ---------------------------------------------------------------------
use layoutcraft_vsdx::writer::{patch_page, patch_page_cells};

impl Engine {
    /// Apply one edit `op` to the shape(s) `id` on `page` (ops: 1 resize group, 2 move, 3 resize, 4 delete, 5 move several, 6 delete several,
    /// 7 rotate to angle, 8 set text, 10 format, 11 rotate several, 12 flip, 13 format a text range, 14 align, 15 distribute, 16 layer,
    /// 17 / 18 shape data row, 45 reset to the master's size and angle; see the wasm crate's `vl_edit` for the meaning of `a`..`d` and `flag`)
    /// and re-import. Glued connectors follow.
    #[allow(clippy::too_many_arguments)]
    pub fn edit(&mut self, page: usize, op: i32, id: &str, a: f64, b: f64, c: f64, d: f64, flag: i32) -> Result<(), String> {
        if let Some(batch) = self.batch.as_mut() {
            if batch.page != page {
                return Err(format!("a batch is open on page {}: end or cancel it first", batch.page));
            }
            if op == 8 {
                let (target, text) = id.split_once('\n').unwrap_or((id, ""));
                return batch.builder.set_text(target, text).map_err(|error| error.to_string());
            }
            return Err("a batch is open: only drawing shapes, setting their text and adding connectors are supported until end_batch".to_string());
        }
        let mut id = id.to_string();
        let mut op = op;
        // moving or deleting a container or a list takes what it holds with it (2 and 4 take one shape, 5 and 6 several)
        if matches!(op, 2 | 4 | 5 | 6) {
            let named: Vec<String> = id.split('\n').filter(|one| !one.is_empty()).map(str::to_string).collect();
            let all = self.with_contents(page, &named);
            if all.len() > named.len() {
                (op, id) = (if matches!(op, 2 | 5) { 5 } else { 6 }, all.join("\n"));
            }
        }
        // deleting every member of a group that draws nothing of its own deletes the group, so no empty group stays behind
        if matches!(op, 4 | 6) {
            let named: Vec<String> = id.split('\n').filter(|one| !one.is_empty()).map(str::to_string).collect();
            let widened = self.with_emptied_groups(page, &named);
            if widened != named {
                (op, id) = (if widened.len() == 1 { 4 } else { 6 }, widened.join("\n"));
            }
        }
        // where everything is before a move: a move can take a shape into a container or out of it
        // Visio refuses to turn a container (Selection.Rotate on a selection holding one: "shape protection, container, and/or layer properties
        // prevent complete execution"; a member or a shape outside turns, docs/45-containers.md)
        if op == 11 {
            let named: Vec<String> = id.split('\n').filter(|one| !one.is_empty()).map(str::to_string).collect();
            if self.holds_container(page, &named) {
                return Err("a container cannot be turned; turn its members instead".to_string());
            }
        }
        // a page with no Relationships cell and no container row has neither containers to settle nor callouts to follow
        let page_links = self.import_state.as_ref().and_then(|state| state.page_has_links(page));
        // where everything is before a move or an arrangement: it can take a shape into a container or out of it
        let before = (page_links != Some(false) && matches!(op, 2 | 5 | 14 | 15)).then(|| self.boxes(page));
        // a callout's tail follows its target after anything that can change a frame
        let callout_before = (page_links != Some(false) && matches!(op, 2 | 3 | 5 | 7 | 11 | 12 | 14 | 15 | 45)).then(|| self.boxes(page));
        let package = self.package.as_ref().ok_or("no document")?;
        let cached_connects = self.import_state.as_ref().and_then(|state| state.cached_connects(page));
        let mut editor = match &self.import_state {
            Some(state) => state.open_editor(package, package, page),
            None => GroupEditor::open(package, page),
        }
        .map_err(|e| e.to_string())?;
        // Op 4 deletes the shape: glued connector ends stay where they are (as in Visio) and the
        // shape, its contents and their glue rows go.
        let mut removed: Vec<String> = Vec::new();
        let mut new_font: Option<String> = None;
        let patches = match op {
            4 => {
                let ids = editor.subtree_ids(&id).map_err(|e| e.to_string())?;
                let part = package.pages().map_err(|e| e.to_string())?[page].part.clone();
                let connects_owned;
                let connects: &[layoutcraft_vsdx::Connect] = match &cached_connects {
                    Some(connects) => connects.as_slice(),
                    None => {
                        connects_owned = package.connects(&part).map_err(|e| e.to_string())?;
                        &connects_owned
                    }
                };
                let patches = editor.detach_patches(&ids, connects);
                removed.push(id.clone());
                Ok::<_, layoutcraft_vsdx::Error>(patches)
            }
            // Op 5 moves several shapes (ids separated by newlines) by one page delta; op 6 deletes
            // several. Both write one patch and re-import once.
            5 => {
                let mut all = Vec::new();
                // a shape inside another one that moves goes along with it and is not moved twice
                let mut below = Vec::new();
                for one in id.split('\n').filter(|one| !one.is_empty()) {
                    below.extend(editor.subtree_ids(one).map_err(|e| e.to_string())?.into_iter().filter(|inside| inside != one));
                }
                for one in id.split('\n').filter(|one| !one.is_empty() && !below.iter().any(|inside| inside == one)) {
                    all.extend(editor.move_member(one, (a, b), false).map_err(|e| e.to_string())?);
                }
                Ok::<_, layoutcraft_vsdx::Error>(all)
            }
            6 => {
                let part = package.pages().map_err(|e| e.to_string())?[page].part.clone();
                let connects_owned;
                let connects: &[layoutcraft_vsdx::Connect] = match &cached_connects {
                    Some(connects) => connects.as_slice(),
                    None => {
                        connects_owned = package.connects(&part).map_err(|e| e.to_string())?;
                        &connects_owned
                    }
                };
                let mut gone = Vec::new();
                let mut below = Vec::new();
                for one in id.split('\n').filter(|one| !one.is_empty()) {
                    let tree = editor.subtree_ids(one).map_err(|e| e.to_string())?;
                    below.extend(tree.iter().filter(|inside| inside.as_str() != one).cloned());
                    gone.extend(tree);
                    removed.push(one.to_string());
                }
                // a shape inside another one that goes needs no removal of its own
                removed.retain(|one| !below.contains(one));
                Ok::<_, layoutcraft_vsdx::Error>(editor.detach_patches(&gone, connects))
            }
            // Op 10 formats shapes: the id parameter is "<id>\n<id>...\n<json>" with the JSON
            // `{fill, line, weight, pattern, fontPt}` (all optional; colours "#rrggbb" or "none").
            10 => {
                let (ids, json) = id.rsplit_once('\n').ok_or_else(|| "expected shape ids and a style".to_string())?;
                let value: serde_json::Value = serde_json::from_str(json).map_err(|e| format!("bad style: {e}"))?;
                let text = |key: &str| value.get(key).and_then(|v| v.as_str()).map(str::to_string);
                let edit = layoutcraft_vsdx::groupedit::StyleEdit {
                    fill: text("fill"),
                    line: text("line"),
                    weight_px: value.get("weight").and_then(|v| v.as_f64()),
                    pattern: value.get("pattern").and_then(|v| v.as_u64()).map(|v| v as u32),
                    font_pt: value.get("fontPt").and_then(|v| v.as_f64()),
                    bold: value.get("bold").and_then(|v| v.as_bool()),
                    italic: value.get("italic").and_then(|v| v.as_bool()),
                    underline: value.get("underline").and_then(|v| v.as_bool()),
                    font_family: text("fontFamily"),
                    text_color: text("textColor"),
                    v_align: text("vAlign"),
                    fill_trans: value.get("fillTrans").and_then(|v| v.as_f64()),
                    line_trans: value.get("lineTrans").and_then(|v| v.as_f64()),
                    shadow: value.get("shadow").and_then(|v| v.as_bool()),
                    begin_arrow: value.get("beginArrow").and_then(|v| v.as_u64()).map(|v| v as u32),
                    end_arrow: value.get("endArrow").and_then(|v| v.as_u64()).map(|v| v as u32),
                    begin_arrow_size: value.get("beginArrowSize").and_then(|v| v.as_u64()).map(|v| v as u32),
                    end_arrow_size: value.get("endArrowSize").and_then(|v| v.as_u64()).map(|v| v as u32),
                    fill_pattern: value.get("fillPattern").and_then(|v| v.as_u64()).map(|v| v as u32),
                    // custom gradient: "gradientStops": [[position 0..1, "#rrggbb", transparency 0..1], ...]
                    gradient_stops: value.get("gradientStops").and_then(|v| v.as_array()).map(|stops| {
                        stops
                            .iter()
                            .map(|stop| {
                                (
                                    stop.get(0).and_then(|v| v.as_f64()).unwrap_or(f64::NAN),
                                    stop.get(1).and_then(|v| v.as_str()).unwrap_or("").to_string(),
                                    stop.get(2).and_then(|v| v.as_f64()).unwrap_or(0.0),
                                )
                            })
                            .collect()
                    }),
                    gradient_angle_deg: value.get("gradientAngle").and_then(|v| v.as_f64()),
                    gradient_dir: value.get("gradientDir").and_then(|v| v.as_u64()).map(|v| v as u32),
                    gradient_enabled: value.get("gradientEnabled").and_then(|v| v.as_bool()),
                    glow_px: value.get("glowPx").and_then(|v| v.as_f64()),
                    glow_color: value.get("glowColor").and_then(|v| v.as_str()).map(str::to_string),
                    glow_trans: value.get("glowTrans").and_then(|v| v.as_f64()),
                    soft_edges_px: value.get("softEdgesPx").and_then(|v| v.as_f64()),
                    reflection: value.get("reflection").and_then(|v| v.as_bool()),
                    bevel: value.get("bevel").and_then(|v| v.as_u64()).map(|v| v as u32),
                    bevel_px: value.get("bevelPx").and_then(|v| v.as_f64()),
                    fill_back: text("fillBack"),
                    shadow_color: text("shadowColor"),
                    shadow_dx: value.get("shadowDx").and_then(|v| v.as_f64()),
                    shadow_dy: value.get("shadowDy").and_then(|v| v.as_f64()),
                    shadow_blur: value.get("shadowBlur").and_then(|v| v.as_f64()),
                    shadow_trans: value.get("shadowTrans").and_then(|v| v.as_f64()),
                    shadow_type: value.get("shadowType").and_then(|v| v.as_u64()).map(|v| v as u32),
                    shadow_scale: value.get("shadowScale").and_then(|v| v.as_f64()),
                    shadow_angle: value.get("shadowAngle").and_then(|v| v.as_f64()),
                    line_cap: value.get("lineCap").and_then(|v| v.as_u64()).map(|v| v as u32),
                    rounding_px: value.get("rounding").and_then(|v| v.as_f64()),
                    lock: value.get("lock").and_then(|v| v.as_bool()),
                };
                new_font = edit.font_family.clone();
                let ids: Vec<String> = ids.split('\n').filter(|i| !i.is_empty()).map(str::to_string).collect();
                editor.style_patches(&ids, &edit)
            }
            // Op 8 sets the text of a shape: the id parameter is "<id>\n<new text>"; only the changed
            // characters are replaced so the formatting runs stay.
            8 => {
                let (target, text) = id.split_once('\n').unwrap_or((id.as_str(), ""));
                // the text of the model: a last empty line is a line break at its end, the file has one more (`file_text`)
                Ok::<_, layoutcraft_vsdx::Error>(vec![layoutcraft_vsdx::writer::ShapeCellPatch::new(target).edit_text(layoutcraft_vsdx::writer::file_text(text))])
            }
            // Op 13 formats a RANGE of a shape's text: the id parameter is "<id> NEWLINE <json>" with
            // `{"start", "end", "cells": {"Strikethru": "1", ...}, "set": bits, "clear": bits, "para": {"HorzAlign": "2", ...}}`
            // (character offsets of the plain text); runs and paragraphs are split at the ends of the range.
            13 => {
                let (target, json) = id.split_once(char::from(10u8)).ok_or_else(|| "text format: expected id, newline, json".to_string())?;
                let value: serde_json::Value = serde_json::from_str(json).map_err(|e| format!("text format: {e}"))?;
                let pairs = |key: &str| -> Vec<(String, String)> {
                    value.get(key).and_then(|v| v.as_object()).map(|map| map.iter().map(|(k, v)| (k.clone(), v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string()))).collect()).unwrap_or_default()
                };
                let char_cells = pairs("cells");
                if let Some((_, font)) = char_cells.iter().find(|(k, _)| k == "Font") {
                    new_font = Some(font.clone());
                }
                let set = value.get("set").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
                let clear = value.get("clear").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
                let range = layoutcraft_vsdx::writer::TextRangeFormat {
                    start: value.get("start").and_then(|v| v.as_u64()).unwrap_or(0) as usize,
                    end: value.get("end").and_then(|v| v.as_u64()).unwrap_or(0) as usize,
                    char_cells,
                    char_style: (set != 0 || clear != 0).then_some((set, clear)),
                    para_cells: pairs("para"),
                    // what the shape shows now (a master's size/font/colour is not in the page shape): new run rows copy it
                    base_cells: self.document.as_ref()
                        .and_then(|doc| {
                            let shape = doc.pages.get(page)?.shapes.iter().find(|s| s.visio_id.as_deref() == Some(target))?.clone();
                            let mut cells: Vec<(String, String)> = Vec::new();
                            if let Some(px) = shape.font_size {
                                cells.push(("Size".to_string(), (px / 96.0).to_string()));
                            }
                            if let Some(font) = shape.font_family {
                                // the model keeps a CSS stack ("Calibri", Helvetica, ...): the file wants the first face name
                                let face = font.split(',').next().unwrap_or("").trim().trim_matches(|c| c == '"' || c == '\'').to_string();
                                if !face.is_empty() {
                                    cells.push(("Font".to_string(), face));
                                }
                            }
                            if let Some(color) = shape.text_color.filter(|c| c.starts_with('#') && c.len() == 7) {
                                cells.push(("Color".to_string(), color));
                            }
                            Some(cells)
                        })
                        .unwrap_or_default(),
                };
                Ok::<_, layoutcraft_vsdx::Error>(vec![layoutcraft_vsdx::writer::ShapeCellPatch::new(target).text_range(range)])
            }
            // Op 11 turns the shapes (ids separated by newlines) by `a` radians; one shape about its pin,
            // several as one body about the centre of their joint box. Op 12 mirrors them about the
            // vertical axis (`flag` 0) or the horizontal axis (`flag` 1) through that centre.
            11 | 12 => {
                let ids: Vec<String> = id.split('\n').filter(|one| !one.is_empty()).map(str::to_string).collect();
                if op == 11 { editor.rotate_many(&ids, a) } else { editor.flip_many(&ids, flag != 0) }
            }
            // Op 14 aligns the shapes (ids separated by newlines) to the first one: `flag` is unused, `a` the mode (0 left,
            // 1 centre, 2 right, 3 top, 4 middle, 5 bottom). Op 15 spaces them evenly (`flag` 0 horizontally, 1 vertically).
            14 | 15 => {
                let ids: Vec<String> = id.split('\n').filter(|one| !one.is_empty()).map(str::to_string).collect();
                if op == 14 { editor.align_many(&ids, a.max(0.0) as u32) } else { editor.distribute_many(&ids, flag != 0) }
            }
            // Op 17 writes a Shape Data row: `id`, newline, JSON `{"name","label","value","prompt","format","type","invisible"}`
            // (with `"sortOnly": true` only the row's SortKey cell, to `"sortKey"`);
            // op 18 removes the row `id` newline name.
            17 | 18 => {
                let (target, rest) = id.split_once(char::from(10u8)).ok_or_else(|| "shape data: expected id, newline, payload".to_string())?;
                let data = if op == 18 {
                    let name = rest.trim().to_string();
                    let inherited = editor.master_supplies_data_row(target, &name);
                    layoutcraft_vsdx::writer::DataEdit { name, remove: true, inherited, ..Default::default() }
                } else {
                    let v: serde_json::Value = serde_json::from_str(rest).map_err(|e| format!("shape data: {e}"))?;
                    let text = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
                    layoutcraft_vsdx::writer::DataEdit {
                        name: text("name"),
                        remove: false,
                        label: text("label"),
                        value: text("value"),
                        prompt: text("prompt"),
                        format: text("format"),
                        kind: v.get("type").and_then(|x| x.as_u64()).unwrap_or(0) as u32,
                        invisible: v.get("invisible").and_then(|x| x.as_bool()).unwrap_or(false),
                        sort_key: text("sortKey"),
                        inherited: false,
                        sort_only: v.get("sortOnly").and_then(|x| x.as_bool()).unwrap_or(false),
                    }
                };
                Ok::<_, layoutcraft_vsdx::Error>(vec![layoutcraft_vsdx::writer::ShapeCellPatch::new(target.to_string()).data_edit(data)])
            }
            // Op 16 puts the shapes (ids separated by newlines) on layer `a` (`flag` 1) or takes them off it (`flag` 0).
            16 => {
                let ids: Vec<String> = id.split('\n').filter(|one| !one.is_empty()).map(str::to_string).collect();
                editor.set_layer_membership(&ids, a.max(0.0) as u32, flag != 0)
            }
            // Op 7 turns a shape about its pin to the absolute angle `a` (radians).
            7 => editor.rotate_member(&id, a),
            // Op 43 runs the right-click switch `row` of a shape (`id`, newline, row); op 44 puts its shown label at the page
            // point (`a`, `b`).
            43 => {
                let (target, row) = id.split_once(char::from(10u8)).ok_or_else(|| "switch: expected id, newline, row".to_string())?;
                editor.toggle_action(target, row)
            }
            44 => editor.move_label(&id, (a, b)),
            // Op 45 resets shapes (ids separated by newlines) to the size and angle a fresh drop of their master would have,
            // about the shape's own pin: ONE undo step. Shapes without a master, or whose master has no size, are left alone.
            45 => {
                let catalog = layoutcraft_vsdx::MasterCatalog::load(package).map_err(|e| e.to_string())?;
                let target_ratio = layoutcraft_vsdx::pageops::page_scale_ratio(package, page).unwrap_or(1.0);
                let shapes = editor.page_shapes_by_master_and_layer();
                let mut patches = Vec::new();
                for one in id.split('\n').filter(|one| !one.is_empty()) {
                    let Some((_, Some(master_id), _)) = shapes.iter().find(|(shape, ..)| shape == one) else { continue };
                    let Some(master) = catalog.masters.get(master_id) else { continue };
                    let top = master.top.as_ref().and_then(|top| master.shapes.get(top));
                    let cell = |name: &str| top.and_then(|top| top.cells.get(name)).and_then(|cell| cell.value.as_deref()).and_then(|value| value.parse::<f64>().ok());
                    let (Some(w), Some(h)) = (cell("Width"), cell("Height")) else { continue };
                    // the turn a fresh drop would have: the master's own Angle
                    let angle = cell("Angle").unwrap_or(0.0);
                    // a master authored on a scaled page is shrunk by a drop on this page, as `add_master_instance` does
                    let factor = if master.page_ratio > 0.0 && target_ratio >= 1.0 - 1e-9 { master.page_ratio / target_ratio } else { 1.0 };
                    let (w, h) = (w * factor, h * factor);
                    if w.abs() < 1e-9 || h.abs() < 1e-9 {
                        continue;
                    }
                    // keep the shape's own pin where it is: the fractions of its box that the pin sits at
                    let Some(sheet) = editor.shape_sheet(one) else { continue };
                    let value = |name: &str| {
                        let cells = sheet["cells"].as_array()?;
                        cells.iter().find(|cell| cell["name"] == name)?.get("value")?.as_str()?.parse::<f64>().ok()
                    };
                    let (Some(width), Some(height)) = (value("Width"), value("Height")) else { continue };
                    if width.abs() < 1e-9 || height.abs() < 1e-9 {
                        continue;
                    }
                    let anchor = (value("LocPinX").unwrap_or(width / 2.0) / width, value("LocPinY").unwrap_or(height / 2.0) / height);
                    patches.extend(editor.resize_member(one, (w, h), anchor, false).map_err(|e| e.to_string())?);
                    patches.extend(editor.rotate_member(one, angle).map_err(|e| e.to_string())?);
                }
                if patches.is_empty() {
                    return Err("no selected shape has a master size to go back to".to_string());
                }
                Ok(patches)
            }
            1 => editor.resize_group(&id, (a, b), (c, d)),
            2 => editor.move_member(&id, (a, b), flag != 0),
            3 => editor.resize_member(&id, (a, b), (c, d), flag != 0),
            _ => return Err(format!("unknown edit operation {op}")),
        }
        .map_err(|e| e.to_string())?;
        // the shapes this edit wrote: only the connectors glued to them (or written themselves) are routed again below
        let changed: Vec<String> = patches.iter().map(|patch| patch.visio_id.clone()).collect();
        let mut adopt_changed = changed.clone();
        adopt_changed.extend(removed.iter().cloned());
        // Only an operation that can change a shape's frame reroutes the glued connectors; text, format, layer and shape data edits and
        // deletes (4, 6: glued ends stay where they are) leave every route alone.
        let reroute = !matches!(op, 4 | 6 | 8 | 10 | 13 | 16 | 17 | 18 | 39 | 43 | 44);
        let empty_connects: Vec<layoutcraft_vsdx::Connect> = Vec::new();
        let connects_owned;
        // the glue rows do not change in a move, resize, turn or style edit: reuse the ones the import read when it has them
        let connects: &[layoutcraft_vsdx::Connect] = if reroute {
            match &cached_connects {
                Some(connects) => connects.as_slice(),
                None => {
                    let part = package.pages().map_err(|e| e.to_string())?[page].part.clone();
                    connects_owned = package.connects(&part).map_err(|e| e.to_string())?;
                    &connects_owned
                }
            }
        } else {
            empty_connects.as_slice()
        };
        // nothing is glued to a shape this edit wrote (or to one inside it) and no connector is one of them: no route can change, so the page
        // is not opened again for it
        let touched = || {
            let mut touched: Vec<String> = changed.clone();
            for id in &changed {
                match editor.subtree_ids(id) {
                    Ok(inside) => touched.extend(inside),
                    // a shape the editor does not know (written new by this edit): cannot tell
                    Err(_) => return true,
                }
            }
            connects.iter().any(|connect| touched.contains(&connect.from_sheet) || touched.contains(&connect.to_sheet))
        };
        let need_reroute = reroute && !connects.is_empty() && touched();
        let mut bytes;
        let mut moved;
        // Bring the editor the edit was made from up to date with the cells it wrote: then the connectors can be routed from it,
        // and their patches go in the same page write as the edit's own patches instead of writing, inflating and parsing the page
        // twice. Any other kind of patch writes the page first and opens it again.
        let in_place = need_reroute && editor.apply_cell_patches(&patches);
        if in_place {
            let jump = self.document.as_ref().and_then(|document| document.pages.get(page)).and_then(|page| page.line_jump.clone()).unwrap_or_default();
            editor.set_avoid_shapes(self.avoid_shapes);
            let reroutes = editor.reroute_connectors_after(connects, &jump, &changed);
            if !reroutes.is_empty() {
                adopt_changed.extend(reroutes.iter().map(|patch| patch.visio_id.clone()));
            }
            let mut all_patches = patches;
            all_patches.extend(reroutes);
            bytes = patch_page(package, page, &all_patches, &[], &removed).map_err(|e| e.to_string())?;
            if let Some(font) = new_font {
                // A font the document does not list yet is added to its font list, as Visio does.
                let styled = Package::from_bytes(&bytes).map_err(|e| e.to_string())?;
                bytes = layoutcraft_vsdx::writer::ensure_face_names(&styled, &[font]).map_err(|e| e.to_string())?;
            }
            moved = Package::from_written_bytes(&bytes).map_err(|e| e.to_string())?;
        } else {
            bytes = patch_page(package, page, &patches, &[], &removed).map_err(|e| e.to_string())?;
            if let Some(font) = new_font {
                // A font the document does not list yet is added to its font list, as Visio does.
                let styled = Package::from_bytes(&bytes).map_err(|e| e.to_string())?;
                bytes = layoutcraft_vsdx::writer::ensure_face_names(&styled, &[font]).map_err(|e| e.to_string())?;
            }
            // Connectors glued to connection points follow the shapes that moved. The result is parsed once: the package is kept
            // when nothing is rerouted.
            moved = Package::from_bytes(&bytes).map_err(|e| e.to_string())?;
            if need_reroute {
                let editor = match &self.import_state {
                    Some(state) => state.open_editor(package, &moved, page),
                    None => GroupEditor::open(&moved, page),
                }
                .map_err(|e| e.to_string())?;
                let jump = moved.pages().map_err(|e| e.to_string())?[page].line_jump.clone().unwrap_or_default();
                editor.set_avoid_shapes(self.avoid_shapes);
                let reroutes = editor.reroute_connectors_after(connects, &jump, &changed);
                if !reroutes.is_empty() {
                    adopt_changed.extend(reroutes.iter().map(|patch| patch.visio_id.clone()));
                    bytes = patch_page_cells(&moved, page, &reroutes).map_err(|e| e.to_string())?;
                    moved = Package::from_bytes(&bytes).map_err(|e| e.to_string())?;
                }
            }
        }
        let previous = self.bytes.clone();
        let connects_unchanged = removed.is_empty();
        let hint = layoutcraft_vsdx::EditHint { page, changed_shapes: &adopt_changed, connects_unchanged };
        self.adopt_package_edit(bytes, moved, Some(&hint))?;
        let (before_fp, after_fp) = (fingerprint(&previous), fingerprint(&self.bytes));
        self.edit_hint = Some((before_fp, after_fp, page, adopt_changed, connects_unchanged));
        self.history.push(previous);
        if let Some(before) = before {
            let moved: Vec<String> = id.split('\n').filter(|one| !one.is_empty()).map(str::to_string).collect();
            self.settle_membership(page, &moved, &before)?;
        }
        if let Some(before) = callout_before {
            self.settle_callouts(page, &before)?;
        }
        Ok(())
    }
}

impl Engine {
    /// The callouts of `page` as JSON `[{"callout","target"}]` (sheet IDs), read from the shapes' `Relationships` cells.
    pub fn callouts_json(&self, page: usize) -> Result<String, String> {
        let links = self.callout_links(page)?;
        Ok(serde_json::Value::Array(links.into_iter().map(|(callout, target)| serde_json::json!({ "callout": callout, "target": target })).collect()).to_string())
    }

    fn callout_links(&self, page: usize) -> Result<Vec<(String, String)>, String> {
        let package = self.package.as_ref().ok_or("no document")?;
        let part = package.pages().map_err(|e| e.to_string())?.get(page).ok_or("no such page")?.part.clone();
        Ok(layoutcraft_vsdx::callouts::callout_links(&package.text(&part).map_err(|e| e.to_string())?))
    }

    /// The patches that write the tail of `callout` for its `target` from where the two are now; `None` when the callout is turned (its
    /// own coordinates are then not the page's) or a box has no size.
    fn tail_patch(&self, page: usize, callout: &str, target: &str) -> Option<layoutcraft_vsdx::writer::ShapeCellPatch> {
        let shape = self.document.as_ref()?.pages.get(page)?.shapes.iter().find(|shape| shape.visio_id.as_deref() == Some(callout))?;
        if shape.rot.abs() > 1e-9 {
            return None;
        }
        let (c, t) = (self.container_box(page, callout).ok()?, self.container_box(page, target).ok()?);
        let tail = layoutcraft_vsdx::callouts::tail(c, t)?;
        let mut patch = layoutcraft_vsdx::writer::ShapeCellPatch::new(callout);
        for row in layoutcraft_vsdx::callouts::tail_rows(tail, c.2 - c.0, c.3 - c.1) {
            patch = patch.row_override(row);
        }
        Some(patch)
    }

    /// After an edit: the tail of every callout whose own frame or whose target's frame changed (`before`: the boxes before the edit). A
    /// callout stays where it is when its target moves, and only its tail follows (measured, `docs/45-containers.md`). Part of the edit's undo step.
    fn settle_callouts(&mut self, page: usize, before: &BTreeMap<String, Bounds>) -> Result<(), String> {
        if self.import_state.as_ref().and_then(|state| state.page_has_links(page)) == Some(false) {
            return Ok(());
        }
        let links = self.callout_links(page)?;
        if links.is_empty() {
            return Ok(());
        }
        let after = self.boxes(page);
        let changed = |id: &String| before.get(id) != after.get(id);
        let patches: Vec<_> = links.iter().filter(|(callout, target)| changed(callout) || changed(target)).filter_map(|(callout, target)| self.tail_patch(page, callout, target)).collect();
        if patches.is_empty() {
            return Ok(());
        }
        let package = self.package.as_ref().ok_or("no document")?;
        let bytes = patch_page_cells(package, page, &patches).map_err(|e| e.to_string())?;
        self.adopt(bytes)
    }

    /// Attach `callout` to `target`: the two `Relationships` terms and the tail from where they stand, ONE undo step. A callout has one target, so
    /// an earlier one is let go. Refused for the same shape twice, for a missing shape, and for a callout that is itself the target of other
    /// callouts' chain is not checked (Visio allows a callout on a callout).
    pub fn callout_attach(&mut self, page: usize, callout: &str, target: &str) -> Result<(), String> {
        use layoutcraft_vsdx::containers::{page_membership, with_membership};
        use layoutcraft_vsdx::callouts::{CALLOUTS, CALLOUT_OF};
        if callout == target {
            return Err("a shape cannot be the callout of itself".to_string());
        }
        let boxes = self.boxes(page);
        if !boxes.contains_key(callout) || !boxes.contains_key(target) {
            return Err("the callout and its target must be shapes of the page".to_string());
        }
        let package = self.package.as_ref().ok_or("no document")?;
        let part = package.pages().map_err(|e| e.to_string())?.get(page).ok_or("no such page")?.part.clone();
        let (mut formulas, _) = page_membership(&package.text(&part).map_err(|e| e.to_string())?);
        let mut changed = std::collections::BTreeSet::new();
        let mut set = |on: &str, kind: u32, other: &str, present: bool, formulas: &mut BTreeMap<String, String>| {
            let new = with_membership(formulas.get(on).map(String::as_str), kind, other, present);
            formulas.insert(on.to_string(), new);
            changed.insert(on.to_string());
        };
        for (old_callout, old_target) in self.callout_links(page)? {
            if old_callout == callout {
                set(&old_target, CALLOUTS, callout, false, &mut formulas);
                set(callout, CALLOUT_OF, &old_target, false, &mut formulas);
            }
        }
        set(target, CALLOUTS, callout, true, &mut formulas);
        set(callout, CALLOUT_OF, target, true, &mut formulas);
        let mut patches: Vec<layoutcraft_vsdx::writer::ShapeCellPatch> = changed
            .iter()
            .filter(|id| id.as_str() != callout)
            .map(|id| layoutcraft_vsdx::writer::ShapeCellPatch::new(id.clone()).set_with_formula("Relationships", "0", formulas[id].clone()))
            .collect();
        let mut own = self.tail_patch(page, callout, target).unwrap_or_else(|| layoutcraft_vsdx::writer::ShapeCellPatch::new(callout));
        own = own.set_with_formula("Relationships", "0", formulas[callout].clone());
        patches.push(own);
        let bytes = patch_page_cells(package, page, &patches).map_err(|e| e.to_string())?;
        let previous = self.bytes.clone();
        self.adopt(bytes)?;
        self.history.push(previous);
        Ok(())
    }

    /// Let `callout` go from its target: it stays on the page as an ordinary shape, ONE undo step. An error when it has none.
    pub fn callout_detach(&mut self, page: usize, callout: &str) -> Result<(), String> {
        use layoutcraft_vsdx::containers::{page_membership, with_membership};
        use layoutcraft_vsdx::callouts::{CALLOUTS, CALLOUT_OF};
        let links: Vec<(String, String)> = self.callout_links(page)?.into_iter().filter(|(one, _)| one == callout).collect();
        if links.is_empty() {
            return Err("that shape is not a callout of anything".to_string());
        }
        let package = self.package.as_ref().ok_or("no document")?;
        let part = package.pages().map_err(|e| e.to_string())?.get(page).ok_or("no such page")?.part.clone();
        let (mut formulas, _) = page_membership(&package.text(&part).map_err(|e| e.to_string())?);
        let mut changed = std::collections::BTreeSet::new();
        for (_, target) in &links {
            for (on, kind, other) in [(target.as_str(), CALLOUTS, callout), (callout, CALLOUT_OF, target.as_str())] {
                let new = with_membership(formulas.get(on).map(String::as_str), kind, other, false);
                formulas.insert(on.to_string(), new);
                changed.insert(on.to_string());
            }
        }
        let patches: Vec<_> = changed.iter().map(|id| layoutcraft_vsdx::writer::ShapeCellPatch::new(id.clone()).set_with_formula("Relationships", "0", formulas[id].clone())).collect();
        let bytes = patch_page_cells(package, page, &patches).map_err(|e| e.to_string())?;
        let previous = self.bytes.clone();
        self.adopt(bytes)?;
        self.history.push(previous);
        Ok(())
    }
}

/// `ConFixedCode` of a pinned connector (Visio: never reroute) and of an automatic one (what a new dynamic connector has).
const PINNED_CODE: u32 = 2;
const AUTOMATIC_CODE: u32 = 6;

impl Engine {
    /// Whether a route edited by hand (a segment moved, a point edited) keeps the connector as it is. On by default; when off the edit is written but
    /// the connector stays as it was, so the router may make its route again at the next move (Visio's default).
    pub fn pin_edited_routes(&self) -> bool {
        !self.leave_edited_routes
    }

    /// Whether a connector that has a bend keeps clear of the other shapes of the page, as Visio's does (measured, docs/66), and not only of
    /// the two shapes it is glued to. Off by default; a straight connector is never moved by it. Applies to the next route computed.
    pub fn avoid_shapes(&self) -> bool {
        self.avoid_shapes
    }

    /// Set `avoid_shapes`.
    pub fn set_avoid_shapes(&mut self, avoid: bool) {
        self.avoid_shapes = avoid;
    }

    /// Set `pin_edited_routes`.
    pub fn set_pin_edited_routes(&mut self, pin: bool) {
        self.leave_edited_routes = !pin;
    }

    fn is_connector(&self, page: usize, id: &str) -> bool {
        self.document.as_ref().and_then(|document| document.pages.get(page)).is_some_and(|page| page.connectors.iter().any(|connector| connector.visio_id.as_deref() == Some(id)))
    }

    /// Whether the connector `id` keeps the route it has (`ConFixedCode` 2 never or 3 on crossover, what Visio writes for a route changed by hand) rather
    /// than being routed again whenever a shape it is glued to moves; `None` for a shape that is not a connector (`docs/66-connector-reroute.md`).
    pub fn connector_route_pinned(&self, page: usize, id: &str) -> Option<bool> {
        let connector = self.document.as_ref()?.pages.get(page)?.connectors.iter().find(|connector| connector.visio_id.as_deref() == Some(id))?;
        Some(matches!(connector.con_fixed_code, Some(2 | 3)))
    }

    /// Move one segment of the route of the glued connector `id` sideways by `offset` inches (up or right, see `routeedit::move_segment`), ONE undo
    /// step. The connector is pinned by it, so nothing routes it again until `set_connector_route_pinned(.., false)`. Its ends stay glued where they are.
    pub fn connector_move_segment(&mut self, page: usize, id: &str, segment: usize, offset: f64) -> Result<(), String> {
        if !self.is_connector(page, id) {
            return Err("that shape is not a connector".to_string());
        }
        let package = self.package.as_ref().ok_or("no document")?;
        let editor = GroupEditor::open(package, page).map_err(|e| e.to_string())?;
        let route = editor.connector_route(id).ok_or("this connector's route is not stored as plain lines")?;
        let moved = layoutcraft_vsdx::routeedit::move_segment(&route, segment, offset)?;
        let patch = editor.pinned_route_patch(id, &moved, self.pin_edited_routes()).ok_or("the route does not start and end at the connector's ends")?;
        let bytes = patch_page_cells(package, page, &[patch]).map_err(|e| e.to_string())?;
        let bytes = self.with_hops_after_edit(page, bytes, id, Some(route))?;
        let previous = self.bytes.clone();
        self.adopt(bytes)?;
        self.history.push(previous);
        Ok(())
    }

    /// Pin the connector `id` (its route is kept: written as `ConFixedCode` 2, so Visio keeps it too) or let the router have it again (6; the route
    /// is made again at once), ONE undo step. An error for a shape that is not a connector.
    pub fn set_connector_route_pinned(&mut self, page: usize, id: &str, pinned: bool) -> Result<(), String> {
        if !self.is_connector(page, id) {
            return Err("that shape is not a connector".to_string());
        }
        self.set_connectors_route_pinned(page, &[id.to_string()], pinned).map(|_| ())
    }

    /// The same for several shapes (the connectors among `ids` are changed, the others are passed over) or, when `ids` is empty, for every connector
    /// of the page; ONE undo step. The number of connectors whose state changed; nothing is written, and no undo step made, when it is 0.
    pub fn set_connectors_route_pinned(&mut self, page: usize, ids: &[String], pinned: bool) -> Result<usize, String> {
        let wanted: Vec<String> = {
            let document = self.document.as_ref().ok_or("no document")?;
            let shown = document.pages.get(page).ok_or("no such page")?;
            shown
                .connectors
                .iter()
                .filter_map(|connector| connector.visio_id.clone().map(|id| (id, connector.con_fixed_code)))
                .filter(|(id, code)| (ids.is_empty() || ids.contains(id)) && matches!(code, Some(2 | 3)) != pinned)
                .map(|(id, _)| id)
                .collect()
        };
        if wanted.is_empty() {
            return Ok(0);
        }
        let package = self.package.as_ref().ok_or("no document")?;
        let code = if pinned { PINNED_CODE } else { AUTOMATIC_CODE };
        let patches: Vec<layoutcraft_vsdx::writer::ShapeCellPatch> = wanted.iter().map(|id| layoutcraft_vsdx::writer::ShapeCellPatch::new(id.clone()).set("ConFixedCode", code.to_string())).collect();
        let mut bytes = patch_page_cells(package, page, &patches).map_err(|e| e.to_string())?;
        if !pinned {
            let moved = Package::from_bytes(&bytes).map_err(|e| e.to_string())?;
            let part = moved.pages().map_err(|e| e.to_string())?[page].part.clone();
            let connects = moved.connects(&part).map_err(|e| e.to_string())?;
            let editor = GroupEditor::open(&moved, page).map_err(|e| e.to_string())?;
            let jump = moved.pages().map_err(|e| e.to_string())?[page].line_jump.clone().unwrap_or_default();
            editor.set_avoid_shapes(self.avoid_shapes);
            let reroutes = editor.reroute_connectors_after(&connects, &jump, &wanted);
            if !reroutes.is_empty() {
                bytes = patch_page_cells(&moved, page, &reroutes).map_err(|e| e.to_string())?;
            }
        }
        let previous = self.bytes.clone();
        self.adopt(bytes)?;
        self.history.push(previous);
        Ok(wanted.len())
    }
}

/// A box in scene pixels: left, top, right, bottom.
type Bounds = (f64, f64, f64, f64);

impl Engine {
    /// The box of every shape of `page` by sheet ID; a group that has no shape of its own spans its members.
    fn boxes(&self, page: usize) -> BTreeMap<String, Bounds> {
        let mut boxes: BTreeMap<String, Bounds> = BTreeMap::new();
        let Some(page) = self.document.as_ref().and_then(|document| document.pages.get(page)) else { return boxes };
        let own: std::collections::BTreeSet<&str> = page.shapes.iter().filter_map(|shape| shape.visio_id.as_deref()).collect();
        for shape in &page.shapes {
            let root = shape.group.as_ref().and_then(|group| group.get("rootId")).and_then(|root| root.as_str()).filter(|root| !own.contains(root));
            for id in shape.visio_id.as_deref().into_iter().chain(root) {
                let b = (shape.x, shape.y, shape.x + shape.w, shape.y + shape.h);
                boxes.entry(id.to_string()).and_modify(|a| *a = (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3))).or_insert(b);
            }
        }
        boxes
    }

    /// Whether one of the shapes `ids` of `page` is a container: it has members, or it states itself one.
    fn holds_container(&self, page: usize, ids: &[String]) -> bool {
        let Some(shown) = self.document.as_ref().and_then(|document| document.pages.get(page)) else { return false };
        if shown.containers.iter().any(|record| record["kind"].as_str() == Some("container") && record["visioId"].as_str().is_some_and(|id| ids.iter().any(|one| one == id))) {
            return true;
        }
        let declared = self.package.as_ref().and_then(|package| {
            let part = package.pages().ok()?.get(page)?.part.clone();
            Some(layoutcraft_vsdx::containers::page_membership(&package.text(&part).ok()?).1)
        });
        declared.is_some_and(|declared| ids.iter().any(|one| declared.contains_key(one)))
    }

    /// The memberships a move of `moved` from `before` to `after` changes, as (container, shape, joins). `declared` are the
    /// shapes that call themselves containers (empty ones have no record yet), each with whether it is locked.
    fn membership_changes(&self, page: usize, moved: &[String], declared: &BTreeMap<String, bool>, before: &BTreeMap<String, Bounds>, after: &BTreeMap<String, Bounds>) -> Vec<(String, String, bool)> {
        let Some(records) = self.document.as_ref().and_then(|document| document.pages.get(page)).map(|page| &page.containers) else { return Vec::new() };
        let mut containers: Vec<&str> = records.iter().filter(|record| record["kind"].as_str() == Some("container")).filter_map(|record| record["visioId"].as_str()).collect();
        containers.extend(declared.keys().map(String::as_str).filter(|id| !containers.contains(id)).collect::<Vec<_>>());
        let inside = |boxes: &BTreeMap<String, Bounds>, shape: &str, container: &str| match (boxes.get(shape), boxes.get(container)) {
            (Some(s), Some(c)) => Some(s.0 >= c.0 - 0.5 && s.1 >= c.1 - 0.5 && s.2 <= c.2 + 0.5 && s.3 <= c.3 + 0.5),
            _ => None,
        };
        // Visio keeps a member while its centre is inside the container: one that overhangs the edge stays (measured, docs/45-containers.md)
        let centre_inside = |boxes: &BTreeMap<String, Bounds>, shape: &str, container: &str| match (boxes.get(shape), boxes.get(container)) {
            (Some(s), Some(c)) => {
                let (x, y) = ((s.0 + s.2) / 2.0, (s.1 + s.3) / 2.0);
                Some(x >= c.0 && x <= c.2 && y >= c.1 && y <= c.3)
            }
            _ => None,
        };
        let shift = |boxes: &BTreeMap<String, Bounds>, id: &str| boxes.get(id).map(|b| (b.0, b.1));
        let mut changes = Vec::new();
        for container in containers {
            // a locked container keeps what it has
            if declared.get(container) == Some(&true) {
                continue;
            }
            let members: Vec<&str> = records.iter().filter(|record| record["visioId"].as_str() == Some(container)).filter_map(|record| record["members"].as_array()).flatten().filter_map(|id| id.as_str()).collect();
            if moved.iter().any(|id| id == container) {
                // a container that moved: its members that moved the same way went along; one left behind (Align and Distribute move the
                // container alone) leaves when its centre is out of it now
                for member in members {
                    let along = match (shift(before, member), shift(after, member), shift(before, container), shift(after, container)) {
                        (Some(m0), Some(m1), Some(c0), Some(c1)) => ((m1.0 - m0.0) - (c1.0 - c0.0)).abs() < 0.5 && ((m1.1 - m0.1) - (c1.1 - c0.1)).abs() < 0.5,
                        _ => true,
                    };
                    if !along && centre_inside(after, member, container) == Some(false) {
                        changes.push((container.to_string(), member.to_string(), false));
                    }
                }
                continue;
            }
            for shape in moved {
                let member = members.contains(&shape.as_str());
                if member {
                    if centre_inside(before, shape, container) == Some(true) && centre_inside(after, shape, container) == Some(false) {
                        changes.push((container.to_string(), shape.clone(), false));
                    }
                } else if let (Some(false), Some(true)) = (inside(before, shape, container), inside(after, shape, container)) {
                    changes.push((container.to_string(), shape.clone(), true));
                }
            }
        }
        changes
    }

    /// The containers that moving the shapes `ids` of `page` by (`dx`, `dy`) inches (y up) would put a shape into, each with
    /// its box in scene pixels (left, top, right, bottom): what a host marks while the shapes are dragged.
    pub fn drop_targets(&mut self, page: usize, ids: &[String], dx: f64, dy: f64) -> Vec<(String, (f64, f64, f64, f64))> {
        let moved = self.with_contents(page, ids);
        let print = fingerprint(&self.bytes);
        if !matches!(&self.declared, Some((p, f, _)) if *p == page && *f == print) {
            let declared = self.package.as_ref().and_then(|package| {
                let part = package.pages().ok()?.get(page)?.part.clone();
                Some(layoutcraft_vsdx::containers::page_membership(&package.text(&part).ok()?).1)
            });
            self.declared = Some((page, print, declared.unwrap_or_default()));
        }
        let before = self.boxes(page);
        let mut after = before.clone();
        for id in &moved {
            if let Some(b) = after.get_mut(id) {
                // a page inch is 96 scene pixels, and the scene's y runs down
                *b = (b.0 + dx * 96.0, b.1 - dy * 96.0, b.2 + dx * 96.0, b.3 - dy * 96.0);
            }
        }
        let Some((_, _, declared)) = &self.declared else { return Vec::new() };
        let mut targets: Vec<(String, Bounds)> = Vec::new();
        for (container, _, joins) in self.membership_changes(page, &moved, declared, &before, &after) {
            if let Some(b) = before.get(&container).filter(|_| joins && !targets.iter().any(|(known, _)| *known == container)) {
                targets.push((container.clone(), *b));
            }
        }
        targets
    }

    /// After a move of `moved`: a shape that went wholly into a container becomes its member, and a member whose centre is no
    /// longer inside its container leaves it. Only that change counts, so a shape that already stuck out stays as it
    /// was. Locked containers keep their members. Part of the move's undo step. (Visio drops a member whose centre is out,
    /// measured, and its help says dropping a shape into a container adds it: `docs/45-containers.md`.)
    fn settle_membership(&mut self, page: usize, moved: &[String], before: &BTreeMap<String, Bounds>) -> Result<(), String> {
        use layoutcraft_vsdx::containers::{page_membership, with_membership};
        if self.import_state.as_ref().and_then(|state| state.page_has_links(page)) == Some(false) {
            return Ok(());
        }
        let after = self.boxes(page);
        let package = self.package.as_ref().ok_or("no document")?;
        let part = package.pages().map_err(|e| e.to_string())?.get(page).ok_or("no such page")?.part.clone();
        let (mut formulas, declared) = page_membership(&package.text(&part).map_err(|e| e.to_string())?);
        let mut changed = std::collections::BTreeSet::new();
        let mut joined = std::collections::BTreeSet::new();
        for (container, shape, present) in self.membership_changes(page, moved, &declared, before, &after) {
            if present {
                joined.insert(container.clone());
            }
            for (on, kind, other) in [(&container, 1, &shape), (&shape, 4, &container)] {
                let new = with_membership(formulas.get(on).map(String::as_str), kind, other, present);
                formulas.insert(on.clone(), new);
                changed.insert(on.clone());
            }
        }
        if changed.is_empty() {
            return Ok(());
        }
        let patches: Vec<layoutcraft_vsdx::writer::ShapeCellPatch> = changed.iter().map(|id| layoutcraft_vsdx::writer::ShapeCellPatch::new(id.clone()).set_with_formula("Relationships", "0", formulas[id].clone())).collect();
        let bytes = patch_page_cells(package, page, &patches).map_err(|e| e.to_string())?;
        self.adopt(bytes)?;
        // a container set to grow as needed takes the room its margin and heading need, and never gives any back
        for container in joined {
            if !self.container_grows_as_needed(page, &container) {
                continue;
            }
            let Some(members) = self.container_members(page, &container) else { continue };
            let required = self.container_required_box(page, &container, &members)?;
            let current = self.container_box(page, &container)?;
            let target = (current.0.min(required.0), current.1.min(required.1), current.2.max(required.2), current.3.max(required.3));
            if target != current {
                self.place_container(page, &container, target, false)?;
            }
        }
        Ok(())
    }
}

impl Engine {
    /// The editor of `page`, kept between preview calls while the drawing does not change.
    fn ensure_preview(&mut self, page: usize) -> Result<(), String> {
        let print = fingerprint(&self.bytes);
        let fresh = !matches!(&self.preview, Some((p, f, _, _)) if *p == page && *f == print);
        if fresh {
            let package = self.package.as_ref().ok_or("no document")?;
            let part = package.pages().map_err(|e| e.to_string())?.get(page).ok_or("no such page")?.part.clone();
            let connects = package.connects(&part).map_err(|e| e.to_string())?;
            let editor = GroupEditor::open(package, page).map_err(|e| e.to_string())?;
            self.preview = Some((page, print, editor, connects));
        }
        Ok(())
    }

    /// The new routes of the connectors glued to the shapes `ids` of `page` when they move by `delta` (JSON `[{"id","route":[[x,y]..]}]`). The page's editor is kept between calls while the document does not change.
    pub fn preview_move(&mut self, page: usize, ids: &[String], delta: (f64, f64)) -> Result<String, String> {
        let ids = &self.with_contents(page, ids);
        self.ensure_preview(page)?;
        let (_, _, editor, connects) = self.preview.as_ref().ok_or("no preview")?;
        let routes = editor.preview_connector_routes(connects, ids, delta);
        Ok(serde_json::Value::Array(routes.into_iter().map(|(id, route)| serde_json::json!({"id": id, "route": route.iter().map(|p| [p.0, p.1]).collect::<Vec<_>>()})).collect()).to_string())
    }

    /// Where a connector between `from` and `to` would land and run right now, the same plan `add_connector_between` writes:
    /// JSON `{begin: {x, y, n}, end: {x, y, n}, route: [[x, y] ..]}` in page inches, y up, where `n` is the connection point
    /// number the end glues to (or null). No change to the drawing; the page's editor is kept between calls while the
    /// document does not change.
    pub fn preview_connector(&mut self, page: usize, from: &EndTarget, to: &EndTarget) -> Result<String, String> {
        self.ensure_preview(page)?;
        let editor = &self.preview.as_ref().ok_or("no preview")?.2;
        let plan = editor.plan_between(from, to).map_err(|e| e.to_string())?;
        Ok(serde_json::json!({
            "begin": { "x": plan.begin.0, "y": plan.begin.1, "n": plan.begin_site },
            "end": { "x": plan.end.0, "y": plan.end.1, "n": plan.end_site },
            "route": plan.route.iter().map(|p| [p.0, p.1]).collect::<Vec<_>>(),
        })
        .to_string())
    }
}

impl Engine {
    /// A page, layer, guide, comment, hyperlink, style, theme, connection-point or document-property operation, ONE undo step. `op` is the number
    /// of the wasm `vl_page_op` (1..42), `a` and `b` its numbers, `text` its text.
    /// Returns the page to show afterwards.
    pub fn page_op(&mut self, op: i32, a: usize, b: usize, name: &str) -> Result<String, String> {
        let name = name.to_string();
        let package = self.package.as_ref().ok_or("no document")?;
        let (bytes, show) = match op {
            1 => layoutcraft_vsdx::pageops::add_page(package, a, if name.trim().is_empty() { None } else { Some(name.as_str()) }).map_err(|e| e.to_string())?,
            2 => {
                let bytes = layoutcraft_vsdx::pageops::delete_page(package, a).map_err(|e| e.to_string())?;
                (bytes, a.saturating_sub(1))
            }
            3 => (layoutcraft_vsdx::pageops::rename_page(package, a, &name).map_err(|e| e.to_string())?, a),
            4 => (layoutcraft_vsdx::pageops::move_page(package, a, b).map_err(|e| e.to_string())?, b),
            5 => layoutcraft_vsdx::pageops::duplicate_page(package, a).map_err(|e| e.to_string())?,
            // 7: add a layer called `name` to page `a`; 8: change layer `b` of page `a` from the text
            // "name|visible|print|lock|active|snap|glue" (an empty or missing field leaves it, flags are 0 or 1); the output holds
            // the page to show (`a`)
            7 => (layoutcraft_vsdx::pageops::add_layer(package, a, &name).map_err(|e| e.to_string())?.0, a),
            8 => {
                let parts: Vec<&str> = name.split('|').collect();
                let flag = |i: usize| parts.get(i).and_then(|v| match v.trim() { "1" => Some(true), "0" => Some(false), _ => None });
                let new_name = parts.first().map(|s| s.trim()).filter(|s| !s.is_empty());
                let change = layoutcraft_vsdx::pageops::LayerChange { visible: flag(1), print: flag(2), lock: flag(3), active: flag(4), snap: flag(5), glue: flag(6) };
                (layoutcraft_vsdx::pageops::set_layer(package, a, b as u32, new_name, &change).map_err(|e| e.to_string())?, a)
            }
            // 10: the colour of layer `b` of page `a` from the text `#rrggbb` or `none`
            10 => (layoutcraft_vsdx::pageops::set_layer_color(package, a, b as u32, name.trim()).map_err(|e| e.to_string())?, a),
            // 9: delete layer `b` of page `a` (shapes stay, layer numbers are renumbered)
            9 => (layoutcraft_vsdx::pageops::delete_layer(package, a, b as u32).map_err(|e| e.to_string())?, a),
            // 16: add a guide to page `a` (`b` 1 = vertical, 0 = horizontal) at the position in inches in the text; 17: move the guide
            // with the ID before `|` in the text to the position after it; 18: delete the guide with the ID in the text
            16 => (layoutcraft_vsdx::guides::add_guide(package, a, b == 1, name.trim().parse::<f64>().map_err(|_| "the position is not a number")?).map_err(|e| e.to_string())?.0, a),
            17 => {
                let (id, position) = name.split_once('|').ok_or("expected id|position")?;
                (layoutcraft_vsdx::guides::move_guide(package, a, id.trim(), position.trim().parse::<f64>().map_err(|_| "the position is not a number")?).map_err(|e| e.to_string())?, a)
            }
            18 => (layoutcraft_vsdx::guides::delete_guide(package, a, name.trim()).map_err(|e| e.to_string())?, a),
            // 19: replace all hyperlinks of the shape named before the first `|` in the text by the JSON list after it (see `vl_hyperlinks`)
            19 => {
                let (id, json) = name.split_once('|').ok_or("expected shape id|json")?;
                let list: Vec<serde_json::Value> = serde_json::from_str(json).map_err(|e| format!("the hyperlinks are not valid JSON: {e}"))?;
                let text = |v: &serde_json::Value, k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
                let flag = |v: &serde_json::Value, k: &str| v.get(k).and_then(|x| x.as_bool()).unwrap_or(false);
                let links: Vec<layoutcraft_vsdx::hyperlinks::Hyperlink> = list
                    .iter()
                    .map(|v| layoutcraft_vsdx::hyperlinks::Hyperlink { name: text(v, "name"), description: text(v, "description"), address: text(v, "address"), sub_address: text(v, "subAddress"), extra_info: text(v, "extraInfo"), frame: text(v, "frame"), new_window: flag(v, "newWindow"), default: flag(v, "default"), invisible: flag(v, "invisible") })
                    .collect();
                (layoutcraft_vsdx::hyperlinks::set_hyperlinks(package, a, id.trim(), &links).map_err(|e| e.to_string())?, a)
            }
            // 40: name the shape given before the first `|` in the text with the text after it (empty = automatic name again); the name it got (unique on the page) is read back from the model
            40 => {
                let (id, wanted) = name.split_once('|').ok_or("expected shape id|name")?;
                (layoutcraft_vsdx::shapename::set_shape_name(package, a, id.trim(), wanted).map_err(|e| e.to_string())?.0, a)
            }
            // 39: set the alt text (Shape > Alt Text, User.visAltDescription) of the shape named before the first `|` in the text to the text after it (empty = remove)
            39 => {
                let (id, alt) = name.split_once('|').ok_or("expected shape id|alt text")?;
                (layoutcraft_vsdx::alttext::set_alt_text(package, a, id.trim(), alt).map_err(|e| e.to_string())?, a)
            }
            // 46: set the hover tip (the shape's `Comment` cell) of the shape named before the first `|` in the text to the text after it (empty = remove)
            46 => {
                let (id, tip) = name.split_once('|').ok_or("expected shape id|tip")?;
                (layoutcraft_vsdx::screentip::set_tip(package, a, id.trim(), tip).map_err(|e| e.to_string())?, a)
            }
            // 20: add a comment to page `a` from the text "shape id (empty = the page itself)|author|initials|YYYY-MM-DDTHH:MM:SS|comment text"
            20 => {
                let parts: Vec<&str> = name.splitn(5, '|').collect();
                if parts.len() != 5 {
                    return Err("expected shape|author|initials|date|text".to_string());
                }
                let shape = if parts[0].trim().is_empty() { None } else { Some(parts[0].trim()) };
                (layoutcraft_vsdx::comments::add_comment(package, a, shape, parts[1], parts[2], parts[4], parts[3]).map_err(|e| e.to_string())?.0, a)
            }
            // 21: change the text of a comment from "comment id|YYYY-MM-DDTHH:MM:SS|new text"; 22: delete the comment with the ID in the text
            21 => {
                let parts: Vec<&str> = name.splitn(3, '|').collect();
                if parts.len() != 3 {
                    return Err("expected id|date|text".to_string());
                }
                (layoutcraft_vsdx::comments::set_comment_text(package, parts[0].trim(), parts[2], parts[1]).map_err(|e| e.to_string())?, a)
            }
            22 => (layoutcraft_vsdx::comments::delete_comment(package, name.trim()).map_err(|e| e.to_string())?, a),
            // 47: reply to a comment, from the text "parent comment id|author|initials|YYYY-MM-DDTHH:MM:SS|reply text" (page `a` is only used to name the page's undo step)
            47 => {
                let parts: Vec<&str> = name.splitn(5, '|').collect();
                if parts.len() != 5 {
                    return Err("expected parent id|author|initials|date|text".to_string());
                }
                (layoutcraft_vsdx::comments::add_reply(package, parts[0].trim(), parts[1], parts[2], parts[4], parts[3]).map_err(|e| e.to_string())?.0, a)
            }
            // 15: the drawing scale of page `a` from the text "paper,paperUnit,drawing,drawingUnit" (units in ft mm cm m)
            15 => {
                let parts: Vec<&str> = name.split(',').collect();
                if parts.len() != 4 {
                    return Err("expected paper,paperUnit,drawing,drawingUnit".to_string());
                }
                let num = |s: &str| s.trim().parse::<f64>().map_err(|_| format!("{s} is not a number"));
                (layoutcraft_vsdx::pageops::set_drawing_scale(package, a, num(parts[0])?, parts[1], num(parts[2])?, parts[3]).map_err(|e| e.to_string())?, a)
            }
            // 23: the print setup of page `a` from JSON {orientation, margins: [l, r, t, b], grid, scale: [x, y], fit, pages: [x, y], center: [h, v]}
            23 => {
                let v: serde_json::Value = serde_json::from_str(&name).map_err(|e| format!("print setup: {e}"))?;
                let f = |x: &serde_json::Value| x.as_f64().ok_or_else(|| "a print setup number is missing".to_string());
                let pair = |k: &str| -> Result<(serde_json::Value, serde_json::Value), String> {
                    let a = v.get(k).and_then(|x| x.as_array()).filter(|a| a.len() >= 2).ok_or_else(|| format!("print setup {k} needs two values"))?;
                    Ok((a[0].clone(), a[1].clone()))
                };
                let margins = v.get("margins").and_then(|x| x.as_array()).filter(|a| a.len() == 4).ok_or("print setup margins need four values")?;
                let (sx, sy) = pair("scale")?;
                let (px, py) = pair("pages")?;
                let (cx, cy) = pair("center")?;
                let setup = layoutcraft_vsdx::pageops::PrintSetup {
                    orientation: if v.get("orientation").and_then(|x| x.as_u64()) == Some(2) { 2 } else { 1 },
                    margins: [f(&margins[0])?, f(&margins[1])?, f(&margins[2])?, f(&margins[3])?],
                    grid: v.get("grid").and_then(|x| x.as_bool()).unwrap_or(false),
                    scale: (f(&sx)?, f(&sy)?),
                    fit: v.get("fit").and_then(|x| x.as_bool()).unwrap_or(false),
                    pages: (f(&px)? as u32, f(&py)? as u32),
                    center: (cx.as_bool().unwrap_or(false), cy.as_bool().unwrap_or(false)),
                };
                (layoutcraft_vsdx::pageops::set_print_setup(package, a, &setup).map_err(|e| e.to_string())?, a)
            }
            // 24: add a connection point to the shape with the ID before the first `|` of the text, at "fx|fy" (0..1 of its width / height from the bottom left)
            24 => {
                let parts: Vec<&str> = name.split('|').collect();
                if parts.len() != 3 {
                    return Err("expected shape id|fx|fy".to_string());
                }
                let num = |s: &str| s.trim().parse::<f64>().map_err(|_| format!("{s} is not a number"));
                (layoutcraft_vsdx::connpoints::add_connection_point(package, a, parts[0].trim(), num(parts[1])?, num(parts[2])?).map_err(|e| e.to_string())?.0, a)
            }
            // 25: move connection point n of the shape, text "shape id|n|fx|fy" (0..1 of its width / height from the bottom left); the connectors glued to
            // the shape are routed again like after any move
            25 => {
                let parts: Vec<&str> = name.split('|').collect();
                if parts.len() != 4 {
                    return Err("expected shape id|n|fx|fy".to_string());
                }
                let num = |s: &str| s.trim().parse::<f64>().map_err(|_| format!("{s} is not a number"));
                let bytes = layoutcraft_vsdx::connpoints::move_connection_point(package, a, parts[0].trim(), parts[1].trim().parse::<usize>().map_err(|_| "the point number is not a number")?, num(parts[2])?, num(parts[3])?).map_err(|e| e.to_string())?;
                let moved = Package::from_bytes(&bytes).map_err(|e| e.to_string())?;
                let part = moved.pages().map_err(|e| e.to_string())?[a].part.clone();
                let connects = moved.connects(&part).map_err(|e| e.to_string())?;
                let editor = GroupEditor::open(&moved, a).map_err(|e| e.to_string())?;
                let jump = moved.pages().map_err(|e| e.to_string())?[a].line_jump.clone().unwrap_or_default();
                editor.set_avoid_shapes(self.avoid_shapes);
                let reroutes = editor.reroute_connectors(&connects, &jump);
                (if reroutes.is_empty() { bytes } else { patch_page_cells(&moved, a, &reroutes).map_err(|e| e.to_string())? }, a)
            }
            // 26: delete connection point n of the shape, text "shape id|n"; later points are renumbered (glue follows), connectors glued to the deleted point are unglued
            26 => {
                let parts: Vec<&str> = name.split('|').collect();
                if parts.len() != 2 {
                    return Err("expected shape id|n".to_string());
                }
                (layoutcraft_vsdx::connpoints::delete_connection_point(package, a, parts[0].trim(), parts[1].trim().parse::<usize>().map_err(|_| "the point number is not a number")?).map_err(|e| e.to_string())?, a)
            }
            // 27 / 28 / 29: edit points of a freeform shape (step 251), text "shape id|index|x|y" (move vertex index to x,y; page inches),
            // "shape id|after|x|y" (insert a vertex after vertex `after`), "shape id|index" (delete); glued connectors are routed again
            27 | 28 | 29 | 34 => {
                let parts: Vec<&str> = name.split('|').collect();
                let num = |s: &str| s.trim().parse::<f64>().map_err(|_| format!("{s} is not a number"));
                let idx = |s: &str| s.trim().parse::<usize>().map_err(|_| format!("{s} is not a vertex number"));
                let edit = match (op, parts.len()) {
                    (27, 4) => layoutcraft_vsdx::groupedit::vertices::VertexEdit::Move { index: idx(parts[1])?, to: (num(parts[2])?, num(parts[3])?) },
                    (28, 4) => layoutcraft_vsdx::groupedit::vertices::VertexEdit::Insert { after: idx(parts[1])?, at: (num(parts[2])?, num(parts[3])?) },
                    (29, 2) => layoutcraft_vsdx::groupedit::vertices::VertexEdit::Delete { index: idx(parts[1])? },
                    // 34: "shape id|segment|bow": the signed bow (sagitta, inches) of the arc from vertex `segment` to the next (0 = straight)
                    (34, 3) => layoutcraft_vsdx::groupedit::vertices::VertexEdit::Bulge { segment: idx(parts[1])?, bow: num(parts[2])? },
                    _ => return Err("expected shape id|index|x|y (or shape id|index for a delete)".to_string()),
                };
                let mut bytes = layoutcraft_vsdx::groupedit::vertices::edit_vertices(package, a, parts[0].trim(), edit).map_err(|e| e.to_string())?;
                // a route edited by hand is kept: the connector is pinned in the same step, so the reroute below and every later move leave it be (docs/66)
                if self.pin_edited_routes() && self.is_connector(a, parts[0].trim()) {
                    let edited = Package::from_bytes(&bytes).map_err(|e| e.to_string())?;
                    bytes = patch_page_cells(&edited, a, &[layoutcraft_vsdx::writer::ShapeCellPatch::new(parts[0].trim()).set("ConFixedCode", PINNED_CODE.to_string())]).map_err(|e| e.to_string())?;
                }
                let moved = Package::from_bytes(&bytes).map_err(|e| e.to_string())?;
                let part = moved.pages().map_err(|e| e.to_string())?[a].part.clone();
                let connects = moved.connects(&part).map_err(|e| e.to_string())?;
                let editor = GroupEditor::open(&moved, a).map_err(|e| e.to_string())?;
                let jump = moved.pages().map_err(|e| e.to_string())?[a].line_jump.clone().unwrap_or_default();
                editor.set_avoid_shapes(self.avoid_shapes);
                let reroutes = editor.reroute_connectors(&connects, &jump);
                (if reroutes.is_empty() { bytes } else { patch_page_cells(&moved, a, &reroutes).map_err(|e| e.to_string())? }, a)
            }
            // 36: apply a style: the text is `style id|scope|shape ids separated by commas` (scope all, line, fill or text); 37: create or change the custom style
            // whose JSON is in the text (`name`, `basedOn`, `lineColor`, `lineWeight`, `linePattern`, `fillColor`, `fillPattern`; step 293)
            36 => {
                let mut parts = name.splitn(3, '|');
                let (style, scope, ids) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""), parts.next().unwrap_or(""));
                let ids: Vec<String> = ids.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
                if ids.is_empty() {
                    return Err("select a shape first".to_string());
                }
                (layoutcraft_vsdx::styleedit::apply_style(package, a, &ids, style.trim(), scope.trim()).map_err(|e| e.to_string())?, a)
            }
            37 => {
                let spec: serde_json::Value = serde_json::from_str(&name).map_err(|e| format!("the style is not valid JSON: {e}"))?;
                (layoutcraft_vsdx::styleedit::define_style(package, &spec).map_err(|e| e.to_string())?, a)
            }
            // 38: delete the custom style whose id is in the text (step 298)
            38 => (layoutcraft_vsdx::styleedit::delete_style(package, name.trim()).map_err(|e| e.to_string())?, a),
            // 35: Fit Curve: the open polyline with the shape id in the text becomes a smooth spline through its vertices (step 285)
            35 => (layoutcraft_vsdx::groupedit::vertices::fit_curve(package, a, name.trim()).map_err(|e| e.to_string())?, a),
            // 42: the Ruler & Grid cells of page `a` from the text "grid x spacing|grid y spacing|grid x origin|grid y origin|ruler x
            // origin|ruler y origin" (inches of the drawing; a spacing of 0 is a variable grid)
            42 => {
                let values: Vec<f64> = name.split('|').map(|v| v.trim().parse::<f64>().map_err(|_| format!("{v} is not a number"))).collect::<Result<_, _>>()?;
                let [sx, sy, gx, gy, rx, ry] = values[..] else { return Err("expected six numbers: grid spacing x|y, grid origin x|y, ruler origin x|y".to_string()) };
                let grid = layoutcraft_vsdx::pageops::RulerGrid { grid_spacing: (sx, sy), grid_origin: (gx, gy), ruler_origin: (rx, ry) };
                (layoutcraft_vsdx::pageops::set_ruler_grid(package, a, &grid).map_err(|e| e.to_string())?, a)
            }
            // 41: move the text block of the shape, text "shape id|dx|dy" (page inches, y up); the block keeps its size
            41 => {
                let parts: Vec<&str> = name.split('|').collect();
                if parts.len() != 3 {
                    return Err("expected shape id|dx|dy".to_string());
                }
                let num = |s: &str| s.trim().parse::<f64>().map_err(|_| format!("{s} is not a number"));
                let patches = layoutcraft_vsdx::groupedit::text_block_patches(package, a, parts[0].trim(), (num(parts[1])?, num(parts[2])?)).map_err(|e| e.to_string())?;
                (patch_page_cells(package, a, &patches).map_err(|e| e.to_string())?, a)
            }
            // 31: choose variant 0..3 (the number in the text) of the drawing's theme (Design > Variants; probe-variants.ps1)
            // 30: apply the gallery theme named in the text to the whole drawing (Design > Themes; step 257); 31: the colour
            // variant 0..3 in the text, for the whole drawing; 32 and 33: the same for shown page `a` only (see `theme_edit`)
            30..=33 => (theme_edit(package, op, a, &name)?, a),
            // 12: show the background page with the ID in the text (empty = none) beneath page `a`; 13: make page `a` a background
            // page; 14: make the background page with the ID in the text an ordinary page again (the output is its page index)
            12 => (layoutcraft_vsdx::pageops::set_back_page(package, a, if name.trim().is_empty() { None } else { Some(name.trim()) }).map_err(|e| e.to_string())?, a),
            13 => (layoutcraft_vsdx::pageops::make_background(package, a).map_err(|e| e.to_string())?, a),
            14 => layoutcraft_vsdx::pageops::make_foreground(package, name.trim()).map_err(|e| e.to_string())?,
            // 11: the document properties from the JSON text {"title",...} (docprops::DocProps); `a` is ignored, the output is `a`
            11 => {
                let json: serde_json::Value = serde_json::from_str(&name).map_err(|e| format!("bad document properties: {e}"))?;
                let field = |key: &str| json.get(key).and_then(|v| v.as_str()).unwrap_or("").to_string();
                let props = layoutcraft_vsdx::docprops::DocProps {
                    title: field("title"),
                    subject: field("subject"),
                    creator: field("creator"),
                    keywords: field("keywords"),
                    description: field("description"),
                    category: field("category"),
                    manager: field("manager"),
                    company: field("company"),
                };
                (layoutcraft_vsdx::docprops::write_doc_props(package, &props).map_err(|e| e.to_string())?, a)
            }
            // 6: the size of page `a` from the text "width,height" (inches)
            6 => {
                let (w, h) = name.split_once(',').ok_or("expected width,height")?;
                let (w, h) = (w.trim().parse::<f64>().map_err(|_| "the width is not a number")?, h.trim().parse::<f64>().map_err(|_| "the height is not a number")?);
                (layoutcraft_vsdx::pageops::set_page_size(package, a, w, h).map_err(|e| e.to_string())?, a)
            }
            _ => return Err(format!("unknown page operation {op}")),
        };
        let previous = self.bytes.clone();
        self.adopt(bytes)?;
        self.history.push(previous);
        Ok(show.to_string())
    }
}

impl Engine {
    /// Group, ungroup, z-order and shape operations on the shapes in `text` (ids separated by newlines), ONE undo step. `op`: 0 group (returns the new
    /// group's id), 1 ungroup (returns the JSON array of the freed ids), 2 to front, 3 to back, 4 forward, 5 backward, 6 union, 7 combine, 8 fragment,
    /// 9 intersect, 10 subtract, 11 join, 12 trim (JSON array of the new shapes' ids).
    pub fn group_op(&mut self, page: usize, op: i32, text: &str) -> Result<String, String> {
        let package = self.package.as_ref().ok_or("no document")?;
        let (bytes, out) = match op {
            0 => {
                let ids: Vec<String> = text.split('\n').filter(|one| !one.is_empty()).map(str::to_string).collect();
                layoutcraft_vsdx::groupedit::group_shapes(package, page, &ids).map_err(|e| e.to_string())?
            }
            1 => {
                let (bytes, ids) = layoutcraft_vsdx::groupedit::ungroup_shape(package, page, text.trim()).map_err(|e| e.to_string())?;
                (bytes, serde_json::json!(ids).to_string())
            }
            // 2 to the front, 3 to the back, 4 one forward, 5 one backward: the drawing order of the shapes (ids separated by newlines)
            2..=5 => {
                use layoutcraft_vsdx::groupedit::{reorder_shapes, ZOrder};
                let ids: Vec<String> = text.split(char::from(10u8)).filter(|one| !one.is_empty()).map(str::to_string).collect();
                let order = match op { 2 => ZOrder::ToFront, 3 => ZOrder::ToBack, 4 => ZOrder::Forward, _ => ZOrder::Backward };
                (reorder_shapes(package, page, &ids, order).map_err(|e| e.to_string())?, "[]".to_string())
            }
            // 6 Union, 7 Combine, 8 Fragment, 9 Intersect, 10 Subtract, 11 Join (step 286), 12 Trim (step 287) of the shapes (ids separated by newlines, the first one gives the look);
            // the output buffer holds the JSON array of the new shapes' ids
            6..=12 => {
                use layoutcraft_vsdx::groupedit::shapeops::{shape_operation, ShapeOp};
                let ids: Vec<String> = text.split(char::from(10u8)).filter(|one| !one.is_empty()).map(str::to_string).collect();
                let which = match op { 6 => ShapeOp::Union, 7 => ShapeOp::Combine, 8 => ShapeOp::Fragment, 9 => ShapeOp::Intersect, 11 => ShapeOp::Join, 12 => ShapeOp::Trim, _ => ShapeOp::Subtract };
                let (bytes, new_ids) = shape_operation(package, page, which, &ids).map_err(|e| e.to_string())?;
                (bytes, serde_json::json!(new_ids).to_string())
            }
            _ => return Err(format!("unknown group operation {op}")),
        };
        // Ungrouping a turned or mirrored group moves the ends of its connectors: the glued ones are routed again.
        let bytes = if op == 1 {
            let moved = Package::from_bytes(&bytes).map_err(|e| e.to_string())?;
            let part = moved.pages().map_err(|e| e.to_string())?[page].part.clone();
            let connects = moved.connects(&part).map_err(|e| e.to_string())?;
            let editor = GroupEditor::open(&moved, page).map_err(|e| e.to_string())?;
            let jump = moved.pages().map_err(|e| e.to_string())?[page].line_jump.clone().unwrap_or_default();
            editor.set_avoid_shapes(self.avoid_shapes);
            let reroutes = editor.reroute_connectors(&connects, &jump);
            if reroutes.is_empty() { bytes } else { patch_page_cells(&moved, page, &reroutes).map_err(|e| e.to_string())? }
        } else {
            bytes
        };
        let previous = self.bytes.clone();
        self.adopt(bytes)?;
        self.history.push(previous);
        Ok(out)
    }
}

// --- clipboard and connectors ---------------------------------------------------------------------------------
impl Engine {
    /// Copy the shapes `ids` of `page` to the clipboard (only page-level shapes that are not connectors). Returns the number copied.
    pub fn copy(&mut self, page: usize, ids: &[String]) -> Result<usize, String> {
        if ids.is_empty() {
            return Err("nothing to copy".to_string());
        }
        // a container or a list is copied with what it holds
        let ids = self.with_contents(page, ids);
        let package = self.package_ref()?;
        let (copied, rows) = layoutcraft_vsdx::groupedit::copy_shapes(package, page, &ids).map_err(|e| e.to_string())?;
        let count = copied.len();
        self.clipboard = copied;
        self.clipboard_connects = rows;
        Ok(count)
    }

    /// What the container `id` of `page` holds directly, members first listed first; `None` when it is not a container with
    /// members.
    pub fn container_members(&self, page: usize, id: &str) -> Option<Vec<String>> {
        let records = &self.document.as_ref()?.pages.get(page)?.containers;
        let record = records.iter().find(|record| record["visioId"].as_str() == Some(id) && record["kind"].as_str() == Some("container"))?;
        Some(record["members"].as_array()?.iter().filter_map(|member| member.as_str().map(str::to_string)).collect())
    }

    /// Take the container `id` of `page` away and keep what it holds, ONE undo step: the members stay where they are and no
    /// longer name it (as Visio's Disband leaves them, `docs/45-containers.md`).
    pub fn disband_container(&mut self, page: usize, id: &str) -> Result<(), String> {
        self.container_members(page, id).ok_or_else(|| format!("shape {id} is not a container"))?;
        let package = self.package.as_ref().ok_or("no document")?;
        let editor = GroupEditor::open(package, page).map_err(|e| e.to_string())?;
        let gone = editor.subtree_ids(id).map_err(|e| e.to_string())?;
        let part = package.pages().map_err(|e| e.to_string())?[page].part.clone();
        let connects = package.connects(&part).map_err(|e| e.to_string())?;
        // connectors glued to the container keep their ends where they are
        let patches = editor.detach_patches(&gone, &connects);
        let bytes = patch_page(package, page, &patches, &[], &[id.to_string()]).map_err(|e| e.to_string())?;
        self.commit(bytes)
    }

    /// Put a new container round the shapes `ids` of `page` (those that are page-level shapes), ONE undo step; returns its
    /// ID. It lies behind them and is headed "Container".
    pub fn insert_container(&mut self, page: usize, ids: &[String]) -> Result<String, String> {
        use layoutcraft_vsdx::containers::{create, HEADING, MARGIN};
        let boxes = self.boxes(page);
        let held: Vec<String> = ids
            .iter()
            .filter(|id| self.document.as_ref().and_then(|d| d.pages.get(page)).is_some_and(|p| p.shapes.iter().any(|shape| shape.visio_id.as_deref() == Some(id.as_str()) && shape.group.is_none())) || self.document.as_ref().and_then(|d| d.pages.get(page)).is_some_and(|p| p.groups.iter().any(|group| group["visioId"].as_str() == Some(id.as_str()) && group["parentId"].is_null())))
            .cloned()
            .collect();
        let around = held.iter().filter_map(|id| boxes.get(id)).copied().reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3))).ok_or("select the shapes to put in a container")?;
        let package = self.package.as_ref().ok_or("no document")?;
        let height = package.pages().map_err(|e| e.to_string())?.get(page).ok_or("no such page")?.height.unwrap_or(11.0);
        // scene pixels (96 to the inch, y down) to page inches (y up)
        let (left, right) = (around.0 / 96.0 - MARGIN, around.2 / 96.0 + MARGIN);
        let (bottom, top) = (height - around.3 / 96.0 - MARGIN, height - around.1 / 96.0 + MARGIN + HEADING);
        let (bytes, id) = create(package, page, &held, left, bottom, right - left, top - bottom, "Container").map_err(|e| e.to_string())?;
        self.commit(bytes)?;
        Ok(id)
    }

    /// Draw a table of `rows` by `columns` cells with its top left corner at (`left`, `top`) page inches (y up), each `cell_w` by `cell_h`, as a group
    /// of rectangles, ONE undo step; returns the group's ID. `texts[r][c]` is the text of a cell (missing entries are empty). With `header` the first
    /// row has a pale fill and bold text. Visio has no table object of its own (its Chart stencil has only a "Grid" and row and column header
    /// shapes, `docs/52`), so the file holds ordinary rectangles in a group that Visio opens and edits like any other.
    pub fn table_create(&mut self, page: usize, left: f64, top: f64, rows: usize, columns: usize, cell_w: f64, cell_h: f64, header: bool, texts: &[Vec<String>]) -> Result<String, String> {
        if rows == 0 || columns == 0 || rows * columns > 400 {
            return Err("a table has 1 to 400 cells".to_string());
        }
        if !(cell_w > 0.05 && cell_h > 0.05) {
            return Err("a cell must be at least 0.05 in wide and high".to_string());
        }
        let depth = self.undo_depth();
        let result = (|| {
            let mut ids = Vec::new();
            for r in 0..rows {
                for c in 0..columns {
                    let (x0, y1) = (left + c as f64 * cell_w, top - r as f64 * cell_h);
                    let id = self.draw(page, 0, x0, y1 - cell_h, x0 + cell_w, y1)?;
                    if let Some(text) = texts.get(r).and_then(|row| row.get(c)).filter(|t| !t.is_empty()) {
                        self.edit(page, 8, &format!("{id}\n{text}"), 0.0, 0.0, 0.0, 0.0, 0)?;
                    }
                    if header && r == 0 {
                        self.edit(page, 10, &format!("{id}\n{}", serde_json::json!({"fill": "#e3e8f0", "bold": true})), 0.0, 0.0, 0.0, 0.0, 0)?;
                    }
                    ids.push(id);
                }
            }
            if ids.len() < 2 {
                return Ok(ids.remove(0));
            }
            self.group_op(page, 0, &ids.join("\n"))
        })();
        match result {
            Ok(id) => {
                self.collapse_history(depth);
                Ok(id)
            }
            Err(error) => Err(error),
        }
    }

    /// Put the page-level shapes `ids` (in this order) into a new list, ONE undo step; returns the list's ID. `direction` is 0 left to right,
    /// 1 right to left, 2 top to bottom, 3 bottom to top. As in Visio (`docs/45-containers.md`): the first item stays where it is, each next
    /// one follows it 1.5 mm further on, lined up with the first one's edge, and the list is the box round the items (no margin).
    pub fn list_create(&mut self, page: usize, ids: &[String], direction: u32) -> Result<String, String> {
        use layoutcraft_vsdx::containers::{create_list, LIST_GAP};
        let boxes = self.boxes(page);
        let page_shapes = self.document.as_ref().and_then(|d| d.pages.get(page)).ok_or("no such page")?;
        let mut items: Vec<String> = Vec::new();
        for id in ids {
            if items.contains(id) || !page_shapes.shapes.iter().any(|shape| shape.visio_id.as_deref() == Some(id.as_str()) && shape.group.is_none()) {
                continue;
            }
            items.push(id.clone());
        }
        if items.is_empty() {
            return Err("select the shapes to put in a list".to_string());
        }
        let package = self.package.as_ref().ok_or("no document")?;
        let height = package.pages().map_err(|e| e.to_string())?.get(page).ok_or("no such page")?.height.unwrap_or(11.0);
        // scene pixels (96 to the inch, y down) to page inches (y up): boxes as (left, bottom, right, top)
        let to_page = |b: &Bounds| (b.0 / 96.0, height - b.3 / 96.0, b.2 / 96.0, height - b.1 / 96.0);
        let first = boxes.get(&items[0]).map(to_page).ok_or("the first shape is not on the page")?;
        let (mut placed, mut cursor) = (Vec::new(), (first.0, first.3));
        for (n, id) in items.iter().enumerate() {
            let b = boxes.get(id).map(to_page).ok_or("a shape is not on the page")?;
            let (w, h) = (b.2 - b.0, b.3 - b.1);
            // the item's own box (left, bottom, right, top) in the list
            let at = match direction {
                0 => (cursor.0, first.3 - h),
                1 => (cursor.0 - w, first.3 - h),
                2 => (first.0, cursor.1 - h),
                _ => (first.0, cursor.1),
            };
            let rect = (at.0, at.1, at.0 + w, at.1 + h);
            if n == 0 {
                // the first item stays; the cursor then runs from its far edge
            }
            cursor = match direction {
                0 => (rect.2 + LIST_GAP, cursor.1),
                1 => (rect.0 - LIST_GAP, cursor.1),
                2 => (cursor.0, rect.1 - LIST_GAP),
                _ => (cursor.0, rect.3 + LIST_GAP),
            };
            placed.push((id.clone(), rect));
        }
        // item 0 keeps its place exactly (the cursor started at its top left; bottom up directions anchor at its bottom, so redo that one)
        if direction == 3 {
            let shift = first.1 - placed[0].1 .1;
            for (_, r) in placed.iter_mut() {
                r.1 += shift;
                r.3 += shift;
            }
        }
        if direction == 1 {
            let shift = first.2 - placed[0].1 .2;
            for (_, r) in placed.iter_mut() {
                r.0 += shift;
                r.2 += shift;
            }
        }
        let all = placed.iter().map(|(_, r)| *r).reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3))).ok_or("no items")?;
        let (bytes, list) = create_list(package, page, &items, all.0, all.1, all.2 - all.0, all.3 - all.1, direction).map_err(|e| e.to_string())?;
        let package = Package::from_bytes(&bytes).map_err(|e| e.to_string())?;
        let patches: Vec<layoutcraft_vsdx::writer::ShapeCellPatch> = placed
            .iter()
            .map(|(id, r)| layoutcraft_vsdx::writer::ShapeCellPatch::new(id.clone()).set_cached("PinX", format!("{}", (r.0 + r.2) / 2.0)).set_cached("PinY", format!("{}", (r.1 + r.3) / 2.0)))
            .collect();
        let bytes = patch_page_cells(&package, page, &patches).map_err(|e| e.to_string())?;
        self.commit(bytes)?;
        Ok(list)
    }

    /// Whether the container `id` of `page` says so itself (it has the cells of a container, not only members), and if so
    /// whether its membership is locked.
    pub fn container_lock(&self, page: usize, id: &str) -> Option<bool> {
        let package = self.package.as_ref()?;
        let part = package.pages().ok()?.get(page)?.part.clone();
        layoutcraft_vsdx::containers::page_membership(&package.text(&part).ok()?).1.get(id).copied()
    }

    /// Lock or unlock the membership of the container `id` of `page` (ONE undo step): while it is locked, moving shapes
    /// neither adds them to it nor takes its members out.
    pub fn set_container_lock(&mut self, page: usize, id: &str, locked: bool) -> Result<(), String> {
        self.container_lock(page, id).ok_or_else(|| format!("shape {id} has no container settings of its own"))?;
        let package = self.package.as_ref().ok_or("no document")?;
        let patch = layoutcraft_vsdx::writer::ShapeCellPatch::new(id).row_cell("User", "", "msvSDContainerLocked", "Value", if locked { "1" } else { "0" });
        let bytes = patch_page_cells(package, page, &[patch]).map_err(|e| e.to_string())?;
        self.commit(bytes)
    }

    /// Fit the container `id` of `page` around what it holds (ONE undo step): its members' box plus the margin the
    /// container states, and the room its heading keeps on the heading's side (`docs/45-containers.md`). The members do
    /// not move. Fails when the shape holds nothing on the page.
    pub fn fit_container(&mut self, page: usize, id: &str) -> Result<(), String> {
        let members = self.container_members(page, id).ok_or_else(|| format!("shape {id} is not a container"))?;
        let target = self.container_required_box(page, id, &members)?;
        let depth = self.undo_depth();
        let result = self.place_container(page, id, target, true);
        self.one_step_or_nothing(depth, result)
    }

    /// The page-inch box (left, bottom, right, top) that holds `members` with the container's margin on every side and
    /// its heading room on the heading's side.
    fn container_required_box(&self, page: usize, id: &str, members: &[String]) -> Result<(f64, f64, f64, f64), String> {
        let boxes = self.boxes(page);
        let union = members
            .iter()
            .filter_map(|member| boxes.get(member))
            .copied()
            .reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)))
            .ok_or("the container holds nothing to fit")?;
        let page_height = self.page_height_in(page)?;
        let package = self.package.as_ref().ok_or("no document")?;
        let part = package.pages().map_err(|e| e.to_string())?.get(page).ok_or("no such page")?.part.clone();
        let page_xml = package.text(&part).map_err(|e| e.to_string())?;
        let margin = layoutcraft_vsdx::containers::container_margin(page_xml, id).unwrap_or(layoutcraft_vsdx::containers::MARGIN);
        let heading = layoutcraft_vsdx::containers::heading_room(page_xml, id);
        let (mut left, mut bottom) = (union.0 / 96.0 - margin, page_height - union.3 / 96.0 - margin);
        let (mut right, mut top) = (union.2 / 96.0 + margin, page_height - union.1 / 96.0 + margin);
        if let Some((room, side)) = heading {
            use layoutcraft_vsdx::containers::HeadingSide;
            match side {
                HeadingSide::Top => top += room,
                HeadingSide::Bottom => bottom -= room,
                HeadingSide::Left => left -= room,
                HeadingSide::Right => right += room,
            }
        }
        Ok((left, bottom, right, top))
    }

    /// The page-inch box (left, bottom, right, top) of the container `id`.
    fn container_box(&self, page: usize, id: &str) -> Result<(f64, f64, f64, f64), String> {
        let bounds = *self.boxes(page).get(id).ok_or_else(|| format!("shape {id} is not on the page"))?;
        let page_height = self.page_height_in(page)?;
        Ok((bounds.0 / 96.0, page_height - bounds.3 / 96.0, bounds.2 / 96.0, page_height - bounds.1 / 96.0))
    }

    fn page_height_in(&self, page: usize) -> Result<f64, String> {
        let package = self.package.as_ref().ok_or("no document")?;
        Ok(package.pages().map_err(|e| e.to_string())?.get(page).ok_or("no such page")?.height.unwrap_or(11.0))
    }

    /// Whether the container `id` is set to grow as needed, read from the page's file.
    fn container_grows_as_needed(&self, page: usize, id: &str) -> bool {
        let Some(package) = self.package.as_ref() else { return false };
        let Ok(pages) = package.pages() else { return false };
        let Some(page_info) = pages.get(page) else { return false };
        package.text(&page_info.part).is_ok_and(|xml| layoutcraft_vsdx::containers::grows_as_needed(xml, id))
    }

    /// Resize and place the container at `target` (left, bottom, right, top in page inches). `history` says whether the
    /// two writes are undo steps of their own; `false` keeps them inside the caller's step.
    fn place_container(&mut self, page: usize, id: &str, target: (f64, f64, f64, f64), history: bool) -> Result<(), String> {
        let (left, bottom, right, top) = target;
        let (width, height) = (right - left, top - bottom);
        if !(width > 0.0 && height > 0.0) {
            return Err("the container has no room to fit in".to_string());
        }
        let centre = (left + width / 2.0, bottom + height / 2.0);
        let current = self.container_box(page, id)?;
        let current_centre = ((current.0 + current.2) / 2.0, (current.1 + current.3) / 2.0);
        // resize about the centre, then move the centre to where the target puts it
        let bytes = {
            let package = self.package.as_ref().ok_or("no document")?;
            let editor = GroupEditor::open(package, page).map_err(|e| e.to_string())?;
            let patches = editor.resize_member(id, (width, height), (0.5, 0.5), false).map_err(|e| e.to_string())?;
            patch_page(package, page, &patches, &[], &[]).map_err(|e| e.to_string())?
        };
        if history {
            self.commit(bytes)?;
        } else {
            self.adopt(bytes)?;
        }
        // move only the container itself: `Engine::edit` op 2 would take its members along
        let bytes = {
            let package = self.package.as_ref().ok_or("no document")?;
            let editor = GroupEditor::open(package, page).map_err(|e| e.to_string())?;
            let patches = editor.move_member(id, (centre.0 - current_centre.0, centre.1 - current_centre.1), false).map_err(|e| e.to_string())?;
            patch_page(package, page, &patches, &[], &[]).map_err(|e| e.to_string())?
        };
        if history {
            self.commit(bytes)
        } else {
            self.adopt(bytes)
        }
    }

    /// The container `id`'s margin in inches and whether it is set to grow as needed, for its settings window; `None`
    /// when the shape is not a container.
    pub fn container_settings(&self, page: usize, id: &str) -> Option<(f64, bool)> {
        let package = self.package.as_ref()?;
        let part = package.pages().ok()?.get(page)?.part.clone();
        let page_xml = package.text(&part).ok()?;
        // only a shape with the container cells of its own has settings to show
        layoutcraft_vsdx::containers::page_membership(page_xml).1.get(id)?;
        let margin = layoutcraft_vsdx::containers::container_margin(page_xml, id).unwrap_or(layoutcraft_vsdx::containers::MARGIN);
        Some((margin, layoutcraft_vsdx::containers::grows_as_needed(page_xml, id)))
    }

    /// Change the margin the container `id` leaves round its members, in inches (ONE undo step). The frame does not
    /// move; `fit_container` and growth use the new margin from now on.
    pub fn set_container_margin(&mut self, page: usize, id: &str, margin: f64) -> Result<(), String> {
        if !margin.is_finite() || !(0.0..=5.0).contains(&margin) {
            return Err("the container margin must be between 0 and 5 inches".to_string());
        }
        self.container_settings(page, id).ok_or_else(|| format!("shape {id} is not a container"))?;
        let package = self.package.as_ref().ok_or("no document")?;
        let patch = layoutcraft_vsdx::writer::ShapeCellPatch::new(id).row_cell("User", "", "msvSDContainerMargin", "Value", margin.to_string());
        let bytes = patch_page_cells(package, page, &[patch]).map_err(|e| e.to_string())?;
        self.commit(bytes)
    }

    /// Say whether the container `id` grows as needed when a shape joins it (ONE undo step).
    pub fn set_container_resize(&mut self, page: usize, id: &str, grows: bool) -> Result<(), String> {
        self.container_settings(page, id).ok_or_else(|| format!("shape {id} is not a container"))?;
        let package = self.package.as_ref().ok_or("no document")?;
        let patch = layoutcraft_vsdx::writer::ShapeCellPatch::new(id).row_cell("User", "", "msvSDContainerResize", "Value", if grows { "1" } else { "0" });
        let bytes = patch_page_cells(package, page, &[patch]).map_err(|e| e.to_string())?;
        self.commit(bytes)
    }

    /// For a drawn member of a group that has no shape of its own on the page (a group, or a container, with neither geometry
    /// nor text): the ID of that whole group, which a host acts on when the member is picked. `None` for every other shape.
    pub fn group_of_part(&self, page: usize, id: &str) -> Option<String> {
        let shapes = &self.document.as_ref()?.pages.get(page)?.shapes;
        let part = shapes.iter().find(|shape| shape.visio_id.as_deref() == Some(id))?;
        let root = part.group.as_ref()?.get("rootId")?.as_str()?;
        (root != id && !shapes.iter().any(|shape| shape.visio_id.as_deref() == Some(root))).then(|| root.to_string())
    }

    /// The shapes a delete of `ids` takes: `ids`, where all the members of a group are among them and the group draws nothing
    /// of its own (no geometry, fill, line, text or picture), the group in their place, level by level up. A group of a stencil
    /// shape that holds only a picture is such a group: deleting the picture alone would leave an empty, invisible group.
    fn with_emptied_groups(&self, page: usize, ids: &[String]) -> Vec<String> {
        let Some(shapes) = self.document.as_ref().and_then(|document| document.pages.get(page)).map(|page| &page.shapes) else { return ids.to_vec() };
        let parent_of = |shape: &layoutcraft_model::Shape| -> Option<String> {
            let parent = shape.group.as_ref()?.get("parentId")?.as_str()?;
            (shape.visio_id.as_deref() != Some(parent)).then(|| parent.to_string())
        };
        let draws_nothing = |group: &str| {
            let none = |paint: &Option<String>| paint.as_deref().is_none_or(|paint| paint == "none");
            // the group's own entry (a group drawn from its master's members also lists itself as one of them)
            shapes.iter().filter(|shape| shape.visio_id.as_deref() == Some(group) && parent_of(shape).is_none_or(|parent| parent != group)).all(|shape| {
                shape.parts.is_empty() && shape.label.trim().is_empty() && shape.image.is_none() && none(&shape.fill) && none(&shape.stroke)
            })
        };
        let mut out = ids.to_vec();
        loop {
            let parents: Vec<String> = out.iter().filter_map(|id| shapes.iter().find(|shape| shape.visio_id.as_deref() == Some(id.as_str())).and_then(parent_of)).collect();
            let emptied = parents.into_iter().find(|parent| {
                !out.contains(parent)
                    && shapes.iter().filter(|shape| parent_of(shape).as_deref() == Some(parent.as_str())).all(|member| member.visio_id.as_ref().is_some_and(|id| out.contains(id)))
                    && draws_nothing(parent)
            });
            let Some(group) = emptied else { return out };
            let members: Vec<String> = shapes.iter().filter(|shape| parent_of(shape).as_deref() == Some(group.as_str())).filter_map(|shape| shape.visio_id.clone()).collect();
            let at = out.iter().position(|id| members.contains(id)).unwrap_or(out.len());
            out.retain(|id| !members.contains(id));
            out.insert(at.min(out.len()), group);
        }
    }

    /// Whether shape `inner` is `outer` or lies inside it (a member of the group `outer`, at any depth).
    pub fn holds(&self, page: usize, outer: &str, inner: &str) -> bool {
        let Some(shapes) = self.document.as_ref().and_then(|document| document.pages.get(page)).map(|page| &page.shapes) else { return false };
        let mut at = inner.to_string();
        for _ in 0..=shapes.len() {
            if at == outer {
                return true;
            }
            let parent = shapes
                .iter()
                .find(|shape| shape.visio_id.as_deref() == Some(at.as_str()))
                .and_then(|shape| shape.group.as_ref()?.get("parentId")?.as_str().map(str::to_string));
            match parent {
                Some(parent) if parent != at => at = parent,
                _ => return false,
            }
        }
        false
    }

    /// The shape a click selects when it lands on `picked` (the topmost shape painted under the pointer) while `selected` is
    /// the selection: the group comes first, and a click on a member of the selected group selects that member, one level
    /// down at a time: the group-first mode of a group's `SelectMode` cell (value 1, the default of the style sheets; the
    /// public ShapeSheet reference lists 0 group only, 1 group first, 2 members first). While a member is
    /// selected, a click on another member of the same group selects that one, at the same depth. The answer may be a group
    /// that is not a shape of its own on the page (no geometry, no text: see `group_of_part`); a host shows it by its parts.
    /// A group's `SelectMode` cell (group only, members first) is not read yet: every group behaves as Visio's default,
    /// group first.
    pub fn click_target(&self, page: usize, picked: &str, selected: Option<&str>) -> Option<String> {
        let shapes = &self.document.as_ref()?.pages.get(page)?.shapes;
        let parent_of = |id: &str| -> Option<String> {
            let shape = shapes.iter().find(|shape| shape.visio_id.as_deref() == Some(id))?;
            let parent = shape.group.as_ref()?.get("parentId")?.as_str()?;
            (parent != id).then(|| parent.to_string())
        };
        // `picked` and the groups around it, innermost first
        let mut chain = vec![picked.to_string()];
        let mut at = picked.to_string();
        while let Some(parent) = parent_of(&at) {
            if chain.contains(&parent) {
                break;
            }
            chain.push(parent.clone());
            at = parent;
        }
        let top = chain.last()?.clone();
        let Some(selected) = selected else { return Some(top) };
        // the innermost shape of the chain that is the selection or holds it
        let mut around = Some(selected.to_string());
        while let Some(one) = around {
            if let Some(k) = chain.iter().position(|id| *id == one) {
                // on the selection itself it stays; on the selected group it goes one level down; beside the selection,
                // inside the same group, it takes the shape at the selection's depth
                return Some(chain[k.saturating_sub(1)].clone());
            }
            around = parent_of(&one);
        }
        Some(top)
    }

    /// `ids` followed by everything the containers and lists among them hold, nested ones included, each once.
    pub fn with_contents(&self, page: usize, ids: &[String]) -> Vec<String> {
        let mut all: Vec<String> = Vec::new();
        for id in ids {
            if !all.contains(id) {
                all.push(id.clone());
            }
        }
        let Some(page) = self.document.as_ref().and_then(|document| document.pages.get(page)) else { return all };
        let mut next = 0;
        while next < all.len() {
            let holders = page.containers.iter().filter(|record| record["visioId"].as_str() == Some(all[next].as_str()));
            let held: Vec<String> = holders
                .flat_map(|record| ["members", "items"].into_iter().flat_map(move |key| record[key].as_array().into_iter().flatten()))
                .filter_map(|id| id.as_str().map(str::to_string))
                .collect();
            for id in held {
                if !all.contains(&id) {
                    all.push(id);
                }
            }
            next += 1;
        }
        all
    }

    /// Paste the clipboard onto `page`, offset by (`dx`, `dy`) inches (y up), ONE undo step. Returns the new ids of the pasted top-level shapes.
    pub fn paste(&mut self, page: usize, dx: f64, dy: f64) -> Result<Vec<String>, String> {
        if self.clipboard.is_empty() {
            return Err("the clipboard is empty".to_string());
        }
        let package = self.package_ref()?;
        let (bytes, ids) = layoutcraft_vsdx::writer::paste_shapes_with_connects(package, page, &self.clipboard, &self.clipboard_connects, dx, dy).map_err(|e| e.to_string())?;
        self.commit(bytes)?;
        Ok(ids)
    }

    /// Move (or, with `keep`, copy) the shapes `ids` of page `from` to page `to`, ONE undo step. They keep their place on the page; the clipboard is
    /// left as it was. Connectors between the shapes go with them; a connector to a shape that stays behind is not carried. Returns the new ids on `to`.
    pub fn move_shapes_to_page(&mut self, from: usize, ids: &[String], to: usize, keep: bool) -> Result<Vec<String>, String> {
        if from == to {
            return Err("the shapes are on that page already".to_string());
        }
        if ids.is_empty() {
            return Err("select a shape first".to_string());
        }
        if to >= self.page_count().ok_or("no document")? {
            return Err(format!("page {to} does not exist"));
        }
        // a connector with both ends on the moved shapes goes with them (selecting the shapes does not select it)
        let mut ids: Vec<String> = ids.to_vec();
        if let Some(page) = self.document().and_then(|document| document.pages.get(from)) {
            // an endpoint names its shape as "shape:visio:<id>"
            let both = |end: &layoutcraft_model::Endpoint| end.shape_id.as_deref().and_then(|id| id.strip_prefix("shape:visio:")).is_some_and(|id| ids.iter().any(|moved| moved == id));
            let carried: Vec<String> = page.connectors.iter().filter(|c| both(&c.r#from) && both(&c.to)).filter_map(|c| c.visio_id.clone()).filter(|id| !ids.contains(id)).collect();
            ids.extend(carried);
        }
        let ids = &ids[..];
        let (saved, saved_rows) = (self.clipboard.clone(), self.clipboard_connects.clone());
        let depth = self.undo_depth();
        let result = (|| {
            self.copy(from, ids)?;
            let pasted = self.paste(to, 0.0, 0.0)?;
            if !keep {
                self.edit(from, 6, &ids.join("\n"), 0.0, 0.0, 0.0, 0.0, 0)?;
            }
            Ok(pasted)
        })();
        self.clipboard = saved;
        self.clipboard_connects = saved_rows;
        match result {
            Ok(pasted) => {
                self.collapse_history(depth);
                Ok(pasted)
            }
            Err(error) => {
                // nothing half done: back to where it was
                while self.undo_depth() > depth {
                    let _ = self.undo();
                }
                Err(error)
            }
        }
    }

    /// Number of shapes on the clipboard.
    pub fn clipboard_count(&self) -> usize {
        self.clipboard.len()
    }

    /// The quick styles the Shape Styles gallery offers, as `[{name, fill, line, text, shadow}]`, for a host to draw.
    pub fn quick_styles_json(&self) -> String {
        let list: Vec<serde_json::Value> = QUICK_STYLES
            .iter()
            .map(|style| serde_json::json!({ "name": style.name, "fill": style.fill, "line": style.line, "text": style.text, "shadow": style.shadow }))
            .collect();
        serde_json::Value::Array(list).to_string()
    }

    /// Give the shapes `ids` of `page` quick style `index` (ONE undo step). The style is one `Engine::edit` op 10.
    pub fn apply_quick_style(&mut self, page: usize, ids: &[String], index: usize) -> Result<(), String> {
        let style = QUICK_STYLES.get(index).ok_or_else(|| format!("there is no quick style {index}"))?;
        if ids.is_empty() {
            return Err("select a shape first".to_string());
        }
        let change = serde_json::json!({ "fill": style.fill, "line": style.line, "textColor": style.text, "shadow": style.shadow });
        let id = format!("{}\n{change}", ids.join("\n"));
        self.edit(page, 10, &id, 0.0, 0.0, 0.0, 0.0, 0)
    }

    /// The line ends a connector made now gets. The choice is the session's, stays until it is changed, and is not an
    /// edit: setting it adds no undo step.
    pub fn connector_ends(&self) -> ConnectorEnds {
        self.connector_ends
    }

    /// Choose the line ends and sizes that connectors made from now on get (see `connector_ends`).
    pub fn set_connector_ends(&mut self, ends: ConnectorEnds) {
        self.connector_ends = ends;
    }

    /// Put the chosen line ends on the connector just written, before it is committed, so making the connector is one
    /// undo step rather than two.
    fn with_connector_ends(&self, page: usize, bytes: Vec<u8>, id: &str) -> Result<Vec<u8>, String> {
        let ends = self.connector_ends;
        let package = Package::from_bytes(&bytes).map_err(|e| e.to_string())?;
        let patch = layoutcraft_vsdx::writer::ShapeCellPatch::new(id)
            .set("BeginArrow", ends.begin.to_string())
            .set("EndArrow", ends.end.to_string())
            .set("BeginArrowSize", ends.begin_size.to_string())
            .set("EndArrowSize", ends.end_size.to_string());
        layoutcraft_vsdx::writer::patch_page_cells(&package, page, &[patch]).map_err(|e| e.to_string())
    }

    /// Add a glued right-angle connector from shape `from` to shape `to`; `from_site` / `to_site` are 1-based connection points or `None` for the whole shape. The connector takes the line ends of `connector_ends`. ONE undo step; returns the id.
    pub fn add_connector(&mut self, page: usize, from: &str, from_site: Option<usize>, to: &str, to_site: Option<usize>) -> Result<String, String> {
        if self.batch.is_some() {
            return self.add_connector_between(page, &EndTarget::Glue(from.to_string(), from_site), &EndTarget::Glue(to.to_string(), to_site));
        }
        let package = self.package_ref()?;
        let (bytes, id) = layoutcraft_vsdx::groupedit::add_connector(package, page, (from, from_site), (to, to_site)).map_err(|e| e.to_string())?;
        let bytes = self.with_connector_ends(page, bytes, &id)?;
        self.commit(bytes)?;
        Ok(id)
    }

    /// Add a connector whose ends are each glued to a shape or loose at a page position. The connector takes the line ends of `connector_ends`. ONE undo step; returns the id.
    pub fn add_connector_between(&mut self, page: usize, from: &EndTarget, to: &EndTarget) -> Result<String, String> {
        if self.batch.is_some() {
            let batch_page = self.batch.as_ref().map_or(page, |batch| batch.page);
            if batch_page != page {
                return Err(format!("a batch is open on page {batch_page}: end or cancel it first"));
            }
            let ends = self.connector_ends;
            let package = self.package.as_ref().ok_or("no document")?;
            let batch = self.batch.as_mut().expect("batch checked");
            let id = batch.builder.add_connector(package, from, to).map_err(|error| error.to_string())?;
            let cells = vec![
                ("BeginArrow".to_string(), ends.begin.to_string()),
                ("EndArrow".to_string(), ends.end.to_string()),
                ("BeginArrowSize".to_string(), ends.begin_size.to_string()),
                ("EndArrowSize".to_string(), ends.end_size.to_string()),
            ];
            batch.builder.set_new_cells(&id, &cells).map_err(|error| error.to_string())?;
            return Ok(id);
        }
        let package = self.package_ref()?;
        let (bytes, id) = layoutcraft_vsdx::groupedit::add_connector_between(package, page, from, to).map_err(|e| e.to_string())?;
        let bytes = self.with_connector_ends(page, bytes, &id)?;
        self.commit(bytes)?;
        Ok(id)
    }

    /// The begin and the end of a connector trade places, glue included; each line end style stays at its end of the line, so an
    /// arrowhead then points the other way. ONE undo step.
    pub fn reverse_ends(&mut self, page: usize, connector: &str) -> Result<(), String> {
        let all: serde_json::Value = serde_json::from_str(&self.connectors_json(page)?).map_err(|e| e.to_string())?;
        let found = all.as_array().and_then(|list| list.iter().find(|c| c["id"] == connector)).ok_or_else(|| format!("shape {connector} is not a connector"))?;
        let end = |name: &str| -> Result<(Option<(String, Option<usize>)>, (f64, f64)), String> {
            let end = &found[name];
            let at = (end["x"].as_f64().ok_or("the connector end has no position")?, end["y"].as_f64().ok_or("the connector end has no position")?);
            let glue = end["glue"]["sheet"].as_str().map(|sheet| (sheet.to_string(), end["glue"]["n"].as_u64().map(|n| n as usize)));
            Ok((glue, at))
        };
        let (begin, finish) = (end("begin")?, end("end")?);
        let depth = self.undo_depth();
        // The end is let go first: a connector cannot have both ends on one shape while the ends trade places.
        let result = self
            .move_connector_end(page, connector, false, None, finish.1)
            .and_then(|()| self.move_connector_end(page, connector, true, finish.0.as_ref().map(|(s, n)| (s.as_str(), *n)), finish.1))
            .and_then(|()| self.move_connector_end(page, connector, false, begin.0.as_ref().map(|(s, n)| (s.as_str(), *n)), begin.1));
        self.one_step_or_nothing(depth, result)
    }

    /// The centre of a `width` x `height` neighbour of shape `from` in `direction`, one avenue away, and its offset from `from`'s middle.
    fn neighbour_place(&self, page: usize, from: &str, direction: Direction, width: f64, height: f64) -> Result<((f64, f64), (f64, f64)), String> {
        let editor = GroupEditor::open(self.package_ref()?, page).map_err(|e| e.to_string())?;
        let (left, bottom, right, top) = editor.shape_page_box(from).ok_or_else(|| format!("no shape {from}"))?;
        let size: serde_json::Value = serde_json::from_str(&self.page_size_json(page)?).map_err(|e| e.to_string())?;
        let avenue = |axis: usize| size["avenue"][axis].as_f64().unwrap_or(0.0);
        let (dx, dy) = direction.step();
        let middle = ((left + right) / 2.0, (bottom + top) / 2.0);
        let mut offset = (dx * ((right - left) / 2.0 + avenue(0) + width / 2.0), dy * ((top - bottom) / 2.0 + avenue(1) + height / 2.0));
        // A turned shape has its own sides: the neighbour goes out of the side the arrow is on, in the shape's turned direction.
        let turned = self.document().and_then(|doc| doc.pages.get(page).and_then(|p| p.shapes.iter().find(|s| s.visio_id.as_deref() == Some(from)).map(|s| (s.w, s.h, s.rot))));
        if let Some((own_w, own_h, rot)) = turned.filter(|(_, _, rot)| rot.abs() > 1e-9) {
            let (own_half, neighbour_half, gap) = if dx != 0.0 { (own_w / 2.0, width / 2.0, avenue(0)) } else { (own_h / 2.0, height / 2.0, avenue(1)) };
            let reach = own_half + gap + neighbour_half;
            // the model turns clockwise; the page has y up
            let (sin, cos) = (-rot).to_radians().sin_cos();
            offset = (reach * (dx * cos - dy * sin), reach * (dx * sin + dy * cos));
        }
        Ok(((middle.0 + offset.0, middle.1 + offset.1), offset))
    }

    /// The default size (inches) of a shape drawn from scratch with `kind` (0 rectangle .. 6 line).
    fn default_shape_size(kind: i32) -> Option<(f64, f64)> {
        Some(match kind {
            0 | 1 => (1.5, 0.75),
            2 | 3 | 4 => (1.25, 1.0),
            5 => (2.0, 0.5),
            6 => (1.5, 0.0),
            _ => return None,
        })
    }

    /// Place a shape of `kind` with its default size centred on (`x`, `y`) in page inches (y up). ONE undo step; returns the new shape's id.
    pub fn place_shape(&mut self, page: usize, kind: i32, x: f64, y: f64) -> Result<String, String> {
        let (width, height) = Self::default_shape_size(kind).ok_or_else(|| format!("unknown shape kind {kind}"))?;
        self.draw(page, kind, x - width / 2.0, y - height / 2.0, x + width / 2.0, y + height / 2.0)
    }

    /// Connect two shapes of `page` with a glued connector (whole shapes, the current line ends). ONE undo step; returns the connector's id.
    pub fn connect_shapes(&mut self, page: usize, from: &str, to: &str) -> Result<String, String> {
        if from == to {
            return Err("choose two different shapes to connect".to_string());
        }
        let page_data = self.document().and_then(|document| document.pages.get(page)).ok_or("no such page")?;
        for id in [from, to] {
            if !page_data.shapes.iter().any(|shape| shape.visio_id.as_deref() == Some(id)) {
                return Err(if page_data.connectors.iter().any(|connector| connector.visio_id.as_deref() == Some(id)) {
                    format!("{id} is a connector, not a shape")
                } else {
                    format!("shape {id} is not on the page")
                });
            }
        }
        self.add_connector(page, from, None, to, None)
    }

    /// Place a default-size shape of `kind` next to shape `from` in `direction`, one avenue away, and connect the two. ONE undo step; returns its id.
    pub fn connect_new_shape(&mut self, page: usize, from: &str, direction: Direction, kind: i32) -> Result<String, String> {
        let (width, height) = Self::default_shape_size(kind).ok_or_else(|| format!("unknown shape kind {kind}"))?;
        let ((centre_x, centre_y), _) = self.neighbour_place(page, from, direction, width, height)?;
        let depth = self.undo_depth();
        let result = self.place_shape(page, kind, centre_x, centre_y).and_then(|id| self.add_connector(page, from, None, &id, None).map(|_| id));
        self.one_step_or_nothing(depth, result)
    }

    /// Place a shape next to shape `from` in `direction`, one avenue (the page's spacing) away and centred on its axis, and connect
    /// the two. The new shape is master `pick` of an open stencil, or without it a copy of `from`. ONE undo step; returns its id.
    pub fn connect_new_neighbour(&mut self, page: usize, from: &str, direction: Direction, pick: Option<(usize, &str)>) -> Result<String, String> {
        let editor = GroupEditor::open(self.package_ref()?, page).map_err(|e| e.to_string())?;
        let (left, bottom, right, top) = editor.shape_page_box(from).ok_or_else(|| format!("no shape {from}"))?;
        let (width, height) = match pick {
            Some((stencil, master)) => {
                let masters = if stencil == DOCUMENT_STENCIL {
                    serde_json::from_str::<serde_json::Value>(&self.masters_json()?).map_err(|e| e.to_string())?
                } else {
                    let package = self.stencils.get(stencil).and_then(|s| s.as_ref()).ok_or("no such stencil")?;
                    layoutcraft_vsdx::stencil::master_list(package).map_err(|e| e.to_string())?
                };
                let found = masters.as_array().and_then(|list| list.iter().find(|m| m["id"].as_str().map_or_else(|| m["id"].to_string(), str::to_string) == master));
                let found = found.ok_or_else(|| format!("the stencil has no master {master}"))?;
                (found["w"].as_f64().unwrap_or(0.0), found["h"].as_f64().unwrap_or(0.0))
            }
            None => (right - left, top - bottom),
        };
        let ((centre_x, centre_y), offset) = self.neighbour_place(page, from, direction, width, height)?;
        let depth = self.undo_depth();
        let made = match pick {
            Some((stencil, master)) => self.stencil_drop(page, stencil, master, centre_x, centre_y),
            None => {
                // The user's clipboard stays what it was.
                let kept = (std::mem::take(&mut self.clipboard), std::mem::take(&mut self.clipboard_connects));
                let pasted = self.copy(page, &[from.to_string()]).and_then(|_| self.paste(page, offset.0, offset.1));
                (self.clipboard, self.clipboard_connects) = kept;
                pasted.and_then(|ids| ids.into_iter().next().ok_or_else(|| "nothing was copied".to_string()))
            }
        };
        let result = made.and_then(|id| self.add_connector(page, from, None, &id, None).map(|_| id));
        self.one_step_or_nothing(depth, result)
    }

    /// Make the edits since undo depth `depth` one step when they all worked, else take them back.
    fn one_step_or_nothing<T>(&mut self, depth: usize, result: Result<T, String>) -> Result<T, String> {
        match result {
            Ok(value) => {
                self.collapse_history(depth);
                Ok(value)
            }
            Err(error) => {
                while self.undo_depth() > depth && self.undo()? {}
                self.redo.clear();
                Err(error)
            }
        }
    }

    /// The vertices of a freeform shape, page inches y up, as `{points: [[x, y], ...], bows: [...], closed, paths}`; an error
    /// when the shape has no editable points (not a freeform, or arcs it cannot move point by point). A shape with several
    /// outlines (Geometry sections) lists the points of all of them one after the other; `paths` is `[{start, count, closed}]`,
    /// one for each outline, and `closed` is true only for one closed outline. `bows[i]` is the bow of the segment from point i
    /// to point i + 1 (0 = straight; see `arc_bow_through`), and null where no segment can be changed there: between two
    /// outlines, and on an oval or a curve. The point and segment numbers are those the vertex edits (page ops 27-29, 34) take.
    pub fn freeform_points_json(&self, page: usize, id: &str) -> Result<String, String> {
        let package = self.package.as_ref().ok_or("no document")?;
        let (points, paths) = layoutcraft_vsdx::groupedit::vertices::freeform_paths(package, page, id).map_err(|e| e.to_string())?;
        let closed = paths.as_array().is_some_and(|list| list.len() == 1 && list[0]["closed"].as_bool() == Some(true));
        let list = paths.as_array().cloned().unwrap_or_default();
        let mut bows = Vec::new();
        for (at, path) in list.iter().enumerate() {
            let count = path["count"].as_u64().unwrap_or(0) as usize;
            for segment in 0..count.saturating_sub(1) {
                bows.push(path["bows"].get(segment).cloned().unwrap_or(serde_json::Value::Null));
            }
            if at + 1 < list.len() {
                bows.push(serde_json::Value::Null);
            }
        }
        Ok(serde_json::json!({ "points": points, "bows": bows, "closed": closed, "paths": paths }).to_string())
    }

    /// The page-level connectors of `page` as JSON (route, ends, what each end is glued to).
    pub fn connectors_json(&self, page: usize) -> Result<String, String> {
        let package = self.package_ref()?;
        let part = package.pages().map_err(|e| e.to_string())?.get(page).ok_or("no such page")?.part.clone();
        let connects = package.connects(&part).map_err(|e| e.to_string())?;
        let editor = GroupEditor::open(package, page).map_err(|e| e.to_string())?;
        Ok(editor.connectors(&connects).to_string())
    }

    /// The drawing's glue settings (see `layoutcraft_vsdx::gluesettings`): what an end dropped with the pointer glues to.
    pub fn glue_settings(&self) -> GlueSettings {
        GlueSettings(self.package.as_ref().map_or(layoutcraft_vsdx::gluesettings::DEFAULT_GLUE, layoutcraft_vsdx::gluesettings::glue_settings))
    }

    /// Store the glue settings `bits` in the drawing (the Snap and Glue window). ONE undo step.
    pub fn set_glue_settings(&mut self, bits: u32) -> Result<(), String> {
        let package = self.package_ref()?;
        let bytes = layoutcraft_vsdx::gluesettings::set_glue_settings(package, bits).map_err(|e| e.to_string())?;
        self.commit(bytes)
    }

    /// Move one end of `connector` (`begin` = the begin end): glued to `target` (connection point `site`, or the whole shape) or, with `None`, loose at `free`. ONE undo step.
    pub fn move_connector_end(&mut self, page: usize, connector: &str, begin: bool, target: Option<(&str, Option<usize>)>, free: (f64, f64)) -> Result<(), String> {
        let package = self.package_ref()?;
        let target = match target {
            Some((shape, site)) => layoutcraft_vsdx::groupedit::EndTarget::Glue(shape.to_string(), site),
            None => {
                if !free.0.is_finite() || !free.1.is_finite() {
                    return Err("the position is not a number".to_string());
                }
                layoutcraft_vsdx::groupedit::EndTarget::Free(free.0, free.1)
            }
        };
        let old_route = GroupEditor::open(package, page).ok().and_then(|editor| editor.connector_route(connector));
        let bytes = layoutcraft_vsdx::groupedit::move_connector_end(package, page, connector, begin, target).map_err(|e| e.to_string())?;
        let bytes = self.with_hops_after_edit(page, bytes, connector, old_route)?;
        self.commit(bytes)
    }
}

// --- stencils and masters ---------------------------------------------------------------------------------------
use std::io::Cursor;

/// SVG text of master `master` of `source` (a stencil, or the drawing itself) drawn on its own: a scratch drawing
/// with one instance of it; a very thin or very flat picture (a line) is padded so that it stays visible.
pub fn thumb_svg(source: &Package, master: &str) -> Result<String, String> {
    let (bytes, _) = layoutcraft_vsdx::stencil::scratch_drawing_with_master(source, master).map_err(|e| e.to_string())?;
    let package = Package::from_reader(Cursor::new(bytes)).map_err(|e| e.to_string())?;
    let document = import_document(&package).map_err(|e| e.to_string())?;
    let mut media = BTreeMap::new();
    for (id, record) in &document.media {
        if let Some(bytes) = media_bytes(&package, record) {
            media.insert(id.clone(), bytes);
        }
    }
    let svg = scene_from_document_with_options(&document, 0, &media, SceneOptions { print: false, fit_text: true })
        .map(|scene| to_svg(&scene))
        .map_err(|e| e.to_string())?;
    Ok(pad_thumb(&svg))
}

/// Grow the `viewBox` (and `width` / `height`) of a thumbnail SVG to at least 24 x 24 around its centre.
pub fn pad_thumb(svg: &str) -> String {
    const MIN: f64 = 24.0;
    let Some(at) = svg.find("viewBox=\"") else { return svg.to_string() };
    let from = at + "viewBox=\"".len();
    let Some(len) = svg[from..].find('"') else { return svg.to_string() };
    let numbers: Vec<f64> = svg[from..from + len].split_whitespace().filter_map(|n| n.parse().ok()).collect();
    if numbers.len() != 4 || (numbers[2] >= MIN && numbers[3] >= MIN) {
        return svg.to_string();
    }
    let (x, y, w, h) = (numbers[0], numbers[1], numbers[2].max(MIN), numbers[3].max(MIN));
    let (x, y) = (x - (w - numbers[2]) / 2.0, y - (h - numbers[3]) / 2.0);
    let mut out = svg.to_string();
    out.replace_range(from..from + len, &format!("{x} {y} {w} {h}"));
    // the pixel size follows the view box (one pixel per unit, as the original did)
    let width = out.find(" width=\"").map(|n| n + " width=\"".len());
    if let Some(start) = width {
        if let Some(end) = out[start..].find('"') {
            out.replace_range(start..start + end, &format!("{}", w.round()));
        }
    }
    let height = out.find(" height=\"").map(|n| n + " height=\"".len());
    if let Some(start) = height {
        if let Some(end) = out[start..].find('"') {
            out.replace_range(start..start + end, &format!("{}", h.round()));
        }
    }
    out
}

impl Engine {
    /// The masters that shapes on `page` are made from, as JSON `[{id, name, count}]` (count = shapes on the page itself made
    /// from it), in the order the page first uses them. For Select > By master.
    pub fn page_masters_json(&self, page: usize) -> Result<String, String> {
        let package = self.package_ref()?;
        let catalog = layoutcraft_vsdx::MasterCatalog::load(package).map_err(|e| e.to_string())?;
        let editor = GroupEditor::open(package, page).map_err(|e| e.to_string())?;
        let mut list: Vec<(String, usize)> = Vec::new();
        for (_, master, _) in editor.page_shapes_by_master_and_layer() {
            let Some(master) = master else { continue };
            match list.iter_mut().find(|(known, _)| *known == master) {
                Some((_, count)) => *count += 1,
                None => list.push((master, 1)),
            }
        }
        let name = |id: &str| catalog.masters.values().find(|master| master.id == id).map_or_else(|| format!("Master {id}"), |master| master.display_name.clone());
        Ok(serde_json::Value::Array(list.into_iter().map(|(id, count)| serde_json::json!({ "id": id, "name": name(&id), "count": count })).collect()).to_string())
    }

    /// The shapes on `page` itself (a group counts as one, through any shape inside it) that are made from master
    /// `master` and on layer `layer` (each when given; a group is on a layer when it or a shape inside it is), in file order. For
    /// Select > By master and By layer.
    pub fn shapes_by(&self, page: usize, master: Option<&str>, layer: Option<u32>) -> Result<Vec<String>, String> {
        let package = self.package_ref()?;
        let editor = GroupEditor::open(package, page).map_err(|e| e.to_string())?;
        Ok(editor
            .page_shapes_by_master_and_layer()
            .into_iter()
            .filter(|(_, of, layers)| master.is_none_or(|master| of.as_deref() == Some(master)) && layer.is_none_or(|layer| layers.contains(&layer)))
            .map(|(id, ..)| id)
            .collect())
    }

    /// The masters of the open document as JSON `[{id, name (the name Visio shows), w, h}]` (size in inches of the master's top shape; 0 when unknown), in document order of their ids.
    pub fn masters_json(&self) -> Result<String, String> {
        let package = self.package_ref()?;
        let catalog = layoutcraft_vsdx::MasterCatalog::load(package).map_err(|e| e.to_string())?;
        let mut list: Vec<(u64, serde_json::Value)> = catalog
            .masters
            .values()
            .map(|master| {
                let top = master.top.as_ref().and_then(|top| master.shapes.get(top));
                let size = |cell: &str| {
                    top.and_then(|shape| shape.cells.get(cell))
                        .and_then(|cell| cell.value.as_deref())
                        .and_then(|value| value.parse::<f64>().ok())
                        .unwrap_or(0.0)
                };
                (
                    master.id.parse::<u64>().unwrap_or(u64::MAX),
                    serde_json::json!({ "id": master.id, "name": master.display_name, "w": size("Width"), "h": size("Height") }),
                )
            })
            .collect();
        list.sort_by_key(|(id, _)| *id);
        Ok(serde_json::Value::Array(list.into_iter().map(|(_, v)| v).collect()).to_string())
    }

    /// Check the bytes of a package without opening it: JSON `{opens, errors, warnings, diagnostics: [{rule, severity, part, message}]}`
    /// (`layoutcraft_vsdx::validate`). Read-only; nothing is opened or changed. A file in an old format (`.vsd`, `.vdx`, ...) is not a
    /// package: the answer says it is converted when opened and is not checked here.
    pub fn validate_package(bytes: &[u8]) -> String {
        use layoutcraft_vsdx::validate::{validate_bytes, Diagnostic, Report, Severity};
        if let Some(kind) = layoutcraft_vsdx::legacy::detect(bytes) {
            let message = format!("This is {}. It is converted when opened and is not checked here.", kind.describe());
            let diagnostic = Diagnostic { rule: "legacy-format", severity: Severity::Info, part: None, message };
            return Report { diagnostics: vec![diagnostic], opens: true }.to_json().to_string();
        }
        validate_bytes(bytes).to_json().to_string()
    }

    /// Open and Repair: repair the package in `bytes` (`layoutcraft_vsdx::repair`; `extension` is the file's ending without the dot, if known) and
    /// open the repaired copy as the drawing. The answer is JSON `{fixed, dropped, remaining}`: what was put right, what could not be kept, and the
    /// package check of the result. The file the bytes came from is not changed; the open drawing is a copy that the host must not save over it.
    /// A drawing in an old format is refused (it is converted when opened normally). When the repaired package still cannot be opened the
    /// drawing that was open stays.
    pub fn open_repaired(&mut self, bytes: Vec<u8>, extension: Option<&str>) -> Result<String, String> {
        if layoutcraft_vsdx::legacy::detect(&bytes).is_some() {
            return Err("This file is in an old Visio format: open it normally, it is converted. There is nothing to repair in it.".to_string());
        }
        let repaired = layoutcraft_vsdx::repair::repair(&bytes, extension).map_err(|e| format!("The file cannot be repaired: {e}"))?;
        let report = repaired.to_json().to_string();
        self.open(repaired.bytes).map_err(|e| format!("The file was repaired as far as it could be, and still cannot be opened: {e}"))?;
        Ok(report)
    }
    /// Open an external stencil (`.vssx` / `.vstx` bytes, or `.vss` / `.vsx` and the other old formats) next to the drawing.
    /// Returns JSON `{index, masters: [..]}`, with `converted` (a message for the user) for an old format.
    pub fn stencil_open(&mut self, bytes: Vec<u8>) -> Result<String, String> {
        if bytes.is_empty() {
            // Visio opens a 0-byte stencil as an empty one (Documents.OpenEx on a 0-byte .vssx and .vss: type stencil, no masters,
            // no error; measured 2026-12-07, docs/53). Its own "Favorites" file is one when nothing was favoured.
            let blank = layoutcraft_vsdx::stencil_write::new_stencil().map_err(|e| e.to_string())?;
            let package = Package::from_bytes(&blank).map_err(|e| e.to_string())?;
            self.stencils.push(Some(package));
            return Ok(serde_json::json!({ "index": self.stencils.len() - 1, "masters": [], "empty": true }).to_string());
        }
        let (bytes, conversion) = as_package_bytes(bytes)?;
        let package = Package::from_bytes(&bytes).map_err(|e| not_a_drawing::unreadable_stencil(&bytes, &e.to_string()))?;
        if let Some(reason) = not_a_drawing::other_package_stencil(&package) {
            return Err(reason);
        }
        let masters = layoutcraft_vsdx::stencil::master_list(&package).map_err(|e| e.to_string())?;
        if masters.as_array().is_none_or(|list| list.is_empty()) {
            return Err("this file has no masters (is it a stencil?)".to_string());
        }
        self.stencils.push(Some(package));
        let index = self.stencils.len() - 1;
        let mut answer = serde_json::json!({ "index": index, "masters": masters });
        if let Some(conversion) = conversion {
            answer["converted"] = conversion.message().into();
        }
        Ok(answer.to_string())
    }

    /// A new stencil without shapes, open next to the drawing. JSON like `stencil_open`.
    pub fn stencil_new(&mut self) -> Result<String, String> {
        let bytes = layoutcraft_vsdx::stencil_write::new_stencil().map_err(|e| e.to_string())?;
        self.stencils.push(Some(Package::from_bytes(&bytes).map_err(|e| e.to_string())?));
        Ok(serde_json::json!({ "index": self.stencils.len() - 1, "masters": [], "empty": true }).to_string())
    }

    /// Stencil `index`, when shapes can be added to it: one that was read from (or made as) a stencil package, not the built-in one.
    fn writable_stencil(&self, index: usize) -> Result<&Package, String> {
        if index == DOCUMENT_STENCIL || self.builtin_stencil == Some(index) || self.bundled_stencils.values().any(|shipped| *shipped == index) {
            return Err("shapes cannot be added to this stencil; make a new stencil".to_string());
        }
        let package = self.stencils.get(index).and_then(|s| s.as_ref()).ok_or("no such stencil")?;
        let stencil_type = package.text("[Content_Types].xml").is_ok_and(|types| types.contains("ms-visio.stencil.main") || types.contains("ms-visio.stencil.macroEnabled"));
        if !stencil_type {
            return Err("this file is a drawing or a template, not a stencil; make a new stencil".to_string());
        }
        Ok(package)
    }

    /// Add the shapes `ids` of `page` to stencil `index` as one master called `name` (the drawing is not changed). JSON
    /// `{id, name, masters: [..]}`; the name gets a number when the stencil has it already.
    pub fn stencil_add_master(&mut self, index: usize, page: usize, ids: &[String], name: &str) -> Result<String, String> {
        let ids = self.with_contents(page, ids);
        let stencil = self.writable_stencil(index)?;
        let (bytes, id, name) = layoutcraft_vsdx::stencil_write::add_master_from_shapes(stencil, self.package_ref()?, page, &ids, name).map_err(|e| e.to_string())?;
        let masters = self.stencil_replace(index, bytes)?;
        Ok(serde_json::json!({ "id": id, "name": name, "masters": masters }).to_string())
    }

    /// Stencil `index` becomes `bytes`; the state before can be brought back with `stencil_undo`. Returns its masters.
    fn stencil_replace(&mut self, index: usize, bytes: Vec<u8>) -> Result<serde_json::Value, String> {
        const DEPTH: usize = 30;
        let package = Package::from_bytes(&bytes).map_err(|e| e.to_string())?;
        let masters = layoutcraft_vsdx::stencil::master_list(&package).map_err(|e| e.to_string())?;
        if let Some(old) = self.stencils.get_mut(index).ok_or("no such stencil")?.replace(package) {
            let (undo, redo) = self.stencil_history.entry(index).or_default();
            undo.push(old);
            if undo.len() > DEPTH {
                undo.remove(0);
            }
            redo.clear();
        }
        Ok(masters)
    }

    /// Give master `id` of stencil `index` another name. JSON `{name, masters}`; the name gets a number when it is taken.
    pub fn stencil_rename_master(&mut self, index: usize, id: &str, name: &str) -> Result<String, String> {
        let (bytes, name) = layoutcraft_vsdx::stencil_manage::rename_master(self.writable_stencil(index)?, id, name).map_err(|e| e.to_string())?;
        let masters = self.stencil_replace(index, bytes)?;
        Ok(serde_json::json!({ "name": name, "masters": masters }).to_string())
    }

    /// Take master `id` out of stencil `index`. JSON `{masters}`.
    pub fn stencil_delete_master(&mut self, index: usize, id: &str) -> Result<String, String> {
        let bytes = layoutcraft_vsdx::stencil_manage::delete_master(self.writable_stencil(index)?, id).map_err(|e| e.to_string())?;
        let masters = self.stencil_replace(index, bytes)?;
        Ok(serde_json::json!({ "masters": masters }).to_string())
    }

    /// A copy of master `id` behind it. JSON `{id, name, masters}`.
    pub fn stencil_duplicate_master(&mut self, index: usize, id: &str) -> Result<String, String> {
        let (bytes, copy, name) = layoutcraft_vsdx::stencil_manage::duplicate_master(self.writable_stencil(index)?, id).map_err(|e| e.to_string())?;
        let masters = self.stencil_replace(index, bytes)?;
        Ok(serde_json::json!({ "id": copy, "name": name, "masters": masters }).to_string())
    }

    /// Move master `id` to place `to` (0 = first). JSON `{masters}`.
    pub fn stencil_move_master(&mut self, index: usize, id: &str, to: usize) -> Result<String, String> {
        let bytes = layoutcraft_vsdx::stencil_manage::move_master(self.writable_stencil(index)?, id, to).map_err(|e| e.to_string())?;
        let masters = self.stencil_replace(index, bytes)?;
        Ok(serde_json::json!({ "masters": masters }).to_string())
    }

    /// The stencil changes by name, for the hosts that pass them as text: "rename" (`arg`: the new name), "delete", "duplicate",
    /// "move" (`arg`: the new place, 0 = first), "undo" and "redo".
    pub fn stencil_change(&mut self, index: usize, what: &str, id: &str, arg: &str) -> Result<String, String> {
        match what {
            "rename" => self.stencil_rename_master(index, id, arg),
            "delete" => self.stencil_delete_master(index, id),
            "duplicate" => self.stencil_duplicate_master(index, id),
            "move" => {
                let to = arg.trim().parse().map_err(|_| "the place to move to is a number, 0 for the first".to_string())?;
                self.stencil_move_master(index, id, to)
            }
            "undo" => self.stencil_undo(index, false),
            "redo" => self.stencil_undo(index, true),
            _ => Err(format!("unknown stencil change {what}")),
        }
    }

    /// Master `id` of stencil `index` as a drawing of one page, to be edited in a view of its own (`stencil_save_master` puts it
    /// back).
    pub fn stencil_master_drawing(&self, index: usize, id: &str) -> Result<Vec<u8>, String> {
        layoutcraft_vsdx::stencil_edit::master_drawing(self.writable_stencil(index)?, id).map_err(|e| e.to_string())
    }

    /// Edit master `id` of stencil `index`: the drawing is put aside whole (with its undo steps) and the master is the open
    /// drawing, until `end_master_edit`. The stencils and the clipboard stay.
    pub fn begin_master_edit(&mut self, index: usize, id: &str) -> Result<(), String> {
        if self.master_view.is_some() {
            return Err("a stencil shape is being edited already".to_string());
        }
        let mut view = Engine::default();
        view.open(self.stencil_master_drawing(index, id)?)?;
        let mut kept = std::mem::replace(self, view);
        self.carry_over(&mut kept);
        self.master_view = Some(Box::new((kept, index, id.to_string())));
        Ok(())
    }

    /// Opening another drawing would be saved into the master, so it waits.
    pub(crate) fn not_while_editing_a_master(&self) -> Result<(), String> {
        match self.master_view {
            Some(_) => Err("finish editing the stencil shape first (save it to the stencil, or go back)".to_string()),
            None => Ok(()),
        }
    }

    /// The stencil of the master that is being edited.
    pub fn master_edit(&self) -> Option<usize> {
        self.master_view.as_ref().map(|view| view.1)
    }

    /// Finish editing a master and show the drawing again; `save` puts the master back first, and when that fails the edit goes
    /// on. JSON `{index, saved, masters}` (`masters` when saved).
    pub fn end_master_edit(&mut self, save: bool) -> Result<String, String> {
        let (index, id) = self.master_view.as_ref().map(|view| (view.1, view.2.clone())).ok_or("no stencil shape is being edited")?;
        let mut done = serde_json::json!({ "index": index, "saved": save });
        if save {
            let bytes = self.export().ok_or("the stencil shape has no content")?.to_vec();
            let saved: serde_json::Value = serde_json::from_str(&self.stencil_save_master(index, &id, &bytes)?).map_err(|e| e.to_string())?;
            done["masters"] = saved["masters"].clone();
        }
        let (mut kept, _, _) = *self.master_view.take().ok_or("no stencil shape is being edited")?;
        kept.carry_over(self);
        *self = kept;
        Ok(done.to_string())
    }

    /// Take over from `other` what belongs to the host and not to one drawing.
    fn carry_over(&mut self, other: &mut Engine) {
        std::mem::swap(&mut self.clipboard, &mut other.clipboard);
        std::mem::swap(&mut self.clipboard_connects, &mut other.clipboard_connects);
        std::mem::swap(&mut self.stencils, &mut other.stencils);
        std::mem::swap(&mut self.builtin_stencil, &mut other.builtin_stencil);
        std::mem::swap(&mut self.bundled_stencils, &mut other.bundled_stencils);
        std::mem::swap(&mut self.leave_edited_routes, &mut other.leave_edited_routes);
        std::mem::swap(&mut self.avoid_shapes, &mut other.avoid_shapes);
        std::mem::swap(&mut self.stencil_history, &mut other.stencil_history);
    }

    /// Put the edited drawing `bytes` back as master `id` of stencil `index`; an undo step of the stencil. JSON `{masters}`.
    pub fn stencil_save_master(&mut self, index: usize, id: &str, bytes: &[u8]) -> Result<String, String> {
        let drawing = Package::from_bytes(bytes).map_err(|e| e.to_string())?;
        let bytes = layoutcraft_vsdx::stencil_edit::save_master_drawing(self.writable_stencil(index)?, id, &drawing).map_err(|e| e.to_string())?;
        let masters = self.stencil_replace(index, bytes)?;
        Ok(serde_json::json!({ "masters": masters }).to_string())
    }

    /// Whether stencil `index` has something to undo and to redo.
    pub fn stencil_can_undo_redo(&self, index: usize) -> (bool, bool) {
        self.stencil_history.get(&index).map_or((false, false), |(undo, redo)| (!undo.is_empty(), !redo.is_empty()))
    }

    /// Take back the last change of stencil `index` (`redo`: do it again). JSON `{masters}`.
    pub fn stencil_undo(&mut self, index: usize, redo: bool) -> Result<String, String> {
        let history = self.stencil_history.get_mut(&index);
        let (from, to) = match history {
            Some((undo, again)) if redo => (again, undo),
            Some((undo, again)) => (undo, again),
            None => return Err("there is nothing to undo in this stencil".to_string()),
        };
        let package = from.pop().ok_or(if redo { "there is nothing to redo in this stencil" } else { "there is nothing to undo in this stencil" })?;
        let masters = layoutcraft_vsdx::stencil::master_list(&package).map_err(|e| e.to_string())?;
        if let Some(old) = self.stencils.get_mut(index).ok_or("no such stencil")?.replace(package) {
            to.push(old);
        }
        Ok(serde_json::json!({ "masters": masters }).to_string())
    }

    /// Add an SVG file to stencil `index` as a master called `name`: native shapes, or the picture when the file cannot become
    /// shapes. JSON `{id, name, masters, notes}`; `notes` says what was left out.
    pub fn stencil_add_svg(&mut self, index: usize, data: &[u8], name: &str) -> Result<String, String> {
        if !layoutcraft_render::svgfile::is_svg(data) {
            return Err("the file is not an SVG picture".to_string());
        }
        self.writable_stencil(index)?;
        // a group `connection-points` in the SVG names the master's connection points (`svg_points`); it is not drawn
        let (point_list, source) = match std::str::from_utf8(data) {
            Ok(text) => {
                let (points, rest) = svg_points::split_connection_points(text);
                let source = if points.is_empty() { data.to_vec() } else { rest.into_bytes() };
                (points, source)
            }
            Err(_) => (Vec::new(), data.to_vec()),
        };
        let picture = layoutcraft_render::svgfile::load(&source)?;
        // the master is first drawn on a page of its own: the file's size at 96 pixels to the inch, from 0.1 to 8 in
        let (w, h) = (f64::from(picture.width) / 96.0, f64::from(picture.height) / 96.0);
        let scale = (8.0 / w.max(h)).min(1.0);
        let (w, h) = ((w * scale).max(0.1), (h * scale).max(0.1));
        let options = layoutcraft_vsdx::BlankOptions { width_in: 11.0, height_in: 11.0, metric: false, name: "Page-1".to_string() };
        let blank = Package::from_bytes(&layoutcraft_vsdx::write_blank_document(&options).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        let mut notes = picture.notes.clone();
        let mut fractions: Vec<(f64, f64)> = Vec::new();
        let drawn = match layoutcraft_render::svgart::art(&picture.svg) {
            Ok(art) => {
                notes.extend(art.notes.clone());
                if let Some(bounds) = layoutcraft_vsdx::artwrite::art_bounds(&art) {
                    for point in &point_list {
                        match svg_points::fraction_of(*point, bounds) {
                            Some(fraction) => fractions.push(fraction),
                            None => notes.push(format!("A connection point at {}, {} lies outside the shape and was left out.", point.0, point.1)),
                        }
                    }
                }
                layoutcraft_vsdx::artwrite::insert_art(&blank, 0, &art, 1.0, 1.0, 1.0 + w, 1.0 + h)
            }
            Err(why) => {
                notes.push(format!("Added as a picture: {why}."));
                layoutcraft_vsdx::draw::insert_svg_picture(&blank, 0, &picture.png, &picture.svg, 1.0, 1.0, 1.0 + w, 1.0 + h)
            }
        };
        let (mut bytes, shape) = drawn.map_err(|e| e.to_string())?;
        if !fractions.is_empty() {
            // the stated points replace the four in the middles of the sides
            let existing = GroupEditor::open(&Package::from_bytes(&bytes).map_err(|e| e.to_string())?, 0).map_err(|e| e.to_string())?.connection_points(&shape).len();
            for n in (1..=existing).rev() {
                bytes = layoutcraft_vsdx::connpoints::delete_connection_point(&Package::from_bytes(&bytes).map_err(|e| e.to_string())?, 0, &shape, n).map_err(|e| e.to_string())?;
            }
            for (fx, fy) in &fractions {
                bytes = layoutcraft_vsdx::connpoints::add_connection_point(&Package::from_bytes(&bytes).map_err(|e| e.to_string())?, 0, &shape, *fx, *fy).map_err(|e| e.to_string())?.0;
            }
        }
        let drawing = Package::from_bytes(&bytes).map_err(|e| e.to_string())?;
        let stencil = self.writable_stencil(index)?;
        let (bytes, id, name) = layoutcraft_vsdx::stencil_write::add_master_from_shapes(stencil, &drawing, 0, &[shape], name).map_err(|e| e.to_string())?;
        let masters = self.stencil_replace(index, bytes)?;
        Ok(serde_json::json!({ "id": id, "name": name, "masters": masters, "notes": notes }).to_string())
    }

    /// Whether shapes can be added to stencil `index` and it can be saved.
    pub fn stencil_writable(&self, index: usize) -> bool {
        self.writable_stencil(index).is_ok()
    }

    /// The package bytes of stencil `index`, to be saved as a `.vssx` file (`.vssm` when it holds macros, see `stencil_extension`).
    pub fn stencil_export(&self, index: usize) -> Result<Vec<u8>, String> {
        let package = self.writable_stencil(index)?;
        // parts nothing changed are copied as they are
        layoutcraft_vsdx::writer::write_package_edit(package, Default::default(), &[]).map_err(|e| e.to_string())
    }

    /// The file name ending stencil `index` is saved with.
    pub fn stencil_extension(&self, index: usize) -> &'static str {
        let macros = self.stencils.get(index).and_then(|s| s.as_ref()).is_some_and(|p| p.contains("visio/vbaProject.bin"));
        if macros { "vssm" } else { "vssx" }
    }

    /// Open the built-in "Basic shapes" stencil the first time and answer with it every time (JSON like `stencil_open`).
    pub fn stencil_builtin(&mut self) -> Result<String, String> {
        if let Some(index) = self.builtin_stencil {
            if let Some(Some(package)) = self.stencils.get(index) {
                let masters = layoutcraft_vsdx::stencil::master_list(package).map_err(|e| e.to_string())?;
                return Ok(serde_json::json!({ "index": index, "masters": masters }).to_string());
            }
        }
        let bytes = layoutcraft_vsdx::builtin::builtin_stencil().map_err(|e| e.to_string())?;
        let package = Package::from_reader(Cursor::new(bytes)).map_err(|e| e.to_string())?;
        let masters = layoutcraft_vsdx::stencil::master_list(&package).map_err(|e| e.to_string())?;
        self.stencils.push(Some(package));
        let index = self.stencils.len() - 1;
        self.builtin_stencil = Some(index);
        Ok(serde_json::json!({ "index": index, "masters": masters }).to_string())
    }

    /// The names of the stencils that ship with the product, in the order the Shapes panel lists them.
    pub fn bundled_stencil_names(&self) -> Vec<String> {
        layoutcraft_vsdx::builtin::bundled_names().iter().map(|name| name.to_string()).collect()
    }

    /// Open the shipped stencil `name` the first time and answer with it every time (JSON like `stencil_open`). Its shapes cannot be changed in
    /// place: "make a new stencil" and add copies of them.
    pub fn stencil_bundled(&mut self, name: &str) -> Result<String, String> {
        if name == "Basic shapes" {
            return self.stencil_builtin();
        }
        if let Some(index) = self.bundled_stencils.get(name).copied() {
            if let Some(Some(package)) = self.stencils.get(index) {
                let masters = layoutcraft_vsdx::stencil::master_list(package).map_err(|e| e.to_string())?;
                return Ok(serde_json::json!({ "index": index, "masters": masters }).to_string());
            }
        }
        let bytes = layoutcraft_vsdx::builtin::bundled_stencil(name).ok_or_else(|| format!("no shipped stencil called {name}"))?;
        let package = Package::from_reader(Cursor::new(bytes.to_vec())).map_err(|e| e.to_string())?;
        let masters = layoutcraft_vsdx::stencil::master_list(&package).map_err(|e| e.to_string())?;
        self.stencils.push(Some(package));
        let index = self.stencils.len() - 1;
        self.bundled_stencils.insert(name.to_string(), index);
        Ok(serde_json::json!({ "index": index, "masters": masters }).to_string())
    }

    /// Forget stencil `index` (the others keep their numbers). `false` when there is no such slot.
    pub fn stencil_close(&mut self, index: usize) -> bool {
        match self.stencils.get_mut(index) {
            Some(slot) => {
                *slot = None;
                self.stencil_history.remove(&index);
                true
            }
            None => false,
        }
    }

    /// SVG of master `master` of stencil `index` on its own (`DOCUMENT_STENCIL`: a master of the open drawing).
    pub fn stencil_thumb(&self, index: usize, master: &str) -> Result<String, String> {
        if index == DOCUMENT_STENCIL {
            return self.master_thumb(master);
        }
        let stencil = self.stencils.get(index).and_then(|s| s.as_ref()).ok_or("no such stencil")?;
        thumb_svg(stencil, master)
    }

    /// SVG of master `master` of the open drawing on its own.
    pub fn master_thumb(&self, master: &str) -> Result<String, String> {
        thumb_svg(self.package_ref()?, master)
    }

    /// Drop an instance of master `master` of stencil `index` on `page`, pin at (`x`, `y`); the master is copied into the drawing first (once). ONE undo step; returns the new shape's id.
    pub fn stencil_drop(&mut self, page: usize, index: usize, master: &str, x: f64, y: f64) -> Result<String, String> {
        // the drawing's own master (`DOCUMENT_STENCIL`): nothing to copy into the drawing
        if index == DOCUMENT_STENCIL {
            return self.add_master(page, master, x, y);
        }
        let package = self.package_ref()?;
        let stencil = self.stencils.get(index).and_then(|s| s.as_ref()).ok_or("no such stencil")?;
        let (with_master, new_master) = layoutcraft_vsdx::stencil::import_master(package, stencil, master).map_err(|e| e.to_string())?;
        let with_master = Package::from_reader(Cursor::new(with_master)).map_err(|e| e.to_string())?;
        let (bytes, shape) = layoutcraft_vsdx::writer::add_master_instance(&with_master, page, &new_master, x, y).map_err(|e| e.to_string())?;
        self.commit(bytes)?;
        Ok(shape)
    }

    /// `bytes` (the drawing after the route of connector `id` changed) with the hops of the connectors around it brought up to date: see
    /// `GroupEditor::rehop_after_edit`. `old_route` is the connector's route before the change (page inches).
    fn with_hops_after_edit(&self, page: usize, bytes: Vec<u8>, id: &str, old_route: Option<Vec<(f64, f64)>>) -> Result<Vec<u8>, String> {
        let moved = Package::from_bytes(&bytes).map_err(|e| e.to_string())?;
        let jump = moved.pages().map_err(|e| e.to_string())?.get(page).ok_or("no such page")?.line_jump.clone().unwrap_or_default();
        let editor = GroupEditor::open(&moved, page).map_err(|e| e.to_string())?;
        let patches = editor.rehop_after_edit(&jump, id, old_route.as_deref());
        if patches.is_empty() {
            return Ok(bytes);
        }
        patch_page_cells(&moved, page, &patches).map_err(|e| e.to_string())
    }

    /// The line jump settings of `page` (the defaults when the page sheet has none).
    pub fn line_jump(&self, page: usize) -> Result<layoutcraft_model::LineJump, String> {
        let package = self.package.as_ref().ok_or("no document")?;
        Ok(package.pages().map_err(|e| e.to_string())?.get(page).ok_or_else(|| format!("no page {page}"))?.line_jump.clone().unwrap_or_default())
    }

    /// Set the line jumps of `page` (which lines hop and how the hop looks; `layoutcraft_vsdx::pageops::set_line_jump`) and give the
    /// connectors their hops again (their paths stay), ONE undo step.
    pub fn set_line_jump(&mut self, page: usize, jump: &layoutcraft_model::LineJump) -> Result<(), String> {
        let package = self.package.as_ref().ok_or("no document")?;
        let bytes = layoutcraft_vsdx::pageops::set_line_jump(package, page, jump).map_err(|e| e.to_string())?;
        let moved = Package::from_bytes(&bytes).map_err(|e| e.to_string())?;
        let editor = GroupEditor::open(&moved, page).map_err(|e| e.to_string())?;
        let patches = editor.rehop_connectors(jump);
        let bytes = if patches.is_empty() { bytes } else { patch_page_cells(&moved, page, &patches).map_err(|e| e.to_string())? };
        self.commit(bytes)
    }

    /// Change Shape: replace a shape by an instance of a master; `text` is `shape id|master id`; `index` < 0 means the master is one of the drawing, else it is imported from stencil `index`. Glued connectors are routed again. ONE undo step; returns the new id.
    pub fn replace_shape(&mut self, page: usize, index: i32, text: &str) -> Result<String, String> {
        let package = self.package_ref()?;
        let (shape, master) = text.split_once('|').ok_or("expected shape id|master id")?;
        let (work, master) = if index >= 0 {
            let stencil = self.stencils.get(index as usize).and_then(|s| s.as_ref()).ok_or("no such stencil")?;
            let (with_master, new_master) = layoutcraft_vsdx::stencil::import_master(package, stencil, master.trim()).map_err(|e| e.to_string())?;
            (Package::from_reader(Cursor::new(with_master)).map_err(|e| e.to_string())?, new_master)
        } else {
            (Package::from_bytes(&self.bytes).map_err(|e| e.to_string())?, master.trim().to_string())
        };
        let (bytes, new_id) = layoutcraft_vsdx::replace::replace_shape(&work, page, shape.trim(), &master).map_err(|e| e.to_string())?;
        let moved = Package::from_bytes(&bytes).map_err(|e| e.to_string())?;
        let part = moved.pages().map_err(|e| e.to_string())?[page].part.clone();
        let connects = moved.connects(&part).map_err(|e| e.to_string())?;
        let editor = GroupEditor::open(&moved, page).map_err(|e| e.to_string())?;
        let jump = moved.pages().map_err(|e| e.to_string())?[page].line_jump.clone().unwrap_or_default();
        editor.set_avoid_shapes(self.avoid_shapes);
        let reroutes = editor.reroute_connectors(&connects, &jump);
        let bytes = if reroutes.is_empty() { bytes } else { patch_page_cells(&moved, page, &reroutes).map_err(|e| e.to_string())? };
        self.commit(bytes)?;
        Ok(new_id)
    }

    /// Put the shape `id`, just added to `page` as the last undo step, onto the page's active layers, in that same undo
    /// step (the public layer properties: an active layer takes the shapes added to the page; with several active layers
    /// it goes onto each, a choice not measured in Visio). Nothing happens without an active layer. On failure the
    /// addition is undone too.
    fn onto_active_layers(&mut self, page: usize, id: &str) -> Result<(), String> {
        let active: Vec<u32> = self.layer_switches(page)?.into_iter().filter(|layer| layer.active).map(|layer| layer.index).collect();
        if active.is_empty() {
            return Ok(());
        }
        let depth = self.undo_depth().saturating_sub(1);
        let result = active.iter().try_for_each(|layer| self.edit(page, 16, id, f64::from(*layer), 0.0, 0.0, 0.0, 1).map(|_| ()));
        self.collapse_history(depth);
        if result.is_err() && self.undo_depth() > depth {
            let _ = self.undo();
        }
        result
    }

    /// The `Active`, `Snap` and `Glue` switches of the layers of `page` (`layoutcraft_vsdx::pageops::layer_switches`).
    pub fn layer_switches(&self, page: usize) -> Result<Vec<layoutcraft_vsdx::pageops::LayerSwitches>, String> {
        let package = self.package.as_ref().ok_or("no document")?;
        layoutcraft_vsdx::pageops::layer_switches(package, page).map_err(|e| e.to_string())
    }

    /// The shapes of `page` that connectors do not glue to (`glue` true) or that other shapes do not snap to (`glue` false):
    /// those on a layer with that switch off. A shape on several layers is left out when any of them has it off (a choice:
    /// the public description does not say, and it was not measured in Visio).
    pub fn shapes_kept_from(&self, page: usize, glue: bool) -> Vec<String> {
        let Ok(switches) = self.layer_switches(page) else { return Vec::new() };
        let off: Vec<u32> = switches.iter().filter(|layer| if glue { !layer.glue } else { !layer.snap }).map(|layer| layer.index).collect();
        if off.is_empty() {
            return Vec::new();
        }
        self.document
            .as_ref()
            .and_then(|doc| doc.pages.get(page))
            .map(|p| p.shapes.iter().filter(|shape| shape.layers.iter().any(|layer| off.contains(layer))).filter_map(|shape| shape.visio_id.clone()).collect())
            .unwrap_or_default()
    }

    /// Drop an instance of master `master` of the drawing on `page`, pin at (`x`, `y`). ONE undo step; returns the new id.
    pub fn add_master(&mut self, page: usize, master: &str, x: f64, y: f64) -> Result<String, String> {
        let package = self.package_ref()?;
        let (bytes, new_id) = layoutcraft_vsdx::writer::add_master_instance(package, page, master, x, y).map_err(|e| e.to_string())?;
        self.commit(bytes)?;
        // a shape whose master puts it on layers keeps those; one without goes onto the active layers
        let own_layers = self.document.as_ref().and_then(|doc| doc.pages.get(page)?.shapes.iter().find(|s| s.visio_id.as_deref() == Some(new_id.as_str())).map(|s| !s.layers.is_empty())).unwrap_or(false);
        if !own_layers {
            self.onto_active_layers(page, &new_id)?;
        }
        Ok(new_id)
    }
}

// --- read-only information about the open drawing (JSON text) ----------------------------------------------
fn page_index_of(pages: &[layoutcraft_vsdx::PageRef], part: &str) -> usize {
    pages.iter().position(|p| p.part == part).unwrap_or(0)
}

impl Engine {
    /// The document properties as JSON. Read-only.
    pub fn doc_props_json(&self) -> Result<String, String> {
        let package = self.package.as_ref().ok_or("no document")?;
        let p = layoutcraft_vsdx::docprops::read_doc_props(package);
        Ok(serde_json::json!({
            "title": p.title, "subject": p.subject, "creator": p.creator, "keywords": p.keywords,
            "description": p.description, "category": p.category, "manager": p.manager, "company": p.company,
        }).to_string())
    }

    /// The ShapeSheet of shape `id` as JSON. Read-only.
    pub fn shape_sheet_json(&self, page: usize, id: &str) -> Result<String, String> {
        let package = self.package.as_ref().ok_or("no document")?;
        let editor = layoutcraft_vsdx::groupedit::GroupEditor::open(package, page).map_err(|e| e.to_string())?;
        editor.shape_sheet(id).map(|v| v.to_string()).ok_or_else(|| format!("no shape {id}"))
    }

    /// The PageSheet of `page` as JSON, in the form of `shape_sheet_json` with `kind` "Page". Read-only.
    pub fn page_sheet_json(&self, page: usize) -> Result<String, String> {
        let package = self.package.as_ref().ok_or("no document")?;
        layoutcraft_vsdx::pageops::page_sheet(package, page).map(|v| v.to_string()).map_err(|e| e.to_string())
    }

    /// The DocumentSheet as JSON, in the form of `shape_sheet_json` with `kind` "Document". Read-only.
    pub fn document_sheet_json(&self) -> Result<String, String> {
        let package = self.package.as_ref().ok_or("no document")?;
        layoutcraft_vsdx::pageops::document_sheet(package).map(|v| v.to_string()).map_err(|e| e.to_string())
    }

    /// The theme gallery with the drawing's current theme, variant and per-page themes as JSON. Read-only.
    pub fn themes_json(&self) -> Result<String, String> {
        let current = self.package.as_ref().and_then(|package| {
            let part = package.names().find(|n| { let l = n.to_ascii_lowercase(); l.starts_with("visio/theme/theme") && l.ends_with(".xml") })?.to_string();
            let text = package.text(&part).ok()?;
            let at = text.find("<a:theme ")?;
            let tag = &text[at..at + text[at..].find('>')?];
            let key = tag.find("name=")? + "name=".len();
            let quote = tag[key..].chars().next().filter(|c| *c == '"' || *c == '\'')?;
            let n = key + 1;
            let raw = tag[n..n + tag[n..].find(quote)?].to_string();
            Some(layoutcraft_vsdx::themes::own_name(&raw).map(str::to_string).unwrap_or(raw))
        });
        let variant = self.package.as_ref().map(layoutcraft_vsdx::pageops::theme_variant).unwrap_or(0);
        // per shown page: the gallery index of the page's theme (0 = none; null = not stated, the page follows the drawing's theme) and its variant
        let per_page: Vec<serde_json::Value> = self.package.as_ref().map(layoutcraft_vsdx::pageops::page_themes).unwrap_or_default().into_iter().map(|(theme, variant)| serde_json::json!({ "theme": theme, "variant": variant })).collect();
        Ok(serde_json::json!({ "themes": layoutcraft_vsdx::themes::gallery(), "current": current, "variant": variant, "pages": per_page }).to_string())
    }

    /// The comments of the drawing as JSON. Read-only.
    pub fn comments_json(&self) -> Result<String, String> {
        let package = self.package.as_ref().ok_or("no document")?;
        let list = layoutcraft_vsdx::comments::list_comments(package).map_err(|e| e.to_string())?;
        Ok(
            serde_json::Value::Array(
                list.into_iter()
                    .map(|c| {
                        let mut entry = serde_json::json!({"id": c.id, "author": c.author, "initials": c.initials, "page": c.page_index.map(|i| i as i64).unwrap_or(-1), "shape": c.shape_id, "date": c.date, "editDate": c.edit_date, "text": c.text});
                        // only a reply names its parent: a comment that starts a thread is listed exactly as before
                        if let Some(parent) = &c.parent_id {
                            entry["parent"] = serde_json::json!(parent);
                        }
                        entry
                    })
                    .collect(),
            )
            .to_string(),
        )
    }

    /// The hyperlinks of shape `id` as JSON. Read-only.
    /// The hover tip of a shape (its `Comment` cell), empty when it has none.
    pub fn shape_tip(&self, page: usize, id: &str) -> Result<String, String> {
        let package = self.package.as_ref().ok_or("no document")?;
        Ok(layoutcraft_vsdx::screentip::read_tip(package, page, id).map_err(|e| e.to_string())?.unwrap_or_default())
    }

    pub fn hyperlinks_json(&self, page: usize, id: &str) -> Result<String, String> {
        let package = self.package.as_ref().ok_or("no document")?;
        let links = layoutcraft_vsdx::hyperlinks::read_hyperlinks(package, page, id).map_err(|e| e.to_string())?;
        Ok(
            serde_json::Value::Array(
                links
                    .into_iter()
                    .map(|l| serde_json::json!({"name": l.name, "description": l.description, "address": l.address, "subAddress": l.sub_address, "extraInfo": l.extra_info, "frame": l.frame, "newWindow": l.new_window, "default": l.default, "invisible": l.invisible}))
                    .collect(),
            )
            .to_string(),
        )
    }

    /// The ruler guides of `page` as JSON. Read-only.
    pub fn guides_json(&self, page: usize) -> Result<String, String> {
        let document = self.document.as_ref().ok_or("no document")?;
        let page = document.pages.get(page).ok_or("no such page")?;
        let list: Vec<serde_json::Value> = page
            .guides
            .iter()
            .map(|g| serde_json::json!({"id": g.visio_id, "x": g.x_in, "y": g.y_in, "vertical": (g.angle - std::f64::consts::FRAC_PI_2).abs() < 0.1 || (g.angle + std::f64::consts::FRAC_PI_2).abs() < 0.1}))
            .collect();
        Ok(serde_json::Value::Array(list).to_string())
    }

    /// The background pages and each page's background as JSON. Read-only.
    pub fn background_info_json(&self) -> Result<String, String> {
        let package = self.package.as_ref().ok_or("no document")?;
        let info = layoutcraft_vsdx::pageops::background_info(package).map_err(|e| e.to_string())?;
        Ok(serde_json::json!({
            "backgrounds": info.backgrounds.iter().map(|(id, name)| serde_json::json!({"id": id, "name": name})).collect::<Vec<_>>(),
            "assigned": info.assigned,
        }).to_string())
    }

    /// The names of the shapes of `page` as JSON `{id: name}`. Read-only.
    pub fn shape_names_json(&self, page: usize) -> Result<String, String> {
        let package = self.package.as_ref().ok_or("no document")?;
        let list = layoutcraft_vsdx::shapename::names(package, page).map_err(|e| e.to_string())?;
        let map: serde_json::Map<String, serde_json::Value> = list.into_iter().map(|(id, name)| (id, serde_json::Value::String(name))).collect();
        Ok(serde_json::Value::Object(map).to_string())
    }

    /// The page names as a JSON array. Read-only.
    pub fn page_names_json(&self) -> Result<String, String> {
        let package = self.package.as_ref().ok_or("no document")?;
        let names: Vec<String> = package.pages().map_err(|e| e.to_string())?.into_iter().map(|p| p.name).collect();
        Ok(serde_json::json!(names).to_string())
    }

    /// The frames of every shape on `page` as JSON. Read-only.
    pub fn group_info_json(&self, page: usize) -> Result<String, String> {
        let package = self.package.as_ref().ok_or("no document")?;
        let editor = GroupEditor::open(package, page).map_err(|e| e.to_string())?;
        Ok(editor.describe().to_string())
    }

    /// The painted parts of shape `id` as JSON, for recolouring them one by one: `[{"id", "role", "fill", "stroke", "strokeWidth", "editable"}]`.
    /// `id` of a part is the id of the page-level shape that holds its paint: pass it to the style edit (`edit` op 10) to recolour
    /// that part alone. A part without such a shape, and a `tint` part (derived from the fill), is not `editable`. Read-only.
    pub fn shape_parts_json(&self, page: usize, id: &str) -> Result<String, String> {
        let document = self.document().ok_or("no document")?;
        let page_data = document.pages.get(page).ok_or_else(|| format!("no page {page}"))?;
        let shape = page_data.shapes.iter().find(|shape| shape.visio_id.as_deref() == Some(id)).ok_or_else(|| format!("no shape {id}"))?;
        let parts: Vec<serde_json::Value> = shape
            .parts
            .iter()
            .filter_map(|part| {
                let source = part.source.as_ref()?;
                Some(serde_json::json!({
                    "id": source.page_shape_id,
                    "masterShape": source.master_shape_id,
                    "role": source.role,
                    "fill": part.fill,
                    "stroke": part.stroke,
                    "strokeWidth": part.stroke_width,
                    "editable": source.page_shape_id.is_some() && source.role != "tint",
                }))
            })
            .collect();
        Ok(serde_json::Value::Array(parts).to_string())
    }

    /// The end points and port names of shape `id` as JSON (`GroupEditor::shape_handles`). Read-only.
    pub fn shape_handles_json(&self, page: usize, id: &str) -> Result<String, String> {
        let package = self.package.as_ref().ok_or("no document")?;
        let editor = GroupEditor::open(package, page).map_err(|e| e.to_string())?;
        Ok(editor.shape_handles(id).to_string())
    }

    /// The format values of shape `id` as JSON. Read-only.
    pub fn style_info_json(&self, page: usize, id: &str) -> Result<String, String> {
        let package = self.package.as_ref().ok_or("no document")?;
        let editor = GroupEditor::open(package, page).map_err(|e| e.to_string())?;
        editor.style_info(id).map(|v| v.to_string()).map_err(|e| e.to_string())
    }

    /// The style sheets of the drawing as JSON. Read-only.
    pub fn styles_list_json(&self) -> Result<String, String> {
        let package = self.package.as_ref().ok_or("no document")?;
        layoutcraft_vsdx::styleedit::list_styles(package).map_err(|e| e.to_string())
    }

    /// The connection points of shape `id` as JSON. Read-only.
    pub fn connection_points_json(&self, page: usize, id: &str) -> Result<String, String> {
        let package = self.package.as_ref().ok_or("no document")?;
        let editor = GroupEditor::open(package, page).map_err(|e| e.to_string())?;
        let points: Vec<serde_json::Value> = editor
            .connection_points(id)
            .into_iter()
            .map(|(n, x, y)| serde_json::json!({ "n": n, "x": x, "y": y }))
            .collect();
        Ok(serde_json::Value::Array(points).to_string())
    }

    /// The page point (`x`, `y` in inches, y up) as fractions of the own box of shape `id` (0..1 from its lower left corner,
    /// before it is turned or flipped, through the groups it is in): what op 24 / 25 take for a connection point there.
    /// Not clamped. Read-only.
    pub fn shape_fraction(&self, page: usize, id: &str, x: f64, y: f64) -> Result<(f64, f64), String> {
        let package = self.package.as_ref().ok_or("no document")?;
        let editor = GroupEditor::open(package, page).map_err(|e| e.to_string())?;
        editor.shape_fraction(id, (x, y)).ok_or_else(|| format!("shape {id} has no box to measure in"))
    }

    /// Where the fractions (`fx`, `fy`) of the own box of shape `id` are on the page (inches, y up): the inverse of
    /// `shape_fraction`. Read-only.
    pub fn fraction_point(&self, page: usize, id: &str, fx: f64, fy: f64) -> Result<(f64, f64), String> {
        let package = self.package.as_ref().ok_or("no document")?;
        let editor = GroupEditor::open(package, page).map_err(|e| e.to_string())?;
        editor.fraction_point(id, (fx, fy)).ok_or_else(|| format!("shape {id} has no box to measure in"))
    }

    /// Which shape owns the text shown for `id` and what it says, as JSON. Read-only.
    pub fn text_info_json(&self, page: usize, id: &str) -> Result<String, String> {
        let package = self.package.as_ref().ok_or("no document")?;
        let editor = GroupEditor::open(package, page).map_err(|e| e.to_string())?;
        let (owner, text) = editor.text_owner(package, page, id).map_err(|e| e.to_string())?;
        Ok(serde_json::json!({ "owner": owner, "text": text }).to_string())
    }

    /// The names of the Shape Data rows of shape `id` in the order a Shape Data window lists them: by their `SortKey`
    /// (rows without one first, as the text compares), in file order where the keys are equal. Read-only.
    pub fn data_rows_in_order(&self, page: usize, id: &str) -> Result<Vec<String>, String> {
        let document = self.document.as_ref().ok_or("no document")?;
        let shape = document.pages.get(page).ok_or("no such page")?.shapes.iter().find(|shape| shape.visio_id.as_deref() == Some(id)).ok_or_else(|| format!("shape {id} not found"))?;
        // a shape inside a group has its sort keys in the group's part of the page: file order then
        let keys = self.package.as_ref().and_then(|package| layoutcraft_vsdx::writer::data_sort_keys(package, page, id).ok()).unwrap_or_default();
        let key_of = |name: &str| keys.iter().find(|(known, _)| known == name).map_or("", |(_, key)| key.as_str());
        let mut names: Vec<&str> = shape.data.iter().map(|row| row.name.as_str()).collect();
        // a stable sort keeps the file order among equal keys
        names.sort_by(|a, b| key_of(a).cmp(key_of(b)));
        Ok(names.into_iter().map(str::to_string).collect())
    }

    /// Move the Shape Data row `name` of shape `id` `delta` places in the order of `data_rows_in_order`: every row gets
    /// the sort key of its new place (`0001`, `0002`, ...; only the `SortKey` cells are written), ONE undo step. A move
    /// past either end changes nothing and is not an error.
    pub fn move_data_row(&mut self, page: usize, id: &str, name: &str, delta: i32) -> Result<(), String> {
        let mut order = self.data_rows_in_order(page, id)?;
        let at = order.iter().position(|known| known == name).ok_or_else(|| format!("the shape has no field {name}"))?;
        let to = at as i64 + i64::from(delta);
        if to < 0 || to >= order.len() as i64 || delta == 0 {
            return Ok(());
        }
        let row = order.remove(at);
        order.insert(to as usize, row);
        let depth = self.undo_depth();
        let result = order.iter().enumerate().try_for_each(|(place, row)| {
            let json = serde_json::json!({ "name": row, "sortKey": format!("{:04}", place + 1), "sortOnly": true });
            self.edit(page, 17, &format!("{id}\n{json}"), 0.0, 0.0, 0.0, 0.0, 0)
        });
        self.collapse_history(depth);
        if result.is_err() && self.undo_depth() > depth {
            let _ = self.undo();
        }
        result
    }

    /// The Shape Data rows of shape `id` with their sort keys as JSON. Read-only.
    pub fn data_sort_json(&self, page: usize, id: &str) -> Result<String, String> {
        let package = self.package.as_ref().ok_or("no document")?;
        let keys = layoutcraft_vsdx::writer::data_sort_keys(package, page, id).map_err(|e| e.to_string())?;
        Ok(serde_json::Value::Array(keys.into_iter().map(|(name, key)| serde_json::json!({ "name": name, "sortKey": key })).collect()).to_string())
    }

    /// The formatting of characters `start..end` of the text of shape `id` as JSON. Read-only.
    pub fn text_state_json(&self, page: usize, id: &str, start: usize, end: usize) -> Result<String, String> {
        let package = self.package.as_ref().ok_or("no document")?;
        layoutcraft_vsdx::writer::text_state(package, page, id, start, end).map_err(|e| e.to_string())
    }

    /// Width, height, scale and print setup of `page` as JSON. Read-only.
    /// Where the printed page is cut into sheets (View > Page Breaks), in page inches: x positions from the page's left,
    /// y from its bottom, and how many sheets across and down. `{x: [...], y: [...], sheets: [across, down]}`; both lists
    /// are empty when the drawing fits one sheet. The rule is the one measured for the web shell (Visio, step 225).
    pub fn page_breaks_json(&self, page: usize) -> Result<String, String> {
        let size: serde_json::Value = serde_json::from_str(&self.page_size_json(page)?).map_err(|e| e.to_string())?;
        let (x, y, across, down) = page_breaks_from_size(&size);
        Ok(serde_json::json!({ "x": x, "y": y, "sheets": [across, down] }).to_string())
    }

    /// The Ruler & Grid cells of `page` (`layoutcraft_vsdx::pageops::RulerGrid`, inches of the drawing). Read-only.
    pub fn ruler_grid(&self, page: usize) -> Result<RulerGrid, String> {
        let package = self.package.as_ref().ok_or("no document")?;
        layoutcraft_vsdx::pageops::ruler_grid(package, page).map_err(|e| e.to_string())
    }

    pub fn page_size_json(&self, page: usize) -> Result<String, String> {
        let package = self.package.as_ref().ok_or("no document")?;
        let pages = package.pages().map_err(|e| e.to_string())?;
        let page = pages.get(page).ok_or("no such page")?;
        // The page is shown in millimetres when its paper unit (the unit of the PageScale cell) is a metric one.
        let scale = layoutcraft_vsdx::pageops::page_scale(package, page_index_of(&pages, &page.part)).map_err(|e| e.to_string())?;
        let metric = layoutcraft_vsdx::pageops::is_metric_unit(&scale.paper_unit);
        let print = layoutcraft_vsdx::pageops::print_setup(package, page_index_of(&pages, &page.part)).ok();
        let paper = layoutcraft_vsdx::pageops::paper_size(package, page_index_of(&pages, &page.part)).ok().flatten();
        let unit_name = |code: &str| match code.to_ascii_uppercase().as_str() { "IN_F" => "in".to_string(), "F_I" => "ft".to_string(), other => other.to_ascii_lowercase() };
        // the space between a shape and the one AutoConnect places next to it: the page's AvenueSize cells, else 7.5 mm = 0.2953 in (measured on Visio: the same default on a Letter and on an A4 page written without the cell)
        let own = layoutcraft_vsdx::pageops::avenue_size(package, page_index_of(&pages, &page.part)).ok().flatten();
        let default_avenue = 0.2952755905511811;
        let avenue = own.map(|a| [a.0, a.1]).unwrap_or([default_avenue, default_avenue]);
        let avenue_own = own.is_some();
        Ok(serde_json::json!({
            "w": page.width.unwrap_or(8.5), "h": page.height.unwrap_or(11.0), "metric": metric,
            "avenue": avenue, "avenueOwn": avenue_own,
            "scale": {"paper": scale.paper, "paperUnit": unit_name(&scale.paper_unit), "drawing": scale.drawing, "drawingUnit": unit_name(&scale.drawing_unit), "type": scale.scale_type},
            "print": print.as_ref().map(|p| serde_json::json!({"orientation": p.orientation, "margins": p.margins, "grid": p.grid, "scale": [p.scale.0, p.scale.1], "fit": p.fit, "pages": [p.pages.0, p.pages.1], "center": [p.center.0, p.center.1], "paper": paper.map(|s| [s.0, s.1])})),
        }).to_string())
    }
}

/// The sheet cuts of a page from its `page_size_json` value: x positions from the page's left and y from its bottom, page
/// inches, and how many sheets across and down. The first sheet shows the drawing from its bottom-left corner; every
/// further sheet moves on by the printable area (paper minus margins) over the print scale, and nothing is cut when the
/// drawing fits one sheet (the rule measured for the web shell, Visio step 225).
fn page_breaks_from_size(size: &serde_json::Value) -> (Vec<f64>, Vec<f64>, usize, usize) {
    let number = |value: &serde_json::Value, index: usize, fallback: f64| value.get(index).and_then(serde_json::Value::as_f64).unwrap_or(fallback);
    let width = size["w"].as_f64().unwrap_or(8.5);
    let height = size["h"].as_f64().unwrap_or(11.0);
    let print = &size["print"];
    let margins = &print["margins"];
    let (left, right, top, bottom) = (number(margins, 0, 0.0), number(margins, 1, 0.0), number(margins, 2, 0.0), number(margins, 3, 0.0));
    let (paper_w, paper_h) = (number(&print["paper"], 0, width), number(&print["paper"], 1, height));
    let (area_w, area_h) = ((paper_w - left - right).max(0.1), (paper_h - top - bottom).max(0.1));
    let fit = print["fit"].as_bool().unwrap_or(false);
    let factor = if fit {
        (number(&print["pages"], 0, 1.0) * area_w / width).min(number(&print["pages"], 1, 1.0) * area_h / height)
    } else {
        number(&print["scale"], 0, 1.0)
    };
    if factor <= 0.0 || !(width * factor > paper_w + 1e-6 || height * factor > paper_h + 1e-6) {
        return (Vec::new(), Vec::new(), 1, 1);
    }
    let count = |content: f64, paper: f64, stride: f64| (1.0 + ((content - paper) / stride - 1e-9).ceil()).max(1.0) as usize;
    let across = count(width * factor, paper_w, area_w);
    let down = count(height * factor, paper_h, area_h);
    let x = (1..across).map(|sheet| sheet as f64 * area_w / factor).filter(|at| *at < width).collect();
    let y = (1..down).map(|sheet| sheet as f64 * area_h / factor).filter(|at| *at < height).collect();
    (x, y, across, down)
}

/// The package after theme operation `op` (see `Engine::page_op`): 30 the theme named `value` for the whole drawing, 31 the
/// colour variant `value` (0..3) for the whole drawing, 32 and 33 the same for shown page `page` only.
fn theme_edit(package: &Package, op: i32, page: usize, value: &str) -> Result<Vec<u8>, String> {
    use layoutcraft_vsdx::pageops;
    let variant = || value.trim().parse::<u32>().map_err(|_| "the variant is a number from 0 to 3".to_string());
    match op {
        30 => pageops::apply_theme(package, value.trim()),
        31 => pageops::set_theme_variant(package, variant()?),
        32 => pageops::apply_theme_page(package, value.trim(), Some(page)),
        33 => pageops::set_theme_variant_page(package, variant()?, Some(page)),
        _ => return Err(format!("{op} is not a theme operation")),
    }
    .map_err(|e| e.to_string())
}

impl Engine {
    /// The drawing as it would be after theme operation `op` (30 to 33, as `page_op` takes them): for showing a choice before
    /// it is made. The open drawing, its history and its pictures stay as they are.
    pub fn preview_theme(&self, op: i32, page: usize, value: &str) -> Result<Document, String> {
        let package = self.package.as_ref().ok_or("no document")?;
        let bytes = theme_edit(package, op, page, value)?;
        let changed = Package::from_bytes(&bytes).map_err(|e| e.to_string())?;
        import_document(&changed).map_err(|e| e.to_string())
    }

    /// A small drawing of our own in theme `theme`, colour variant `variant`: what a theme gallery draws as its picture.
    pub fn theme_sample(theme: &str, variant: u32) -> Result<Document, String> {
        let mut sample = Engine::new();
        sample.new_blank(4.0, 2.75, false, "Theme")?;
        let first = sample.draw(0, 0, 0.35, 1.5, 1.85, 2.4)?;
        let second = sample.draw(0, 1, 2.15, 1.5, 3.65, 2.4)?;
        let third = sample.draw(0, 0, 2.15, 0.35, 3.65, 1.0)?;
        sample.add_connector(0, &first, None, &third, None)?;
        sample.edit(0, 8, &format!("{second}\nAa"), 0.0, 0.0, 0.0, 0.0, 0)?;
        // large letters: the picture is shown small
        sample.edit(0, 13, &format!("{second}\n{}", serde_json::json!({ "start": 0, "end": 2, "cells": { "Size": "0.5" } })), 0.0, 0.0, 0.0, 0.0, 0)?;
        sample.page_op(30, 0, 0, theme)?;
        sample.page_op(31, 0, 0, &variant.to_string())?;
        sample.document.take().ok_or_else(|| "the sample could not be drawn".to_string())
    }
}

impl Engine {
    /// Whether `redo` would do something (an undone state that still leads from the current document).
    pub fn can_redo(&self) -> bool {
        self.redo.last().is_some_and(|(led_to, _)| *led_to == fingerprint(&self.bytes))
    }
}

impl Engine {
    /// Process > Check Diagram on every page (see `check`): the issues with their page index; `alt_text` also lists shapes without text and alt text.
    pub fn check_diagram(&self, alt_text: bool) -> Result<Vec<check::Issue>, String> {
        let model: serde_json::Value = serde_json::from_str(&self.json().ok_or("no document")?).map_err(|e| e.to_string())?;
        let pages = model["pages"].as_array().map_or(0, Vec::len);
        let mut issues = Vec::new();
        for page in 0..pages {
            let size = self.page_size_json(page).ok().and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok()).and_then(|s| Some((s["w"].as_f64()?, s["h"].as_f64()?)));
            issues.extend(check::check_page(&model, page, size, alt_text).into_iter().map(|mut issue| {
                issue.page = Some(page);
                issue
            }));
        }
        Ok(issues)
    }
}

impl Engine {
    /// Review > Compare Documents: the open drawing (new) against another drawing (old), see `compare`.
    pub fn compare_with(&self, other: &Engine) -> Result<Vec<compare::Diff>, String> {
        let current: serde_json::Value = serde_json::from_str(&self.json().ok_or("no document")?).map_err(|e| e.to_string())?;
        let old: serde_json::Value = serde_json::from_str(&other.json().ok_or("no document in the other file")?).map_err(|e| e.to_string())?;
        Ok(compare::compare_models(&current, &old))
    }
}

impl Engine {
    /// One page as it prints, for Print Preview: RGBA rows on white paper at `scale` times 96 dpi.
    pub fn print_page_rgba(&self, page: usize, scale: f64) -> Result<(u32, u32, Vec<u8>), String> {
        let (width, height, rgb) = self.render_page_rgb(page, scale)?;
        let mut rgba = Vec::with_capacity(rgb.len() / 3 * 4);
        for pixel in rgb.chunks_exact(3) {
            rgba.extend_from_slice(&[pixel[0], pixel[1], pixel[2], 255]);
        }
        Ok((width, height, rgba))
    }

    /// The page rendered to 8 bit RGB rows on white paper at `scale` times 96 dpi (print view), for the picture pages of the PDF export.
    pub(crate) fn render_page_rgb(&self, page: usize, scale: f64) -> Result<(u32, u32, Vec<u8>), String> {
        let document = self.document.as_ref().ok_or("no document")?;
        let mut media = BTreeMap::new();
        if let Some(package) = self.package.as_ref() {
            for (id, record) in &document.media {
                if let Some(bytes) = media_bytes(package, record) {
                    media.insert(id.clone(), bytes);
                }
            }
        }
        let scene = scene_from_document_with_options(document, page, &media, SceneOptions { print: true, fit_text: true }).map_err(|e| e.to_string())?;
        layoutcraft_render::render_rgb(&scene, scale, [255, 255, 255])
    }
}

/// A drawing's glue settings (`Engine::glue_settings`): the bits of `layoutcraft_vsdx::gluesettings`. A host asks it
/// before it turns a pointer drop into glue; an explicit edit (`add_connector`, `move_connector_end`) glues as it is told.
/// LayoutCraft glues to connection points and to a shape as a whole; guides, handles, vertices and geometry are kept
/// in the file but not glued to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GlueSettings(pub u32);

impl GlueSettings {
    /// Whether a dropped end glues at all.
    pub fn glues(self) -> bool {
        self.0 & layoutcraft_vsdx::gluesettings::GLUE_OFF == 0
    }

    /// Whether a dropped end glues to a connection point within reach (else to the shape as a whole).
    pub fn to_connection_points(self) -> bool {
        self.glues() && self.0 & layoutcraft_vsdx::gluesettings::GLUE_TO_CONNECTION_POINTS != 0
    }
}

/// The bow of a quarter circle over a chord, as a share of the chord: the default arc of the Arc tool. A quarter circle over
/// chord c has radius c / sqrt(2), and its sagitta r (1 - cos 45 deg) is 0.2071 c.
pub const QUARTER_ARC_BOW: f64 = 0.207_106_781_186_547_5;

/// The points of `stroke` that stay when every point closer than `tolerance` to the chord of its stretch is dropped
/// (Douglas-Peucker); the ends always stay.
fn thin_stroke(stroke: &[(f64, f64)], tolerance: f64) -> Vec<(f64, f64)> {
    if stroke.len() < 3 {
        return stroke.to_vec();
    }
    let (a, b) = (stroke[0], stroke[stroke.len() - 1]);
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let length = dx.hypot(dy);
    let (mut worst, mut at) = (-1.0_f64, 0);
    for (i, p) in stroke.iter().enumerate().take(stroke.len() - 1).skip(1) {
        let distance = if length < 1e-9 { (p.0 - a.0).hypot(p.1 - a.1) } else { ((p.0 - a.0) * dy - (p.1 - a.1) * dx).abs() / length };
        if distance > worst {
            worst = distance;
            at = i;
        }
    }
    if worst <= tolerance {
        return vec![a, b];
    }
    let mut out = thin_stroke(&stroke[..=at], tolerance);
    out.pop();
    out.extend(thin_stroke(&stroke[at..], tolerance));
    out
}

/// 4 to 40 well spread points of `stroke` for a spline: thinned, then topped up evenly along the stroke when fewer than 4.
fn stroke_to_curve_points(stroke: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut tolerance = 0.03;
    let mut points = thin_stroke(stroke, tolerance);
    while points.len() > 40 {
        tolerance *= 1.5;
        points = thin_stroke(stroke, tolerance);
    }
    if points.len() >= 4 {
        return points;
    }
    let mut lengths = vec![0.0];
    for pair in stroke.windows(2) {
        lengths.push(lengths[lengths.len() - 1] + (pair[1].0 - pair[0].0).hypot(pair[1].1 - pair[0].1));
    }
    let total = lengths[lengths.len() - 1];
    (0..4)
        .map(|k| {
            let target = total * f64::from(k) / 3.0;
            let mut i = 1;
            while i < lengths.len() - 1 && lengths[i] < target {
                i += 1;
            }
            let span = if lengths[i] - lengths[i - 1] > 0.0 { lengths[i] - lengths[i - 1] } else { 1.0 };
            let t = ((target - lengths[i - 1]) / span).clamp(0.0, 1.0);
            (stroke[i - 1].0 + (stroke[i].0 - stroke[i - 1].0) * t, stroke[i - 1].1 + (stroke[i].1 - stroke[i - 1].1) * t)
        })
        .collect()
}

/// The bow of the arc from `a` to `b` that passes through `p` (page inches, y up), as edit points op 34 takes it: the signed
/// distance of `p` from the chord's middle along the right-hand normal (dy, -dx) / chord of the direction a to b. 0 for a
/// chord too short to bend.
pub fn arc_bow_through(a: (f64, f64), b: (f64, f64), p: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let chord = dx.hypot(dy);
    if chord < 1e-9 {
        return 0.0;
    }
    (p.0 - (a.0 + b.0) / 2.0) * (dy / chord) + (p.1 - (a.1 + b.1) / 2.0) * (-dx / chord)
}

/// Points along the arc from `a` to `b` with bow `bow` (see `arc_bow_through`), `a` and `b` included; the two ends for a
/// straight segment. For drawing an arc segment and finding it under the pointer.
pub fn arc_points(a: (f64, f64), b: (f64, f64), bow: f64, steps: usize) -> Vec<(f64, f64)> {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let chord = dx.hypot(dy);
    if chord < 1e-9 || bow.abs() < 1e-9 || !bow.is_finite() {
        return vec![a, b];
    }
    let (nx, ny) = (dy / chord, -dx / chord);
    let (mx, my) = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
    // the centre lies on the normal through the chord's middle, the bow's point on the circle
    let h = (bow * bow - chord * chord / 4.0) / (2.0 * bow);
    let centre = (mx + nx * h, my + ny * h);
    let radius = (chord / 2.0).hypot(h);
    let angle = |p: (f64, f64)| (p.1 - centre.1).atan2(p.0 - centre.0);
    let tau = std::f64::consts::TAU;
    let (start, end, middle) = (angle(a), angle(b), angle((mx + nx * bow, my + ny * bow)));
    let ccw = (end - start).rem_euclid(tau);
    // turn the way that passes the bow's point
    let sweep = if (middle - start).rem_euclid(tau) <= ccw { ccw } else { ccw - tau };
    let steps = steps.max(2);
    (0..=steps)
        .map(|k| {
            let t = start + sweep * k as f64 / steps as f64;
            (centre.0 + radius * t.cos(), centre.1 + radius * t.sin())
        })
        .collect()
}

#[cfg(test)]
mod comment_date_tests {
    #[test]
    fn dates_fall_on_the_calendar() {
        assert_eq!(super::comment_date(0), "1970-01-01T00:00:00");
        // a leap day, and the last second of a year
        assert_eq!(super::comment_date(951_782_400), "2000-02-29T00:00:00");
        assert_eq!(super::comment_date(1_767_225_599), "2025-12-31T23:59:59");
    }
}

#[cfg(test)]
mod conversion_tests {
    use super::Engine;

    /// An old-format drawing opens as a `.vsdx` drawing that says it was converted; opening anything else clears that.
    #[test]
    fn an_old_format_drawing_opens_as_vsdx_and_says_so() {
        let old = br#"<VisioDocument xmlns="http://schemas.microsoft.com/visio/2003/core"><Pages><Page ID="0"><PageSheet><PageProps><PageWidth>8.5</PageWidth><PageHeight>11</PageHeight></PageProps></PageSheet><Shapes/></Page></Pages></VisioDocument>"#;
        let mut engine = Engine::new();
        engine.open(old.to_vec()).unwrap();
        assert!(engine.conversion.as_ref().is_some_and(|c| c.message().contains(".vsdx")));
        let saved = engine.export().unwrap().to_vec();
        assert!(saved.starts_with(b"PK"));
        engine.open(saved).unwrap();
        assert!(engine.conversion.is_none());
    }
}

#[cfg(test)]
mod page_break_tests {
    use super::page_breaks_from_size;

    #[test]
    fn sheets_are_cut_at_the_printable_area_and_a_fitting_page_has_none() {
        let tiled = serde_json::json!({"w": 11.0, "h": 8.5, "print": {"margins": [0.25, 0.25, 0.25, 0.25], "scale": [1.0, 1.0], "fit": false, "pages": [1, 1], "paper": [8.5, 11.0]}});
        let (x, y, across, down) = page_breaks_from_size(&tiled);
        assert_eq!((across, down), (2, 1), "{x:?} {y:?}");
        assert_eq!(x.len(), 1);
        assert!((x[0] - 8.0).abs() < 1e-9, "{x:?}");
        assert!(y.is_empty());
        let fits = serde_json::json!({"w": 8.0, "h": 10.0, "print": {"margins": [0.25, 0.25, 0.25, 0.25], "scale": [1.0, 1.0], "fit": false, "pages": [1, 1], "paper": [8.5, 11.0]}});
        assert_eq!(page_breaks_from_size(&fits), (Vec::new(), Vec::new(), 1, 1));
        // two pages wide when fitted: the printable area is spread over the two sheets
        let fitted = serde_json::json!({"w": 11.0, "h": 8.5, "print": {"margins": [0.25, 0.25, 0.25, 0.25], "scale": [1.0, 1.0], "fit": true, "pages": [2, 1], "paper": [8.5, 11.0]}});
        let (x, y, across, down) = page_breaks_from_size(&fitted);
        assert!(x.len() == 1 && y.is_empty(), "{x:?} {y:?}");
        assert!((x[0] - 8.0 / (10.5 / 8.5)).abs() < 1e-9 && across == 2 && down == 1, "{x:?} {across} {down}");
    }
}
