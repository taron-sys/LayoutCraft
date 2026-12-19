//! The MCP server on the native engine (docs/32-mcp.md, docs/35-mcp-native.md). `tests/oracle/tools-list.json` is the tool list of the server:
//! it is edited here, together with the tool it describes, and served as is. The retired Node server (last in commit c9aa852) had the same list.
use std::path::{Component, Path, PathBuf};

use layoutcraft_engine::{EndTarget, Engine};
use serde_json::{json, Value};

const TOOLS_LIST: &str = include_str!("../tests/oracle/tools-list.json");
const PROTOCOLS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];
const INSTRUCTIONS: &str = "Coordinates are inches, the origin is the lower left corner of the page, y grows upward. Draw shapes with draw_shape, join them with add_connector, then save as .vsdx or export.";
const PX_PER_INCH: f64 = 96.0;

pub struct Server {
    base: PathBuf,
    engine: Engine,
}

type ToolResult = Result<String, String>;

/// The most pixels a picture returned to an assistant may have on a side, and the most bytes it may have.
const PICTURE_MAX_SIDE: u32 = 3000;
const PICTURE_MAX_BYTES: usize = 3_000_000;

/// Standard base64 with padding.
fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = (u32::from(chunk[0]) << 16) | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8) | u32::from(*chunk.get(2).unwrap_or(&0));
        for (i, shift) in [18, 12, 6, 0].into_iter().enumerate() {
            if i <= chunk.len() {
                out.push(ALPHABET[((n >> shift) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

fn text_result(r: ToolResult) -> Value {
    match r {
        Ok(text) => json!({ "content": [{ "type": "text", "text": text }] }),
        Err(text) => json!({ "isError": true, "content": [{ "type": "text", "text": text }] }),
    }
}

/// JSON.stringify(v, null, 1)
fn pretty(v: &Value) -> String {
    let mut out = Vec::new();
    let formatter = serde_json::ser::PrettyFormatter::with_indent(b" ");
    let mut ser = serde_json::Serializer::with_formatter(&mut out, formatter);
    serde::Serialize::serialize(v, &mut ser).expect("serialise");
    String::from_utf8(out).expect("utf8")
}

/// String(v) for a JSON value: strings as they are, numbers and the rest as JSON.
fn id_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// One end of `add_connector`: `{id, side?}` is glued to a shape, `{x, y}` is loose at a page position.
fn connector_end(a: &Value, key: &str) -> Result<EndTarget, String> {
    let end = a.get(key).ok_or_else(|| format!("{key} is required"))?;
    let given = |name: &str| end.get(name).filter(|v| !v.is_null());
    let side = given("side").and_then(Value::as_u64).filter(|s| *s > 0).map(|s| s as usize);
    match (given("id"), given("x"), given("y")) {
        (Some(id), None, None) => Ok(EndTarget::Glue(id_text(id), side)),
        (None, Some(x), Some(y)) if side.is_none() => match (x.as_f64(), y.as_f64()) {
            (Some(x), Some(y)) => Ok(EndTarget::Free(x, y)),
            _ => Err(format!("{key}: x and y must be numbers")),
        },
        _ => Err(format!("{key} needs either id (with an optional side) or both x and y")),
    }
}

/// A text argument that must be there and not be empty.
fn required_text(a: &Value, key: &str) -> Result<String, String> {
    a.get(key).filter(|v| !v.is_null()).map(id_text).filter(|t| !t.trim().is_empty()).ok_or_else(|| format!("{key} is required"))
}

/// The time now (UTC) as a comment's date.
fn now() -> String {
    let seconds = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    layoutcraft_engine::comment_date(seconds)
}

fn ids_of(a: &Value) -> Result<Vec<String>, String> {
    match a.get("ids").and_then(Value::as_array) {
        Some(list) if !list.is_empty() => Ok(list.iter().map(id_text).collect()),
        _ => Err("ids must be a list of shape ids".into()),
    }
}

/// `points`: a list of `[x, y]` pairs in page inches.
fn points_of(a: &Value) -> Result<Vec<(f64, f64)>, String> {
    let pair = |v: &Value| match v.as_array().map(Vec::as_slice) {
        Some([x, y]) => x.as_f64().zip(y.as_f64()).filter(|(x, y)| x.is_finite() && y.is_finite()),
        _ => None,
    };
    a.get("points")
        .and_then(Value::as_array)
        .filter(|list| (2..=200).contains(&list.len()))
        .and_then(|list| list.iter().map(pair).collect())
        .ok_or_else(|| "points must be a list of 2 to 200 [x, y] pairs".into())
}

fn num(a: &Value, k: &str) -> Result<f64, String> {
    a.get(k).and_then(Value::as_f64).filter(|v| v.is_finite()).ok_or_else(|| format!("{k} must be a number"))
}

/// JS truthiness of a JSON value.
fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0 && !f.is_nan()),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

/// String(v ?? '').toLowerCase()
fn js_lower(v: &Value) -> String {
    if v.is_null() { String::new() } else { id_text(v).to_lowercase() }
}

fn flag(a: &Value, k: &str) -> i32 {
    a.get(k).is_some_and(truthy) as i32
}

/// A number the way JS prints it inside a template string (`${w}`): 11 not 11.0.
fn js_num(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e15 {
        format!("{}", v as i64)
    } else {
        format!("{v}")
    }
}

fn inch(v: f64) -> f64 {
    (v / PX_PER_INCH * 1e6).round() / 1e6
}

impl Server {
    pub fn new(root: PathBuf) -> Self {
        let mut engine = Engine::new();
        engine.new_blank(11.0, 8.5, false, "Page-1").expect("blank drawing");
        Self { base: root, engine }
    }

    /// A path below the root folder (anything else is refused).
    fn inside(&self, p: Option<&Value>) -> Result<PathBuf, String> {
        let text = p.and_then(Value::as_str).filter(|s| !s.is_empty()).ok_or("a path is required")?;
        let mut full = self.base.clone();
        let mut depth = 0usize;
        for part in Path::new(text).components() {
            match part {
                Component::Normal(n) => {
                    full.push(n);
                    depth += 1;
                }
                Component::CurDir => {}
                Component::ParentDir if depth > 0 => {
                    full.pop();
                    depth -= 1;
                }
                _ => return Err(format!("the path is outside the root folder: {text}")),
            }
        }
        Ok(full)
    }

    /// The optional `text` and `style` of a tool that draws a shape.
    fn text_and_style(&mut self, a: &Value, page: usize, id: &str) -> Result<(), String> {
        if let Some(text) = a.get("text").and_then(Value::as_str).filter(|t| !t.is_empty()) {
            self.engine.edit(page, 8, &format!("{id}\n{text}"), 0.0, 0.0, 0.0, 0.0, 0)?;
        }
        if let Some(style) = a.get("style").filter(|s| !s.is_null()) {
            self.engine.edit(page, 10, &format!("{id}\n{style}"), 0.0, 0.0, 0.0, 0.0, 0)?;
        }
        Ok(())
    }

    /// `export` with format png: binary, so it needs a path below the root.
    fn export_png(&mut self, a: &Value, page: usize) -> ToolResult {
        let shown = a.get("path").and_then(Value::as_str).filter(|s| !s.is_empty()).ok_or("a png export needs a path")?;
        let full = self.inside(Some(&json!(shown)))?;
        let scale = match a.get("scale") {
            None | Some(Value::Null) => 1.0,
            Some(value) => value.as_f64().filter(|scale| (0.1..=8.0).contains(scale)).ok_or("scale must be from 0.1 to 8")?,
        };
        let bytes = self.engine.png(page, scale).ok_or("no document")??;
        if let Some(dir) = full.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        craft_atomic::atomic_write(&full, &bytes).map_err(|e| e.to_string())?;
        Ok(format!("wrote {shown} ({} bytes)", bytes.len()))
    }

    /// The picture of a page for an assistant: an MCP image block (base64 PNG) after a text line with its size. Refused, with the reason, when the
    /// picture would be wider or higher than `PICTURE_MAX_SIDE` pixels or larger than `PICTURE_MAX_BYTES`.
    fn page_picture(&mut self, a: &Value) -> Value {
        let made = (|| -> Result<(Vec<u8>, u32, u32), String> {
            let page = self.page(a)?;
            let scale = match a.get("scale") {
                None | Some(Value::Null) => 1.0,
                Some(value) => value.as_f64().filter(|scale| (0.1..=4.0).contains(scale)).ok_or("scale must be from 0.1 to 4")?,
            };
            let bytes = self.engine.png(page, scale).ok_or("no document")??;
            let side = |at: usize| bytes.get(at..at + 4).map_or(0, |b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]));
            let (width, height) = (side(16), side(20));
            if width > PICTURE_MAX_SIDE || height > PICTURE_MAX_SIDE {
                return Err(format!("the picture would be {width} x {height} pixels; the most is {PICTURE_MAX_SIDE} on a side. Use a smaller scale."));
            }
            if bytes.len() > PICTURE_MAX_BYTES {
                return Err(format!("the picture is {} bytes; the most is {PICTURE_MAX_BYTES}. Use a smaller scale.", bytes.len()));
            }
            Ok((bytes, width, height))
        })();
        match made {
            Ok((bytes, width, height)) => json!({ "content": [
                { "type": "text", "text": format!("{width} x {height} pixels") },
                { "type": "image", "data": base64(&bytes), "mimeType": "image/png" },
            ] }),
            Err(error) => text_result(Err(error)),
        }
    }

    fn page(&self, a: &Value) -> Result<usize, String> {
        let count = self.engine.page_count().unwrap_or(0);
        let n = match a.get("page") {
            None | Some(Value::Null) => 0.0,
            Some(v) => v.as_f64().unwrap_or(f64::NAN),
        };
        if n.fract() != 0.0 || n < 0.0 || n >= count as f64 {
            return Err(format!("no page {} (the drawing has {count})", a.get("page").map_or("0".to_string(), |v| v.to_string().trim_matches('"').to_string())));
        }
        Ok(n as usize)
    }

    fn model(&self) -> Value {
        self.engine.json().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null)
    }

    pub fn handle_line(&mut self, line: &str) -> Vec<String> {
        let msg: Value = match serde_json::from_str(line) {
            Ok(v) => v,
            Err(_) => return vec![json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": "parse error" } }).to_string()],
        };
        let batch = match msg {
            Value::Array(list) => list,
            one => vec![one],
        };
        batch.iter().filter_map(|one| self.handle(one)).map(|v| v.to_string()).collect()
    }

    /// One JSON-RPC message in, the response (None for a notification) out.
    pub fn handle(&mut self, msg: &Value) -> Option<Value> {
        let id = msg.get("id").cloned();
        let method = msg.get("method").and_then(Value::as_str);
        let params = msg.get("params").cloned().unwrap_or(Value::Null);
        let ok = |result: Value| Some(json!({ "jsonrpc": "2.0", "id": id.clone(), "result": result }));
        let err = |code: i64, message: String| Some(json!({ "jsonrpc": "2.0", "id": id.clone().unwrap_or(Value::Null), "error": { "code": code, "message": message } }));
        let Some(method) = method else {
            return if id.is_none() { None } else { err(-32600, "invalid request".into()) };
        };
        id.as_ref()?; // notifications need no answer
        match method {
            "initialize" => {
                let want = params.get("protocolVersion").and_then(Value::as_str).unwrap_or("");
                let version = if PROTOCOLS.contains(&want) { want } else { PROTOCOLS[0] };
                ok(json!({ "protocolVersion": version, "capabilities": { "tools": { "listChanged": false }, "resources": { "listChanged": false } }, "serverInfo": { "name": "layoutcraft", "version": env!("CARGO_PKG_VERSION") }, "instructions": INSTRUCTIONS }))
            }
            "ping" => ok(json!({})),
            "tools/list" => ok(serde_json::from_str(TOOLS_LIST).expect("tools-list.json")),
            "tools/call" => {
                let Some(name) = params.get("name").and_then(Value::as_str) else { return err(-32602, "name is required".into()) };
                let args = match params.get("arguments") {
                    Some(v) if !v.is_null() => v.clone(),
                    _ => json!({}),
                };
                if name == "page_picture" {
                    return ok(self.page_picture(&args));
                }
                ok(text_result(self.call_tool(name, &args)))
            }
            "resources/list" => {
                let names: Vec<String> = self.engine.page_names_json().ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
                let mut list: Vec<Value> = names.iter().enumerate().map(|(i, n)| json!({ "uri": format!("layoutcraft://page/{i}/svg"), "name": format!("{n} (SVG)"), "mimeType": "image/svg+xml" })).collect();
                list.push(json!({ "uri": "layoutcraft://model", "name": "Drawing model (JSON)", "mimeType": "application/json" }));
                ok(json!({ "resources": list }))
            }
            "resources/read" => {
                let uri = params.get("uri").and_then(Value::as_str).unwrap_or("");
                if uri == "layoutcraft://model" {
                    return ok(json!({ "contents": [{ "uri": uri, "mimeType": "application/json", "text": self.engine.json().unwrap_or_default() }] }));
                }
                let page = uri.strip_prefix("layoutcraft://page/").and_then(|r| r.strip_suffix("/svg")).filter(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit())).and_then(|d| d.parse::<usize>().ok());
                if let Some(n) = page.filter(|n| *n < self.engine.page_count().unwrap_or(0)) {
                    if let Some(Ok(svg)) = self.engine.svg(n, false) {
                        return ok(json!({ "contents": [{ "uri": uri, "mimeType": "image/svg+xml", "text": svg }] }));
                    }
                }
                err(-32002, format!("no such resource: {uri}"))
            }
            "prompts/list" => ok(json!({ "prompts": [] })),
            other => err(-32601, format!("method not found: {other}")),
        }
    }

    fn call_tool(&mut self, name: &str, a: &Value) -> ToolResult {
        if self.engine.batch_active() && !matches!(name, "begin_batch" | "end_batch" | "cancel_batch" | "draw_shape" | "set_text" | "add_connector") {
            return Err("a batch is open: only draw_shape, set_text and add_connector work until end_batch or cancel_batch".into());
        }
        match name {
            "begin_batch" => {
                let p = self.page(a)?;
                self.engine.begin_batch(p)?;
                Ok(pretty(&json!({ "page": p, "batch": true })))
            }
            "end_batch" => {
                let summary = self.engine.end_batch()?;
                Ok(pretty(&summary.to_json()))
            }
            "cancel_batch" => {
                let cancelled = self.engine.cancel_batch()?;
                Ok(pretty(&json!({ "cancelled": cancelled })))
            }
            "new_drawing" => {
                let num = |k: &str, d: f64| a.get(k).and_then(Value::as_f64).unwrap_or(d);
                let label = a.get("name").and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or("Page-1");
                self.engine.new_blank(num("width", 11.0), num("height", 8.5), a.get("metric").and_then(Value::as_bool).unwrap_or(false), label)?;
                Ok("new drawing".into())
            }
            "open" => {
                let full = self.inside(a.get("path"))?;
                let bytes = std::fs::read(&full).map_err(|e| e.to_string())?;
                let shown = a["path"].as_str().unwrap_or("");
                match full.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref() {
                    Some("drawio") => {
                        self.engine.new_blank(11.0, 8.5, false, "Page-1")?;
                        let r = self.engine.import_drawio(&bytes)?;
                        Ok(format!("opened {shown} (draw.io): {r:?}"))
                    }
                    Some("excalidraw") => {
                        self.engine.new_blank(11.0, 8.5, false, "Page-1")?;
                        let r = self.engine.import_excalidraw(&String::from_utf8_lossy(&bytes))?;
                        Ok(format!("opened {shown} (Excalidraw): {r:?}"))
                    }
                    Some("dxf") => {
                        let r = self.engine.import_dxf(&bytes)?;
                        Ok(format!("opened {shown} (DXF) as a new drawing: {}", r.notice()))
                    }
                    Some("json") => {
                        let notice = self.engine.open_model_json(&bytes)?;
                        Ok(format!("opened {shown} (model JSON) as a new drawing: {notice}"))
                    }
                    _ => {
                        self.engine.open(bytes)?;
                        let converted = self.engine.open_notice().map_or_else(String::new, |notice| format!(". {notice}"));
                        Ok(format!("opened {shown}: {} page(s){converted}", self.engine.page_count().unwrap_or(0)))
                    }
                }
            }
            "save" => {
                let full = self.inside(a.get("path"))?;
                // only the model file's own double ending, so that no other .json file below the root is written over
                let name = full.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
                let model = name.ends_with(".layoutcraft.json");
                if !model && full.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref() != Some("vsdx") {
                    return Err("the file name must end in .vsdx or .layoutcraft.json".into());
                }
                if let Some(dir) = full.parent() {
                    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
                }
                let shown = a["path"].as_str().unwrap_or("");
                if model {
                    let text = self.engine.json().ok_or("no document")?;
                    craft_atomic::atomic_write(&full, text.as_bytes()).map_err(|e| e.to_string())?;
                    let losses = self.engine.model_json_loss_notice().map_or_else(String::new, |notice| format!(". {notice}"));
                    return Ok(format!("saved {shown}{losses}"));
                }
                craft_atomic::atomic_write(&full, self.engine.export().ok_or("no document")?).map_err(|e| e.to_string())?;
                Ok(format!("saved {shown}"))
            }
            "list_pages" => {
                let names: Vec<String> = serde_json::from_str(&self.engine.page_names_json()?).map_err(|e| e.to_string())?;
                let model = self.model();
                let mut rows = Vec::new();
                for (i, n) in names.iter().enumerate() {
                    let size: Value = serde_json::from_str(&self.engine.page_size_json(i)?).map_err(|e| e.to_string())?;
                    let shapes = model["pages"][i]["shapes"].as_array().map_or(0, Vec::len);
                    rows.push(json!({ "index": i, "name": n, "width": size["w"], "height": size["h"], "shapes": shapes }));
                }
                Ok(pretty(&Value::Array(rows)))
            }
            "list_shapes" => {
                let p = self.page(a)?;
                let size: Value = serde_json::from_str(&self.engine.page_size_json(p)?).map_err(|e| e.to_string())?;
                let page_h = size["h"].as_f64().unwrap_or(0.0);
                let names: Value = serde_json::from_str(&self.engine.shape_names_json(p)?).map_err(|e| e.to_string())?;
                let model = self.model();
                let rows: Vec<Value> = model["pages"][p]["shapes"].as_array().map_or_else(Vec::new, |list| list.iter().map(|s| shape_row(s, page_h, &names)).collect());
                Ok(pretty(&Value::Array(rows)))
            }
            "export" => {
                let p = self.page(a)?;
                let format = a.get("format").and_then(Value::as_str).unwrap_or("");
                if format == "png" {
                    return self.export_png(a, p);
                }
                if format == "pptx" {
                    let shown = a.get("path").and_then(Value::as_str).filter(|s| !s.is_empty()).ok_or("a pptx export needs a path")?;
                    let full = self.inside(Some(&json!(shown)))?;
                    let bytes = self.engine.export_pptx()?;
                    if let Some(dir) = full.parent() {
                        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
                    }
                    craft_atomic::atomic_write(&full, &bytes).map_err(|e| e.to_string())?;
                    return Ok(format!("wrote {shown} ({} bytes): one slide per page, each a picture of the page, not editable shapes", bytes.len()));
                }
                let text = match format {
                    "svg" => self.engine.svg_described(p, false).ok_or("no document")??,
                    "dxf" => self.engine.export_dxf(p)?.dxf,
                    "drawio" => self.engine.export_drawio()?,
                    "excalidraw" => pretty(&self.engine.export_excalidraw(p)?),
                    "share" => self.engine.export_share_file()?.html,
                    "mermaid" => self.engine.export_mermaid(p)?.text,
                    _ => return Err("format must be svg, png, pptx, dxf, drawio, excalidraw, mermaid or share".into()),
                };
                let Some(shown) = a.get("path").and_then(Value::as_str).filter(|s| !s.is_empty()) else { return Ok(text) };
                let full = self.inside(Some(&json!(shown)))?;
                if let Some(dir) = full.parent() {
                    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
                }
                craft_atomic::atomic_write(&full, text.as_bytes()).map_err(|e| e.to_string())?;
                let notice = self.engine.export_notice(format, p).map(|n| format!(". {n}")).unwrap_or_default();
                Ok(format!("wrote {shown} ({} characters){notice}", text.encode_utf16().count()))
            }
            "draw_shape" => {
                let p = self.page(a)?;
                if self.engine.batch_active() && a.get("style").filter(|s| !s.is_null()).is_some() {
                    return Err("style is not applied inside a batch: draw without style, then style the shapes after end_batch".into());
                }
                let kinds = ["rectangle", "rounded", "ellipse", "diamond", "triangle", "textbox", "line"];
                let kind = a.get("kind").and_then(Value::as_str).and_then(|k| kinds.iter().position(|x| *x == k)).ok_or_else(|| format!("kind must be one of {}", kinds.join(", ")))?;
                let (x0, y0, x1, y1) = (num(a, "x0")?, num(a, "y0")?, num(a, "x1")?, num(a, "y1")?);
                let id = self.engine.draw(p, kind as i32, x0, y0, x1, y1)?;
                self.text_and_style(a, p, &id)?;
                Ok(pretty(&json!({ "id": id })))
            }
            "draw_path" => {
                let p = self.page(a)?;
                let points = points_of(a)?;
                let id = match a.get("kind").and_then(Value::as_str) {
                    Some("polyline") => self.engine.draw_polyline(p, &points, false)?,
                    Some("polygon") => self.engine.draw_polyline(p, &points, true)?,
                    Some("curve") => self.engine.draw_curve(p, &points)?,
                    Some("arc") => match points[..] {
                        [from, to] => self.engine.draw_arc(p, from, to, num(a, "bow")?)?,
                        _ => return Err("an arc takes two points and a bow".into()),
                    },
                    _ => return Err("kind must be one of polyline, polygon, curve, arc".into()),
                };
                self.text_and_style(a, p, &id)?;
                Ok(pretty(&json!({ "id": id })))
            }
            "edit_points" => {
                let p = self.page(a)?;
                let id = a.get("id").map(id_text).filter(|id| !id.is_empty() && !id.contains('|')).ok_or("id must be a shape id")?;
                let index = || a.get("index").and_then(Value::as_u64).ok_or("index must be a point or segment number, from 0");
                let (op, text) = match a.get("action").and_then(Value::as_str) {
                    Some("list") => return self.engine.freeform_points_json(p, &id),
                    Some("move") => (27, format!("{id}|{}|{}|{}", index()?, num(a, "x")?, num(a, "y")?)),
                    Some("insert") => (28, format!("{id}|{}|{}|{}", index()?, num(a, "x")?, num(a, "y")?)),
                    Some("delete") => (29, format!("{id}|{}", index()?)),
                    Some("bend") => (34, format!("{id}|{}|{}", index()?, num(a, "bow")?)),
                    _ => return Err("action must be one of list, move, insert, delete, bend".into()),
                };
                self.engine.page_op(op, p, 0, &text)?;
                Ok("ok".into())
            }
            "add_connector" => {
                let p = self.page(a)?;
                let (from, to) = (connector_end(a, "from")?, connector_end(a, "to")?);
                let id = self.engine.add_connector_between(p, &from, &to)?;
                Ok(pretty(&json!({ "id": id })))
            }
            "set_text" => {
                let p = self.page(a)?;
                let id = a.get("id").map(id_text).unwrap_or_default();
                let text = a.get("text").map(id_text).unwrap_or_default();
                self.engine.edit(p, 8, &format!("{id}\n{text}"), 0.0, 0.0, 0.0, 0.0, 0)?;
                Ok("ok".into())
            }
            "style_shapes" => {
                let p = self.page(a)?;
                let ids = ids_of(a)?;
                let style = a.get("style").filter(|s| !s.is_null()).cloned().unwrap_or_else(|| json!({}));
                self.engine.edit(p, 10, &format!("{}\n{style}", ids.join("\n")), 0.0, 0.0, 0.0, 0.0, 0)?;
                Ok("ok".into())
            }
            "delete_shapes" => {
                let p = self.page(a)?;
                self.engine.edit(p, 6, &ids_of(a)?.join("\n"), 0.0, 0.0, 0.0, 0.0, 0)?;
                Ok("ok".into())
            }
            "add_page" => {
                let count = self.engine.page_count().unwrap_or(0);
                let after = a.get("after").and_then(Value::as_f64).map_or(count.saturating_sub(1), |v| v.max(0.0) as usize);
                self.engine.page_op(1, after, 0, a.get("name").and_then(Value::as_str).unwrap_or(""))?;
                Ok(format!("pages: {}", self.engine.page_count().unwrap_or(0)))
            }
            "move_shapes" => {
                let p = self.page(a)?;
                let ids = ids_of(a)?;
                let (dx, dy) = (num(a, "dx")?, num(a, "dy")?);
                if ids.len() == 1 {
                    self.engine.edit(p, 2, &ids[0], dx, dy, 0.0, 0.0, 0)?;
                } else {
                    self.engine.edit(p, 5, &ids.join("\n"), dx, dy, 0.0, 0.0, 0)?;
                }
                Ok("ok".into())
            }
            "rotate_shapes" => {
                let p = self.page(a)?;
                let ids = ids_of(a)?;
                self.engine.edit(p, 11, &ids.join("\n"), num(a, "degrees")? * std::f64::consts::PI / 180.0, 0.0, 0.0, 0.0, 0)?;
                Ok("ok".into())
            }
            "flip_shapes" => {
                let p = self.page(a)?;
                let ids = ids_of(a)?;
                self.engine.edit(p, 12, &ids.join("\n"), 0.0, 0.0, 0.0, 0.0, flag(a, "vertical"))?;
                Ok("ok".into())
            }
            "align_shapes" => {
                let p = self.page(a)?;
                let modes = ["left", "center", "right", "top", "middle", "bottom"];
                let ids = ids_of(a)?;
                let m = a.get("mode").and_then(Value::as_str).and_then(|m| modes.iter().position(|x| *x == m)).ok_or("mode must be left, center, right, top, middle or bottom")?;
                self.engine.edit(p, 14, &ids.join("\n"), m as f64, 0.0, 0.0, 0.0, 0)?;
                Ok("ok".into())
            }
            "distribute_shapes" => {
                let ids = ids_of(a)?;
                if ids.len() < 3 {
                    return Err("distribute needs at least three shapes".into());
                }
                let p = self.page(a)?;
                self.engine.edit(p, 15, &ids.join("\n"), 0.0, 0.0, 0.0, 0.0, flag(a, "vertical"))?;
                Ok("ok".into())
            }
            "group_shapes" => {
                let ids = ids_of(a)?;
                if ids.len() < 2 {
                    return Err("a group needs at least two shapes".into());
                }
                let p = self.page(a)?;
                let id = self.engine.group_op(p, 0, &ids.join("\n"))?;
                Ok(pretty(&json!({ "id": id })))
            }
            "ungroup_shape" => {
                let p = self.page(a)?;
                self.engine.group_op(p, 1, &a.get("id").map(id_text).unwrap_or_default())?;
                Ok("ok".into())
            }
            "reorder_shapes" => {
                let p = self.page(a)?;
                let ids = ids_of(a)?;
                let how = a.get("how").and_then(Value::as_str).unwrap_or("");
                let op = ["front", "back", "forward", "backward"].iter().position(|x| *x == how).ok_or_else(|| format!("unknown drawing order {how}"))? as i32 + 2;
                self.engine.group_op(p, op, &ids.join("\n"))?;
                Ok("ok".into())
            }
            "shape_operation" => {
                let ids = ids_of(a)?;
                if ids.len() < 2 {
                    return Err("a shape operation needs at least two shapes".into());
                }
                let p = self.page(a)?;
                let how = a.get("how").and_then(Value::as_str).unwrap_or("");
                let op = ["union", "combine", "fragment", "intersect", "subtract", "join", "trim"].iter().position(|x| *x == how).ok_or_else(|| format!("unknown shape operation {how}"))? as i32 + 6;
                let result = self.engine.group_op(p, op, &ids.join("\n"))?;
                Ok(pretty(&serde_json::from_str::<Value>(&result).map_err(|e| e.to_string())?))
            }
            "list_connectors" => {
                let p = self.page(a)?;
                Ok(pretty(&serde_json::from_str::<Value>(&self.engine.connectors_json(p)?).map_err(|e| e.to_string())?))
            }
            "set_shape_name" => {
                let p = self.page(a)?;
                let id = a.get("id").map(id_text).unwrap_or_default();
                self.engine.page_op(40, p, 0, &format!("{id}|{}", a.get("name").map(id_text).unwrap_or_default()))?;
                let names: Value = serde_json::from_str(&self.engine.shape_names_json(p)?).map_err(|e| e.to_string())?;
                Ok(pretty(&json!({ "name": names[&id].as_str().unwrap_or("") })))
            }
            "set_alt_text" => {
                let p = self.page(a)?;
                self.engine.page_op(39, p, 0, &format!("{}|{}", a.get("id").map(id_text).unwrap_or_default(), a.get("text").map(id_text).unwrap_or_default()))?;
                Ok("ok".into())
            }
            "set_hyperlinks" => {
                let links = a.get("links").filter(|l| l.is_array()).ok_or("links must be a list")?;
                let p = self.page(a)?;
                let id = a.get("id").map(id_text).unwrap_or_default();
                self.engine.page_op(19, p, 0, &format!("{id}|{links}"))?;
                let now: Vec<Value> = serde_json::from_str(&self.engine.hyperlinks_json(p, &id)?).map_err(|e| e.to_string())?;
                Ok(format!("{} link(s)", now.len()))
            }
            "set_shape_data" => {
                let p = self.page(a)?;
                let id = a.get("id").map(id_text).unwrap_or_default();
                let name = a.get("name").cloned().unwrap_or(Value::Null);
                let label = match a.get("label") {
                    Some(Value::String(s)) if !s.is_empty() => json!(s),
                    _ => name.clone(),
                };
                let row = json!({ "name": name, "label": label, "value": a.get("value").map(id_text).unwrap_or_default(), "prompt": "", "format": "", "type": a.get("type").cloned().filter(|t| !t.is_null()).unwrap_or(json!(0)), "invisible": false });
                self.engine.edit(p, 17, &format!("{id}\n{row}"), 0.0, 0.0, 0.0, 0.0, 0)?;
                Ok("ok".into())
            }
            "set_page_size" => {
                let (w, h) = (num(a, "width")?, num(a, "height")?);
                if w <= 0.0 || h <= 0.0 {
                    return Err("the size must be positive".into());
                }
                let p = self.page(a)?;
                self.engine.page_op(6, p, 0, &format!("{},{}", js_num(w), js_num(h)))?;
                Ok("ok".into())
            }
            "rename_page" => {
                let p = self.page(a)?;
                self.engine.page_op(3, p, 0, &a.get("name").map(id_text).unwrap_or_default())?;
                Ok("ok".into())
            }
            "duplicate_page" => {
                let p = self.page(a)?;
                self.engine.page_op(5, p, 0, "")?;
                Ok(format!("pages: {}", self.engine.page_count().unwrap_or(0)))
            }
            "delete_page" => {
                if self.engine.page_count().unwrap_or(0) < 2 {
                    return Err("the last page cannot be deleted".into());
                }
                let p = self.page(a)?;
                self.engine.page_op(2, p, 0, "")?;
                Ok(format!("pages: {}", self.engine.page_count().unwrap_or(0)))
            }
            "add_layer" => {
                let p = self.page(a)?;
                self.engine.page_op(7, p, 0, &a.get("name").map(id_text).unwrap_or_default())?;
                Ok("ok".into())
            }
            "list_layers" => {
                let p = self.page(a)?;
                let model = self.model();
                let rows: Vec<Value> = model["pages"][p]["layers"].as_array().map_or_else(Vec::new, |l| {
                    l.iter().enumerate().map(|(index, l)| json!({ "index": index, "name": l["name"], "visible": truthy(&l["visible"]), "print": l["print"] != json!(false), "locked": truthy(&l["locked"]) })).collect()
                });
                Ok(pretty(&Value::Array(rows)))
            }
            "set_layer" => {
                let p = self.page(a)?;
                let at = self.layer_index(p, a.get("layer"))?;
                let mut changed = false;
                let tri = |k: &str, changed: &mut bool| match a.get(k) {
                    Some(v) if !v.is_null() => {
                        *changed = true;
                        if truthy(v) { "1" } else { "0" }
                    }
                    _ => "",
                };
                let (visible, print, locked) = (tri("visible", &mut changed), tri("print", &mut changed), tri("locked", &mut changed));
                let name = match a.get("newName") {
                    Some(v) if !v.is_null() => {
                        changed = true;
                        id_text(v)
                    }
                    _ => String::new(),
                };
                if changed {
                    self.engine.page_op(8, p, at, &format!("{name}|{visible}|{print}|{locked}"))?;
                }
                if let Some(color) = a.get("color").filter(|c| !c.is_null()) {
                    self.engine.page_op(10, p, at, &id_text(color))?;
                }
                Ok("ok".into())
            }
            "assign_layer" => {
                let p = self.page(a)?;
                let ids = ids_of(a)?;
                let at = self.layer_index(p, a.get("layer"))?;
                let member = a.get("member") != Some(&json!(false));
                self.engine.edit(p, 16, &ids.join("\n"), at as f64, 0.0, 0.0, 0.0, member as i32)?;
                Ok("ok".into())
            }
            "delete_layer" => {
                let p = self.page(a)?;
                let at = self.layer_index(p, a.get("layer"))?;
                self.engine.page_op(9, p, at, "")?;
                Ok("ok".into())
            }
            "list_themes" => {
                let t: Value = serde_json::from_str(&self.engine.themes_json()?).map_err(|e| e.to_string())?;
                let themes: Vec<Value> = t["themes"].as_array().map_or_else(Vec::new, |l| l.iter().map(|x| json!({ "name": x["name"], "accents": x["accents"], "fonts": x["fonts"] })).collect());
                Ok(pretty(&json!({ "current": t["current"], "variant": t["variant"], "themes": themes })))
            }
            "apply_theme" => {
                let name = a.get("name").map(id_text).unwrap_or_default();
                if a.get("page").is_none() {
                    self.engine.page_op(30, 0, 0, &name)?;
                } else {
                    let p = self.page(a)?;
                    self.engine.page_op(32, p, 0, &name)?;
                }
                let t: Value = serde_json::from_str(&self.engine.themes_json()?).map_err(|e| e.to_string())?;
                Ok(format!("theme {}", if t["current"].is_null() { "null".to_string() } else { id_text(&t["current"]) }))
            }
            "open_stencil" => {
                let st = match a.get("path").filter(|p| truthy(p)) {
                    Some(path) => {
                        let bytes = std::fs::read(self.inside(Some(path))?).map_err(|e| e.to_string())?;
                        self.engine.stencil_open(bytes)?
                    }
                    None => self.engine.stencil_builtin()?,
                };
                let st: Value = serde_json::from_str(&st).map_err(|e| e.to_string())?;
                let masters: Vec<Value> = st["masters"].as_array().map_or_else(Vec::new, |l| l.iter().map(|m| json!({ "id": m["id"], "name": m["name"] })).collect());
                let mut answer = json!({ "stencil": st["index"], "masters": masters });
                if st["converted"].is_string() {
                    answer["converted"] = st["converted"].clone();
                }
                Ok(pretty(&answer))
            }
            "save_to_stencil" => {
                // an SVG file instead of shapes of the drawing: no drawing is needed
                let svg = match a.get("svg").filter(|v| !v.is_null()) {
                    Some(shown) => {
                        let file = self.inside(Some(shown))?;
                        let stem = file.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                        Some((std::fs::read(&file).map_err(|e| e.to_string())?, stem))
                    }
                    None => None,
                };
                let p = if svg.is_some() { 0 } else { self.page(a)? };
                let full = self.inside(a.get("path"))?;
                let ending = full.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).unwrap_or_default();
                if ending != "vssx" && ending != "vssm" {
                    return Err("the file name must end in .vssx".into());
                }
                let ids: Vec<String> = a.get("ids").and_then(Value::as_array).map(|list| list.iter().map(id_text).collect()).unwrap_or_default();
                let name = a.get("name").and_then(Value::as_str).filter(|n| !n.is_empty()).map(str::to_string).or_else(|| svg.as_ref().map(|s| s.1.clone())).unwrap_or_else(|| "Master".to_string());
                let opened = if full.exists() {
                    let bytes = std::fs::read(&full).map_err(|e| e.to_string())?;
                    // an old binary or XML stencil is converted when read; it is never written over
                    if !bytes.is_empty() && !bytes.starts_with(b"PK") {
                        return Err("this stencil is in an old format; give the new .vssx file another name".into());
                    }
                    self.engine.stencil_open(bytes)?
                } else {
                    self.engine.stencil_new()?
                };
                let opened: Value = serde_json::from_str(&opened).map_err(|e| e.to_string())?;
                let index = opened["index"].as_u64().ok_or("no such stencil")? as usize;
                let added = match &svg {
                    Some((bytes, _)) => self.engine.stencil_add_svg(index, bytes, &name),
                    None => self.engine.stencil_add_master(index, p, &ids, &name),
                };
                let added = added.and_then(|added| Ok((added, self.engine.stencil_export(index)?)));
                self.engine.stencil_close(index);
                let (added, bytes) = added?;
                if let Some(dir) = full.parent() {
                    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
                }
                craft_atomic::atomic_write(&full, &bytes).map_err(|e| e.to_string())?;
                let added: Value = serde_json::from_str(&added).map_err(|e| e.to_string())?;
                let mut answer = json!({ "saved": a["path"], "master": added["id"], "name": added["name"], "masters": added["masters"].as_array().map_or(0, Vec::len) });
                if added["notes"].as_array().is_some_and(|notes| !notes.is_empty()) {
                    answer["notes"] = added["notes"].clone();
                }
                Ok(pretty(&answer))
            }
            "edit_stencil" => {
                let full = self.inside(a.get("path"))?;
                let ending = full.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).unwrap_or_default();
                if ending != "vssx" && ending != "vssm" {
                    return Err("only a .vssx stencil can be changed".into());
                }
                let what = a.get("change").and_then(Value::as_str).unwrap_or("");
                if !["rename", "delete", "duplicate", "move", "to_drawing", "from_drawing"].contains(&what) {
                    return Err("change must be rename, delete, duplicate, move, to_drawing or from_drawing".into());
                }
                let master = a.get("master").map(id_text).unwrap_or_default();
                // a master edited as a drawing of its own: written out, changed with the drawing tools, read back
                let drawing = match what {
                    "to_drawing" | "from_drawing" => {
                        let file = self.inside(a.get("drawing"))?;
                        if !file.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("vsdx")) {
                            return Err("\"drawing\" is a .vsdx file name".into());
                        }
                        Some(file)
                    }
                    _ => None,
                };
                let arg = match what {
                    "rename" => a.get("name").and_then(Value::as_str).unwrap_or("").to_string(),
                    "move" => a.get("to").and_then(Value::as_u64).ok_or("give the place to move to as \"to\", 0 for the first")?.to_string(),
                    _ => String::new(),
                };
                let read = match (what, &drawing) {
                    ("from_drawing", Some(file)) => Some(std::fs::read(file).map_err(|e| e.to_string())?),
                    _ => None,
                };
                let opened: Value = serde_json::from_str(&self.engine.stencil_open(std::fs::read(&full).map_err(|e| e.to_string())?)?).map_err(|e| e.to_string())?;
                let index = opened["index"].as_u64().ok_or("no such stencil")? as usize;
                if let ("to_drawing", Some(file)) = (what, &drawing) {
                    let bytes = self.engine.stencil_master_drawing(index, &master);
                    self.engine.stencil_close(index);
                    craft_atomic::atomic_write(file, &bytes?).map_err(|e| e.to_string())?;
                    return Ok(format!("Wrote the master as {}. Open it, change it, save it, then call edit_stencil with from_drawing.", file.display()));
                }
                let changed = match &read {
                    Some(bytes) => self.engine.stencil_save_master(index, &master, bytes),
                    None => self.engine.stencil_change(index, what, &master, &arg),
                };
                let changed = changed.and_then(|changed| Ok((changed, self.engine.stencil_export(index)?)));
                self.engine.stencil_close(index);
                let (changed, bytes) = changed?;
                craft_atomic::atomic_write(&full, &bytes).map_err(|e| e.to_string())?;
                Ok(pretty(&serde_json::from_str::<Value>(&changed).map_err(|e| e.to_string())?))
            }
            "drop_master" => {
                let p = self.page(a)?;
                let stencil = a.get("stencil").and_then(Value::as_u64).ok_or("no such stencil")? as usize;
                let master = a.get("master").map(id_text).unwrap_or_default();
                let id = self.engine.stencil_drop(p, stencil, &master, num(a, "x")?, num(a, "y")?)?;
                Ok(pretty(&json!({ "id": id })))
            }
            "insert_picture" => {
                let p = self.page(a)?;
                let bytes = std::fs::read(self.inside(a.get("path"))?).map_err(|e| e.to_string())?;
                let (x0, y0, x1, y1) = (num(a, "x0")?, num(a, "y0")?, num(a, "x1")?, num(a, "y1")?);
                let id = match a.get("as").and_then(Value::as_str) {
                    Some("shapes") => self.engine.insert_svg_shapes(p, &bytes, x0, y0, x1, y1)?,
                    None | Some("picture") => self.engine.insert_picture(p, &bytes, x0, y0, x1, y1)?,
                    Some(other) => return Err(format!("\"as\" is picture or shapes, not {other}")),
                };
                let mut answer = json!({ "id": id });
                if let Some(notice) = self.engine.take_picture_notice() {
                    answer["notes"] = json!(notice);
                }
                Ok(pretty(&answer))
            }
            "check_diagram" => {
                let all = a.get("allPages").is_some_and(truthy);
                let count = self.engine.page_count().unwrap_or(0);
                let pages: Vec<usize> = if all { (0..count).collect() } else { vec![self.page(a)?] };
                let model = self.model();
                let alt = a.get("altText").is_some_and(truthy);
                let mut issues = Vec::new();
                for &p in &pages {
                    let size: Value = serde_json::from_str(&self.engine.page_size_json(p)?).map_err(|e| e.to_string())?;
                    let size = size["w"].as_f64().zip(size["h"].as_f64());
                    for mut i in layoutcraft_engine::check::check_page(&model, p, size, alt) {
                        i.page = Some(p);
                        issues.push(i);
                    }
                }
                if let Some(csv) = a.get("csv").filter(|c| !c.is_null()) {
                    let names: Vec<String> = model["pages"].as_array().map_or_else(Vec::new, |l| l.iter().enumerate().map(|(k, q)| q["name"].as_str().filter(|n| !n.is_empty()).map_or_else(|| format!("Page-{}", k + 1), str::to_string)).collect());
                    let text = format!("\u{feff}{}", layoutcraft_engine::check::issues_to_csv(&issues, &names));
                    std::fs::write(self.inside(Some(csv))?, text).map_err(|e| e.to_string())?;
                }
                let rows: Vec<Value> = issues
                    .iter()
                    .map(|i| {
                        let mut o = serde_json::Map::new();
                        o.insert("kind".into(), json!(i.kind));
                        o.insert("id".into(), json!(i.id));
                        o.insert("message".into(), json!(i.message));
                        if let Some(f) = &i.fix {
                            o.insert("fix".into(), json!(f));
                        }
                        if all {
                            o.insert("page".into(), json!(i.page));
                        }
                        Value::Object(o)
                    })
                    .collect();
                Ok(pretty(&Value::Array(rows)))
            }
            "compare_files" => {
                let load = |p: Option<&Value>| -> Result<Engine, String> {
                    let full = self.inside(p)?;
                    let bytes = std::fs::read(&full).map_err(|e| e.to_string())?;
                    let mut e = Engine::new();
                    match full.extension().and_then(|x| x.to_str()).map(str::to_ascii_lowercase).as_deref() {
                        Some("drawio") => {
                            e.new_blank(11.0, 8.5, false, "Page-1")?;
                            e.import_drawio(&bytes)?;
                        }
                        Some("excalidraw") => {
                            e.new_blank(11.0, 8.5, false, "Page-1")?;
                            e.import_excalidraw(&String::from_utf8_lossy(&bytes))?;
                        }
                        Some("dxf") => {
                            e.import_dxf(&bytes)?;
                        }
                        Some("json") => {
                            e.open_model_json(&bytes)?;
                        }
                        _ => e.open(bytes)?,
                    }
                    Ok(e)
                };
                let (new, old) = (load(a.get("file"))?, load(a.get("other"))?);
                let diffs = new.compare_with(&old)?;
                if let Some(csv) = a.get("csv").filter(|c| !c.is_null()) {
                    std::fs::write(self.inside(Some(csv))?, format!("\u{feff}{}", layoutcraft_engine::compare::diffs_to_csv(&diffs))).map_err(|e| e.to_string())?;
                }
                let rows: Vec<Value> = diffs.iter().map(|d| json!({ "page": d.page, "pageName": d.page_name, "kind": d.kind, "what": d.what, "id": d.id, "label": d.label, "detail": d.detail })).collect();
                Ok(pretty(&Value::Array(rows)))
            }
            "open_and_repair" => {
                let full = self.inside(a.get("path"))?;
                let bytes = std::fs::read(&full).map_err(|e| e.to_string())?;
                let extension = full.extension().and_then(|x| x.to_str()).map(str::to_ascii_lowercase);
                let report: Value = serde_json::from_str(&self.engine.open_repaired(bytes, extension.as_deref())?).map_err(|e| e.to_string())?;
                Ok(pretty(&report))
            }
            "import_dot" => {
                let text = match (a.get("text").and_then(Value::as_str), a.get("path")) {
                    (Some(text), None) => text.to_string(),
                    (None, Some(path)) => std::fs::read_to_string(self.inside(Some(path))?).map_err(|e| format!("could not read the text: {e}"))?,
                    _ => return Err("give the graph as either `text` or `path`".into()),
                };
                let name = a.get("name").and_then(Value::as_str).filter(|n| !n.trim().is_empty()).unwrap_or("Graph");
                Ok(pretty(&self.engine.import_dot(&text, name)?.to_json()))
            }
            "import_graphml" => {
                let text = match (a.get("text").and_then(Value::as_str), a.get("path")) {
                    (Some(text), None) => text.to_string(),
                    (None, Some(path)) => std::fs::read_to_string(self.inside(Some(path))?).map_err(|e| format!("could not read the text: {e}"))?,
                    _ => return Err("give the graph as either `text` or `path`".into()),
                };
                let name = a.get("name").and_then(Value::as_str).filter(|n| !n.trim().is_empty()).unwrap_or("Graph");
                Ok(pretty(&self.engine.import_graphml(&text, name)?.to_json()))
            }
            "import_bpmn" => {
                let full = self.inside(a.get("path"))?;
                if !full.extension().and_then(|x| x.to_str()).is_some_and(|x| x.eq_ignore_ascii_case("bpmn") || x.eq_ignore_ascii_case("bpm")) {
                    return Err("give a .bpmn or .bpm file".into());
                }
                let bytes = std::fs::read(&full).map_err(|e| format!("could not read the file: {e}"))?;
                let stem = full.file_stem().and_then(|x| x.to_str()).unwrap_or("BPMN");
                let name = a.get("name").and_then(Value::as_str).filter(|n| !n.trim().is_empty()).unwrap_or(stem);
                Ok(pretty(&self.engine.import_bpmn(&bytes, name)?.to_json()))
            }
            "check_bpmn" => {
                let issues = self.engine.check_bpmn(self.page(a)?)?;
                Ok(pretty(&Value::Array(issues.iter().map(|i| i.to_json()).collect())))
            }
            "export_bpmn" => {
                let shown = a.get("path").and_then(Value::as_str).filter(|s| !s.is_empty()).ok_or("an export needs a path")?;
                if !shown.to_ascii_lowercase().ends_with(".bpmn") {
                    return Err("the file must end in .bpmn".into());
                }
                let full = self.inside(Some(&json!(shown)))?;
                let made = self.engine.export_bpmn(self.page(a)?)?;
                if let Some(dir) = full.parent() {
                    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
                }
                craft_atomic::atomic_write(&full, made.text.as_bytes()).map_err(|e| e.to_string())?;
                Ok(pretty(&json!({"path": shown, "bytes": made.text.len(), "notes": made.notes})))
            }
            "import_mermaid" => {
                let text = match (a.get("text").and_then(Value::as_str), a.get("path")) {
                    (Some(text), None) => text.to_string(),
                    (None, Some(path)) => std::fs::read_to_string(self.inside(Some(path))?).map_err(|e| format!("could not read the text: {e}"))?,
                    _ => return Err("give the diagram as either `text` or `path`".into()),
                };
                let name = a.get("name").and_then(Value::as_str).filter(|n| !n.trim().is_empty()).unwrap_or("Mermaid");
                Ok(pretty(&self.engine.import_mermaid(&text, name)?.to_json()))
            }
            "import_table" => {
                let text = match (a.get("csv").and_then(Value::as_str), a.get("path")) {
                    (Some(text), None) => text.to_string(),
                    (None, Some(path)) => std::fs::read_to_string(self.inside(Some(path))?).map_err(|e| format!("could not read the table: {e}"))?,
                    _ => return Err("give the table as either `path` or `csv`".into()),
                };
                let spec = layoutcraft_engine::table_import::TableSpec::from_json(&json!({
                    "idColumn": a.get("idColumn"), "labelColumn": a.get("labelColumn"), "parentColumn": a.get("parentColumn"), "hasHeader": a.get("hasHeader"), "delimiter": a.get("delimiter"),
                }).to_string())?;
                if a.get("preview").is_some_and(truthy) {
                    return Ok(pretty(&layoutcraft_engine::table_import::preview(&text, &spec)?.to_json()));
                }
                let p = self.page(a)?;
                Ok(pretty(&self.engine.import_table(p, &text, &spec)?.to_json()))
            }
            "link_data" => {
                let text = match (a.get("csv").and_then(Value::as_str), a.get("path")) {
                    (Some(text), None) => text.to_string(),
                    (None, Some(path)) => std::fs::read_to_string(self.inside(Some(path))?).map_err(|e| format!("could not read the table: {e}"))?,
                    _ => return Err("give the table as either `path` or `csv`".into()),
                };
                let table = layoutcraft_engine::table_import::parse_csv(&text, None)?;
                let key = a.get("keyColumn").and_then(Value::as_str).ok_or("keyColumn is the name of the table column that holds the key")?;
                let field = a.get("matchField").and_then(Value::as_str).filter(|f| !f.is_empty());
                let ids = if a.get("ids").is_some() { ids_of(a)? } else { Vec::new() };
                let p = self.page(a)?;
                let report = self.engine.link_data(p, &table, key, field, a.get("overwrite").is_some_and(truthy), &ids)?;
                Ok(pretty(&json!({ "linked": report.linked, "written": report.written, "keptHandTyped": report.kept, "unmatchedShapes": report.unmatched_shapes, "unmatchedRows": report.unmatched_rows })))
            }
            "validate_package" => {
                let bytes = std::fs::read(self.inside(a.get("path"))?).map_err(|e| e.to_string())?;
                let report: Value = serde_json::from_str(&Engine::validate_package(&bytes)).map_err(|e| e.to_string())?;
                Ok(pretty(&report))
            }
            "inventory" => {
                let all = a.get("allPages").is_some_and(truthy);
                let names: Vec<String> = serde_json::from_str(&self.engine.page_names_json()?).map_err(|e| e.to_string())?;
                let model = self.model();
                let p = if all { 0 } else { self.page(a)? };
                let (rows, data_cols) = layoutcraft_engine::inventory::inventory_data(&model, &names, p, all);
                let columns: Vec<String> = match a.get("columns") {
                    None => ["page", "id", "text"].iter().map(|s| s.to_string()).chain(data_cols.iter().map(|c| c.key.clone())).collect(),
                    Some(list) => list.as_array().map_or_else(Vec::new, |l| l.iter().map(id_text).collect()),
                };
                if let Some(csv) = a.get("csv").filter(|c| !c.is_null()) {
                    std::fs::write(self.inside(Some(csv))?, format!("\u{feff}{}", layoutcraft_engine::inventory::inventory_csv(&model, &names, p, &columns, all))).map_err(|e| e.to_string())?;
                }
                let cols: Vec<Value> = columns.iter().map(|k| json!({ "key": k, "label": layoutcraft_engine::inventory::label(&data_cols, k) })).collect();
                let table: Vec<Value> = rows
                    .iter()
                    .map(|r| Value::Array(columns.iter().map(|k| match k.as_str() { "id" => r.id.clone(), other => json!(layoutcraft_engine::inventory::cell(r, other)) }).collect()))
                    .collect();
                Ok(pretty(&json!({ "columns": cols, "rows": table })))
            }
            "find_shapes" => {
                let query = a.get("query").map(id_text);
                if query.as_deref().is_none_or(str::is_empty) && a.get("dataName").is_none() {
                    return Err("give a query or a dataName".into());
                }
                if a.get("dataValue").is_some() && a.get("dataName").is_none() {
                    return Err("dataValue needs a dataName".into());
                }
                let q = query.unwrap_or_default().to_lowercase();
                let same = |x: &Value, y: &str| js_lower(x) == y.to_lowercase();
                let count = self.engine.page_count().unwrap_or(0);
                let pages: Vec<usize> = if a.get("allPages").is_some_and(truthy) { (0..count).collect() } else { vec![self.page(a)?] };
                let model = self.model();
                let mut out = Vec::new();
                for p in pages {
                    let size: Value = serde_json::from_str(&self.engine.page_size_json(p)?).map_err(|e| e.to_string())?;
                    let names: Value = serde_json::from_str(&self.engine.shape_names_json(p)?).map_err(|e| e.to_string())?;
                    for s in model["pages"][p]["shapes"].as_array().cloned().unwrap_or_default() {
                        let row = shape_row(&s, size["h"].as_f64().unwrap_or(0.0), &names);
                        let data = s["data"].as_array().cloned().unwrap_or_default();
                        let hay = [row["text"].clone(), row["altText"].clone(), row["name"].clone()].into_iter().chain(data.iter().map(|d| d["value"].clone()));
                        let text_hit = q.is_empty() || hay.into_iter().any(|v| js_lower(&v).contains(&q));
                        let data_hit = match a.get("dataName") {
                            None => true,
                            Some(n) => {
                                let n = id_text(n);
                                data.iter().any(|d| same(&d["name"], &n) && a.get("dataValue").is_none_or(|v| same(&d["value"], &id_text(v))))
                            }
                        };
                        if text_hit && data_hit {
                            let mut o = serde_json::Map::new();
                            o.insert("page".into(), json!(p));
                            o.extend(row.as_object().cloned().unwrap_or_default());
                            out.push(Value::Object(o));
                        }
                    }
                }
                Ok(pretty(&Value::Array(out)))
            }
            "add_border" => {
                let styles = layoutcraft_engine::borders::BORDER_STYLES;
                let style = a.get("style").map(id_text).unwrap_or_else(|| "undefined".into());
                if !styles.iter().any(|(n, _)| *n == style) {
                    return Err(format!("unknown border style: {style} (one of {})", styles.iter().map(|(n, _)| *n).collect::<Vec<_>>().join(", ")));
                }
                let p = self.page(a)?;
                let id = self.engine.apply_border(p, &style, &a.get("title").map(id_text).unwrap_or_default())?;
                Ok(pretty(&json!({ "backgroundPage": id })))
            }
            "remove_border" => {
                let p = self.page(a)?;
                self.engine.remove_border(p)?;
                Ok("ok".into())
            }
            "shape_parts" => {
                let p = self.page(a)?;
                let id = a.get("id").map(id_text).unwrap_or_default();
                let parts: Value = serde_json::from_str(&self.engine.shape_parts_json(p, &id)?).map_err(|e| e.to_string())?;
                Ok(pretty(&json!({ "id": id, "parts": parts })))
            }
            "get_page" => {
                let p = self.page(a)?;
                let size: Value = serde_json::from_str(&self.engine.page_size_json(p)?).map_err(|e| e.to_string())?;
                let names: Vec<String> = serde_json::from_str(&self.engine.page_names_json()?).map_err(|e| e.to_string())?;
                let model = self.model();
                let pg = &model["pages"][p];
                let bg: Value = serde_json::from_str(&self.engine.background_info_json()?).map_err(|e| e.to_string())?;
                let assigned = bg["assigned"][p].clone();
                let background = if truthy(&assigned) {
                    let name = bg["backgrounds"].as_array().and_then(|l| l.iter().find(|b| b["id"] == assigned)).map_or(Value::Null, |b| b["name"].clone());
                    json!({ "id": assigned, "name": name })
                } else {
                    Value::Null
                };
                let layers: Vec<Value> = pg["layers"].as_array().map_or_else(Vec::new, |l| l.iter().map(|l| json!({ "name": l["name"], "visible": l["visible"] != json!(false), "locked": truthy(&l["locked"]) })).collect());
                Ok(pretty(&json!({ "index": p, "name": names[p], "width": size["w"], "height": size["h"], "shapes": pg["shapes"].as_array().map_or(0, Vec::len), "connectors": pg["connectors"].as_array().map_or(0, Vec::len), "layers": layers, "background": background })))
            }
            "apply_quick_style" => {
                let p = self.page(a)?;
                let ids = ids_of(a)?;
                let styles: Value = serde_json::from_str(&self.engine.quick_styles_json()).map_err(|e| e.to_string())?;
                let names: Vec<&str> = styles.as_array().map_or_else(Vec::new, |list| list.iter().filter_map(|s| s["name"].as_str()).collect());
                let want = a.get("style").map(id_text).unwrap_or_default();
                let index = names.iter().position(|n| n.eq_ignore_ascii_case(&want)).ok_or_else(|| format!("unknown quick style: {want} (one of {})", names.join(", ")))?;
                self.engine.apply_quick_style(p, &ids, index)?;
                Ok(format!("applied the {} quick style", names[index]))
            }
            "set_connector_ends" => {
                // the ranges of the BeginArrow / EndArrow and BeginArrowSize / EndArrowSize cells (Visio ShapeSheet reference)
                let mut ends = self.engine.connector_ends();
                for (key, value, max) in [("beginArrow", &mut ends.begin, 45), ("endArrow", &mut ends.end, 45), ("beginSize", &mut ends.begin_size, 6), ("endSize", &mut ends.end_size, 6)] {
                    if let Some(given) = a.get(key).filter(|v| !v.is_null()) {
                        *value = given.as_u64().filter(|n| *n <= max).ok_or_else(|| format!("{key} must be a whole number from 0 to {max}"))? as u32;
                    }
                }
                self.engine.set_connector_ends(ends);
                Ok(pretty(&json!({ "beginArrow": ends.begin, "endArrow": ends.end, "beginSize": ends.begin_size, "endSize": ends.end_size })))
            }
            "reverse_connector" => {
                let p = self.page(a)?;
                let id = a.get("id").map(id_text).ok_or("id is required")?;
                self.engine.reverse_ends(p, &id)?;
                Ok("ok".into())
            }
            "document_properties" => {
                const KEYS: [&str; 8] = ["title", "subject", "creator", "keywords", "description", "category", "manager", "company"];
                let mut props: Value = serde_json::from_str(&self.engine.doc_props_json()?).map_err(|e| e.to_string())?;
                let mut changed = false;
                for key in KEYS {
                    if let Some(given) = a.get(key).filter(|v| !v.is_null()) {
                        props[key] = Value::String(given.as_str().ok_or_else(|| format!("{key} must be text"))?.to_string());
                        changed = true;
                    }
                }
                if changed {
                    self.engine.page_op(11, 0, 0, &props.to_string())?;
                }
                Ok(pretty(&serde_json::from_str::<Value>(&self.engine.doc_props_json()?).map_err(|e| e.to_string())?))
            }
            "set_connector_route" => {
                let p = self.page(a)?;
                let mode = required_text(a, "mode")?;
                let pinned = match mode.as_str() {
                    "keep" => true,
                    "auto" => false,
                    _ => return Err("mode must be \"keep\" or \"auto\"".into()),
                };
                // no ids: every connector of the page
                let ids = if a.get("ids").is_some_and(|v| !v.is_null()) { ids_of(a)? } else { Vec::new() };
                let changed = self.engine.set_connectors_route_pinned(p, &ids, pinned)?;
                Ok(pretty(&json!({ "changed": changed })))
            }
            "move_connector_segment" => {
                let p = self.page(a)?;
                let id = required_text(a, "id")?;
                let segment = a.get("segment").and_then(Value::as_u64).ok_or("segment is required (0 = the first segment of the route)")? as usize;
                let offset = a.get("offset").and_then(Value::as_f64).ok_or("offset is required (inches)")?;
                self.engine.connector_move_segment(p, &id, segment, offset)?;
                Ok("ok".into())
            }
            "insert_container" => {
                let p = self.page(a)?;
                let id = self.engine.insert_container(p, &ids_of(a)?)?;
                Ok(pretty(&json!({ "id": id })))
            }
            "create_list" => {
                let p = self.page(a)?;
                let direction = match a.get("direction").and_then(Value::as_str).unwrap_or("down") {
                    "right" => 0,
                    "left" => 1,
                    "down" => 2,
                    "up" => 3,
                    _ => return Err("direction must be right, left, down or up".into()),
                };
                let id = self.engine.list_create(p, &ids_of(a)?, direction)?;
                Ok(pretty(&json!({ "id": id })))
            }
            "create_table" => {
                let p = self.page(a)?;
                let count = |key: &str| a.get(key).and_then(Value::as_u64).filter(|n| *n >= 1).map(|n| n as usize).ok_or_else(|| format!("{key} must be a whole number of at least 1"));
                let texts: Vec<Vec<String>> = a
                    .get("cells")
                    .and_then(Value::as_array)
                    .map(|rows| rows.iter().map(|row| row.as_array().map_or_else(Vec::new, |cells| cells.iter().map(id_text).collect())).collect())
                    .unwrap_or_default();
                let id = self.engine.table_create(
                    p,
                    num(a, "left")?,
                    num(a, "top")?,
                    count("rows")?,
                    count("columns")?,
                    num(a, "cellWidth").unwrap_or(1.5),
                    num(a, "cellHeight").unwrap_or(0.4),
                    a.get("header").and_then(Value::as_bool).unwrap_or(true),
                    &texts,
                )?;
                Ok(pretty(&json!({ "id": id })))
            }
            "set_line_jumps" => {
                let p = self.page(a)?;
                let mut jump = self.engine.line_jump(p)?;
                if let Some(code) = a.get("code") {
                    jump.code = code.as_i64().ok_or("code is a whole number from 0 to 7")? as i32;
                }
                if let Some(style) = a.get("style") {
                    jump.style = style.as_i64().ok_or("style is a whole number from 0 to 8")? as i32;
                }
                if let Some(x) = a.get("factorX") {
                    jump.factor_x = x.as_f64().ok_or("factorX is a number from 0.1 to 10")?;
                }
                if let Some(y) = a.get("factorY") {
                    jump.factor_y = y.as_f64().ok_or("factorY is a number from 0.1 to 10")?;
                }
                if a.get("code").is_some() || a.get("style").is_some() || a.get("factorX").is_some() || a.get("factorY").is_some() {
                    self.engine.set_line_jump(p, &jump)?;
                }
                Ok(pretty(&json!({ "code": jump.code, "style": jump.style, "factorX": jump.factor_x, "factorY": jump.factor_y })))
            }
            "shape_tip" => {
                let p = self.page(a)?;
                let shape = required_text(a, "shape")?;
                if let Some(text) = a.get("text").filter(|v| !v.is_null()) {
                    let text = text.as_str().ok_or("text must be text")?;
                    self.engine.page_op(46, p, 0, &format!("{shape}|{text}"))?;
                }
                let tip = self.engine.shape_tip(p, &shape)?;
                Ok(pretty(&json!({ "shape": shape, "tip": tip })))
            }
            "layout_page" => {
                let p = self.page(a)?;
                let ids = if a.get("ids").is_some() { ids_of(a)? } else { Vec::new() };
                let down = match a.get("direction").and_then(Value::as_str).unwrap_or("down") {
                    "down" => true,
                    "right" => false,
                    _ => return Err("direction must be down or right".into()),
                };
                let spacing = match a.get("spacing").and_then(Value::as_str).unwrap_or("normal") {
                    "tight" => 0,
                    "normal" => 1,
                    "loose" => 2,
                    _ => return Err("spacing must be tight, normal or loose".into()),
                };
                if a.get("preview").and_then(Value::as_bool).unwrap_or(false) {
                    let moves = self.engine.layout_plan(p, &ids, down, spacing)?;
                    let list: Vec<Value> = moves.iter().map(|m| json!({ "id": m.id, "dx": inch(m.dx), "dy": inch(m.dy) })).collect();
                    return Ok(pretty(&json!({ "moves": list, "applied": false })));
                }
                let moved = self.engine.layout_apply(p, &ids, down, spacing)?;
                Ok(pretty(&json!({ "moved": moved, "applied": true })))
            }
            "fit_container" => {
                let p = self.page(a)?;
                self.engine.fit_container(p, &required_text(a, "id")?)?;
                Ok("ok".into())
            }
            "container_settings" => {
                let p = self.page(a)?;
                let id = required_text(a, "id")?;
                self.engine.container_settings(p, &id).ok_or_else(|| format!("shape {id} is not a container"))?;
                let given = |key: &str| a.get(key).filter(|v| !v.is_null());
                let margin = given("margin").map(|v| v.as_f64().filter(|m| (0.0..=5.0).contains(m)).ok_or("margin must be a number of inches from 0 to 5")).transpose()?;
                let grows = given("growAsNeeded").map(|v| v.as_bool().ok_or("growAsNeeded must be true or false")).transpose()?;
                let locked = given("lockMembership").map(|v| v.as_bool().ok_or("lockMembership must be true or false")).transpose()?;
                // the changes of one call are one undo step
                let depth = self.engine.undo_depth();
                let changed = (|| -> Result<(), String> {
                    if let Some(margin) = margin {
                        self.engine.set_container_margin(p, &id, margin)?;
                    }
                    if let Some(grows) = grows {
                        self.engine.set_container_resize(p, &id, grows)?;
                    }
                    if let Some(locked) = locked {
                        self.engine.set_container_lock(p, &id, locked)?;
                    }
                    Ok(())
                })();
                if let Err(error) = changed {
                    while self.engine.undo_depth() > depth && self.engine.undo()? {}
                    return Err(error);
                }
                self.engine.collapse_history(depth);
                let (margin, grows) = self.engine.container_settings(p, &id).ok_or("the container is gone")?;
                let members = self.engine.container_members(p, &id).unwrap_or_default();
                Ok(pretty(&json!({ "margin": margin, "growAsNeeded": grows, "lockMembership": self.engine.container_lock(p, &id).unwrap_or(false), "members": members })))
            }
            "disband_container" => {
                let p = self.page(a)?;
                self.engine.disband_container(p, &required_text(a, "id")?)?;
                Ok("ok".into())
            }
            "list_comments" => Ok(pretty(&serde_json::from_str::<Value>(&self.engine.comments_json()?).map_err(|e| e.to_string())?)),
            "add_comment" => {
                let p = self.page(a)?;
                let text = required_text(a, "text")?;
                let author = a.get("author").map(id_text).filter(|t| !t.trim().is_empty()).unwrap_or_else(|| "AI assistant".to_string());
                let initials = a.get("initials").map(id_text).filter(|t| !t.trim().is_empty()).unwrap_or_else(|| author.split_whitespace().filter_map(|w| w.chars().next()).flat_map(char::to_uppercase).collect());
                let shape = a.get("shape").map(id_text).unwrap_or_default();
                if [&shape, &author, &initials].iter().any(|field| field.contains('|')) {
                    return Err("shape, author and initials cannot contain |".into());
                }
                let before = self.comment_ids()?;
                // the text comes last in the engine's operation, so it may contain the separator
                self.engine.page_op(20, p, 0, &format!("{}|{author}|{initials}|{}|{text}", shape.trim(), now()))?;
                let id = self.comment_ids()?.into_iter().find(|id| !before.contains(id)).unwrap_or_default();
                Ok(pretty(&json!({ "id": id })))
            }
            "edit_comment" => {
                let id = required_text(a, "id")?;
                if id.contains('|') {
                    return Err("no comment has that id".into());
                }
                self.engine.page_op(21, 0, 0, &format!("{id}|{}|{}", now(), required_text(a, "text")?))?;
                Ok("ok".into())
            }
            "review_begin" => {
                self.engine.review_begin()?;
                Ok("review started: the drawing as it is now is Before".into())
            }
            "review_changes" => {
                if let (Some(page), Some(shown)) = (a.get("page"), a.get("path").and_then(Value::as_str).filter(|s| !s.is_empty())) {
                    let page = page.as_u64().ok_or("page must be a page number")? as usize;
                    let svg = self.engine.review_before_svg(page)?;
                    let full = self.inside(Some(&json!(shown)))?;
                    if let Some(dir) = full.parent() {
                        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
                    }
                    craft_atomic::atomic_write(&full, svg.as_bytes()).map_err(|e| e.to_string())?;
                    return Ok(format!("wrote the Before picture of page {page} to {shown}"));
                }
                Ok(pretty(&self.engine.review_changes()?.to_json()))
            }
            "review_accept" => {
                let made = self.engine.review_accept()?;
                Ok(format!("kept {made} edit(s) as one undo step"))
            }
            "review_reject" => {
                let made = self.engine.review_reject()?;
                Ok(format!("rejected {made} edit(s); one undo brings them back"))
            }
            "list_callouts" => {
                let p = self.page(a)?;
                Ok(pretty(&serde_json::from_str::<Value>(&self.engine.callouts_json(p)?).map_err(|e| e.to_string())?))
            }
            "add_callout" => {
                let p = self.page(a)?;
                let target = required_text(a, "target")?;
                let size: Value = serde_json::from_str(&self.engine.page_size_json(p)?).map_err(|e| e.to_string())?;
                let page_h = size["h"].as_f64().unwrap_or(0.0);
                let names: Value = serde_json::from_str(&self.engine.shape_names_json(p)?).map_err(|e| e.to_string())?;
                let model = self.model();
                let row = model["pages"][p]["shapes"]
                    .as_array()
                    .and_then(|list| list.iter().map(|s| shape_row(s, page_h, &names)).find(|r| r["id"].as_str() == Some(target.trim())))
                    .ok_or_else(|| format!("no shape {target}"))?;
                let f = |k: &str| row[k].as_f64().unwrap_or(0.0);
                // placed as Visio places a callout dropped on a target: its left edge 0.55 in right of the target's left edge and its bottom 0.25 in above the target's top
                let (w, h) = (num(a, "width").unwrap_or(1.5), num(a, "height").unwrap_or(0.5));
                let (x0, y0) = (f("x") + 0.554, f("y") + f("h") + 0.252);
                let id = self.engine.draw(p, 1, x0, y0, x0 + w, y0 + h)?;
                self.engine.edit(p, 8, &format!("{id}\n{}", required_text(a, "text")?), 0.0, 0.0, 0.0, 0.0, 0)?;
                self.engine.callout_attach(p, &id, target.trim())?;
                Ok(pretty(&json!({ "id": id })))
            }
            "attach_callout" => {
                let p = self.page(a)?;
                self.engine.callout_attach(p, required_text(a, "callout")?.trim(), required_text(a, "target")?.trim())?;
                Ok("ok".into())
            }
            "detach_callout" => {
                let p = self.page(a)?;
                self.engine.callout_detach(p, required_text(a, "callout")?.trim())?;
                Ok("ok".into())
            }
            "reply_comment" => {
                let parent = required_text(a, "id")?;
                let text = required_text(a, "text")?;
                let author = a.get("author").map(id_text).filter(|t| !t.trim().is_empty()).unwrap_or_else(|| "AI assistant".to_string());
                let initials = a.get("initials").map(id_text).filter(|t| !t.trim().is_empty()).unwrap_or_else(|| author.split_whitespace().filter_map(|w| w.chars().next()).collect::<String>().to_uppercase());
                if [&parent, &author, &initials].iter().any(|field| field.contains('|')) {
                    return Err("id, author and initials cannot contain |".into());
                }
                let before = self.comment_ids()?;
                self.engine.page_op(47, 0, 0, &format!("{}|{author}|{initials}|{}|{text}", parent.trim(), now()))?;
                let id = self.comment_ids()?.into_iter().find(|id| !before.contains(id)).unwrap_or_default();
                Ok(pretty(&json!({ "id": id })))
            }
            "delete_comment" => {
                self.engine.page_op(22, 0, 0, &required_text(a, "id")?)?;
                Ok("ok".into())
            }
            "list_guides" => {
                let p = self.page(a)?;
                Ok(pretty(&serde_json::from_str::<Value>(&self.engine.guides_json(p)?).map_err(|e| e.to_string())?))
            }
            "add_guide" => {
                let p = self.page(a)?;
                let at = num(a, "at")?;
                let vertical = a.get("vertical").and_then(Value::as_bool).unwrap_or(true);
                let before = self.guide_ids(p)?;
                self.engine.page_op(16, p, usize::from(vertical), &at.to_string())?;
                let id = self.guide_ids(p)?.into_iter().find(|id| !before.contains(id)).unwrap_or_default();
                Ok(pretty(&json!({ "id": id })))
            }
            "move_guide" => {
                let p = self.page(a)?;
                let id = required_text(a, "id")?;
                if id.contains('|') {
                    return Err("no guide has that id".into());
                }
                self.engine.page_op(17, p, 0, &format!("{id}|{}", num(a, "at")?))?;
                Ok("ok".into())
            }
            "delete_guide" => {
                let p = self.page(a)?;
                self.engine.page_op(18, p, 0, &required_text(a, "id")?)?;
                Ok("ok".into())
            }
            "change_shape" => {
                let p = self.page(a)?;
                let (id, master) = (required_text(a, "id")?, required_text(a, "master")?);
                if id.contains('|') || master.contains('|') {
                    return Err("no shape or master has that id".into());
                }
                // the engine's stencil number: below 0 = a master of the drawing itself
                let stencil = match a.get("stencil").filter(|v| !v.is_null()) {
                    Some(v) => v.as_u64().and_then(|n| i32::try_from(n).ok()).ok_or("stencil must be the number of an open stencil")?,
                    None => -1,
                };
                let new_id = self.engine.replace_shape(p, stencil, &format!("{id}|{master}"))?;
                Ok(pretty(&json!({ "id": new_id })))
            }
            "tidy_spacing" => {
                let p = self.page(a)?;
                let moved = self.engine.tidy(p, &ids_of(a)?)?;
                Ok(pretty(&json!({ "moved": moved })))
            }
            "move_text_block" => {
                let p = self.page(a)?;
                let id = required_text(a, "id")?;
                if id.contains('|') {
                    return Err("no shape has that id".into());
                }
                self.engine.page_op(41, p, 0, &format!("{id}|{}|{}", num(a, "dx")?, num(a, "dy")?))?;
                Ok("ok".into())
            }
            "undo" => Ok(if self.engine.undo()? { "undone" } else { "nothing to undo" }.into()),
            "redo" => Ok(if self.engine.redo()? { "redone" } else { "nothing to redo" }.into()),
            _ if self.tool_exists(name) => Err(format!("the tool {name} is not in the native server yet")),
            _ => Err(format!("unknown tool {name}")),
        }
    }

    fn layer_index(&self, p: usize, name: Option<&Value>) -> Result<usize, String> {
        let model = self.model();
        let layers = model["pages"][p]["layers"].as_array().cloned().unwrap_or_default();
        let want = name.map(id_text).unwrap_or_else(|| "undefined".into());
        layers.iter().position(|l| l["name"].as_str() == Some(want.as_str())).ok_or_else(|| {
            let have: Vec<&str> = layers.iter().filter_map(|l| l["name"].as_str()).collect();
            format!("no layer named {want} (layers: {})", if have.is_empty() { "none".to_string() } else { have.join(", ") })
        })
    }

    fn comment_ids(&self) -> Result<Vec<String>, String> {
        let list: Value = serde_json::from_str(&self.engine.comments_json()?).map_err(|e| e.to_string())?;
        Ok(list.as_array().map_or_else(Vec::new, |l| l.iter().map(|c| id_text(&c["id"])).collect()))
    }

    fn guide_ids(&self, p: usize) -> Result<Vec<String>, String> {
        let list: Value = serde_json::from_str(&self.engine.guides_json(p)?).map_err(|e| e.to_string())?;
        Ok(list.as_array().map_or_else(Vec::new, |l| l.iter().map(|g| id_text(&g["id"])).collect()))
    }

    fn tool_exists(&self, name: &str) -> bool {
        let list: Value = serde_json::from_str(TOOLS_LIST).unwrap_or(Value::Null);
        list["tools"].as_array().is_some_and(|t| t.iter().any(|x| x["name"] == name))
    }
}

