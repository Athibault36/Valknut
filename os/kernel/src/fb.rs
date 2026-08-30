//! Tiny framebuffer helpers (brand splash).

use crate::font;

/// Draw three outlined triangles approximating a valknut knot.
pub unsafe fn draw_valknut(
    addr: *mut u8,
    pitch: usize,
    color: u32,
    cx: i32,
    cy: i32,
    size: i32,
) {
    let tri = |x0: i32, y0: i32, x1: i32, y1: i32, x2: i32, y2: i32| {
        draw_line(addr, pitch, color, x0, y0, x1, y1);
        draw_line(addr, pitch, color, x1, y1, x2, y2);
        draw_line(addr, pitch, color, x2, y2, x0, y0);
    };
    let s = size;
    // Upward
    tri(cx, cy - s, cx - s, cy + s / 2, cx + s, cy + s / 2);
    // Down-left
    tri(cx - s / 2, cy + s, cx - s - s / 2, cy - s / 2, cx + s / 2, cy - s / 2);
    // Down-right
    tri(cx + s / 2, cy + s, cx - s / 2, cy - s / 2, cx + s + s / 2, cy - s / 2);
}

/// Draw `text` with 8×8 glyphs at pixel `(x,y)` (steel/ember chrome).
pub unsafe fn draw_text(addr: *mut u8, pitch: usize, color: u32, mut x: i32, y: i32, text: &str) {
    for b in text.bytes() {
        let g = font::glyph8(b);
        for row in 0..8i32 {
            let bits = g[row as usize];
            for col in 0..8i32 {
                if bits & (0x80 >> col) != 0 {
                    put_pixel(addr, pitch, color, x + col, y + row);
                }
            }
        }
        x += 8;
    }
}

unsafe fn put_pixel(addr: *mut u8, pitch: usize, color: u32, x: i32, y: i32) {
    if x < 0 || y < 0 {
        return;
    }
    let off = (y as usize) * pitch + (x as usize) * 4;
    (addr.add(off) as *mut u32).write_volatile(color);
}

unsafe fn draw_line(
    addr: *mut u8,
    pitch: usize,
    color: u32,
    mut x0: i32,
    mut y0: i32,
    x1: i32,
    y1: i32,
) {
    let dx = (x1 - x0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let dy = -(y1 - y0).abs();
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    loop {
        put_pixel(addr, pitch, color, x0, y0);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smoke_compiles() {
        assert!(true);
    }

    #[test]
    fn glyph_v_nonzero() {
        assert_ne!(font::glyph8(b'V')[0], 0);
    }
}
