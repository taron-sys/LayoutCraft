//! The class section (specification chapter 10.1, R13 to R15): the table of object classes a drawing defines. Entities and objects that are
//! not built in refer to these by class number.

use super::bits::BitReader;
use crate::Result;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassDefinition {
    pub number: i16,
    /// In R14 a flag whether objects of the class can be moved, edited and so on.
    pub version: i16,
    pub application_name: String,
    pub cplusplus_name: String,
    pub dxf_name: String,
    pub was_a_zombie: bool,
    /// 0x1F2 for classes that produce entities, 0x1F3 for classes that produce objects.
    pub item_class_id: i16,
}

impl ClassDefinition {
    /// Whether objects of this class are entities (they can be drawn).
    pub fn is_entity(&self) -> bool {
        self.item_class_id == 0x1F2
    }
}

/// The classes in the data of the class section (what `class_section` returns).
pub fn classes(data: &[u8]) -> Result<Vec<ClassDefinition>> {
    let mut reader = BitReader::new(data);
    let mut out = Vec::new();
    // a class takes at least 2 + 2 + 3 * 2 + 1 + 2 bits; the data ends with the padding of its last byte
    while reader.remaining() >= 16 {
        out.push(ClassDefinition {
            number: reader.bs()?,
            version: reader.bs()?,
            application_name: reader.text()?,
            cplusplus_name: reader.text()?,
            dxf_name: reader.text()?,
            was_a_zombie: reader.bit()?,
            item_class_id: reader.bs()?,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bits written the way the format writes them: a tiny writer for the tests.
    #[derive(Default)]
    struct Writer {
        bits: Vec<bool>,
    }

    impl Writer {
        fn push(&mut self, value: u64, count: u32) {
            for i in (0..count).rev() {
                self.bits.push(value >> i & 1 == 1);
            }
        }
        fn short(&mut self, value: i16) {
            // the short form always works (chapter 2.2)
            self.push(0, 2);
            self.push(u64::from(value as u16 & 0xFF), 8);
            self.push(u64::from(value as u16 >> 8), 8);
        }
        fn text(&mut self, value: &str) {
            self.short(value.len() as i16 + 1);
            for byte in value.bytes().chain([0]) {
                self.push(u64::from(byte), 8);
            }
        }
        fn bytes(&self) -> Vec<u8> {
            self.bits.chunks(8).map(|chunk| (0..8).fold(0u8, |acc, i| acc << 1 | u8::from(chunk.get(i).copied().unwrap_or(false)))).collect()
        }
    }

    #[test]
    fn classes_are_read_until_the_data_ends() {
        let mut writer = Writer::default();
        for (number, app, cpp, dxf, entity) in [(500, "ObjectDBX Classes", "AcDbDictionaryWithDefault", "ACDBDICTIONARYWDFLT", false), (501, "AutoCAD", "AcDbHatch", "HATCH", true)] {
            writer.short(number);
            writer.short(0);
            writer.text(app);
            writer.text(cpp);
            writer.text(dxf);
            writer.push(0, 1);
            writer.short(if entity { 0x1F2 } else { 0x1F3 });
        }
        let read = classes(&writer.bytes()).unwrap();
        assert_eq!(read.len(), 2);
        assert_eq!((read[0].number, read[0].cplusplus_name.as_str(), read[0].is_entity()), (500, "AcDbDictionaryWithDefault", false));
        assert_eq!((read[1].number, read[1].dxf_name.as_str(), read[1].is_entity()), (501, "HATCH", true));
    }

    #[test]
    fn no_classes_is_an_empty_list_and_a_cut_class_is_an_error() {
        assert!(classes(&[]).unwrap().is_empty());
        let mut writer = Writer::default();
        writer.short(500);
        writer.short(0);
        writer.text("AutoCAD");
        let mut bytes = writer.bytes();
        bytes.truncate(bytes.len() - 3);
        assert!(classes(&bytes).is_err());
    }
}
