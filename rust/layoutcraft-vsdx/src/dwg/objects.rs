//! One object of the object data (specification chapter 20, R13 and R14): the common envelope every object and entity starts with, and the
//! entities that draw lines, arcs and circles.

use super::bits::BitReader;
use super::crc::crc16;
use crate::{Error, Result};

/// The object type numbers of the entities read here (chapter 20.3).
pub const TYPE_ARC: i16 = 0x11;
pub const TYPE_CIRCLE: i16 = 0x12;
pub const TYPE_LINE: i16 = 0x13;

/// What only entities carry in their envelope (chapter 20.4.1).
#[derive(Debug, Clone, PartialEq)]
pub struct EntityFields {
    /// 0 owner reference present, 1 paper space, 2 model space.
    pub mode: u8,
    pub linetype_by_layer: bool,
    /// Whether the previous/next entity links are left out.
    pub no_links: bool,
    /// The colour index: 256 by layer, 0 by block.
    pub color: i16,
    pub linetype_scale: f64,
    /// Bit 0 set: the entity is not shown.
    pub invisible: i16,
}

/// The start of an object: what every object carries before its own data (chapters 20.1, 20.2 and 20.4.1).
#[derive(Debug, Clone, PartialEq)]
pub struct ObjectEnvelope {
    /// The length of the object in bytes, not counting the check value.
    pub length: u32,
    pub object_type: i16,
    pub handle: u64,
    /// The size of the object data in bits, which ends where the handle references begin.
    pub data_bits: u32,
    pub reactors: i32,
    /// Present for entities only.
    pub entity: Option<EntityFields>,
}

/// Whether an object type number of the fixed table (chapter 20.3) is an entity. Types above 500 belong to classes (their class says).
pub fn builtin_entity(object_type: i16) -> bool {
    matches!(object_type, 1..=8 | 0x0A..=0x29 | 0x2B..=0x2F | 0x4A | 0x4D | 0x4E | 0x1F2)
}

/// The envelope of the object that starts at `offset` in the file, with the check value of the whole object verified.
pub fn read_envelope(file: &[u8], offset: u64, is_entity: impl Fn(i16) -> bool) -> Result<(ObjectEnvelope, BitReader<'_>)> {
    let start = usize::try_from(offset).map_err(|_| Error("DWG: an object offset outside the file".to_string()))?;
    let bytes = file.get(start..).ok_or_else(|| Error("DWG: an object offset outside the file".to_string()))?;
    let mut reader = BitReader::new(bytes);
    let length = reader.ms()?;
    let header_bytes = reader.position() / 8;
    let total = header_bytes + length as usize;
    let stored = bytes.get(total..total + 2).ok_or_else(|| Error("DWG: an object reaches past the end of the file".to_string()))?;
    if crc16(0xC0C1, &bytes[..total]) != u16::from_le_bytes([stored[0], stored[1]]) {
        return Err(Error("DWG: the check value of an object does not match".to_string()));
    }
    // read inside the object only (a damaged length must not lead into the next object)
    let mut reader = BitReader::new(&bytes[..total]);
    reader.ms()?;
    let object_type = reader.bs()?;
    let (_, handle) = reader.handle()?;
    // extended entity data: sizes and bytes, ended by a size of 0 (their content is not needed to draw)
    loop {
        let size = reader.bs()?;
        if size == 0 {
            break;
        }
        reader.handle()?;
        for _ in 0..size {
            reader.rc()?;
        }
    }
    let entity = is_entity(object_type);
    if entity && reader.bit()? {
        // a graphic image: a long with its size in bytes, then the bytes
        let size = reader.rl()?;
        for _ in 0..size {
            reader.rc()?;
        }
    }
    let data_bits = reader.rl()?;
    let (reactors, entity) = if entity {
        let mode = reader.bb()?;
        let reactors = reader.bl()?;
        let linetype_by_layer = reader.bit()?;
        let no_links = reader.bit()?;
        let color = reader.bs()?;
        let linetype_scale = reader.bd()?;
        let invisible = reader.bs()?;
        (reactors, Some(EntityFields { mode, linetype_by_layer, no_links, color, linetype_scale, invisible }))
    } else {
        (reader.bl()?, None)
    };
    Ok((ObjectEnvelope { length, object_type, handle, data_bits, reactors, entity }, reader))
}

