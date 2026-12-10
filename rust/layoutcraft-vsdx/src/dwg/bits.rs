//! The bit-level data types of the DWG format (specification chapter 2): a reader over a byte slice that hands out bits most significant
//! first, and the compressed forms built on it (BS, BL, BD, handles, text and so on).

use crate::{Error, Result};

/// A cursor over bit-coded data. Reading past the end is an error, never a panic.
#[derive(Debug, Clone)]
pub struct BitReader<'a> {
    data: &'a [u8],
    /// The position in bits from the start of `data`.
    position: usize,
}

fn cut_short() -> Error {
    Error("DWG: the bit-coded data is cut short".to_string())
}

impl<'a> BitReader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        BitReader { data, position: 0 }
    }

    /// The position in bits.
    pub fn position(&self) -> usize {
        self.position
    }

    /// The bits left.
    pub fn remaining(&self) -> usize {
        (self.data.len() * 8).saturating_sub(self.position)
    }

    /// Skip to the next byte boundary (a check value follows on one).
    pub fn align(&mut self) {
        self.position = self.position.div_ceil(8) * 8;
    }

    /// B: one bit.
    /// Move to an absolute bit position of the data.
    pub fn skip_to(&mut self, bit: usize) -> Result<()> {
        if bit > self.data.len() * 8 {
            return Err(cut_short());
        }
        self.position = bit;
        Ok(())
    }

    pub fn bit(&mut self) -> Result<bool> {
        let byte = *self.data.get(self.position / 8).ok_or_else(cut_short)?;
        let bit = byte >> (7 - self.position % 8) & 1;
        self.position += 1;
        Ok(bit == 1)
    }

    /// The next `count` bits (at most 32) as a number, first bit highest.
    fn bits(&mut self, count: u32) -> Result<u32> {
        let mut value = 0u32;
        for _ in 0..count {
            value = value << 1 | u32::from(self.bit()?);
        }
        Ok(value)
    }

    /// BB: a two-bit code.
    pub fn bb(&mut self) -> Result<u8> {
        Ok(self.bits(2)? as u8)
    }

    /// 3B: one to three bits; reading stops at a 0 bit (chapter 2.1).
    pub fn b3(&mut self) -> Result<u8> {
        let mut value = 0u8;
        for _ in 0..3 {
            let bit = self.bit()?;
            value = value << 1 | u8::from(bit);
            if !bit {
                break;
            }
        }
        Ok(value)
    }

    /// RC: a raw byte, at any bit position.
    pub fn rc(&mut self) -> Result<u8> {
        Ok(self.bits(8)? as u8)
    }

    /// RS: a raw little-endian short.
    pub fn rs(&mut self) -> Result<u16> {
        Ok(u16::from(self.rc()?) | u16::from(self.rc()?) << 8)
    }

    /// RL: a raw little-endian long.
    pub fn rl(&mut self) -> Result<u32> {
        Ok(u32::from(self.rs()?) | u32::from(self.rs()?) << 16)
    }

    /// RD: a raw double.
    pub fn rd(&mut self) -> Result<f64> {
        let mut bytes = [0u8; 8];
        for byte in &mut bytes {
            *byte = self.rc()?;
        }
        Ok(f64::from_le_bytes(bytes))
    }

    /// 2RD
    pub fn rd2(&mut self) -> Result<(f64, f64)> {
        Ok((self.rd()?, self.rd()?))
    }

    /// 3RD
    pub fn rd3(&mut self) -> Result<(f64, f64, f64)> {
        Ok((self.rd()?, self.rd()?, self.rd()?))
    }

    /// BS: a bitshort (chapter 2.2): 00 a short follows, 01 a byte, 10 zero, 11 the value 256.
    pub fn bs(&mut self) -> Result<i16> {
        Ok(match self.bb()? {
            0 => self.rs()? as i16,
            1 => i16::from(self.rc()?),
            2 => 0,
            _ => 256,
        })
    }

    /// BL: a bitlong (chapter 2.3): 00 a long follows, 01 a byte, 10 zero.
    pub fn bl(&mut self) -> Result<i32> {
        match self.bb()? {
            0 => Ok(self.rl()? as i32),
            1 => Ok(i32::from(self.rc()?)),
            2 => Ok(0),
            _ => Err(Error("DWG: the unused bitlong code 11".to_string())),
        }
    }

    /// BLL: a bitlonglong (chapter 2.4): a 3B length, then that many bytes, least significant first.
    pub fn bll(&mut self) -> Result<u64> {
        let length = self.b3()?;
        let mut value = 0u64;
        for index in 0..length {
            value |= u64::from(self.rc()?) << (8 * u32::from(index));
        }
        Ok(value)
    }

    /// BD: a bitdouble (chapter 2.5): 00 a double follows, 01 one, 10 zero.
    pub fn bd(&mut self) -> Result<f64> {
        match self.bb()? {
            0 => self.rd(),
            1 => Ok(1.0),
            2 => Ok(0.0),
            _ => Err(Error("DWG: the unused bitdouble code 11".to_string())),
        }
    }

    /// 2BD
    pub fn bd2(&mut self) -> Result<(f64, f64)> {
        Ok((self.bd()?, self.bd()?))
    }

    /// 3BD
    pub fn bd3(&mut self) -> Result<(f64, f64, f64)> {
        Ok((self.bd()?, self.bd()?, self.bd()?))
    }

    /// DD: a bitdouble with a default (chapter 2.9): the bytes that are present replace parts of the default's representation.
    pub fn dd(&mut self, default: f64) -> Result<f64> {
        let mut bytes = default.to_le_bytes();
        match self.bb()? {
            0 => {}
            1 => {
                for byte in &mut bytes[..4] {
                    *byte = self.rc()?;
                }
            }
            2 => {
                bytes[4] = self.rc()?;
                bytes[5] = self.rc()?;
                for byte in &mut bytes[..4] {
                    *byte = self.rc()?;
                }
            }
            _ => return self.rd(),
        }
        Ok(f64::from_le_bytes(bytes))
    }

    /// MS: a modular short (chapter 2.7): shorts of 15 bits, a set top bit means another short follows.
    pub fn ms(&mut self) -> Result<u32> {
        let mut value = 0u32;
        for index in 0..2 {
            let short = u32::from(self.rs()?);
            value |= (short & 0x7FFF) << (15 * index);
            if short & 0x8000 == 0 {
                return Ok(value);
            }
        }
        Err(Error("DWG: a modular short is too long".to_string()))
    }

    /// H: a handle reference (chapter 2.13): a 4-bit code, a 4-bit byte count and that many bytes, highest first. Returns (code, value).
    pub fn handle(&mut self) -> Result<(u8, u64)> {
        let code = self.bits(4)? as u8;
        let counter = self.bits(4)?;
        if counter > 8 {
            return Err(Error("DWG: a handle of more than 8 bytes".to_string()));
        }
        let mut value = 0u64;
        for _ in 0..counter {
            value = value << 8 | u64::from(self.rc()?);
        }
        Ok((code, value))
    }

    /// T: text of R13 to R2000: a bitshort length, then that many bytes (the drawing's code page; unmapped bytes become U+FFFD).
    pub fn text(&mut self) -> Result<String> {
        let length = usize::try_from(self.bs()?).map_err(|_| Error("DWG: a text of negative length".to_string()))?;
        if length * 8 > self.remaining() {
            return Err(cut_short());
        }
        let mut bytes = Vec::with_capacity(length);
        for _ in 0..length {
            bytes.push(self.rc()?);
        }
        // the code page is carried by the file header; the common case (ASCII, Latin-1 look-alikes) reads as Latin-1 here
        let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
        Ok(bytes[..end].iter().map(|&b| char::from(b)).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The bytes of a string of 0 and 1 (padded with zero bits).
    fn bits(text: &str) -> Vec<u8> {
        let digits: Vec<u8> = text.bytes().filter(|b| *b == b'0' || *b == b'1').map(|b| b - b'0').collect();
        digits.chunks(8).map(|chunk| (0..8).fold(0u8, |acc, i| acc << 1 | chunk.get(i).copied().unwrap_or(0))).collect()
    }

    #[test]
    fn bitshorts_follow_the_example_of_the_specification() {
        let data = bits("0000000001000000011011010000111110");
        let mut reader = BitReader::new(&data);
        let read: Vec<i16> = (0..5).map(|_| reader.bs().unwrap()).collect();
        assert_eq!(read, vec![257, 0, 256, 15, 0]);
    }

    #[test]
    fn bitlongs_follow_the_example_of_the_specification() {
        let data = bits("000000000100000001000000000000000010010000111110");
        let mut reader = BitReader::new(&data);
        let read: Vec<i32> = (0..4).map(|_| reader.bl().unwrap()).collect();
        assert_eq!(read, vec![257, 0, 15, 0]);
    }

    #[test]
    fn a_negative_bitshort_uses_the_short_form() {
        let data = bits("00 11111111 11111111");
        assert_eq!(BitReader::new(&data).bs().unwrap(), -1);
    }

    #[test]
    fn a_modular_short_follows_the_example_of_the_specification() {
        let data = bits("00110001 11110100 10001101 00000000");
        assert_eq!(BitReader::new(&data).ms().unwrap(), 4_650_033);
    }

    #[test]
    fn handles_follow_the_example_of_the_specification() {
        // 5.2.05.E7 is the usual form of a hard pointer to handle 0x5E7 (chapter 2.13)
        let data = [0x52, 0x05, 0xE7];
        assert_eq!(BitReader::new(&data).handle().unwrap(), (5, 0x5E7));
        // a handle without bytes
        assert_eq!(BitReader::new(&[0x40]).handle().unwrap(), (4, 0));
    }

    #[test]
    fn data_can_start_at_any_bit() {
        // a bit, then a byte 0xA5 and a bitdouble code for 1.0, then a bitdouble holding 2.5
        let two_and_a_half = 2.5f64.to_le_bytes().iter().map(|b| format!("{b:08b}")).collect::<String>();
        let data = bits(&format!("1 10100101 01 00 {two_and_a_half}"));
        let mut reader = BitReader::new(&data);
        assert!(reader.bit().unwrap());
        assert_eq!(reader.rc().unwrap(), 0xA5);
        assert_eq!(reader.bd().unwrap(), 1.0);
        assert_eq!(reader.bd().unwrap(), 2.5);
    }

    #[test]
    fn bitdoubles_and_their_defaults() {
        let data = bits("10 01");
        let mut reader = BitReader::new(&data);
        assert_eq!((reader.bd().unwrap(), reader.bd().unwrap()), (0.0, 1.0));
        // DD: no data keeps the default; four bytes replace the low bytes of the default
        let mut reader = BitReader::new(&[0b0000_0000]);
        assert_eq!(reader.dd(5.5).unwrap(), 5.5);
        let low = 7.25f64.to_le_bytes();
        let replaced = bits(&format!("01 {}", low[..4].iter().map(|b| format!("{b:08b}")).collect::<String>()));
        let expected = f64::from_le_bytes([low[0], low[1], low[2], low[3], 5.5f64.to_le_bytes()[4], 5.5f64.to_le_bytes()[5], 5.5f64.to_le_bytes()[6], 5.5f64.to_le_bytes()[7]]);
        assert_eq!(BitReader::new(&replaced).dd(5.5).unwrap(), expected);
    }

    #[test]
    fn three_bit_codes_stop_at_a_zero() {
        let data = bits("0 10 110 111");
        let mut reader = BitReader::new(&data);
        let read: Vec<u8> = (0..4).map(|_| reader.b3().unwrap()).collect();
        assert_eq!(read, vec![0, 2, 6, 7]);
    }

    #[test]
    fn bitlonglongs_take_a_length_then_bytes() {
        // 3B length 2 (110 is length 6; 10 is length 2), then bytes 0x34 0x12
        let data = bits("10 00110100 00010010");
        assert_eq!(BitReader::new(&data).bll().unwrap(), 0x1234);
    }

    #[test]
    fn text_is_a_length_and_bytes() {
        let mut stream = String::from("01 00000101");
        for byte in b"Line\0" {
            stream.push_str(&format!(" {byte:08b}"));
        }
        let data = bits(&stream);
        assert_eq!(BitReader::new(&data).text().unwrap(), "Line");
    }

    #[test]
    fn reading_past_the_end_is_an_error() {
        let mut reader = BitReader::new(&[0xFF]);
        assert!(reader.rs().is_err());
        assert!(BitReader::new(&[]).bit().is_err());
        // a text that claims more bytes than the data holds
        let data = bits("01 11111111");
        assert!(BitReader::new(&data).text().is_err());
        // alignment moves to the next byte
        let mut reader = BitReader::new(&[0, 1]);
        reader.bit().unwrap();
        reader.align();
        assert_eq!((reader.position(), reader.rc().unwrap()), (8, 1));
    }
}