fn shape_row(s: &Value, page_h: f64, names: &Value) -> Value {
    let f = |k: &str| s[k].as_f64().unwrap_or(0.0);
    let id = match &s["visioId"] {
        Value::String(t) => t.clone(),
        other => other.to_string(),
    };
    let rot = f("rot");
    let rotation = if rot != 0.0 { (-rot * 1e6).round() / 1e6 } else { 0.0 };
    json!({
        "id": id, "type": s["type"], "x": inch(f("x")), "y": inch(page_h * PX_PER_INCH - f("y") - f("h")), "w": inch(f("w")), "h": inch(f("h")),
        "rotation": rotation, "text": s["label"].as_str().unwrap_or(""), "name": names[&id].as_str().unwrap_or(""), "altText": s["altText"].as_str().unwrap_or(""),
        "fill": s["fill"], "line": s["stroke"],
    })
}


/// Run the server on this process's stdin and stdout until stdin closes: one JSON-RPC 2.0 message per line in, the answers one per line out.
/// `layoutcraft-mcp --root <folder>` and `layoutcraft-app --mcp --root <folder>` both call this.
pub fn serve_stdio(root: std::path::PathBuf) {
    use std::io::{BufRead, Write};
    let mut server = Server::new(root);
    let stdout = std::io::stdout();
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let mut out = stdout.lock();
        for answer in server.handle_line(&line) {
            let _ = writeln!(out, "{answer}");
        }
        let _ = out.flush();
    }
}

