//! A fixed-size character-cell screen for deterministic text UIs.

use core::fmt;

/// Screen width in character cells.
pub const SCREEN_COLS: usize = 100;
/// Screen height in character cells.
pub const SCREEN_ROWS: usize = 36;

const TAB_WIDTH: usize = 4;

/// A fixed character-cell grid. One Unicode scalar per cell.
#[derive(Clone, Copy)]
pub struct Screen {
    cells: [[char; SCREEN_COLS]; SCREEN_ROWS],
}

impl Screen {
    /// Create a blank screen.
    pub const fn new() -> Self {
        Self {
            cells: [[' '; SCREEN_COLS]; SCREEN_ROWS],
        }
    }

    /// Width in cells.
    pub const fn cols(&self) -> usize {
        SCREEN_COLS
    }

    /// Height in cells.
    pub const fn rows(&self) -> usize {
        SCREEN_ROWS
    }

    /// Clear every cell to a space.
    pub fn clear(&mut self) {
        self.cells = [[' '; SCREEN_COLS]; SCREEN_ROWS];
    }

    /// Write one character, clipped to the screen.
    pub fn put(&mut self, x: usize, y: usize, ch: char) {
        if x < SCREEN_COLS && y < SCREEN_ROWS {
            self.cells[y][x] = ch;
        }
    }

    /// Clear one row and write a single line, clipped to the screen width.
    pub fn write_line(&mut self, row: usize, text: &str) {
        if row >= SCREEN_ROWS {
            return;
        }
        self.cells[row] = [' '; SCREEN_COLS];
        for (x, ch) in text.chars().take(SCREEN_COLS).enumerate() {
            self.cells[row][x] = ch;
        }
    }

    /// Write wrapped text into a rectangular viewport.
    ///
    /// Wrapping is character-based. Tabs expand to four-column stops. Newlines
    /// start a new logical line. `scroll` skips logical lines from the top.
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
        for row in &self.cells {
            let mut width = SCREEN_COLS;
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

/// Visit every displayed character with its logical line and column.
/// Returns the total number of logical lines.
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
