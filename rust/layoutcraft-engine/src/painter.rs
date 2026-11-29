//! Copy Format: the look of one shape as a style that `Engine::edit` op 10 can give to others.

use crate::Engine;

impl Engine {
    /// The look of shape `id` of `page` (fill, line, shadow and text) as the JSON style of `edit` op 10, taken from what
    /// the shape is drawn with: colours that came from a theme are copied as plain colours; gradients, patterns of the
    /// fill and effects other than the shadow are not copied.
    pub fn format_of(&self, page: usize, id: &str) -> Result<String, String> {
        let shape = self
            .document()
            .and_then(|document| document.pages.get(page))
            .and_then(|page| page.shapes.iter().find(|shape| shape.visio_id.as_deref() == Some(id)))
            .ok_or_else(|| format!("shape {id} has no format to copy"))?;
        let mut style = serde_json::Map::new();
        let mut put = |key: &str, value: serde_json::Value| {
            style.insert(key.to_string(), value);
        };
        let colour = |value: &Option<String>| value.clone().filter(|value| value == "none" || (value.len() == 7 && value.starts_with('#')));
        if let Some(fill) = colour(&shape.fill) {
            put("fill", fill.into());
        }
        if let Some(line) = colour(&shape.stroke) {
            put("line", line.into());
        }
        if let Some(width) = shape.stroke_width.filter(|width| *width >= 0.0) {
            put("weight", width.into());
        }
        // the line pattern's number is a cell the drawing keeps; a plain line needs none
        let pattern = self.style_info_json(page, id).ok().and_then(|info| serde_json::from_str::<serde_json::Value>(&info).ok()).and_then(|info| info["linePattern"].as_f64());
        match pattern {
            Some(pattern) => put("pattern", (pattern.round().clamp(0.0, 23.0) as u32).into()),
            None if shape.stroke_style.as_deref().is_none_or(|name| name == "solid") && shape.stroke.as_deref() != Some("none") => put("pattern", 1.into()),
            None => {}
        }
        put("fillTrans", (1.0 - shape.fill_opacity.unwrap_or(1.0)).clamp(0.0, 1.0).into());
        put("lineTrans", (1.0 - shape.stroke_opacity.unwrap_or(1.0)).clamp(0.0, 1.0).into());
        put("shadow", shape.shadow.is_some().into());
        if let Some(text) = colour(&shape.text_color).filter(|value| value != "none") {
            put("textColor", text.into());
        }
        if let Some(pixels) = shape.font_size.filter(|size| *size > 0.0) {
            put("fontPt", ((pixels * 72.0 / 96.0 * 100.0).round() / 100.0).into());
        }
        if let Some(family) = shape.font_family.clone().filter(|family| !family.is_empty()) {
            put("fontFamily", family.into());
        }
        put("bold", shape.bold.unwrap_or(false).into());
        put("italic", shape.italic.unwrap_or(false).into());
        put("underline", shape.underline.unwrap_or(false).into());
        if let Some(place) = shape.v_align.clone() {
            put("vAlign", place.into());
        }
        Ok(serde_json::Value::Object(style).to_string())
    }
}

#[cfg(test)]
mod tests {
    use crate::Engine;

    #[test]
    fn the_copied_format_gives_another_shape_the_same_look() {
        let mut engine = Engine::new();
        engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
        let a = engine.draw(0, 0, 1.0, 1.0, 3.0, 2.0).unwrap();
        let b = engine.draw(0, 0, 5.0, 1.0, 7.0, 2.0).unwrap();
        let style = r##"{"fill":"#ff8800","line":"#003366","weight":4,"pattern":2,"fillTrans":0.25,"shadow":true,"textColor":"#112233","fontPt":18,"bold":true,"vAlign":"top"}"##;
        engine.edit(0, 10, &format!("{a}\n{style}"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
        let look = |engine: &Engine, id: &str| {
            let shape = engine.document().unwrap().pages[0].shapes.iter().find(|shape| shape.visio_id.as_deref() == Some(id)).unwrap().clone();
            (shape.fill, shape.stroke, shape.stroke_width, shape.stroke_style, shape.fill_opacity, shape.shadow.is_some(), shape.text_color, shape.font_size, shape.bold, shape.v_align)
        };
        let frame = |engine: &Engine| engine.document().unwrap().pages[0].shapes.iter().map(|shape| (shape.x, shape.y, shape.w, shape.h)).collect::<Vec<_>>();
        let places = frame(&engine);
        assert_ne!(look(&engine, &a), look(&engine, &b));
        let copied = engine.format_of(0, &a).unwrap();
        engine.edit(0, 10, &format!("{b}\n{copied}"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
        assert_eq!(look(&engine, &a), look(&engine, &b), "{copied}");
        assert_eq!(frame(&engine), places, "only the look is copied");
        assert!(engine.format_of(0, "999").is_err());
    }
}