/// A line, arc or circle in the drawing's units (WCS for a default extrusion).
#[derive(Debug, Clone, PartialEq)]
pub enum Primitive {
    Line { start: (f64, f64, f64), end: (f64, f64, f64) },
    Arc { center: (f64, f64, f64), radius: f64, start_angle: f64, end_angle: f64, extrusion: (f64, f64, f64) },
    Circle { center: (f64, f64, f64), radius: f64, extrusion: (f64, f64, f64) },
}

/// The entity data of a line, arc or circle (R13/R14), read from the reader that `read_envelope` returned; `None` for other types.
pub fn read_primitive(envelope: &ObjectEnvelope, reader: &mut BitReader<'_>) -> Result<Option<Primitive>> {
    Ok(match envelope.object_type {
        TYPE_LINE => {
            let start = reader.bd3()?;
            let end = reader.bd3()?;
            skip_thickness_and_extrusion(reader)?;
            Some(Primitive::Line { start, end })
        }
        TYPE_CIRCLE => {
            let center = reader.bd3()?;
            let radius = reader.bd()?;
            let (_, extrusion) = thickness_and_extrusion(reader)?;
            Some(Primitive::Circle { center, radius, extrusion })
        }
        TYPE_ARC => {
            let center = reader.bd3()?;
            let radius = reader.bd()?;
            let (_, extrusion) = thickness_and_extrusion(reader)?;
            let start_angle = reader.bd()?;
            let end_angle = reader.bd()?;
            Some(Primitive::Arc { center, radius, start_angle, end_angle, extrusion })
        }
        _ => None,
    })
}

/// BT (a bitdouble in R13/R14) and BE (a 3BD in R13/R14), chapters 2.8 and 2.10.
fn thickness_and_extrusion(reader: &mut BitReader<'_>) -> Result<(f64, (f64, f64, f64))> {
    Ok((reader.bd()?, reader.bd3()?))
}

