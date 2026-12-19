//! Templates of our own for File > New from template (todo T3-04): small starter drawings built from our own shapes and connectors, so no
//! template, stencil or artwork of anyone else is in them (`PROVENANCE.md`: written by the program, nothing copied). A page is US Letter, or
//! A4 when `metric` is set. The new drawing has no undo history: the template is how it starts.
use crate::Engine;

/// `(id, name, what it is)` of the built-in templates.
pub const BUILTIN_TEMPLATES: &[(&str, &str, &str)] = &[
    ("flowchart", "Flowchart", "Start, a step, a decision with a way back, and an end"),
    ("org-chart", "Org chart", "One head, three leads and two people under the first lead"),
    ("timeline", "Timeline", "A line with five milestones, labelled below"),
    ("network", "Network", "A router, a switch and three connected devices"),
    ("floor-plan", "Floor plan", "Three rooms around a hall, with a table in the hall"),
];

const ROUNDED: i32 = 1;
const ELLIPSE: i32 = 2;
const DIAMOND: i32 = 3;
const RECTANGLE: i32 = 0;
const TEXTBOX: i32 = 5;

impl Engine {
    /// Start a new drawing from the built-in template `id` (see `BUILTIN_TEMPLATES`).
    pub fn new_from_builtin(&mut self, id: &str, metric: bool) -> Result<(), String> {
        let (_, name, _) = BUILTIN_TEMPLATES.iter().find(|(known, ..)| *known == id).ok_or_else(|| format!("no built-in template {id}"))?;
        let (width, height) = if metric { (11.693, 8.268) } else { (11.0, 8.5) };
        self.new_blank(width, height, metric, name)?;
        match id {
            "flowchart" => self.template_flowchart(width, height)?,
            "org-chart" => self.template_org_chart(width, height)?,
            "network" => self.template_network(width, height)?,
            "floor-plan" => self.template_floor_plan(width, height)?,
            _ => self.template_timeline(width, height)?,
        }
        self.history.clear();
        Ok(())
    }

    /// A shape of `kind` centred at (`cx`, `cy`) inches (y up), `w` by `h`, with `text`.
    fn template_shape(&mut self, kind: i32, cx: f64, cy: f64, w: f64, h: f64, text: &str) -> Result<String, String> {
        let id = self.draw(0, kind, cx - w / 2.0, cy - h / 2.0, cx + w / 2.0, cy + h / 2.0)?;
        if !text.is_empty() {
            self.edit(0, 8, &format!("{id}\n{text}"), 0.0, 0.0, 0.0, 0.0, 0)?;
        }
        Ok(id)
    }

    fn template_flowchart(&mut self, width: f64, height: f64) -> Result<(), String> {
        let x = width / 2.0;
        let top = height - 1.0;
        let start = self.template_shape(ROUNDED, x, top, 1.8, 0.7, "Start")?;
        let work = self.template_shape(RECTANGLE, x, top - 1.4, 2.0, 0.8, "Do the work")?;
        let check = self.template_shape(DIAMOND, x, top - 2.9, 2.4, 1.2, "Good enough?")?;
        let done = self.template_shape(ROUNDED, x, top - 4.4, 1.8, 0.7, "Done")?;
        let rework = self.template_shape(RECTANGLE, x + 3.6, top - 2.9, 2.0, 0.8, "Rework")?;
        self.add_connector(0, &start, None, &work, None)?;
        self.add_connector(0, &work, None, &check, None)?;
        self.add_connector(0, &check, None, &done, None)?;
        self.add_connector(0, &check, None, &rework, None)?;
        self.add_connector(0, &rework, None, &work, None)?;
        Ok(())
    }

    fn template_org_chart(&mut self, width: f64, height: f64) -> Result<(), String> {
        let x = width / 2.0;
        let top = height - 1.0;
        let head = self.template_shape(RECTANGLE, x, top, 2.2, 0.8, "Head of the team")?;
        let mut leads = Vec::new();
        for (n, name) in ["Lead one", "Lead two", "Lead three"].iter().enumerate() {
            leads.push(self.template_shape(RECTANGLE, x + (n as f64 - 1.0) * 3.2, top - 1.6, 2.2, 0.8, name)?);
            self.add_connector(0, &head, None, &leads[n], None)?;
        }
        for (n, name) in ["Person A", "Person B"].iter().enumerate() {
            let person = self.template_shape(RECTANGLE, x - 3.2 + (n as f64 - 0.5) * 2.5, top - 3.2, 2.0, 0.7, name)?;
            self.add_connector(0, &leads[0], None, &person, None)?;
        }
        Ok(())
    }

    fn template_timeline(&mut self, width: f64, height: f64) -> Result<(), String> {
        let y = height / 2.0;
        let line = self.draw(0, 6, 1.0, y, width - 1.0, y)?;
        let _ = line;
        let step = (width - 3.0) / 4.0;
        for (n, name) in ["Kick-off", "Design", "Build", "Test", "Launch"].iter().enumerate() {
            let cx = 1.5 + n as f64 * step;
            self.template_shape(ELLIPSE, cx, y, 0.35, 0.35, "")?;
            self.template_shape(TEXTBOX, cx, y - 0.7, 1.6, 0.5, name)?;
        }
        Ok(())
    }

    fn template_network(&mut self, width: f64, height: f64) -> Result<(), String> {
        let x = width / 2.0;
        let top = height - 1.2;
        let router = self.template_shape(ROUNDED, x, top, 2.0, 0.8, "Router")?;
        let switch = self.template_shape(RECTANGLE, x, top - 1.7, 2.6, 0.8, "Switch")?;
        self.add_connector(0, &router, None, &switch, None)?;
        for (n, name) in ["Server", "Workstation", "Printer"].iter().enumerate() {
            let device = self.template_shape(RECTANGLE, x + (n as f64 - 1.0) * 3.0, top - 3.6, 2.0, 0.8, name)?;
            self.add_connector(0, &switch, None, &device, None)?;
        }
        Ok(())
    }

    fn template_floor_plan(&mut self, width: f64, height: f64) -> Result<(), String> {
        // three rooms along the top, a hall below them with a table; walls are plain rectangles, our own drawing
        let margin = 1.0;
        let room_w = (width - 2.0 * margin) / 3.0;
        let room_h = (height - 2.0 * margin) * 0.45;
        let top = height - margin;
        for (n, name) in ["Office", "Meeting room", "Storage"].iter().enumerate() {
            let cx = margin + room_w * (n as f64 + 0.5);
            self.template_shape(RECTANGLE, cx, top - room_h / 2.0, room_w - 0.15, room_h, name)?;
        }
        let hall_h = height - 2.0 * margin - room_h - 0.15;
        let hall_cy = margin + hall_h / 2.0;
        self.template_shape(RECTANGLE, width / 2.0, hall_cy, width - 2.0 * margin, hall_h, "Hall")?;
        self.template_shape(RECTANGLE, width / 2.0, hall_cy, 3.2, 0.9, "Table")?;
        Ok(())
    }
}
