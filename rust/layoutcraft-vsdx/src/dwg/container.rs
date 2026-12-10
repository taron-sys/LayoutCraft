//! The R13/R14 container: file header, section locators, framed sections and the object map (specification chapters 3, 10, 23).

use super::crc::crc16;
use crate::{Error, Result};

/// The versions this reader frames. R2000 and later use other layouts (and compression) and come in later stages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DwgVersion {
    /// "AC1012"
    R13,
    /// "AC1014"
    R14,
}

/// One section-locator record of the file header: where a section starts and how long it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SectionLocator {
    /// 0 header variables, 1 classes, 2 object map, 3 and 4 other data (chapter 3.2.6).
    pub number: u8,
    /// Absolute position in the file.
    pub seeker: u32,
    pub size: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DwgHeader {
    pub version: DwgVersion,
    /// Position of the preview image, 0 when there is none.
    pub image_seeker: u32,
    pub code_page: u16,
    pub sections: Vec<SectionLocator>,
}

/// Where one object starts in the file, from the object map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ObjectLocation {
    pub handle: u64,
    pub offset: u64,
}

/// The sentinel after the section locators (chapter 3.2.6).
const HEADER_END_SENTINEL: [u8; 16] = [0x95, 0xA0, 0x4E, 0x28, 0x99, 0x82, 0x1A, 0xE5, 0x5E, 0x41, 0xE0, 0x5F, 0x9D, 0x3A, 0x4D, 0x00];
const HEADER_VARIABLES_START: [u8; 16] = [0xCF, 0x7B, 0x1F, 0x23, 0xFD, 0xDE, 0x38, 0xA9, 0x5F, 0x7C, 0x68, 0xB8, 0x4E, 0x6D, 0x33, 0x5F];
const HEADER_VARIABLES_END: [u8; 16] = [0x30, 0x84, 0xE0, 0xDC, 0x02, 0x21, 0xC7, 0x56, 0xA0, 0x83, 0x97, 0x47, 0xB1, 0x92, 0xCC, 0xA0];
const CLASSES_START: [u8; 16] = [0x8D, 0xA1, 0xC4, 0xB8, 0xC4, 0xA9, 0xF8, 0xC5, 0xC0, 0xDC, 0xF4, 0x5F, 0xE7, 0xCF, 0xB6, 0x8A];
const CLASSES_END: [u8; 16] = [0x72, 0x5E, 0x3B, 0x47, 0x3B, 0x56, 0x07, 0x3A, 0x3F, 0x23, 0x0B, 0xA0, 0x18, 0x30, 0x49, 0x75];

/// Starting value of the check of every section but the file header (chapter 3.2.6 and 10).
const SECTION_CRC_START: u16 = 0xC0C1;
/// The most section locators a header can hold (the specification has seen up to six).
const MAX_SECTIONS: u32 = 6;

fn error(what: impl Into<String>) -> Error {
    Error(format!("DWG: {}", what.into()))
}

fn u16_le(data: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(data.get(at..at.checked_add(2)?)?.try_into().ok()?))
}