fn skip_thickness_and_extrusion(reader: &mut BitReader<'_>) -> Result<()> {
    thickness_and_extrusion(reader).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The R14 line, arc and circle of the worked examples in chapter 20.4 of the specification, written out from the printed dumps: the
    /// length, the object and its check value.
    const LINE: [u8; 57] = [
        0x35, 0x00, 0x44, 0xC0, 0x73, 0x22, 0xE8, 0x08, 0x00, 0x01, 0x13, 0x00, 0x6B, 0xB5, 0x95, 0xB2, 0xD9, 0x24, 0x08, 0x04, 0x88, 0x93, 0xFD, 0xFD, 0x9A, 0x00,
        0xFA, 0x04, 0x53, 0xE6, 0xF4, 0xDB, 0xB6, 0xB6, 0x90, 0x20, 0x12, 0x02, 0x4F, 0xF7, 0xF6, 0x68, 0x03, 0xE8, 0x15, 0x4E, 0x08, 0x11, 0x82, 0x88, 0x7A, 0x88, 0x9A,
        0x03, 0x06, 0xFA, 0xFE,
    ];
    const ARC: [u8; 62] = [
        0x3A, 0x00, 0x44, 0x40, 0x59, 0x24, 0xE8, 0x08, 0x00, 0x05, 0x5B, 0x0F, 0x61, 0xAA, 0x41, 0xEB, 0xF9, 0xA0, 0x88, 0x05, 0xDD, 0x50, 0x53, 0x3A, 0x0A, 0x70, 0xEA,
        0x04, 0x13, 0xB4, 0xFD, 0xAC, 0x6D, 0xCB, 0x7A, 0x9F, 0xD4, 0x88, 0x6D, 0xE1, 0xF9, 0xBC, 0xBC, 0x60, 0x08, 0x00, 0x27, 0x5B, 0x70, 0xE5, 0x02, 0x68, 0x7A, 0x01,
        0x82, 0x88, 0x7E, 0x08, 0x33, 0x05, 0x91, 0x5F,
    ];
    const CIRCLE: [u8; 47] = [
        0x2B, 0x00, 0x44, 0x80, 0x64, 0xA0, 0xC8, 0x08, 0x00, 0x05, 0x5B, 0x0A, 0x88, 0xA1, 0xBF, 0x90, 0x3F, 0xC3, 0x48, 0x00, 0x45, 0x2D, 0xC2, 0xC7, 0x6F, 0x28, 0xFA,
        0x04, 0x6A, 0x9D, 0xCD, 0x75, 0xA2, 0x1A, 0x72, 0x9F, 0xD4, 0x98, 0x28, 0x87, 0xE0, 0x96, 0x50, 0x86, 0x6D, 0x36, 0x1C,
    ];

    fn read(bytes: &[u8]) -> (ObjectEnvelope, Primitive, usize) {
        let (envelope, mut reader) = read_envelope(bytes, 0, builtin_entity).expect("envelope");
        let primitive = read_primitive(&envelope, &mut reader).expect("data").expect("a primitive");
        (envelope, primitive, reader.position())
    }

    #[test]
    fn the_line_of_the_specification_reads_with_its_handle_and_exact_size() {
        let (envelope, primitive, position) = read(&LINE);
        assert_eq!((envelope.object_type, envelope.handle, envelope.length), (TYPE_LINE, 0xCC, 0x35));
        // the entity data ends exactly where the envelope says the object data ends (the size field is not counted in that number)
        assert_eq!(position, envelope.data_bits as usize + 16);
        let Primitive::Line { start, end } = primitive else { panic!("a line") };
        assert!([start.0, start.1, start.2, end.0, end.1, end.2].iter().all(|v| v.is_finite()));
        assert_ne!(start, end);
    }

    #[test]
    fn the_arc_of_the_specification_reads_with_its_handle_and_exact_size() {
        let (envelope, primitive, position) = read(&ARC);
        assert_eq!((envelope.object_type, envelope.handle), (TYPE_ARC, 0x64));
        assert_eq!(position, envelope.data_bits as usize + 16);
        let Primitive::Arc { radius, start_angle, end_angle, extrusion, .. } = primitive else { panic!("an arc") };
        assert!(radius > 0.0 && radius.is_finite());
        assert!(start_angle.is_finite() && end_angle.is_finite());
        assert_eq!(extrusion, (0.0, 0.0, 1.0));
    }

    #[test]
    fn the_circle_of_the_specification_reads_with_its_handle_and_exact_size() {
        let (envelope, primitive, position) = read(&CIRCLE);
        assert_eq!((envelope.object_type, envelope.handle), (TYPE_CIRCLE, 0x92));
        assert_eq!(position, envelope.data_bits as usize + 16);
        let Primitive::Circle { radius, extrusion, .. } = primitive else { panic!("a circle") };
        assert!(radius > 0.0 && radius.is_finite());
        assert_eq!(extrusion, (0.0, 0.0, 1.0));
    }

    #[test]
    fn a_changed_object_is_refused_and_other_types_give_no_primitive() {
        let mut bad = LINE;
        bad[20] ^= 0x01;
        assert!(read_envelope(&bad, 0, builtin_entity).unwrap_err().0.contains("check value"));
        assert!(read_envelope(&LINE, 1000, builtin_entity).is_err(), "an offset outside the data");
        assert!(read_envelope(&LINE[..30], 0, builtin_entity).is_err(), "cut short");
        // the same bytes read as a non-entity give no primitive (the type is not a line of a drawing we know to be an entity)
        let (mut envelope, mut reader) = read_envelope(&CIRCLE, 0, builtin_entity).unwrap();
        envelope.object_type = 0x32;
        assert_eq!(read_primitive(&envelope, &mut reader).unwrap(), None);
    }

    /// Bits written most significant first, for a hand-made polyline.
    fn bits(parts: &[(u64, u32)]) -> Vec<u8> {
        let all: Vec<bool> = parts.iter().flat_map(|(v, n)| (0..*n).rev().map(move |i| v >> i & 1 == 1)).collect();
        all.chunks(8).map(|ch| (0..8).fold(0u8, |a, i| a << 1 | u8::from(ch.get(i).copied().unwrap_or(false)))).collect()
    }

    #[test]
    fn a_light_polyline_reads_its_points_and_a_wild_count_is_refused() {
        // flag 512 (closed) as a bitshort in the short form, 2 points as a bitlong in the char form (01 + byte), then two raw doubles each
        let one = 1.0f64.to_le_bytes();
        let two = 2.0f64.to_le_bytes();
        let mut parts: Vec<(u64, u32)> = vec![(0, 2), (512 & 0xFF, 8), (512 >> 8, 8), (1, 2), (2, 8)];
        for v in [one, two, two, one] {
            for b in v {
                parts.push((u64::from(b), 8));
            }
        }
        let data = bits(&parts);
        let polyline = read_light_polyline(&mut BitReader::new(&data)).unwrap();
        assert!(polyline.closed);
        assert_eq!(polyline.points, vec![(1.0, 2.0), (2.0, 1.0)]);
        // a count far beyond what the data holds is an error, not an allocation
        let wild = bits(&[(0, 2), (0, 8), (0, 8), (0, 2), (0x7FFF_FFFF, 32)]);
        assert!(read_light_polyline(&mut BitReader::new(&wild)).is_err());
    }

    /// The R14 layer DEFPOINTS of chapter 20.4.54, from the printed dump.
    const LAYER: [u8; 31] = [
        0x1B, 0x00, 0x4C, 0xC0, 0x66, 0x6A, 0x20, 0x00, 0x00, 0x09, 0x09, 0x44, 0x45, 0x46, 0x50, 0x4F, 0x49, 0x4E, 0x54, 0x53, 0xC0, 0x41, 0xD0, 0x40, 0x8C, 0x14, 0x14,
        0x45, 0x48, 0x34, 0x8F,
    ];

    #[test]
    fn the_layer_of_the_specification_reads_with_its_name() {
        let (envelope, mut reader) = read_envelope(&LAYER, 0, builtin_entity).expect("envelope");
        assert_eq!((envelope.object_type, envelope.handle), (0x33, 0x99));
        let layer = read_layer(&envelope, &mut reader).expect("layer");
        assert_eq!(layer.name, "DEFPOINTS");
        assert!(!layer.frozen && !layer.locked);
    }

    #[test]
    fn handle_references_resolve_to_absolute_handles() {
        assert_eq!(absolute_handle(100, 5, 7), Some(7));
        assert_eq!(absolute_handle(100, 6, 0), Some(101));
        assert_eq!(absolute_handle(100, 8, 0), Some(99));
        assert_eq!(absolute_handle(100, 0xA, 5), Some(105));
        assert_eq!(absolute_handle(100, 0xC, 5), Some(95));
        assert_eq!(absolute_handle(3, 0xC, 5), None);
        assert_eq!(absolute_handle(3, 9, 5), None);
    }

    #[test]
    fn the_built_in_entity_table_separates_entities_from_table_objects() {
        for entity in [1, 7, TYPE_ARC, TYPE_CIRCLE, TYPE_LINE, 0x2C, 0x4D] {
            assert!(builtin_entity(entity), "{entity}");
        }
        for object in [0x2A, 0x30, 0x32, 0x33, 0x4F, 500] {
            assert!(!builtin_entity(object), "{object}");
        }
    }
}