/// The folder after `--root` in `args` (the current folder without it).
pub fn root_from_args(args: &[String]) -> std::path::PathBuf {
    std::path::PathBuf::from(args.iter().position(|a| a == "--root").and_then(|i| args.get(i + 1)).cloned().unwrap_or_else(|| ".".to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tools_list_is_the_checked_in_one() {
        let mut s = Server::new(std::env::temp_dir());
        let got = s.handle(&json!({"jsonrpc":"2.0","id":1,"method":"tools/list"})).unwrap()["result"].clone();
        let want: Value = serde_json::from_str(TOOLS_LIST).unwrap();
        assert_eq!(got, want);
        assert_eq!(want["tools"].as_array().unwrap().len(), 103);
    }

    fn call(s: &mut Server, name: &str, args: Value) -> (bool, String) {
        let r = s.handle(&json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":name,"arguments":args}})).unwrap()["result"].clone();
        (r["isError"] == json!(true), r["content"][0]["text"].as_str().unwrap_or("").to_string())
    }

    #[test]
    fn a_batch_collects_shapes_text_and_connectors_as_one_undo_step() {
        let mut s = Server::new(std::env::temp_dir());
        let id = |t: &str| serde_json::from_str::<Value>(t).unwrap()["id"].as_str().unwrap().to_string();
        let (err, out) = call(&mut s, "begin_batch", json!({}));
        assert!(!err, "{out}");
        let a = id(&call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":1,"y0":1,"x1":3,"y1":2,"text":"A"})).1);
        let b = id(&call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":5,"y0":1,"x1":7,"y1":2})).1);
        assert!(!call(&mut s, "set_text", json!({"id":b.clone(),"text":"B"})).0);
        let line = id(&call(&mut s, "add_connector", json!({"from":{"id":a.clone()},"to":{"id":b.clone()}})).1);
        // other tools wait until the batch ends
        let (err, text) = call(&mut s, "list_shapes", json!({}));
        assert!(err && text.contains("batch is open"), "{text}");
        let (err, out) = call(&mut s, "end_batch", json!({}));
        assert!(!err, "{out}");
        let summary: Value = serde_json::from_str(&out).unwrap();
        assert_eq!((summary["shapes"].as_u64(), summary["connectors"].as_u64(), summary["operations"].as_u64()), (Some(2), Some(1), Some(5)), "{out}");
        let shapes: Value = serde_json::from_str(&call(&mut s, "list_shapes", json!({})).1).unwrap();
        assert_eq!(shapes.as_array().unwrap().len(), 2, "{shapes}");
        assert!(shapes.as_array().unwrap().iter().any(|shape| shape["id"] == a && shape["text"] == "A"), "{shapes}");
        let connectors: Value = serde_json::from_str(&call(&mut s, "list_connectors", json!({})).1).unwrap();
        assert_eq!(connectors.as_array().unwrap().len(), 1, "{connectors}");
        assert!(connectors.as_array().unwrap().iter().any(|c| c["id"] == line), "{connectors}");
        // one undo step takes the whole batch back
        assert!(s.engine.undo().unwrap());
        let shapes: Value = serde_json::from_str(&call(&mut s, "list_shapes", json!({})).1).unwrap();
        assert!(shapes.as_array().unwrap().is_empty(), "{shapes}");
        // a batch that is cancelled changes nothing
        assert!(!call(&mut s, "begin_batch", json!({})).0);
        call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":2,"y0":2,"x1":3,"y1":3}));
        let (err, out) = call(&mut s, "cancel_batch", json!({}));
        assert!(!err && serde_json::from_str::<Value>(&out).unwrap()["cancelled"] == 1, "{out}");
        let shapes: Value = serde_json::from_str(&call(&mut s, "list_shapes", json!({})).1).unwrap();
        assert!(shapes.as_array().unwrap().is_empty());
    }

    #[test]
    fn a_callout_is_drawn_attached_listed_and_let_go() {
        let mut s = Server::new(std::env::temp_dir());
        let id = |t: &str| serde_json::from_str::<Value>(t).unwrap()["id"].as_str().unwrap().to_string();
        let target = id(&call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":2,"y0":2,"x1":3,"y1":3})).1);
        let (err, text) = call(&mut s, "add_callout", json!({"target":target.clone(),"text":"check this"}));
        assert!(!err, "{text}");
        let callout = id(&text);
        let list: Value = serde_json::from_str(&call(&mut s, "list_callouts", json!({})).1).unwrap();
        assert_eq!(list.as_array().unwrap().len(), 1, "{list}");
        assert_eq!((id_text(&list[0]["callout"]), id_text(&list[0]["target"])), (callout.clone(), target.clone()));
        // up and to the right of its target, not on it
        let shapes: Value = serde_json::from_str(&call(&mut s, "list_shapes", json!({})).1).unwrap();
        let find = |wanted: &str| shapes.as_array().unwrap().iter().find(|r| r["id"] == wanted).unwrap().clone();
        assert!(find(&callout)["y"].as_f64().unwrap() > 3.0 && find(&callout)["x"].as_f64().unwrap() > 2.0);
        assert!(call(&mut s, "add_callout", json!({"target":"999","text":"x"})).0, "no such target");
        assert!(!call(&mut s, "detach_callout", json!({"callout":callout.clone()})).0);
        assert_eq!(call(&mut s, "list_callouts", json!({})).1.trim(), "[]");
        assert!(call(&mut s, "detach_callout", json!({"callout":callout.clone()})).0, "it has none now");
        assert!(!call(&mut s, "attach_callout", json!({"callout":callout,"target":target})).0);
        assert_eq!(serde_json::from_str::<Value>(&call(&mut s, "list_callouts", json!({})).1).unwrap().as_array().unwrap().len(), 1);
    }

    #[test]
    fn a_list_lines_its_items_up_in_the_direction_given() {
        let mut s = Server::new(std::env::temp_dir());
        let id = |t: &str| serde_json::from_str::<Value>(t).unwrap()["id"].as_str().unwrap().to_string();
        let a = id(&call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":1,"y0":6,"x1":2,"y1":7})).1);
        let b = id(&call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":5,"y0":2,"x1":6,"y1":3})).1);
        let (err, text) = call(&mut s, "create_list", json!({"ids":[a.clone(), b.clone()],"direction":"right"}));
        assert!(!err, "{text}");
        let shapes: Value = serde_json::from_str(&call(&mut s, "list_shapes", json!({})).1).unwrap();
        let at = |wanted: &str| shapes.as_array().unwrap().iter().find(|r| r["id"] == wanted).unwrap().clone();
        let (first, second) = (at(&a), at(&b));
        assert!(second["x"].as_f64().unwrap() > first["x"].as_f64().unwrap() + first["w"].as_f64().unwrap(), "the second item follows on the right");
        assert_eq!(first["y"], second["y"], "the items line up on the first one's top");
        assert!(call(&mut s, "create_list", json!({"ids":[a],"direction":"sideways"})).0);
    }

    #[test]
    fn a_table_is_drawn_with_its_texts_as_one_group() {
        let mut s = Server::new(std::env::temp_dir());
        let (err, text) = call(&mut s, "create_table", json!({"left":1,"top":6,"rows":2,"columns":2,"cells":[["Item","Qty"],["Bolt",4]]}));
        assert!(!err, "{text}");
        let shapes: Value = serde_json::from_str(&call(&mut s, "list_shapes", json!({})).1).unwrap();
        let texts: Vec<&str> = shapes.as_array().unwrap().iter().filter_map(|r| r["text"].as_str()).collect();
        for want in ["Item", "Qty", "Bolt", "4"] {
            assert!(texts.contains(&want), "{want} in {texts:?}");
        }
        assert!(call(&mut s, "create_table", json!({"left":1,"top":6,"rows":0,"columns":2})).0);
    }

    #[test]
    fn layout_page_previews_then_moves_shapes_into_layers_in_one_step() {
        let mut s = Server::new(std::env::temp_dir());
        let id = |t: &str| serde_json::from_str::<Value>(t).unwrap()["id"].as_str().unwrap().to_string();
        let a = id(&call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":1,"y0":1,"x1":2,"y1":1.5})).1);
        let b = id(&call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":6,"y0":5,"x1":7,"y1":5.5})).1);
        assert!(!call(&mut s, "add_connector", json!({"from":{"id":a.clone()},"to":{"id":b.clone()}})).0);
        let (err, preview) = call(&mut s, "layout_page", json!({"preview":true,"direction":"down"}));
        assert!(!err, "{preview}");
        let preview: Value = serde_json::from_str(&preview).unwrap();
        assert_eq!(preview["applied"], false);
        assert!(!preview["moves"].as_array().unwrap().is_empty());
        let shapes = |s: &mut Server| serde_json::from_str::<Value>(&call(s, "list_shapes", json!({})).1).unwrap();
        let before = shapes(&mut s);
        let (err, done) = call(&mut s, "layout_page", json!({"direction":"down","spacing":"tight"}));
        assert!(!err, "{done}");
        let after = shapes(&mut s);
        assert_ne!(before, after, "the shapes moved");
        let y = |list: &Value, wanted: &str| list.as_array().unwrap().iter().find(|r| r["id"] == wanted).unwrap()["y"].as_f64().unwrap();
        // a is the source, so it is above b (y of list_shapes is up)
        assert!(y(&after, &a) > y(&after, &b), "the source is above its target");
        assert!(call(&mut s, "layout_page", json!({"direction":"sideways"})).0);
        assert!(call(&mut s, "layout_page", json!({"spacing":"huge"})).0);
    }

    #[test]
    fn link_data_fills_shape_data_by_key_and_keeps_hand_typed_values() {
        let mut s = Server::new(std::env::temp_dir());
        let id = |t: &str| serde_json::from_str::<Value>(t).unwrap()["id"].as_str().unwrap().to_string();
        let a = id(&call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":1,"y0":1,"x1":2,"y1":1.5})).1);
        assert!(!call(&mut s, "set_text", json!({"id":a.clone(),"text":"Web"})).0);
        let (err, out) = call(&mut s, "link_data", json!({"csv":"Name,Owner\nWeb,Ann\nDb,Bo","keyColumn":"Name"}));
        assert!(!err, "{out}");
        let out: Value = serde_json::from_str(&out).unwrap();
        assert_eq!((out["linked"].as_u64(), out["written"].as_u64()), (Some(1), Some(1)));
        assert_eq!(out["unmatchedRows"], json!(["Db"]));
        assert!(!call(&mut s, "set_shape_data", json!({"id":a.clone(),"name":"Owner","value":"Zed"})).0);
        let out: Value = serde_json::from_str(&call(&mut s, "link_data", json!({"csv":"Name,Owner\nWeb,Cy","keyColumn":"Name"})).1).unwrap();
        assert_eq!(out["keptHandTyped"], 1);
        assert!(call(&mut s, "link_data", json!({"csv":"Name,Owner\nWeb,Cy","keyColumn":"Nope"})).0);
        assert!(call(&mut s, "link_data", json!({"path":"../outside.csv","keyColumn":"Name"})).0, "outside the root is refused");
    }

    #[test]
    fn bpmn_files_are_drawn_and_written_below_the_root_only() {
        let dir = std::env::temp_dir().join(format!("lc-bpmn-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::copy(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/public/bpmn/order-process.bpmn"), dir.join("in.bpmn")).unwrap();
        let mut s = Server::new(dir.clone());
        let (err, out) = call(&mut s, "import_bpmn", json!({"path":"in.bpmn"}));
        assert!(!err, "{out}");
        let out: Value = serde_json::from_str(&out).unwrap();
        assert!(out["shapes"].as_u64().unwrap() > 10 && out["connectors"].as_u64() == Some(5), "{out}");
        let (err, out) = call(&mut s, "export_bpmn", json!({"path":"out/back.bpmn"}));
        assert!(!err, "{out}");
        let text = std::fs::read_to_string(dir.join("out/back.bpmn")).unwrap();
        assert!(text.contains("Process_Shop") && text.contains("P2D"), "the details of the opened file are kept");
        let (err, out) = call(&mut s, "check_bpmn", json!({}));
        assert!(!err, "{out}");
        assert!(serde_json::from_str::<Value>(&out).unwrap().is_array());
        assert!(call(&mut s, "export_bpmn", json!({"path":"back.txt"})).0, "wrong extension");
        assert!(call(&mut s, "export_bpmn", json!({"path":"../x.bpmn"})).0, "outside the root");
        assert!(call(&mut s, "import_bpmn", json!({"path":"../in.bpmn"})).0, "outside the root");
        assert!(call(&mut s, "import_bpmn", json!({"path":"out/back.txt"})).0, "wrong extension");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_bizagi_bpm_file_is_drawn_through_import_bpmn() {
        let dir = std::env::temp_dir().join(format!("lc-bpm-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::copy(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/public/bpm/minimal.bpm"), dir.join("in.bpm")).unwrap();
        let mut s = Server::new(dir.clone());
        let (err, out) = call(&mut s, "import_bpmn", json!({"path":"in.bpm"}));
        assert!(!err, "{out}");
        let out: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(out["pages"].as_u64(), Some(1), "{out}");
        assert!(out["shapes"].as_u64().unwrap() >= 4 && out["connectors"].as_u64() == Some(2), "{out}");
        assert!(out["losses"].as_array().is_some_and(|l| l.iter().any(|line| line.as_str().is_some_and(|t| t.contains("Bizagi")))), "the version note is in losses: {out}");
        let (err, out) = call(&mut s, "export_bpmn", json!({"path":"out/from-bpm.bpmn"}));
        assert!(!err, "{out}");
        let text = std::fs::read_to_string(dir.join("out/from-bpm.bpmn")).unwrap();
        assert!(text.contains("Do the work"), "the task name is in the exported .bpmn");
        assert!(call(&mut s, "import_bpmn", json!({"path":"../in.bpm"})).0, "outside the root");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn import_dot_draws_a_new_page_reports_losses_and_stays_below_the_root() {
        let mut s = Server::new(std::env::temp_dir());
        let (err, out) = call(&mut s, "import_dot", json!({"text":"digraph { a -> b [color=red]; b -> c }","name":"G"}));
        assert!(!err, "{out}");
        let out: Value = serde_json::from_str(&out).unwrap();
        assert_eq!((out["nodes"].as_u64(), out["connectors"].as_u64()), (Some(3), Some(2)));
        assert!(out["losses"].as_array().is_some_and(|l| !l.is_empty()), "the colour is reported");
        assert!(call(&mut s, "import_dot", json!({"text":"flowchart TD\nA-->B"})).0, "other text is refused");
        assert!(call(&mut s, "import_dot", json!({"path":"../g.dot"})).0, "outside the root");
        assert!(call(&mut s, "import_dot", json!({})).0);
    }

    #[test]
    fn export_mermaid_writes_the_page_as_flowchart_text_or_a_file_below_the_root() {
        let dir = std::env::temp_dir().join(format!("lc-mcp-mermaid-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut s = Server::new(dir.clone());
        let (err, out) = call(&mut s, "import_mermaid", json!({"text":"flowchart TD\nA[Start] --> B[End]"}));
        assert!(!err, "{out}");
        let (err, text) = call(&mut s, "export", json!({"format":"mermaid","page":1}));
        assert!(!err, "{text}");
        assert!(text.starts_with("flowchart TD") && text.contains("Start") && text.contains("End"), "{text}");
        let (err, out) = call(&mut s, "export", json!({"format":"mermaid","page":1,"path":"flow.mmd"}));
        assert!(!err && out.starts_with("wrote flow.mmd"), "{out}");
        let text = std::fs::read_to_string(dir.join("flow.mmd")).unwrap();
        assert!(text.starts_with("flowchart TD") && text.contains("Start"), "{text}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn import_graphml_draws_a_new_page_reports_losses_and_stays_below_the_root() {
        let graphml = r##"<graphml xmlns="http://graphml.graphdrawing.org/xmlns"><key id="d0" for="node" attr.name="label"/><key id="d1" for="node" attr.name="colour"/><graph edgedefault="directed"><node id="a"><data key="d0">Start</data><data key="d1">red</data></node><node id="b"/><edge source="a" target="b"/></graph></graphml>"##;
        let mut s = Server::new(std::env::temp_dir());
        let (err, out) = call(&mut s, "import_graphml", json!({"text":graphml,"name":"G"}));
        assert!(!err, "{out}");
        let out: Value = serde_json::from_str(&out).unwrap();
        assert_eq!((out["nodes"].as_u64(), out["connectors"].as_u64()), (Some(2), Some(1)));
        assert!(out["losses"].as_array().is_some_and(|l| l.iter().any(|line| line.as_str().is_some_and(|t| t.contains("colour")))), "the colour data is reported: {out}");
        assert!(call(&mut s, "import_graphml", json!({"text":"digraph { a -> b }"})).0, "other text is refused");
        assert!(call(&mut s, "import_graphml", json!({"path":"../g.graphml"})).0, "outside the root");
        assert!(call(&mut s, "import_graphml", json!({})).0);
    }

    #[test]
    fn export_pptx_writes_a_presentation_below_the_root_only() {
        let dir = std::env::temp_dir().join(format!("lc-mcp-pptx-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut s = Server::new(dir.clone());
        let (err, out) = call(&mut s, "export", json!({"format":"pptx","path":"talk.pptx"}));
        assert!(!err, "{out}");
        assert!(out.contains("one slide per page"), "{out}");
        assert_eq!(&std::fs::read(dir.join("talk.pptx")).unwrap()[..2], b"PK");
        assert!(call(&mut s, "export", json!({"format":"pptx"})).0, "needs a path");
        assert!(call(&mut s, "export", json!({"format":"pptx","path":"../x.pptx"})).0, "outside the root");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn set_line_jumps_reads_and_changes_the_page_settings() {
        let mut s = Server::new(std::env::temp_dir());
        let read: Value = serde_json::from_str(&call(&mut s, "set_line_jumps", json!({})).1).unwrap();
        let (err, out) = call(&mut s, "set_line_jumps", json!({"code":2,"style":3,"factorX":1.5}));
        assert!(!err, "{out}");
        let now: Value = serde_json::from_str(&out).unwrap();
        assert_eq!((now["code"].as_i64(), now["style"].as_i64(), now["factorX"].as_f64()), (Some(2), Some(3), Some(1.5)));
        assert_eq!(now["factorY"], read["factorY"], "what is not named stays");
        assert!(call(&mut s, "set_line_jumps", json!({"code":9})).0, "out of range is refused");
        let again: Value = serde_json::from_str(&call(&mut s, "set_line_jumps", json!({})).1).unwrap();
        assert_eq!(again["code"], 2, "the refused change changed nothing");
    }

    #[test]
    fn shape_tip_reads_writes_and_removes_the_hover_tip() {
        let mut s = Server::new(std::env::temp_dir());
        let (err, out) = call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":1,"y0":1,"x1":3,"y1":2,"text":"Box"}));
        assert!(!err, "{out}");
        let id = serde_json::from_str::<Value>(&out).unwrap()["id"].as_str().unwrap().to_string();
        let call_tip = |s: &mut Server, args: Value| -> (bool, Value) {
            let (err, out) = call(s, "shape_tip", args);
            (err, serde_json::from_str(&out).unwrap_or(Value::String(out)))
        };
        let (err, read) = call_tip(&mut s, json!({"shape": id}));
        assert!(!err && read["tip"] == "", "{read}");
        let (err, set) = call_tip(&mut s, json!({"shape": id, "text": "Opens the form"}));
        assert!(!err && set["tip"] == "Opens the form", "{set}");
        let (_, read) = call_tip(&mut s, json!({"shape": id}));
        assert_eq!(read["tip"], "Opens the form", "the tip is read back");
        let (err, cleared) = call_tip(&mut s, json!({"shape": id, "text": ""}));
        assert!(!err && cleared["tip"] == "", "an empty text removes the tip: {cleared}");
        assert!(call(&mut s, "shape_tip", json!({"shape": "no-such-shape"})).0, "an unknown shape is refused");
        assert!(call(&mut s, "shape_tip", json!({"shape": id, "text": 5})).0, "a number is not text");
        assert!(call(&mut s, "shape_tip", json!({})).0, "shape is required");
    }

    #[test]
    fn every_listed_tool_is_implemented() {
        let list: Value = serde_json::from_str(TOOLS_LIST).unwrap();
        let mut s = Server::new(std::env::temp_dir());
        for t in list["tools"].as_array().unwrap() {
            let (_, text) = call(&mut s, t["name"].as_str().unwrap(), json!({}));
            assert!(!text.contains("not in the native server yet") && !text.starts_with("unknown tool"), "{}: {text}", t["name"]);
        }
        assert!(call(&mut s, "no_such_tool", json!({})).1.starts_with("unknown tool"));
    }

    /// The model JSON is LayoutCraft's own file: saved, it opens again with the shape and its text.
    #[test]
    fn a_model_json_file_saves_and_opens_again() {
        let root = std::env::temp_dir().join(format!("lcmcp-model-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let mut s = Server::new(root.clone());
        assert!(!call(&mut s, "new_drawing", json!({})).0);
        assert!(!call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":1,"y0":1,"x1":3,"y1":2,"text":"Kept"})).0);
        let (err, text) = call(&mut s, "save", json!({"path":"plan.layoutcraft.json"}));
        assert!(!err, "{text}");
        assert!(!call(&mut s, "new_drawing", json!({})).0);
        let (err, text) = call(&mut s, "open", json!({"path":"plan.layoutcraft.json"}));
        assert!(!err && text.contains("model JSON"), "{text}");
        assert!(call(&mut s, "list_shapes", json!({})).1.contains("Kept"));
        assert!(call(&mut s, "save", json!({"path":"package.json"})).0, "another .json file is not written over");
        assert!(call(&mut s, "save", json!({"path":"../plan.layoutcraft.json"})).0, "outside the root");
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// A .dxf below the root opens as a new drawing; one outside the root is refused like any other file.
    #[test]
    fn a_dxf_file_opens_as_a_new_drawing() {
        let root = std::env::temp_dir().join(format!("lcmcp-dxf-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let line = "0\nSECTION\n2\nENTITIES\n0\nLINE\n8\nWalls\n10\n0\n20\n0\n11\n2\n21\n0\n0\nENDSEC\n0\nEOF\n";
        std::fs::write(root.join("plan.dxf"), line).unwrap();
        let mut s = Server::new(root.clone());
        let (err, text) = call(&mut s, "open", json!({"path":"plan.dxf"}));
        assert!(!err && text.contains("DXF") && text.contains("1 shape(s)"), "{text}");
        let shapes: Value = serde_json::from_str(&call(&mut s, "list_shapes", json!({})).1).unwrap();
        assert_eq!(shapes.as_array().unwrap().len(), 1);
        assert!(call(&mut s, "open", json!({"path":"../plan.dxf"})).0, "outside the root");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn paths_points_and_a_png() {
        let root = std::env::temp_dir().join(format!("lcmcp-path-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let mut s = Server::new(root.clone());
        let (err, text) = call(&mut s, "draw_path", json!({"kind":"polyline","points":[[1,1],[3,1],[3,3]]}));
        assert!(!err, "{text}");
        let id = serde_json::from_str::<Value>(&text).unwrap()["id"].clone();
        let points = |s: &mut Server| serde_json::from_str::<Value>(&call(s, "edit_points", json!({"id":id,"action":"list"})).1).unwrap()["points"].as_array().unwrap().len();
        assert_eq!(points(&mut s), 3);
        let (err, text) = call(&mut s, "edit_points", json!({"id":id,"action":"insert","index":0,"x":2,"y":0.5}));
        assert!(!err, "{text}");
        assert_eq!(points(&mut s), 4);
        for kind in [json!({"kind":"curve","points":[[1,4],[2,5],[3,4],[4,5]]}), json!({"kind":"arc","points":[[5,1],[7,1]],"bow":0.5})] {
            let (err, text) = call(&mut s, "draw_path", kind);
            assert!(!err, "{text}");
        }
        assert!(call(&mut s, "draw_path", json!({"kind":"polyline","points":[[1,1]]})).0, "one point is no line");

        let (err, text) = call(&mut s, "export", json!({"format":"png","path":"out/page.png"}));
        assert!(!err, "{text}");
        assert!(std::fs::read(root.join("out/page.png")).unwrap().starts_with(b"\x89PNG"));
        assert!(call(&mut s, "export", json!({"format":"png"})).0, "a png needs a path");
        assert!(call(&mut s, "export", json!({"format":"png","path":"../escape.png"})).0, "outside the root");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn draw_list_and_the_root_folder() {
        let root = std::env::temp_dir().join(format!("lcmcp-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let mut s = Server::new(root.clone());
        let (err, text) = call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":1,"y0":1,"x1":3,"y1":2,"text":"Hi"}));
        assert!(!err, "{text}");
        let shapes: Value = serde_json::from_str(&call(&mut s, "list_shapes", json!({})).1).unwrap();
        assert_eq!(shapes.as_array().unwrap().len(), 1);
        assert_eq!(shapes[0]["text"], "Hi");
        assert!((shapes[0]["w"].as_f64().unwrap() - 2.0).abs() < 1e-6);
        assert!(call(&mut s, "export", json!({"format":"svg","path":"../escape.svg"})).0);
        let (err, text) = call(&mut s, "export", json!({"format":"drawio","path":"out/a.drawio"}));
        assert!(!err && text.starts_with("wrote out/a.drawio"), "{text}");
        assert!(root.join("out/a.drawio").exists());
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn document_properties_are_read_and_set_and_kept_in_the_saved_file() {
        let mut s = Server::new(std::env::temp_dir());
        let (err, text) = call(&mut s, "document_properties", json!({"title":"Plan","company":"Acme"}));
        assert!(!err, "{text}");
        let props: Value = serde_json::from_str(&text).unwrap();
        assert!(props["title"] == "Plan" && props["company"] == "Acme", "{text}");
        let (err, text) = call(&mut s, "document_properties", json!({"keywords":"a, b"}));
        let props: Value = serde_json::from_str(&text).unwrap();
        assert!(!err && props["keywords"] == "a, b" && props["title"] == "Plan", "a field not given keeps its value: {text}");
        assert!(call(&mut s, "document_properties", json!({"title":5})).0, "a number is not text");
    }

    /// A grouped stencil shape is recoloured part by part: `shape_parts` names the parts, `style_shapes` on one part's id changes that part
    /// and no other part and no other instance of the same stencil shape.
    #[test]
    fn one_part_of_a_stencil_shape_is_recoloured_alone() {
        let root = std::env::temp_dir().join(format!("lcmcp-parts-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let mut s = Server::new(root.clone());
        let drawn = |s: &mut Server, args: Value| {
            let (err, text) = call(s, "draw_shape", args);
            assert!(!err, "{text}");
            let value: Value = serde_json::from_str(&text).unwrap();
            id_text(&value["id"])
        };
        let body = drawn(&mut s, json!({"kind":"rectangle","x0":1,"y0":1,"x1":3,"y1":3}));
        let lamp = drawn(&mut s, json!({"kind":"rectangle","x0":1.2,"y0":1.2,"x1":1.6,"y1":1.6}));
        assert!(!call(&mut s, "style_shapes", json!({"ids":[body.clone()],"style":{"fill":"#336699","line":"none"}})).0);
        assert!(!call(&mut s, "style_shapes", json!({"ids":[lamp.clone()],"style":{"fill":"#ffcc00","line":"none"}})).0);
        let (err, text) = call(&mut s, "group_shapes", json!({"ids":[body, lamp]}));
        assert!(!err, "{text}");
        let group = id_text(&serde_json::from_str::<Value>(&text).unwrap()["id"]);
        let (err, text) = call(&mut s, "save_to_stencil", json!({"path":"own.vssx","ids":[group],"name":"Server"}));
        assert!(!err, "{text}");
        let master = serde_json::from_str::<Value>(&text).unwrap()["master"].clone();
        let (err, text) = call(&mut s, "open_stencil", json!({"path":"own.vssx"}));
        assert!(!err, "{text}");
        let stencil = serde_json::from_str::<Value>(&text).unwrap()["stencil"].clone();
        assert!(!call(&mut s, "new_drawing", json!({})).0);
        let mut instances = Vec::new();
        for x in [2.0, 5.0, 8.0] {
            let (err, text) = call(&mut s, "drop_master", json!({"stencil":stencil,"master":master,"x":x,"y":3}));
            assert!(!err, "{text}");
            instances.push(id_text(&serde_json::from_str::<Value>(&text).unwrap()["id"]));
        }
        let parts_of = |s: &mut Server, id: &str| {
            let (err, text) = call(s, "shape_parts", json!({"id":id}));
            assert!(!err, "{text}");
            serde_json::from_str::<Value>(&text).unwrap()["parts"].as_array().cloned().unwrap()
        };
        let fills = |parts: &[Value]| parts.iter().map(|part| part["fill"].as_str().unwrap_or("").to_string()).collect::<Vec<_>>();
        let before = parts_of(&mut s, &instances[0]);
        assert!(before.len() >= 2 && before.iter().all(|part| part["editable"] == json!(true)), "{before:?}");
        let target = before.iter().find(|part| part["fill"].as_str().is_some_and(|f| f.eq_ignore_ascii_case("#ffcc00"))).expect("the lamp part");
        let (err, text) = call(&mut s, "style_shapes", json!({"ids":[target["id"].clone()],"style":{"fill":"#cc0000"}}));
        assert!(!err, "{text}");
        let after = parts_of(&mut s, &instances[0]);
        let (was, now) = (fills(&before), fills(&after));
        assert_eq!(was.iter().zip(&now).filter(|(a, b)| a != b).count(), 1, "exactly one part changed: {was:?} -> {now:?}");
        assert!(now.iter().any(|f| f.eq_ignore_ascii_case("#cc0000")), "{now:?}");
        for other in &instances[1..] {
            assert_eq!(fills(&parts_of(&mut s, other)), was, "the other instances keep their colours");
        }
        assert!(call(&mut s, "shape_parts", json!({"id":"9999"})).0, "no such shape");
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn page_picture_returns_a_bounded_png_image_and_refuses_the_rest() {
        let mut s = Server::new(std::env::temp_dir());
        call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":0.5,"y0":0.5,"x1":10.5,"y1":8.0}));
        let r = s.handle(&json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"page_picture","arguments":{"scale":0.5}}})).unwrap()["result"].clone();
        assert_ne!(r["isError"], json!(true), "{r}");
        assert_eq!(r["content"][1]["mimeType"], "image/png");
        let data = r["content"][1]["data"].as_str().unwrap();
        assert!(data.starts_with("iVBORw0KGgo"), "a base64 PNG: {}", &data[..20.min(data.len())]);
        let (err, text) = call(&mut s, "page_picture", json!({"scale":4}));
        assert!(err && text.contains("Use a smaller scale"), "a picture past the bound is refused: {text}");
        assert!(call(&mut s, "page_picture", json!({"scale":50})).0, "a scale out of range is refused");
        assert!(call(&mut s, "page_picture", json!({"page":9})).0, "no such page");
        assert_eq!(base64(b"Man"), "TWFu");
        assert_eq!(base64(b"Ma"), "TWE=");
        assert_eq!(base64(b"M"), "TQ==");
    }

    #[test]
    fn a_connector_route_is_kept_moved_by_a_segment_and_given_back() {
        let mut s = Server::new(std::env::temp_dir());
        let shape = |s: &mut Server, x: f64, y: f64| serde_json::from_str::<Value>(&call(s, "draw_shape", json!({"kind":"rectangle","x0":x,"y0":y,"x1":x + 1.0,"y1":y + 1.0})).1).unwrap()["id"].clone();
        let (a, b) = (shape(&mut s, 1.0, 6.0), shape(&mut s, 5.0, 2.0));
        let (_, text) = call(&mut s, "add_connector", json!({"from":{"id":a.clone()},"to":{"id":b.clone()}}));
        let line = serde_json::from_str::<Value>(&text).unwrap()["id"].as_str().unwrap().to_string();
        // a shape that is not a connector is passed over, so nothing changes
        let (err, text) = call(&mut s, "set_connector_route", json!({"mode":"keep","ids":[a.clone()]}));
        assert!(!err && serde_json::from_str::<Value>(&text).unwrap()["changed"] == 0, "{text}");
        let (err, text) = call(&mut s, "set_connector_route", json!({"mode":"sideways"}));
        assert!(err && text.contains("keep"), "{text}");
        // moving a segment keeps the route; "auto" for the whole page gives it back
        let (err, text) = call(&mut s, "move_connector_segment", json!({"id":line.clone(),"segment":0,"offset":0.5}));
        assert!(!err, "{text}");
        let (err, text) = call(&mut s, "set_connector_route", json!({"mode":"keep"}));
        assert!(!err && serde_json::from_str::<Value>(&text).unwrap()["changed"] == 0, "it was kept already: {text}");
        let (err, text) = call(&mut s, "set_connector_route", json!({"mode":"auto"}));
        assert!(!err && serde_json::from_str::<Value>(&text).unwrap()["changed"] == 1, "{text}");
        assert!(call(&mut s, "move_connector_segment", json!({"id":a.clone(),"segment":0,"offset":0.5})).0, "a rectangle is not a connector");
    }

    #[test]
    fn quick_styles_connector_ends_reversing_and_lock() {
        let mut s = Server::new(std::env::temp_dir());
        let shape = |s: &mut Server, x: f64| serde_json::from_str::<Value>(&call(s, "draw_shape", json!({"kind":"rectangle","x0":x,"y0":1,"x1":x + 2.0,"y1":2})).1).unwrap()["id"].clone();
        let (a, b) = (shape(&mut s, 1.0), shape(&mut s, 5.0));
        let fill = |s: &mut Server| serde_json::from_str::<Value>(&call(s, "list_shapes", json!({})).1).unwrap()[0]["fill"].clone();
        let before = fill(&mut s);
        let (err, text) = call(&mut s, "apply_quick_style", json!({"ids":[a.clone()],"style":"Dark"}));
        assert!(!err, "{text}");
        assert_ne!(fill(&mut s), before, "the quick style changed the fill");
        let (err, text) = call(&mut s, "apply_quick_style", json!({"ids":[a.clone()],"style":"Neon"}));
        assert!(err && text.contains("Plain"), "an unknown style names the ones there are: {text}");
        // line ends for new connectors: a session choice, checked, and taken by the next connector
        let (err, text) = call(&mut s, "set_connector_ends", json!({"beginArrow":13,"endArrow":0}));
        assert!(!err && serde_json::from_str::<Value>(&text).unwrap()["beginArrow"] == 13, "{text}");
        assert!(call(&mut s, "set_connector_ends", json!({"endSize":9})).0, "a size past 6 is refused");
        let (err, text) = call(&mut s, "add_connector", json!({"from":{"id":a.clone()},"to":{"id":b.clone()}}));
        assert!(!err, "{text}");
        let line = serde_json::from_str::<Value>(&text).unwrap()["id"].as_str().unwrap().to_string();
        let cell = |s: &Server, name: &str| -> String {
            let sheet: Value = serde_json::from_str(&s.engine.shape_sheet_json(0, &line).unwrap()).unwrap();
            sheet["cells"].as_array().unwrap().iter().find(|c| c["name"] == name).and_then(|c| c["value"].as_str()).unwrap_or("").to_string()
        };
        assert_eq!((cell(&s, "BeginArrow"), cell(&s, "EndArrow")), ("13".to_string(), "0".to_string()));
        // reversing: the glued begin goes to the other shape
        let begin_x = |s: &mut Server| -> f64 {
            let all: Value = serde_json::from_str(&s.engine.connectors_json(0).unwrap()).unwrap();
            all.as_array().unwrap().iter().find(|c| c["id"] == line.as_str()).unwrap()["begin"]["x"].as_f64().unwrap()
        };
        let was = begin_x(&mut s);
        let (err, text) = call(&mut s, "reverse_connector", json!({"id":line.clone()}));
        assert!(!err, "{text}");
        assert!(begin_x(&mut s) > was + 1.0, "the begin is now at the right shape");
        assert!(call(&mut s, "reverse_connector", json!({"id":a.clone()})).0, "a rectangle is not a connector");
        // lock through style_shapes: the lock cells are set, and cleared again
        let locks = |s: &Server| -> Vec<String> {
            let sheet: Value = serde_json::from_str(&s.engine.shape_sheet_json(0, b.as_str().unwrap()).unwrap()).unwrap();
            ["LockMoveX", "LockMoveY", "LockDelete"].iter().map(|n| sheet["cells"].as_array().unwrap().iter().find(|c| c["name"] == *n).and_then(|c| c["value"].as_str()).unwrap_or("0").to_string()).collect()
        };
        let (err, text) = call(&mut s, "style_shapes", json!({"ids":[b.clone()],"style":{"lock":true}}));
        assert!(!err, "{text}");
        assert!(locks(&s).iter().all(|v| v == "1"), "{:?}", locks(&s));
        let (err, text) = call(&mut s, "style_shapes", json!({"ids":[b.clone()],"style":{"lock":false}}));
        assert!(!err && locks(&s).iter().all(|v| v != "1"), "{text} {:?}", locks(&s));
    }

    #[test]
    fn containers_comments_and_guides() {
        let mut s = Server::new(std::env::temp_dir());
        let id = |text: &str| serde_json::from_str::<Value>(text).map(|v| id_text(&v["id"])).unwrap_or_default();
        let a = id(&call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":1,"y0":1,"x1":3,"y1":2})).1);
        let b = id(&call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":4,"y0":1,"x1":6,"y1":2})).1);
        // a container round both, its settings changed in one undo step, fitted, and disbanded
        let (err, text) = call(&mut s, "insert_container", json!({"ids":[a.clone(), b.clone()]}));
        assert!(!err, "{text}");
        let box_id = id(&text);
        let settings = |s: &mut Server, args: Value| serde_json::from_str::<Value>(&call(s, "container_settings", args).1).unwrap_or(Value::Null);
        let first = settings(&mut s, json!({"id":box_id}));
        assert_eq!(first["members"].as_array().map(Vec::len), Some(2), "{first}");
        let depth = s.engine.undo_depth();
        let changed = settings(&mut s, json!({"id":box_id,"margin":0.5,"growAsNeeded":false,"lockMembership":true}));
        assert!((changed["margin"].as_f64().unwrap() - 0.5).abs() < 1e-9 && changed["growAsNeeded"] == false && changed["lockMembership"] == true, "{changed}");
        assert_eq!(s.engine.undo_depth(), depth + 1, "three settings, one undo step");
        assert!(call(&mut s, "container_settings", json!({"id":box_id,"margin":9})).0, "a margin past 5 in is refused");
        assert!(call(&mut s, "container_settings", json!({"id":a.clone()})).0, "a rectangle is not a container");
        assert!(!call(&mut s, "fit_container", json!({"id":box_id})).0);
        assert!(!call(&mut s, "disband_container", json!({"id":box_id})).0);
        let shapes: Value = serde_json::from_str(&call(&mut s, "list_shapes", json!({})).1).unwrap();
        assert!(shapes.as_array().unwrap().iter().all(|r| id_text(&r["id"]) != box_id), "the container is gone, its members stay");
        assert_eq!(shapes.as_array().unwrap().len(), 2);
        // comments: on a shape, with a date, changed and deleted
        let (err, text) = call(&mut s, "add_comment", json!({"text":"check | this","shape":a.clone()}));
        assert!(!err, "{text}");
        let note = id(&text);
        assert!(!note.is_empty(), "{text}");
        let list: Value = serde_json::from_str(&call(&mut s, "list_comments", json!({})).1).unwrap();
        let entry = list.as_array().unwrap().iter().find(|c| id_text(&c["id"]) == note).unwrap().clone();
        assert_eq!((entry["text"].as_str(), entry["author"].as_str(), entry["initials"].as_str(), id_text(&entry["shape"])), (Some("check | this"), Some("AI assistant"), Some("AA"), a.clone()));
        assert!(entry["date"].as_str().is_some_and(|d| d.len() == 19 && d.as_bytes()[10] == b'T'), "{entry}");
        assert!(!call(&mut s, "edit_comment", json!({"id":note,"text":"done"})).0);
        let list: Value = serde_json::from_str(&call(&mut s, "list_comments", json!({})).1).unwrap();
        assert!(list.as_array().unwrap().iter().any(|c| c["text"] == "done"));
        // a reply names its parent and goes with it
        let (err, text) = call(&mut s, "reply_comment", json!({"id":note.clone(),"text":"agreed","author":"Bo Li"}));
        assert!(!err, "{text}");
        let reply = id(&text);
        let list: Value = serde_json::from_str(&call(&mut s, "list_comments", json!({})).1).unwrap();
        let entry = list.as_array().unwrap().iter().find(|c| id_text(&c["id"]) == reply).unwrap().clone();
        assert_eq!((id_text(&entry["parent"]), entry["initials"].as_str(), id_text(&entry["shape"])), (note.clone(), Some("BL"), a.clone()));
        assert!(call(&mut s, "reply_comment", json!({"id":"999","text":"x"})).0, "no such comment");
        assert!(call(&mut s, "reply_comment", json!({"id":note.clone(),"text":"x","author":"A|B"})).0, "a separator in the author is refused");
        assert!(!call(&mut s, "delete_comment", json!({"id":note})).0);
        assert!(call(&mut s, "list_comments", json!({})).1.trim() == "[]", "the reply went with its comment");
        assert!(call(&mut s, "add_comment", json!({"text":"x","author":"A|B"})).0, "a separator in the author is refused");
        // guides
        let (err, text) = call(&mut s, "add_guide", json!({"vertical":true,"at":2.5}));
        assert!(!err, "{text}");
        let guide = id(&text);
        assert!(!call(&mut s, "add_guide", json!({"vertical":false,"at":4})).0);
        let guides: Value = serde_json::from_str(&call(&mut s, "list_guides", json!({})).1).unwrap();
        let list = guides.as_array().unwrap();
        assert_eq!(list.len(), 2);
        let vertical = list.iter().find(|g| id_text(&g["id"]) == guide).unwrap();
        assert!(vertical["vertical"] == true && (vertical["x"].as_f64().unwrap() - 2.5).abs() < 1e-6, "{vertical}");
        assert!(list.iter().any(|g| g["vertical"] == false && (g["y"].as_f64().unwrap() - 4.0).abs() < 1e-6), "{guides}");
        assert!(!call(&mut s, "move_guide", json!({"id":guide,"at":3})).0);
        let guides: Value = serde_json::from_str(&call(&mut s, "list_guides", json!({})).1).unwrap();
        assert!(guides.as_array().unwrap().iter().any(|g| id_text(&g["id"]) == guide && (g["x"].as_f64().unwrap() - 3.0).abs() < 1e-6));
        assert!(!call(&mut s, "delete_guide", json!({"id":guide})).0);
        let guides: Value = serde_json::from_str(&call(&mut s, "list_guides", json!({})).1).unwrap();
        assert_eq!(guides.as_array().unwrap().len(), 1);
    }

    #[test]
    fn change_shape_tidy_spacing_and_the_text_block() {
        let mut s = Server::new(std::env::temp_dir());
        let id = |text: &str| serde_json::from_str::<Value>(text).map(|v| id_text(&v["id"])).unwrap_or_default();
        let shapes = |s: &mut Server| serde_json::from_str::<Value>(&call(s, "list_shapes", json!({})).1).unwrap().as_array().unwrap().clone();
        // three shapes in a rough row with uneven gaps
        let a = id(&call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":1,"y0":1,"x1":2,"y1":2,"text":"A"})).1);
        let b = id(&call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":2.5,"y0":1.1,"x1":3.5,"y1":2.1})).1);
        let c = id(&call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":6,"y0":0.9,"x1":7,"y1":1.9})).1);
        let (err, text) = call(&mut s, "tidy_spacing", json!({"ids":[a.clone(), b.clone(), c.clone()]}));
        assert!(!err && serde_json::from_str::<Value>(&text).unwrap()["moved"].as_u64().unwrap() > 0, "{text}");
        let rows = shapes(&mut s);
        let at = |id: &str| rows.iter().find(|r| id_text(&r["id"]) == id).map(|r| (r["x"].as_f64().unwrap(), r["y"].as_f64().unwrap())).unwrap();
        let (pa, pb, pc) = (at(&a), at(&b), at(&c));
        assert!(((pb.0 - pa.0) - (pc.0 - pb.0)).abs() < 1e-6, "even gaps: {pa:?} {pb:?} {pc:?}");
        assert!((pa.1 - pb.1).abs() < 1e-6 && (pb.1 - pc.1).abs() < 1e-6, "one row: {pa:?} {pb:?} {pc:?}");
        assert!(call(&mut s, "tidy_spacing", json!({"ids":[a.clone()]})).0, "one shape is refused");
        // the text block moves inside the shape
        let block = |s: &Server| {
            let doc = s.engine.document().unwrap();
            let shape = doc.pages[0].shapes.iter().find(|shape| shape.visio_id.as_deref() == Some(a.as_str())).unwrap();
            let tb = shape.text_box.as_ref().unwrap();
            (tb["x"].as_f64().unwrap(), tb["y"].as_f64().unwrap())
        };
        let before = block(&s);
        let (err, text) = call(&mut s, "move_text_block", json!({"id":a.clone(),"dx":0.25,"dy":0}));
        assert!(!err, "{text}");
        assert!(block(&s).0 > before.0, "the block moved right: {before:?} -> {:?}", block(&s));
        // Change Shape with a master of the built-in stencil: a new shape in the old one's place
        let stencil: Value = serde_json::from_str(&call(&mut s, "open_stencil", json!({})).1).unwrap();
        let master = id_text(&stencil["masters"][1]["id"]);
        let count = shapes(&mut s).len();
        let (err, text) = call(&mut s, "change_shape", json!({"id":c.clone(),"stencil":stencil["stencil"],"master":master}));
        assert!(!err, "{text}");
        let replaced = id(&text);
        let rows = shapes(&mut s);
        assert_eq!(rows.len(), count, "one shape for one");
        assert!(rows.iter().all(|r| id_text(&r["id"]) != c) && rows.iter().any(|r| id_text(&r["id"]) == replaced), "{rows:?}");
        assert!(call(&mut s, "change_shape", json!({"id":"999","master":master})).0, "no such shape");
    }

    #[test]
    fn connector_ends_are_glued_or_loose() {
        let mut s = Server::new(std::env::temp_dir());
        let (err, text) = call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":1,"y0":1,"x1":3,"y1":2}));
        assert!(!err, "{text}");
        let shape = serde_json::from_str::<Value>(&text).unwrap()["id"].clone();
        let mut connect = |from: Value, to: Value| call(&mut s, "add_connector", json!({"from":from,"to":to}));
        let (err, loose) = connect(json!({"x":1,"y":5}), json!({"x":4,"y":6}));
        assert!(!err, "{loose}");
        let (err, half) = connect(json!({"id":shape}), json!({"x":6,"y":4}));
        assert!(!err, "{half}");
        // refused: both kinds at once, half a position, a side without a shape, text for a number, ends on top of each other
        for end in [json!({"id":shape,"x":1,"y":1}), json!({"x":1}), json!({"x":1,"y":1,"side":2}), json!({"x":"1","y":1}), json!({})] {
            let (err, text) = connect(end.clone(), json!({"x":7,"y":7}));
            assert!(err && text.starts_with("from"), "{end}: {text}");
        }
        assert!(connect(json!({"x":2,"y":2}), json!({"x":2,"y":2})).0);
        let list: Value = serde_json::from_str(&call(&mut s, "list_connectors", json!({})).1).unwrap();
        let list = list.as_array().unwrap();
        assert_eq!(list.len(), 2, "{list:?}");
        let id = |text: &str| serde_json::from_str::<Value>(text).unwrap()["id"].clone();
        let find = |wanted: &Value| list.iter().find(|c| c["id"] == *wanted).unwrap();
        let loose = find(&id(&loose));
        assert!(loose["begin"]["glue"].is_null() && loose["end"]["glue"].is_null(), "{loose}");
        assert!(loose["end"]["x"].as_f64() > loose["begin"]["x"].as_f64(), "{loose}");
        let half = find(&id(&half));
        assert_eq!(half["begin"]["glue"]["sheet"], shape, "{half}");
        assert!(half["end"]["glue"].is_null(), "{half}");
    }

    #[test]
    fn a_path_outside_the_root_is_refused() {
        let s = Server::new(std::env::temp_dir().join("lcroot"));
        assert!(s.inside(Some(&json!("../x"))).is_err());
        assert!(s.inside(Some(&json!("a/../../x"))).is_err());
        assert!(s.inside(Some(&json!("a/b.vsdx"))).is_ok());
        assert!(s.inside(None).is_err());
    }

    /// The package check reads only below the root, changes nothing, and tells a healthy file from a damaged one.
    #[test]
    fn import_mermaid_draws_a_new_page_reports_losses_and_stays_below_the_root() {
        let dir = std::env::temp_dir().join(format!("lc-mcp-mermaid-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("f.mmd"), "flowchart LR\nA[One] --> B{Two}\nstyle A fill:#f00").unwrap();
        let mut s = Server::new(dir.clone());
        call(&mut s, "new_drawing", json!({}));
        let (bad, text) = call(&mut s, "import_mermaid", json!({"path":"f.mmd","name":"Flow"}));
        assert!(!bad, "{text}");
        let made: Value = serde_json::from_str(&text).unwrap();
        assert_eq!((made["page"].as_u64(), made["nodes"].as_u64(), made["connectors"].as_u64()), (Some(1), Some(2), Some(1)), "{text}");
        assert!(made["losses"].to_string().contains("style"), "{text}");
        assert!(call(&mut s, "import_mermaid", json!({"text":"sequenceDiagram\nA->>B: x"})).0, "other diagrams are refused");
        assert!(call(&mut s, "import_mermaid", json!({"path":"../f.mmd"})).0, "outside the root");
        assert!(call(&mut s, "import_mermaid", json!({})).0 && call(&mut s, "import_mermaid", json!({"text":"a","path":"f.mmd"})).0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn export_share_writes_one_read_only_page_below_the_root() {
        let dir = std::env::temp_dir().join(format!("lc-mcp-share-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut s = Server::new(dir.clone());
        call(&mut s, "new_drawing", json!({}));
        let (bad, text) = call(&mut s, "export", json!({"format":"share","path":"look.html"}));
        assert!(!bad, "{text}");
        let html = std::fs::read_to_string(dir.join("look.html")).unwrap();
        assert!(html.contains("Content-Security-Policy") && html.contains("id=\"share-data\""), "a share file");
        assert!(call(&mut s, "export", json!({"format":"share","path":"../look.html"})).0, "outside the root");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_review_lists_the_changes_and_keeps_or_rejects_them() {
        let dir = std::env::temp_dir().join(format!("lc-mcp-review-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut s = Server::new(dir.clone());
        call(&mut s, "new_drawing", json!({}));
        assert!(call(&mut s, "review_changes", json!({})).0, "no review yet");
        assert!(!call(&mut s, "review_begin", json!({})).0);
        assert!(call(&mut s, "review_begin", json!({})).0, "one at a time");
        let (bad, text) = call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":1,"y0":1,"x1":2,"y1":2,"text":"Added"}));
        assert!(!bad, "{text}");
        let (bad, text) = call(&mut s, "review_changes", json!({}));
        assert!(!bad, "{text}");
        let seen: Value = serde_json::from_str(&text).unwrap();
        assert_eq!((seen["added"].as_u64(), seen["removed"].as_u64()), (Some(1), Some(0)), "{text}");
        let (bad, text) = call(&mut s, "review_changes", json!({"page":0,"path":"before.svg"}));
        assert!(!bad && std::fs::read_to_string(dir.join("before.svg")).unwrap().starts_with("<svg"), "{text}");
        assert!(call(&mut s, "review_changes", json!({"page":0,"path":"../before.svg"})).0, "outside the root");
        let (bad, text) = call(&mut s, "review_reject", json!({}));
        assert!(!bad, "{text}");
        let shapes = |s: &mut Server| serde_json::from_str::<Value>(&call(s, "list_shapes", json!({})).1).map(|v| v.as_array().map_or(0, Vec::len)).unwrap_or(0);
        assert_eq!(shapes(&mut s), 0, "rejected: the page is empty again");
        assert!(call(&mut s, "review_accept", json!({})).0, "the review is over");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn import_table_previews_then_draws_below_the_root_only() {
        let dir = std::env::temp_dir().join(format!("lc-mcp-table-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("org.csv"), "id,name,boss\n1,\"Ada, CEO\",\n\n2,Bo,1\n3,Cy,1\n").unwrap();
        let mut s = Server::new(dir.clone());
        call(&mut s, "new_drawing", json!({}));
        let args = json!({"path":"org.csv","idColumn":1,"labelColumn":2,"parentColumn":3});
        let (bad, text) = call(&mut s, "import_table", json!({"path":"org.csv","idColumn":1,"labelColumn":2,"parentColumn":3,"preview":true}));
        assert!(!bad, "{text}");
        let seen: Value = serde_json::from_str(&text).unwrap();
        assert_eq!((seen["boxes"].as_u64(), seen["connectors"].as_u64()), (Some(3), Some(2)), "{text}");
        let (bad, text) = call(&mut s, "import_table", args);
        assert!(!bad, "{text}");
        let made: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(made["shapes"].as_array().map(Vec::len), Some(3));
        assert!(call(&mut s, "import_table", json!({"path":"../org.csv"})).0, "outside the root");
        assert!(call(&mut s, "import_table", json!({})).0, "a table is required");
        assert!(call(&mut s, "import_table", json!({"path":"org.csv","csv":"a"})).0, "not both");
        assert!(call(&mut s, "import_table", json!({"csv":"a,b\n1,2","idColumn":0})).0, "columns count from 1");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn validate_package_checks_a_file_below_the_root_and_refuses_one_outside() {
        let root = std::env::temp_dir().join(format!("lcmcp-validate-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let mut s = Server::new(root.clone());
        assert!(!call(&mut s, "save", json!({"path":"good.vsdx"})).0);
        let whole = std::fs::read(root.join("good.vsdx")).unwrap();
        std::fs::write(root.join("cut.vsdx"), &whole[..whole.len() / 2]).unwrap();
        std::fs::write(root.join("empty.vssx"), []).unwrap();

        let good: Value = serde_json::from_str(&call(&mut s, "validate_package", json!({"path":"good.vsdx"})).1).unwrap();
        assert_eq!((good["opens"].clone(), good["errors"].clone()), (json!(true), json!(0)), "{good}");
        let cut: Value = serde_json::from_str(&call(&mut s, "validate_package", json!({"path":"cut.vsdx"})).1).unwrap();
        assert_eq!(cut["opens"], json!(false));
        assert!(cut["errors"].as_u64().unwrap() >= 1);
        let empty: Value = serde_json::from_str(&call(&mut s, "validate_package", json!({"path":"empty.vssx"})).1).unwrap();
        assert_eq!(empty["diagnostics"][0]["rule"], "zip-empty");
        // the file is only read
        assert_eq!(std::fs::read(root.join("good.vsdx")).unwrap(), whole);
        assert!(call(&mut s, "validate_package", json!({"path":"../good.vsdx"})).0, "outside the root");
        assert!(call(&mut s, "validate_package", json!({})).0, "a path is required");
        std::fs::remove_dir_all(&root).ok();
    }

    /// Open and Repair opens a repaired copy, leaves the file as it was, and reads only below the root.
    #[test]
    fn save_to_stencil_makes_a_stencil_adds_to_it_and_stays_below_the_root() {
        let root = std::env::temp_dir().join(format!("layoutcraft-mcp-stencil-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let mut s = Server::new(root.clone());
        assert!(!call(&mut s, "new_drawing", json!({})).0);
        let (err, text) = call(&mut s, "draw_shape", json!({"kind":"rectangle","x0":1,"y0":1,"x1":3,"y1":2}));
        assert!(!err, "{text}");
        let id: Value = serde_json::from_str(&text).unwrap_or(Value::String(text.clone()));
        let id = id.get("id").map(id_text).unwrap_or_else(|| id_text(&id));
        for expected in ["Box", "Box.2"] {
            let (err, text) = call(&mut s, "save_to_stencil", json!({"path":"own.vssx","ids":[id],"name":"Box"}));
            assert!(!err, "{text}");
            assert_eq!(serde_json::from_str::<Value>(&text).unwrap()["name"], expected, "{text}");
        }
        let (err, text) = call(&mut s, "open_stencil", json!({"path":"own.vssx"}));
        assert!(!err && text.contains("Box.2"), "{text}");
        assert!(call(&mut s, "save_to_stencil", json!({"path":"../out.vssx","ids":[id]})).0, "outside the root");
        assert!(call(&mut s, "save_to_stencil", json!({"path":"own.vsdx","ids":[id]})).0, "not a stencil name");
        // a master of the file is renamed and the file saved
        let (_, listed) = call(&mut s, "save_to_stencil", json!({"path":"own.vssx","ids":[id],"name":"Third"}));
        let master = serde_json::from_str::<Value>(&listed).unwrap()["master"].clone();
        let (err, text) = call(&mut s, "edit_stencil", json!({"path":"own.vssx","change":"rename","master":master,"name":"Lid"}));
        assert!(!err && text.contains("Lid"), "{text}");
        let (_, text) = call(&mut s, "open_stencil", json!({"path":"own.vssx"}));
        assert!(text.contains("Lid") && !text.contains("Third"), "{text}");
        assert!(call(&mut s, "edit_stencil", json!({"path":"../own.vssx","change":"delete","master":"2"})).0, "outside the root");
        let (err, text) = call(&mut s, "edit_stencil", json!({"path":"own.vssx","change":"to_drawing","master":master,"drawing":"lid.vsdx"}));
        assert!(!err && root.join("lid.vsdx").exists(), "{text}");
        let before = std::fs::read(root.join("own.vssx")).unwrap();
        let (err, text) = call(&mut s, "edit_stencil", json!({"path":"own.vssx","change":"from_drawing","master":master,"drawing":"lid.vsdx"}));
        assert!(!err && std::fs::read(root.join("own.vssx")).unwrap() != before, "{text}");
        assert!(call(&mut s, "edit_stencil", json!({"path":"own.vssx","change":"to_drawing","master":master,"drawing":"../lid.vsdx"})).0, "outside the root");
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn open_and_repair_opens_a_repaired_copy_and_leaves_the_file_alone() {
        let root = std::env::temp_dir().join(format!("lcmcp-repair-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let mut s = Server::new(root.clone());
        assert!(!call(&mut s, "save", json!({"path":"good.vsdx"})).0);
        // the same drawing without its [Content_Types].xml (a package Visio refuses)
        let package = layoutcraft_vsdx::Package::from_bytes(&std::fs::read(root.join("good.vsdx")).unwrap()).unwrap();
        let broken = layoutcraft_vsdx::writer::write_package_edit(&package, Default::default(), &["[Content_Types].xml".to_string()]).unwrap();
        std::fs::write(root.join("broken.vsdx"), &broken).unwrap();
        assert!(!call(&mut s, "new_drawing", json!({})).0);

        let (err, text) = call(&mut s, "open_and_repair", json!({"path":"broken.vsdx"}));
        assert!(!err, "{text}");
        let report: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(report["fixed"][0]["rule"], "repair-content-types-rebuilt");
        assert_eq!(report["remaining"]["errors"], json!(0));
        assert!(!call(&mut s, "list_pages", json!({})).0);
        assert_eq!(std::fs::read(root.join("broken.vsdx")).unwrap(), broken, "the file is not changed");
        assert!(call(&mut s, "open_and_repair", json!({"path":"../broken.vsdx"})).0, "outside the root");
        std::fs::write(root.join("junk.vsdx"), b"junk").unwrap();
        let (err, text) = call(&mut s, "open_and_repair", json!({"path":"junk.vsdx"}));
        assert!(err && text.contains("cannot be repaired"), "{text}");
        std::fs::remove_dir_all(&root).ok();
    }
}
