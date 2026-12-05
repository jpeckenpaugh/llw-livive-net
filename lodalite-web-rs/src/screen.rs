//! A configurable character-cell screen for deterministic text UIs.

use core::fmt;

/// Default screen width in character cells.
pub const SCREEN_COLS: usize = 100;
/// Default screen height in character cells.
pub const SCREEN_ROWS: usize = 36;
/// Maximum supported width.
pub const MAX_SCREEN_COLS: usize = 160;
/// Maximum supported height.
pub const MAX_SCREEN_ROWS: usize = 60;
/// Minimum supported width.
pub const MIN_SCREEN_COLS: usize = 40;
/// Minimum supported height.
pub const MIN_SCREEN_ROWS: usize = 12;

const TAB_WIDTH: usize = 4;

/// A configurable character-cell grid. One Unicode scalar per cell.
#[derive(Clone, Copy)]
pub struct Screen {
    cells: [[char; MAX_SCREEN_COLS]; MAX_SCREEN_ROWS],
    cols: usize,
    rows: usize,
}

impl Screen {
    /// Create the default screen.
    pub const fn new() -> Self {
        Self {
            cells: [[' '; MAX_SCREEN_COLS]; MAX_SCREEN_ROWS],
            cols: SCREEN_COLS,
            rows: SCREEN_ROWS,
        }
    }

    /// Create a screen with clamped dimensions.
    pub const fn sized(cols: usize, rows: usize) -> Self {
        let cols = if cols < MIN_SCREEN_COLS {
            MIN_SCREEN_COLS
        } else if cols > MAX_SCREEN_COLS {
            MAX_SCREEN_COLS
        } else {
            cols
        };
        let rows = if rows < MIN_SCREEN_ROWS {
            MIN_SCREEN_ROWS
        } else if rows > MAX_SCREEN_ROWS {
            MAX_SCREEN_ROWS
        } else {
            rows
        };
        Self {
            cells: [[' '; MAX_SCREEN_COLS]; MAX_SCREEN_ROWS],
            cols,
            rows,
        }
    }

    /// Current width.
    pub const fn cols(&self) -> usize {
        self.cols
    }

    /// Current height.
    pub const fn rows(&self) -> usize {
        self.rows
    }

    /// Resize within supported bounds and clear the screen.
    pub fn resize(&mut self, cols: usize, rows: usize) {
        let resized = Self::sized(cols, rows);
        self.cols = resized.cols;
        self.rows = resized.rows;
        self.clear();
    }

    /// Clear every visible cell to a space.
    pub fn clear(&mut self) {
        for row in self.cells.iter_mut().take(self.rows) {
            row.fill(' ');
        }
    }

    /// Write one character, clipped to the screen.
    pub fn put(&mut self, x: usize, y: usize, ch: char) {
        if x < self.cols && y < self.rows {
            self.cells[y][x] = ch;
        }
    }

    /// Clear one row and write a single line, clipped to the screen width.
    pub fn write_line(&mut self, row: usize, text: &str) {
        if row >= self.rows {
            return;
        }
        self.cells[row].fill(' ');
        for (x, ch) in text.chars().take(self.cols).enumerate() {
            self.cells[row][x] = ch;
        }
    }

    /// Write wrapped text into a rectangular viewport.
    pub fn write_wrapped_scrolled(
        &mut self,
        x: usize,
        y: usize,
        width: usize,
        height: usize,
        text: &str,
        scroll: usize,
    ) {
        if width == 0 || height == 0 {
            return;
        }
        for_each_displayed_char(text, width, |line, col, ch| {
            if line < scroll {
                return;
            }
            let visible_line = line - scroll;
            if visible_line < height {
                self.put(x + col, y + visible_line, ch);
            }
        });
    }

    /// Number of logical display lines after wrapping.
    pub fn line_count(text: &str, width: usize) -> usize {
        if width == 0 {
            return 0;
        }
        for_each_displayed_char(text, width, |_line, _col, _ch| {})
    }

    /// Write the screen as newline-terminated rows, trimming trailing spaces.
    pub fn write_flattened(&self, out: &mut impl fmt::Write) -> fmt::Result {
        for row in self.cells.iter().take(self.rows) {
            let mut width = self.cols;
            while width > 0 && row[width - 1] == ' ' {
                width -= 1;
            }
            for &ch in &row[..width] {
                out.write_char(ch)?;
            }
            out.write_char('\n')?;
        }
        Ok(())
    }
}

impl Default for Screen {
    fn default() -> Self {
        Self::new()
    }
}

fn for_each_displayed_char(
    text: &str,
    width: usize,
    mut visit: impl FnMut(usize, usize, char),
) -> usize {
    let mut line = 0usize;
    let mut col = 0usize;

    for ch in text.chars() {
        match ch {
            '\r' => {}
            '\n' => {
                line += 1;
                col = 0;
            }
            '\t' => {
                let spaces = TAB_WIDTH - (col % TAB_WIDTH);
                for _ in 0..spaces {
                    if col >= width {
                        line += 1;
                        col = 0;
                    }
                    visit(line, col, ' ');
                    col += 1;
                }
            }
            _ => {
                if col >= width {
                    line += 1;
                    col = 0;
                }
                visit(line, col, ch);
                col += 1;
            }
        }
    }

    line + 1
}