fn u32_le(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(data.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

/// Read and check the file header of an R13 or R14 drawing.
pub fn read_header(data: &[u8]) -> Result<DwgHeader> {
    let version = match data.get(..6) {
        Some(b"AC1012") => DwgVersion::R13,
        Some(b"AC1014") => DwgVersion::R14,
        Some(other) if other.starts_with(b"AC10") => {
            return Err(error(format!("version {} is not read yet (only R13 and R14)", String::from_utf8_lossy(other))));
        }
        _ => return Err(error("not a DWG file")),
    };
    let short = || error("the file header is cut short");
    let image_seeker = u32_le(data, 0x0D).ok_or_else(short)?;
    let code_page = u16_le(data, 0x13).ok_or_else(short)?;
    let count = u32_le(data, 0x15).ok_or_else(short)?;
    if !(3..=MAX_SECTIONS).contains(&count) {
        return Err(error(format!("{count} section locators (3 to {MAX_SECTIONS} expected)")));
    }
    let records_end = 0x19 + 9 * count as usize;
    let mut sections = Vec::new();
    for index in 0..count as usize {
        let at = 0x19 + 9 * index;
        sections.push(SectionLocator {
            number: *data.get(at).ok_or_else(short)?,
            seeker: u32_le(data, at + 1).ok_or_else(short)?,
            size: u32_le(data, at + 5).ok_or_else(short)?,
        });
    }
    // the check of the header depends on how many locators it holds (chapter 3.2.6)
    let mask = match count {
        3 => 0xA598,
        4 => 0x8101,
        5 => 0x3CC4,
        _ => 0x8461,
    };
    let stored = u16_le(data, records_end).ok_or_else(short)?;
    if crc16(0, &data[..records_end]) ^ mask != stored {
        return Err(error("the check value of the file header does not match"));
    }
    if data.get(records_end + 2..records_end + 18) != Some(&HEADER_END_SENTINEL[..]) {
        return Err(error("the sentinel after the file header is missing"));
    }
    Ok(DwgHeader { version, image_seeker, code_page, sections })
}

/// The bytes of a section as the file header locates them, checked against the length of the file.
pub fn section_bytes<'a>(data: &'a [u8], header: &DwgHeader, number: u8) -> Result<&'a [u8]> {
    let locator = header.sections.iter().find(|locator| locator.number == number).ok_or_else(|| error(format!("no section {number} in the file header")))?;
    let start = locator.seeker as usize;
    let end = start.checked_add(locator.size as usize).ok_or_else(|| error("section outside the file"))?;
    data.get(start..end).ok_or_else(|| error(format!("section {number} reaches outside the file")))
}

/// A section with start sentinel, a long with the size of its data, the data, a check value and an end sentinel (header variables and classes).
/// Returns the data.
fn framed<'a>(section: &'a [u8], start: &[u8; 16], end: &[u8; 16], name: &str) -> Result<&'a [u8]> {
    if section.get(..16) != Some(&start[..]) {
        return Err(error(format!("the {name} section does not start with its sentinel")));
    }
    let size = u32_le(section, 16).ok_or_else(|| error(format!("the {name} section is cut short")))? as usize;
    let data_end = 20usize.checked_add(size).ok_or_else(|| error(format!("the {name} section is cut short")))?;
    let stored = u16_le(section, data_end).ok_or_else(|| error(format!("the {name} section is cut short")))?;
    if section.get(data_end + 2..data_end + 18) != Some(&end[..]) {
        return Err(error(format!("the {name} section does not end with its sentinel")));
    }
    if crc16(SECTION_CRC_START, &section[16..data_end]) != stored {
        return Err(error(format!("the check value of the {name} section does not match")));
    }
    Ok(&section[20..data_end])
}

/// The data of the header-variables section (bit-coded; read in a later stage).
pub fn header_variables_section<'a>(data: &'a [u8], header: &DwgHeader) -> Result<&'a [u8]> {
    framed(section_bytes(data, header, 0)?, &HEADER_VARIABLES_START, &HEADER_VARIABLES_END, "header variables")
}

/// The data of the class section (bit-coded; read in a later stage).
pub fn class_section<'a>(data: &'a [u8], header: &DwgHeader) -> Result<&'a [u8]> {
    framed(section_bytes(data, header, 1)?, &CLASSES_START, &CLASSES_END, "class")
}

/// A modular char (chapter 2.6): 7 bits per byte, least significant first, a set high bit means another byte follows. With `signed`, a set
/// 0x40 bit in the last byte makes the number negative (the file-position offsets of the object map); handle offsets are never negative.
fn modular_char(data: &[u8], at: &mut usize, signed: bool) -> Result<i64> {
    let mut value: u64 = 0;
    for index in 0..9 {
        let byte = *data.get(*at).ok_or_else(|| error("a modular number is cut short"))?;
        *at += 1;
        let last = byte & 0x80 == 0;
        let negative = signed && last && byte & 0x40 != 0;
        let bits = if negative { byte & 0x3F } else { byte & 0x7F };
        value |= u64::from(bits) << (7 * index);
        if last {
            return Ok(if negative { -(value as i64) } else { value as i64 });
        }
    }
    Err(error("a modular number is too long"))
}

