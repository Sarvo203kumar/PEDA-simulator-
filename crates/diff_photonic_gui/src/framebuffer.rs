//! 2D RGBA Pixel Buffer Rasterizer & Bitmap / SVG Exporter.

use crate::color::Rgba;

/// 2D pixel buffer with hardware-independent software rasterizer.
#[derive(Clone, Debug)]
pub struct PixelBuffer {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<Rgba>,
}

impl PixelBuffer {
    pub fn new(width: usize, height: usize, fill_color: Rgba) -> Self {
        Self {
            width,
            height,
            pixels: vec![fill_color; width * height],
        }
    }

    pub fn clear(&mut self, color: Rgba) {
        self.pixels.fill(color);
    }

    #[inline]
    pub fn set_pixel(&mut self, x: i32, y: i32, color: Rgba) {
        if x >= 0 && x < self.width as i32 && y >= 0 && y < self.height as i32 {
            let idx = y as usize * self.width + x as usize;
            self.pixels[idx] = color;
        }
    }

    #[inline]
    pub fn get_pixel(&self, x: i32, y: i32) -> Option<Rgba> {
        if x >= 0 && x < self.width as i32 && y >= 0 && y < self.height as i32 {
            let idx = y as usize * self.width + x as usize;
            Some(self.pixels[idx])
        } else {
            None
        }
    }

    /// Bresenham's line drawing algorithm.
    pub fn draw_line(&mut self, mut x0: i32, mut y0: i32, x1: i32, y1: i32, color: Rgba) {
        let dx = (x1 - x0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let dy = -(y1 - y0).abs();
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;

        loop {
            self.set_pixel(x0, y0, color);
            if x0 == x1 && y0 == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x0 += sx;
            }
            if e2 <= dx {
                err += dx;
                y0 += sy;
            }
        }
    }

    /// Draw rectangle with optional fill.
    pub fn draw_rect(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        border_color: Rgba,
        fill_color: Option<Rgba>,
    ) {
        if let Some(fill) = fill_color {
            for py in y..(y + h) {
                for px in x..(x + w) {
                    self.set_pixel(px, py, fill);
                }
            }
        }

        self.draw_line(x, y, x + w - 1, y, border_color);
        self.draw_line(x + w - 1, y, x + w - 1, y + h - 1, border_color);
        self.draw_line(x + w - 1, y + h - 1, x, y + h - 1, border_color);
        self.draw_line(x, y + h - 1, x, y, border_color);
    }

    /// Minimal 5x7 ASCII font renderer for technical labels.
    pub fn draw_char(&mut self, x: i32, y: i32, c: char, color: Rgba) {
        let glyph: [u8; 5] = match c {
            'A' | 'a' => [0x7E, 0x11, 0x11, 0x11, 0x7E],
            'B' | 'b' => [0x7F, 0x49, 0x49, 0x49, 0x36],
            'C' | 'c' => [0x3E, 0x41, 0x41, 0x41, 0x22],
            'D' | 'd' => [0x7F, 0x41, 0x41, 0x22, 0x1C],
            'E' | 'e' => [0x7F, 0x49, 0x49, 0x49, 0x41],
            'F' | 'f' => [0x7F, 0x09, 0x09, 0x09, 0x01],
            'G' | 'g' => [0x3E, 0x41, 0x49, 0x49, 0x7A],
            'H' | 'h' => [0x7F, 0x08, 0x08, 0x08, 0x7F],
            'I' | 'i' => [0x00, 0x41, 0x7F, 0x41, 0x00],
            'L' | 'l' => [0x7F, 0x40, 0x40, 0x40, 0x40],
            'M' | 'm' => [0x7F, 0x02, 0x04, 0x02, 0x7F],
            'N' | 'n' => [0x7F, 0x04, 0x08, 0x10, 0x7F],
            'O' | 'o' => [0x3E, 0x41, 0x41, 0x41, 0x3E],
            'P' | 'p' => [0x7F, 0x09, 0x09, 0x09, 0x06],
            'Q' | 'q' => [0x3E, 0x41, 0x51, 0x21, 0x5E],
            'R' | 'r' => [0x7F, 0x09, 0x19, 0x29, 0x46],
            'S' | 's' => [0x46, 0x49, 0x49, 0x49, 0x31],
            'T' | 't' => [0x01, 0x01, 0x7F, 0x01, 0x01],
            'U' | 'u' => [0x3F, 0x40, 0x40, 0x40, 0x3F],
            'V' | 'v' => [0x1F, 0x20, 0x40, 0x20, 0x1F],
            'W' | 'w' => [0x7F, 0x20, 0x18, 0x20, 0x7F],
            'X' | 'x' => [0x63, 0x14, 0x08, 0x14, 0x63],
            'Y' | 'y' => [0x07, 0x08, 0x70, 0x08, 0x07],
            'Z' | 'z' => [0x61, 0x51, 0x49, 0x45, 0x43],
            '0' => [0x3E, 0x51, 0x49, 0x45, 0x3E],
            '1' => [0x00, 0x42, 0x7F, 0x40, 0x00],
            '2' => [0x42, 0x61, 0x51, 0x49, 0x46],
            '3' => [0x21, 0x41, 0x45, 0x4B, 0x31],
            '4' => [0x18, 0x14, 0x12, 0x7F, 0x10],
            '5' => [0x27, 0x45, 0x45, 0x45, 0x39],
            '6' => [0x3C, 0x4A, 0x49, 0x49, 0x30],
            '7' => [0x01, 0x71, 0x09, 0x05, 0x03],
            '8' => [0x36, 0x49, 0x49, 0x49, 0x36],
            '9' => [0x06, 0x49, 0x49, 0x29, 0x1E],
            '.' => [0x00, 0x60, 0x60, 0x00, 0x00],
            ':' => [0x00, 0x36, 0x36, 0x00, 0x00],
            '-' => [0x08, 0x08, 0x08, 0x08, 0x08],
            '+' => [0x08, 0x08, 0x3E, 0x08, 0x08],
            '=' => [0x14, 0x14, 0x14, 0x14, 0x14],
            '/' => [0x20, 0x10, 0x08, 0x04, 0x02],
            '(' => [0x00, 0x3E, 0x41, 0x00, 0x00],
            ')' => [0x00, 0x00, 0x41, 0x3E, 0x00],
            '%' => [0x23, 0x13, 0x08, 0x64, 0x62],
            '>' => [0x00, 0x41, 0x22, 0x14, 0x08],
            '<' => [0x08, 0x14, 0x22, 0x41, 0x00],
            '[' => [0x00, 0x7F, 0x41, 0x41, 0x00],
            ']' => [0x00, 0x41, 0x41, 0x7F, 0x00],
            '_' => [0x40, 0x40, 0x40, 0x40, 0x40],
            ',' => [0x00, 0x50, 0x30, 0x00, 0x00],
            ';' => [0x00, 0x56, 0x36, 0x00, 0x00],
            '|' => [0x00, 0x00, 0x7F, 0x00, 0x00],
            '!' => [0x00, 0x00, 0x5F, 0x00, 0x00],
            '?' => [0x02, 0x01, 0x51, 0x09, 0x06],
            '*' => [0x14, 0x08, 0x3E, 0x08, 0x14],
            '&' => [0x36, 0x49, 0x55, 0x22, 0x50],
            '\'' => [0x00, 0x07, 0x00, 0x00, 0x00],
            '"' => [0x00, 0x07, 0x00, 0x07, 0x00],
            '#' => [0x14, 0x7F, 0x14, 0x7F, 0x14],
            '@' => [0x3E, 0x41, 0x5D, 0x55, 0x1E],
            ' ' => [0x00, 0x00, 0x00, 0x00, 0x00],
            _ => [0x00, 0x00, 0x00, 0x00, 0x00],
        };

        for (col_idx, &col_byte) in glyph.iter().enumerate() {
            for row_idx in 0..7 {
                if (col_byte & (1 << row_idx)) != 0 {
                    self.set_pixel(x + col_idx as i32, y + row_idx as i32, color);
                }
            }
        }
    }

