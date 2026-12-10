//! Reading DWG files, the AutoCAD drawing format (stage 1: the R13/R14 container).
//!
//! Evidence (AGENTS rule 14): the public "Open Design Specification for .dwg files" of the Open Design Alliance, chapters 2.6 (modular
//! chars), 2.14 (CRCs), 3 (R13-R15 file organisation), 10 (class section) and 23 (object map). No other reader's source was consulted.
//! The plan and its stages are in `docs/` (see `docs/64-dwg-reader.md`).
//!
//! This module only frames a file: the file header, the section locators, the sections with their sentinels and checks, and the object
//! map (handle to file position). The bit-coded contents of the sections (header variables, classes, entities) come in later stages.

mod bits;
mod classes;
mod container;
mod crc;
mod objects;

pub use container::{
    class_section, header_variables_section, object_map, read_header, section_bytes, DwgHeader, DwgVersion, ObjectLocation, SectionLocator,
};
pub use bits::BitReader;
pub use classes::{classes, ClassDefinition};
pub use crc::crc16;
pub use objects::{absolute_handle, entity_layer, read_layer, Layer, builtin_entity, read_light_polyline, LightPolyline, read_envelope, read_primitive, EntityFields, ObjectEnvelope, Primitive, TYPE_ARC, TYPE_CIRCLE, TYPE_LINE};