/// A lightweight polyline (chapter 20.4.85, R13/R14 form): 2D points with optional bulges (the tangent of a quarter of the arc's angle).
#[derive(Debug, Clone, PartialEq)]
pub struct LightPolyline {
    pub closed: bool,
    pub points: Vec<(f64, f64)>,
    /// One per point when present, else empty.
    pub bulges: Vec<f64>,
}

/// The data of a lightweight polyline, from the reader `read_envelope` returned. Its type number is not fixed: it is the number of the
/// class whose DXF name is `LWPOLYLINE`.
pub fn read_light_polyline(reader: &mut BitReader<'_>) -> Result<LightPolyline> {
    let flag = reader.bs()?;
    if flag & 4 != 0 {
        reader.bd()?; // constant width
    }
    if flag & 8 != 0 {
        reader.bd()?; // elevation
    }
    if flag & 2 != 0 {
        reader.bd()?; // thickness
    }
    if flag & 1 != 0 {
        reader.bd3()?; // normal
    }
    let count = reader.bl()?;
    let bulge_count = if flag & 16 != 0 { reader.bl()? } else { 0 };
    let width_count = if flag & 32 != 0 { reader.bl()? } else { 0 };
    // every point takes at least 2 bits per coordinate; refuse counts the data cannot hold
    let limit = reader.remaining() as i64 / 4;
    if [count, bulge_count, width_count].iter().any(|n| *n < 0 || i64::from(*n) > limit) {
        return Err(Error("DWG: a polyline claims more points than its data holds".to_string()));
    }
    let mut points = Vec::with_capacity(count as usize);
    for _ in 0..count {
        points.push(reader.rd2()?);
    }
    let mut bulges = Vec::with_capacity(bulge_count as usize);
    for _ in 0..bulge_count {
        bulges.push(reader.bd()?);
    }
    Ok(LightPolyline { closed: flag & 512 != 0, points, bulges })
}

