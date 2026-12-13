//! Thumb-2 instruction decoding used by the NWA relocator.

use super::*;

fn read_thumb_word(bytes: &[u8], offset: usize) -> Result<u16, Error> {
    Ok(u16::from_le_bytes(
        bytes
            .get(offset..offset + 2)
            .ok_or(Error::EABI)?
            .try_into()
            .unwrap(),
    ))
}

pub(super) fn relocate_thumb_mov(
    bytes: &mut [u8],
    offset: usize,
    symbol: u32,
    movt: bool,
) -> Result<(), Error> {
    let upper = read_thumb_word(bytes, offset)?;
    let lower = read_thumb_word(bytes, offset + 2)?;
    let expected = if movt { 0xf2c0 } else { 0xf240 };
    if upper & 0xfbf0 != expected || lower & 0x8000 != 0 {
        return Err(Error::EABI);
    }
    let immediate = (((upper & 0x000f) << 12)
        | ((upper & 0x0400) << 1)
        | ((lower & 0x7000) >> 4)
        | (lower & 0x00ff)) as u16;
    let addend = i32::from(immediate as i16) as u32;
    let relocated = symbol.wrapping_add(addend);
    let value = if movt { relocated >> 16 } else { relocated };
    let upper =
        (upper & 0xfbf0) | (((value & 0xf000) >> 12) as u16) | (((value & 0x800) >> 1) as u16);
    let lower = (lower & 0x8f00) | (((value & 0x0700) << 4) as u16) | ((value & 0x00ff) as u16);
    bytes
        .get_mut(offset..offset + 2)
        .ok_or(Error::EABI)?
        .copy_from_slice(&upper.to_le_bytes());
    bytes
        .get_mut(offset + 2..offset + 4)
        .ok_or(Error::EABI)?
        .copy_from_slice(&lower.to_le_bytes());
    Ok(())
}

pub(super) fn branch_offset(word1: u16, word2: u16) -> i32 {
    let s = ((word1 >> 10) & 1) as i32;
    let j1 = ((word2 >> 13) & 1) as i32;
    let j2 = ((word2 >> 11) & 1) as i32;
    let i1 = (!(j1 ^ s) & 1) as i32;
    let i2 = (!(j2 ^ s) & 1) as i32;
    let value = (s << 24)
        | (i1 << 23)
        | (i2 << 22)
        | (((word1 & 0x03ff) as i32) << 12)
        | (((word2 & 0x07ff) as i32) << 1);
    if s != 0 { value | !0x01ff_ffff } else { value }
}

pub(super) fn write_branch(
    bytes: &mut [u8],
    offset: usize,
    target: i32,
    call: bool,
) -> Result<(), Error> {
    if target & 1 != 0 || !(-0x0100_0000..=0x00ff_fffe).contains(&target) {
        return Err(Error::EOVERFLOW);
    }
    let word1 = read_thumb_word(bytes, offset)?;
    let word2 = read_thumb_word(bytes, offset + 2)?;
    let expected = if call { 0xd000 } else { 0x9000 };
    if word1 & 0xf800 != 0xf000 || word2 & 0xd000 != expected {
        return Err(Error::EABI);
    }
    let value = target as u32;
    let s = (value >> 24) & 1;
    let i1 = (value >> 23) & 1;
    let i2 = (value >> 22) & 1;
    let j1 = (!(i1 ^ s)) & 1;
    let j2 = (!(i2 ^ s)) & 1;
    let first = (word1 & 0xf800) | ((s as u16) << 10) | (((value >> 12) as u16) & 0x03ff);
    let second = (word2 & 0xd000)
        | ((j1 as u16) << 13)
        | ((j2 as u16) << 11)
        | (((value >> 1) as u16) & 0x07ff);
    bytes[offset..offset + 2].copy_from_slice(&first.to_le_bytes());
    bytes[offset + 2..offset + 4].copy_from_slice(&second.to_le_bytes());
    Ok(())
}
