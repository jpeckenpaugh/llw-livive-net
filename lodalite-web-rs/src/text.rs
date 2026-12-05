//! Fixed-buffer output helpers for `no_std` rendering.

use core::fmt;

/// A small UTF-8 sink backed by a fixed byte array.
///
/// The largest snapshot in the scenario is roughly 1.3 KiB; callers normally
/// use a 4–16 KiB buffer.
#[derive(Clone, Copy)]
pub struct TextSink<const N: usize> {
    buf: [u8; N],
    len: usize,
}

impl<const N: usize> TextSink<N> {
    /// Create an empty sink.
    pub const fn new() -> Self {
        Self {
            buf: [0; N],
            len: 0,
        }
    }

    /// Borrow the written text.
    pub fn as_str(&self) -> &str {
        core::str::from_utf8(&self.buf[..self.len]).unwrap_or("")
    }

    /// Number of bytes written.
    pub const fn len(&self) -> usize {
        self.len
    }

    /// Whether nothing has been written.
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Clear the sink and reuse the buffer.
    pub fn clear(&mut self) {
        self.len = 0;
    }
}

impl<const N: usize> Default for TextSink<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> fmt::Write for TextSink<N> {
    fn write_str(&mut self, value: &str) -> fmt::Result {
        let bytes = value.as_bytes();
        let end = self.len.checked_add(bytes.len()).ok_or(fmt::Error)?;
        if end > N {
            return Err(fmt::Error);
        }
        self.buf[self.len..end].copy_from_slice(bytes);
        self.len = end;
        Ok(())
    }
}

/// Write a cents amount as `$1,290.00`.
pub fn write_money(out: &mut impl fmt::Write, cents: i64) -> fmt::Result {
    if cents < 0 {
        out.write_str("-$")?;
    } else {
        out.write_str("$")?;
    }

    let absolute = cents.unsigned_abs();
    write_grouped(out, absolute / 100)?;
    write!(out, ".{:02}", absolute % 100)
}

/// Write a non-negative integer with comma grouping.
fn write_grouped(out: &mut impl fmt::Write, value: u64) -> fmt::Result {
    if value == 0 {
        return out.write_str("0");
    }

    let mut digits = [0u8; 20];
    let mut len = 0;
    let mut rest = value;
    while rest > 0 {
        digits[len] = b'0' + (rest % 10) as u8;
        len += 1;
        rest /= 10;
    }

    for index in (0..len).rev() {
        out.write_str(core::str::from_utf8(&digits[index..index + 1]).unwrap_or("?"))?;
        if index > 0 && index % 3 == 0 {
            out.write_str(",")?;
        }
    }
    Ok(())
}

/// Fixed-capacity UTF-8 string.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FixedText<const N: usize> {
    buf: [u8; N],
    len: usize,
}

impl<const N: usize> FixedText<N> {
    /// Create an empty fixed text.
    pub const fn new() -> Self {
        Self {
            buf: [0; N],
            len: 0,
        }
    }

    /// Replace contents, truncating at a UTF-8 boundary.
    pub fn set(&mut self, value: &str) {
        let mut end = value.len().min(N);
        while end > 0 && !value.is_char_boundary(end) {
            end -= 1;
        }
        self.buf[..end].copy_from_slice(&value.as_bytes()[..end]);
        self.len = end;
    }

    /// Clear the value.
    pub fn clear(&mut self) {
        self.len = 0;
    }

    /// Borrow as a string.
    pub fn as_str(&self) -> &str {
        core::str::from_utf8(&self.buf[..self.len]).unwrap_or("")
    }

    /// Whether the value is empty.
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }
}

impl<const N: usize> Default for FixedText<N> {
    fn default() -> Self {
        Self::new()
    }
}
