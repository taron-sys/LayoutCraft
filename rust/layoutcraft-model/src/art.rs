//! Vector art on its way into a drawing: what a reader of another vector format hands to the writer of shapes.
//! It is not part of the document model and is not stored.

#[derive(Debug, Clone, Default)]
pub struct Art {
    /// The size of the whole picture, in pixels (96 per inch), y down.
    pub width: f64,
    pub height: f64,
    /// Back to front.
    pub paths: Vec<ArtPath>,
    /// What could not be carried over, for the user.
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct ArtPath {
    /// One or more runs; runs of one path cut holes into each other.
    pub runs: Vec<ArtRun>,
    pub fill: Option<ArtFill>,
    pub line: Option<ArtLine>,
}

#[derive(Debug, Clone)]
pub struct ArtRun {
    pub start: (f64, f64),
    pub segments: Vec<ArtSegment>,
    pub closed: bool,
}

#[derive(Debug, Clone, Copy)]
pub enum ArtSegment {
    Line((f64, f64)),
    /// A cubic Bezier curve: two control points and the end.
    Curve((f64, f64), (f64, f64), (f64, f64)),
}

#[derive(Debug, Clone)]
pub enum ArtFill {
    /// `#rrggbb` and 0 (opaque) to 1 (invisible).
    Solid(String, f64),
    /// A linear gradient: the direction in degrees (0 = left to right, clockwise on screen) and stops (position 0 to 1, colour,
    /// transparency).
    Linear(f64, Vec<(f64, String, f64)>),
}

#[derive(Debug, Clone)]
pub struct ArtLine {
    pub color: String,
    pub transparency: f64,
    /// In pixels.
    pub width: f64,
    /// Dash and gap lengths in pixels; empty for a solid line.
    pub dashes: Vec<f64>,
    pub round_cap: bool,
}