    /// Draw formatted text string.
    pub fn draw_text(&mut self, mut x: i32, y: i32, text: &str, color: Rgba) {
        for c in text.chars() {
            self.draw_char(x, y, c, color);
            x += 6; // 5 px glyph + 1 px spacing
        }
    }

    /// Draw a horizontal progress bar with trough and filled indicator.
    pub fn draw_progress_bar(&mut self, x: i32, y: i32, w: i32, h: i32, fraction: f64, fill: Rgba) {
        self.draw_rect(x, y, w, h, Rgba::GRID_LINE, Some(Rgba::DARK_BG));
        let inner_w = ((w - 2).max(0) as f64 * fraction.clamp(0.0, 1.0)).round() as i32;
        if inner_w > 0 && h > 2 {
            self.draw_rect(x + 1, y + 1, inner_w, h - 2, fill, Some(fill));
        }
    }

    /// Encode pixel buffer to standard Windows uncompressed 24-bit BMP image bytes.
    pub fn to_bmp_bytes(&self) -> Vec<u8> {
        let row_size = (self.width * 3 + 3) & !3; // padded to 4-byte boundary
        let image_size = row_size * self.height;
        let file_size = 54 + image_size;

        let mut bytes = Vec::with_capacity(file_size);

        // BMP Header (14 bytes)
        bytes.extend_from_slice(b"BM");
        bytes.extend_from_slice(&(file_size as u32).to_le_bytes());
        bytes.extend_from_slice(&[0, 0, 0, 0]); // reserved
        bytes.extend_from_slice(&54u32.to_le_bytes()); // offset to pixel array

        // DIB Header (BITMAPINFOHEADER, 40 bytes)
        bytes.extend_from_slice(&40u32.to_le_bytes()); // header size
        bytes.extend_from_slice(&(self.width as i32).to_le_bytes());
        bytes.extend_from_slice(&(self.height as i32).to_le_bytes()); // positive = bottom-up
        bytes.extend_from_slice(&1u16.to_le_bytes()); // color planes
        bytes.extend_from_slice(&24u16.to_le_bytes()); // bits per pixel
        bytes.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB compression
        bytes.extend_from_slice(&(image_size as u32).to_le_bytes());
        bytes.extend_from_slice(&2835u32.to_le_bytes()); // 72 DPI horizontal
        bytes.extend_from_slice(&2835u32.to_le_bytes()); // 72 DPI vertical
        bytes.extend_from_slice(&0u32.to_le_bytes()); // palette colors
        bytes.extend_from_slice(&0u32.to_le_bytes()); // important colors

        // Pixel data (bottom-up in BGR format)
        for y in (0..self.height).rev() {
            let row_start = y * self.width;
            for x in 0..self.width {
                let px = self.pixels[row_start + x];
                bytes.push(px.b);
                bytes.push(px.g);
                bytes.push(px.r);
            }
            // Pad row to multiple of 4 bytes
            let pad_len = row_size - self.width * 3;
            for _ in 0..pad_len {
                bytes.push(0);
            }
        }

        bytes
    }
}