/// The object map (chapter 23.1): every object's handle and where it starts in the file. The map is cut into blocks of at most 2032 bytes.
pub fn object_map(data: &[u8], header: &DwgHeader) -> Result<Vec<ObjectLocation>> {
    let map = section_bytes(data, header, 2)?;
    let mut out = Vec::new();
    let mut at = 0usize;
    loop {
        let size_bytes = map.get(at..at + 2).ok_or_else(|| error("the object map is cut short"))?;
        // the size counts its own two bytes, the entries and nothing else; the check value follows (big-endian) and covers all of them
        let size = usize::from(u16::from_be_bytes([size_bytes[0], size_bytes[1]]));
        let stored_at = at.checked_add(size).ok_or_else(|| error("the object map is cut short"))?;
        let block = map.get(at..stored_at).ok_or_else(|| error("an object map block reaches past its section"))?;
        let stored = map.get(stored_at..stored_at + 2).ok_or_else(|| error("the object map is cut short"))?;
        if size < 2 || crc16(SECTION_CRC_START, block) != u16::from_be_bytes([stored[0], stored[1]]) {
            return Err(error("the check value of an object map block does not match"));
        }
        // a block of size 2 holds no entries: the end of the map
        if size == 2 {
            return Ok(out);
        }
        // every block starts again from handle 0 and position 0 (read off a real drawing: the first entry of the second block is a full
        // handle and position, one object after the last entry of the first; the wording of the specification leaves this open)
        let (mut handle, mut offset) = (0u64, 0i64);
        let mut pos = 2usize;
        while pos < block.len() {
            handle = handle.checked_add(modular_char(block, &mut pos, false)? as u64).ok_or_else(|| error("object handle overflow"))?;
            offset += modular_char(block, &mut pos, true)?;
            out.push(ObjectLocation { handle, offset: u64::try_from(offset).map_err(|_| error("an object lies before the start of the file"))? });
        }
        at = stored_at + 2;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The first 0x68 bytes of the worked R14 example in the specification (chapter 10, "empty14.dwg": the file header and the start of the
    /// header-variables section), written out from the printed hex dump.
    const EMPTY14_HEAD: [u8; 0x68] = [
        0x41, 0x43, 0x31, 0x30, 0x31, 0x34, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x3F, 0x0C, 0x00, //
        0x00, 0x00, 0x00, 0x1E, 0x00, 0x05, 0x00, 0x00, 0x00, 0x00, 0x58, 0x00, 0x00, 0x00, 0xED, 0x01, //
        0x00, 0x00, 0x01, 0x45, 0x02, 0x00, 0x00, 0x26, 0x00, 0x00, 0x00, 0x02, 0x27, 0x0B, 0x00, 0x00, //
        0x50, 0x00, 0x00, 0x00, 0x03, 0x77, 0x0B, 0x00, 0x00, 0x35, 0x00, 0x00, 0x00, 0x04, 0x3B, 0x0C, //
        0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x2D, 0x5C, 0x95, 0xA0, 0x4E, 0x28, 0x99, 0x82, 0x1A, 0xE5, //
        0x5E, 0x41, 0xE0, 0x5F, 0x9D, 0x3A, 0x4D, 0x00, 0xCF, 0x7B, 0x1F, 0x23, 0xFD, 0xDE, 0x38, 0xA9, //
        0x5F, 0x7C, 0x68, 0xB8, 0x4E, 0x6D, 0x33, 0x5F,
    ];

    #[test]
    fn the_file_header_of_the_specifications_example_reads_and_checks() {
        let header = read_header(&EMPTY14_HEAD).expect("header");
        assert_eq!(header.version, DwgVersion::R14);
        assert_eq!(header.image_seeker, 0x0C3F);
        assert_eq!(header.code_page, 0x1E);
        let numbers: Vec<_> = header.sections.iter().map(|s| (s.number, s.seeker, s.size)).collect();
        assert_eq!(numbers, vec![(0, 0x58, 0x1ED), (1, 0x245, 0x26), (2, 0xB27, 0x50), (3, 0xB77, 0x35), (4, 0xC3B, 0x04)]);
    }

    #[test]
    fn a_damaged_header_is_refused() {
        let mut flipped = EMPTY14_HEAD;
        flipped[0x1A] ^= 1; // a bit of the first seeker: the check value no longer fits
        assert!(read_header(&flipped).unwrap_err().0.contains("check value"));
        assert!(read_header(&EMPTY14_HEAD[..0x30]).is_err());
        assert!(read_header(b"not a drawing at all, only text").unwrap_err().0.contains("not a DWG"));
        let mut later = EMPTY14_HEAD;
        later[..6].copy_from_slice(b"AC1015");
        assert!(read_header(&later).unwrap_err().0.contains("not read yet"));
    }

    #[test]
    fn modular_numbers_follow_the_examples_of_the_specification() {
        let read = |bytes: &[u8], signed| modular_char(bytes, &mut 0, signed).unwrap();
        assert_eq!(read(&[0b1000_0010, 0b0010_0100], false), 4610);
        assert_eq!(read(&[0b1110_1001, 0b1001_0111, 0b1110_0110, 0b0011_0101], false), 112_823_273);
        assert_eq!(read(&[0b1000_0101, 0b0100_1011], true), -1413);
        assert!(modular_char(&[0x80], &mut 0, false).is_err(), "cut short");
        assert!(modular_char(&[0x80; 12], &mut 0, false).is_err(), "too long");
    }

    /// A header for a file with the given sections as (number, bytes), laid out one after another behind a 0x100-byte header area.
    fn file_with(sections: &[(u8, Vec<u8>)]) -> Vec<u8> {
        let count = sections.len() as u32;
        let mut file = vec![0u8; 0x100];
        file[..6].copy_from_slice(b"AC1014");
        file[0x15..0x19].copy_from_slice(&count.to_le_bytes());
        let mut at = 0x100u32;
        let mut tail = Vec::new();
        for (index, (number, bytes)) in sections.iter().enumerate() {
            let record = 0x19 + 9 * index;
            file[record] = *number;
            file[record + 1..record + 5].copy_from_slice(&at.to_le_bytes());
            file[record + 5..record + 9].copy_from_slice(&(bytes.len() as u32).to_le_bytes());
            tail.extend_from_slice(bytes);
            at += bytes.len() as u32;
        }
        let end = 0x19 + 9 * sections.len();
        let mask = match count {
            3 => 0xA598,
            4 => 0x8101,
            5 => 0x3CC4,
            _ => 0x8461,
        };
        let crc = crc16(0, &file[..end]) ^ mask;
        file[end..end + 2].copy_from_slice(&crc.to_le_bytes());
        file[end + 2..end + 18].copy_from_slice(&HEADER_END_SENTINEL);
        file.extend(tail);
        file
    }

    fn framed_bytes(start: &[u8; 16], end: &[u8; 16], payload: &[u8]) -> Vec<u8> {
        let mut out = start.to_vec();
        out.extend((payload.len() as u32).to_le_bytes());
        out.extend(payload);
        let crc = crc16(SECTION_CRC_START, &out[16..]);
        out.extend(crc.to_le_bytes());
        out.extend(end);
        out
    }

    fn map_block(pairs: &[(u64, i64)]) -> Vec<u8> {
        fn modular(mut value: u64, negative: bool) -> Vec<u8> {
            let mut out = Vec::new();
            loop {
                let low = (value & 0x7F) as u8;
                value >>= 7;
                if value == 0 {
                    // the last byte keeps 0x40 free for the sign
                    if low & 0x40 != 0 {
                        out.push(low | 0x80);
                        out.push(u8::from(negative) << 6);
                    } else {
                        out.push(low | u8::from(negative) << 6);
                    }
                    return out;
                }
                out.push(low | 0x80);
            }
        }
        let mut body = Vec::new();
        for &(handle_step, offset_step) in pairs {
            body.extend(modular(handle_step, false));
            body.extend(modular(offset_step.unsigned_abs(), offset_step < 0));
        }
        let mut block = ((body.len() + 2) as u16).to_be_bytes().to_vec();
        block.extend(body);
        let crc = crc16(SECTION_CRC_START, &block);
        block.extend(crc.to_be_bytes());
        block
    }

    #[test]
    fn the_object_map_adds_up_handles_and_positions() {
        let mut map = map_block(&[(1, 300), (1, 150), (5, -100), (200, 1000)]);
        map.extend([0, 2, 0x01, 0xD0]);
        // the closing block has size 2 and holds only the check value of its own size bytes
        let file = file_with(&[(0, vec![0; 4]), (1, vec![0; 4]), (2, map)]);
        let header = read_header(&file).unwrap();
        let located = object_map(&file, &header).unwrap();
        let pairs: Vec<_> = located.iter().map(|o| (o.handle, o.offset)).collect();
        assert_eq!(pairs, vec![(1, 300), (2, 450), (7, 350), (207, 1350)]);
    }

    #[test]
    fn every_block_of_the_object_map_starts_again_from_zero() {
        let mut map = map_block(&[(1, 300), (1, 57)]);
        map.extend(map_block(&[(1075, 58_467), (1, 57)]));
        map.extend([0, 2, 0x01, 0xD0]);
        let file = file_with(&[(0, vec![0; 4]), (1, vec![0; 4]), (2, map)]);
        let header = read_header(&file).unwrap();
        let pairs: Vec<_> = object_map(&file, &header).unwrap().iter().map(|o| (o.handle, o.offset)).collect();
        assert_eq!(pairs, vec![(1, 300), (2, 357), (1075, 58_467), (1076, 58_524)]);
    }

    #[test]
    fn a_changed_object_map_is_refused() {
        let mut map = map_block(&[(1, 300), (1, 150)]);
        map.extend([0, 2, 0x01, 0xD0]);
        map[3] ^= 0x01;
        let file = file_with(&[(0, vec![0; 4]), (1, vec![0; 4]), (2, map)]);
        let header = read_header(&file).unwrap();
        assert!(object_map(&file, &header).unwrap_err().0.contains("check value"));
    }

    #[test]
    fn framed_sections_return_their_data_and_refuse_damage() {
        let classes = framed_bytes(&CLASSES_START, &CLASSES_END, b"class bytes");
        let variables = framed_bytes(&HEADER_VARIABLES_START, &HEADER_VARIABLES_END, b"variable bytes");
        let file = file_with(&[(0, variables.clone()), (1, classes.clone()), (2, vec![0, 2, 0x01, 0xD0])]);
        let header = read_header(&file).unwrap();
        assert_eq!(class_section(&file, &header).unwrap(), b"class bytes");
        assert_eq!(header_variables_section(&file, &header).unwrap(), b"variable bytes");

        let mut bad = classes;
        bad[22] ^= 0x10;
        let damaged = file_with(&[(0, variables.clone()), (1, bad), (2, vec![0, 2, 0x01, 0xD0])]);
        let header = read_header(&damaged).unwrap();
        assert!(class_section(&damaged, &header).unwrap_err().0.contains("check value"));

        let swapped = file_with(&[(0, variables.clone()), (1, variables), (2, vec![0, 2, 0x01, 0xD0])]);
        let header = read_header(&swapped).unwrap();
        assert!(class_section(&swapped, &header).unwrap_err().0.contains("sentinel"));
    }

    #[test]
    fn a_section_outside_the_file_is_refused() {
        let mut file = file_with(&[(0, vec![0; 4]), (1, vec![0; 4]), (2, vec![0; 4])]);
        file.truncate(0x100 + 6);
        let header = read_header(&file).unwrap();
        assert!(section_bytes(&file, &header, 2).unwrap_err().0.contains("outside"));
        assert!(section_bytes(&file, &header, 9).is_err());
    }
}
