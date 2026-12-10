//! The 16-bit check of the DWG container ("8-bit CRC" in the specification, chapter 2.14.1): a CRC-16 with the reflected polynomial
//! 0xA001, whose table the specification lists, and a starting value that depends on what is checked.

const fn table() -> [u16; 256] {
    let mut out = [0u16; 256];
    let mut i = 0;
    while i < 256 {
        let mut value = i as u16;
        let mut bit = 0;
        while bit < 8 {
            value = if value & 1 == 1 { (value >> 1) ^ 0xA001 } else { value >> 1 };
            bit += 1;
        }
        out[i] = value;
        i += 1;
    }
    out
}

static TABLE: [u16; 256] = table();

/// The check value of `data`, continuing from `initial` (0 for the file header, 0xC0C1 for the other sections).
pub fn crc16(initial: u16, data: &[u8]) -> u16 {
    let mut crc = initial;
    for &byte in data {
        let index = usize::from(byte ^ (crc & 0xFF) as u8);
        crc = (crc >> 8) ^ TABLE[index];
    }
    crc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_starts_like_the_one_in_the_specification() {
        // the first and a few later entries of the table printed in chapter 2.14.1
        assert_eq!([TABLE[0], TABLE[1], TABLE[2], TABLE[3]], [0x0000, 0xC0C1, 0xC181, 0x0140]);
        assert_eq!(TABLE[16], 0xCC01);
        assert_eq!(TABLE[64], 0xF001);
        assert_eq!(TABLE[255], 0x4040);
    }

    #[test]
    fn a_check_can_be_continued_over_two_pieces() {
        let data = b"AC1014 and some more bytes";
        let whole = crc16(0, data);
        let (a, b) = data.split_at(7);
        assert_eq!(crc16(crc16(0, a), b), whole);
    }
}
