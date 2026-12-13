pub mod bnk;
pub mod bod;
pub mod cfg;
pub mod cops_bin;
pub mod fli;
pub mod lzexe;
pub mod mrv;
pub mod palette;
pub mod pcx;
pub mod sprite;
pub mod text_data;

use std::fmt;
use std::io;

/// Errors produced while parsing or validating IZMIR assets.
#[derive(Debug)]
pub enum AssetError {
    Io(io::Error),
    UnexpectedEof(&'static str),
    InvalidMagic(&'static str),
    InvalidFormat(String),
    OutOfBounds(String),
}

impl fmt::Display for AssetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AssetError::Io(err) => write!(f, "I/O error: {err}"),
            AssetError::UnexpectedEof(ctx) => write!(f, "unexpected end of data while reading {ctx}"),
            AssetError::InvalidMagic(ctx) => write!(f, "invalid magic signature for {ctx}"),
            AssetError::InvalidFormat(msg) => write!(f, "invalid format: {msg}"),
            AssetError::OutOfBounds(msg) => write!(f, "out of bounds: {msg}"),
        }
    }
}

impl std::error::Error for AssetError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            AssetError::Io(err) => Some(err),
            _ => None,
        }
    }
}

impl From<io::Error> for AssetError {
    fn from(err: io::Error) -> Self {
        AssetError::Io(err)
    }
}

pub type Result<T> = std::result::Result<T, AssetError>;

pub(crate) fn read_u16_le(data: &[u8], offset: usize) -> Result<u16> {
    let end = offset
        .checked_add(2)
        .ok_or_else(|| AssetError::OutOfBounds("u16 offset overflow".into()))?;
    let bytes = data
        .get(offset..end)
        .ok_or(AssetError::UnexpectedEof("u16"))?;
    Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
}

pub(crate) fn read_i16_le(data: &[u8], offset: usize) -> Result<i16> {
    Ok(read_u16_le(data, offset)? as i16)
}

pub(crate) fn read_u32_le(data: &[u8], offset: usize) -> Result<u32> {
    let end = offset
        .checked_add(4)
        .ok_or_else(|| AssetError::OutOfBounds("u32 offset overflow".into()))?;
    let bytes = data
        .get(offset..end)
        .ok_or(AssetError::UnexpectedEof("u32"))?;
    Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

pub(crate) fn read_i32_le(data: &[u8], offset: usize) -> Result<i32> {
    Ok(read_u32_le(data, offset)? as i32)
}
