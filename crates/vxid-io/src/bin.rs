//! Bounds-checked little-endian byte reader / writer helpers.

use crate::error::{IoError, IoResult};

/// Cursor over a byte slice. Every read is bounds checked and returns
/// [`IoError::Truncated`] instead of panicking.
#[derive(Debug, Clone)]
pub(crate) struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
    format: &'static str,
}

impl<'a> Reader<'a> {
    pub fn new(data: &'a [u8], format: &'static str) -> Self {
        Self {
            data,
            pos: 0,
            format,
        }
    }

    #[inline]
    pub fn remaining(&self) -> usize {
        self.data.len() - self.pos
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.remaining() == 0
    }

    #[inline]
    fn truncated(&self) -> IoError {
        IoError::Truncated {
            format: self.format,
        }
    }

    pub fn bytes(&mut self, n: usize) -> IoResult<&'a [u8]> {
        if n > self.remaining() {
            return Err(self.truncated());
        }
        let s = &self.data[self.pos..self.pos + n];
        self.pos += n;
        Ok(s)
    }

    pub fn array<const N: usize>(&mut self) -> IoResult<[u8; N]> {
        let s = self.bytes(N)?;
        let mut a = [0u8; N];
        a.copy_from_slice(s);
        Ok(a)
    }

    pub fn u32(&mut self) -> IoResult<u32> {
        Ok(u32::from_le_bytes(self.array()?))
    }

    pub fn i32(&mut self) -> IoResult<i32> {
        Ok(i32::from_le_bytes(self.array()?))
    }

    /// Reads a non-negative `i32` length / count.
    pub fn len_i32(&mut self) -> IoResult<usize> {
        let v = self.i32()?;
        usize::try_from(v)
            .map_err(|_| IoError::invalid(self.format, format!("negative length {v}")))
    }

    /// MagicaVoxel `STRING`: `i32` byte count followed by bytes (lossy UTF-8).
    pub fn string(&mut self) -> IoResult<String> {
        let n = self.len_i32()?;
        let b = self.bytes(n)?;
        Ok(String::from_utf8_lossy(b).into_owned())
    }
}

/// Little-endian writer helpers on `Vec<u8>`.
pub(crate) trait WriteLe {
    fn put_u32(&mut self, v: u32);
    fn put_i32(&mut self, v: i32);
    fn put_f32(&mut self, v: f32);
    fn put_str(&mut self, s: &str);
}

impl WriteLe for Vec<u8> {
    #[inline]
    fn put_u32(&mut self, v: u32) {
        self.extend_from_slice(&v.to_le_bytes());
    }
    #[inline]
    fn put_i32(&mut self, v: i32) {
        self.extend_from_slice(&v.to_le_bytes());
    }
    #[inline]
    fn put_f32(&mut self, v: f32) {
        self.extend_from_slice(&v.to_le_bytes());
    }
    /// MagicaVoxel `STRING`.
    fn put_str(&mut self, s: &str) {
        self.put_i32(s.len() as i32);
        self.extend_from_slice(s.as_bytes());
    }
}

/// Pads `buf` with `byte` up to a multiple of 4.
pub(crate) fn pad4(buf: &mut Vec<u8>, byte: u8) {
    while (buf.len() & 3) != 0 {
        buf.push(byte);
    }
}