/// Resolve a handle reference to an absolute handle (chapter 2.13): codes 2 to 5 are absolute, 6 and 8 are the handle of the object
/// itself plus or minus one, 0xA and 0xC plus or minus the stored value.
pub fn absolute_handle(own: u64, code: u8, value: u64) -> Option<u64> {
    match code {
        0..=5 => Some(value),
        6 => own.checked_add(1),
        8 => own.checked_sub(1),
        0xA => own.checked_add(value),
        0xC => own.checked_sub(value),
        _ => None,
    }
}

/// The handle of the layer an entity is drawn on (R13/R14: the handle stream follows the object data).
pub fn entity_layer(envelope: &ObjectEnvelope, file: &[u8], offset: u64) -> Result<u64> {
    let entity = envelope.entity.as_ref().ok_or_else(|| Error("DWG: an object that is not an entity has no layer".to_string()))?;
    let (_, mut reader) = read_envelope(file, offset, |_| true)?;
    // the handle stream starts where the object data ends (the size counts from after the length field)
    reader.skip_to(envelope.data_bits as usize + 16)?;
    if entity.mode == 0 {
        reader.handle()?; // owner
    }
    for _ in 0..envelope.reactors.max(0) {
        reader.handle()?;
    }
    reader.handle()?; // the extension dictionary (a null handle when there is none)
    let (code, value) = reader.handle()?;
    absolute_handle(envelope.handle, code, value).ok_or_else(|| Error("DWG: a layer reference of an unknown kind".to_string()))
}

/// One entry of the layer table (chapter 20.4.54, R13/R14).
#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    pub handle: u64,
    pub name: String,
    pub frozen: bool,
    pub locked: bool,
    /// The colour index as stored; negative when the layer is switched off.
    pub color: i16,
}

impl Layer {
    pub fn visible(&self) -> bool {
        !self.frozen && self.color >= 0
    }
}

pub fn read_layer(envelope: &ObjectEnvelope, reader: &mut BitReader<'_>) -> Result<Layer> {
    let name = reader.text()?;
    reader.bit()?; // the 64 flag
    reader.bs()?; // xref index + 1
    reader.bit()?; // depends on an xref
    let frozen = reader.bit()?;
    reader.bit()?; // the on flag: not reliable, the sign of the colour says whether the layer is off
    reader.bit()?; // frozen in new viewports
    let locked = reader.bit()?;
    let color = reader.bs()?;
    Ok(Layer { handle: envelope.handle, name, frozen, locked, color })
}
