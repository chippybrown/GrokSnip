//! Pixel conversions shared by the capture backends. Rows are tightly packed.

/// Windows GDI 32-bit DIBs and many X11 visuals store B, G, R, X.
pub fn bgra_to_rgba(bgra: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bgra.len() - bgra.len() % 4);
    for px in bgra.chunks_exact(4) {
        out.extend_from_slice(&[px[2], px[1], px[0], 255]);
    }
    out
}

/// Expand a packed ZPixmap using the visual's channel masks.
/// `bpp` is 3 or 4. `lsb_first` is the server's image byte order.
pub fn pixmap_to_rgba(
    data: &[u8],
    width: usize,
    height: usize,
    bpp: usize,
    red_mask: u32,
    green_mask: u32,
    blue_mask: u32,
    lsb_first: bool,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(width.saturating_mul(height).saturating_mul(4));
    if bpp == 0 || width == 0 || height == 0 {
        return out;
    }
    let stride = width * bpp;
    for y in 0..height {
        let row = y * stride;
        if row + stride > data.len() {
            break;
        }
        for x in 0..width {
            let i = row + x * bpp;
            let pixel = read_pixel(&data[i..i + bpp], lsb_first);
            out.push(channel(pixel, red_mask));
            out.push(channel(pixel, green_mask));
            out.push(channel(pixel, blue_mask));
            out.push(255);
        }
    }
    out
}

fn read_pixel(bytes: &[u8], lsb_first: bool) -> u32 {
    let mut value = 0u32;
    if lsb_first {
        for (i, byte) in bytes.iter().enumerate() {
            value |= (*byte as u32) << (8 * i);
        }
    } else {
        for byte in bytes {
            value = (value << 8) | *byte as u32;
        }
    }
    value
}

fn channel(pixel: u32, mask: u32) -> u8 {
    if mask == 0 {
        return 0;
    }
    let shift = mask.trailing_zeros();
    let width = mask.count_ones();
    let raw = (pixel & mask) >> shift;
    if width >= 8 {
        (raw >> (width - 8)) as u8
    } else {
        let max = (1u32 << width) - 1;
        ((raw * 255) / max) as u8
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swaps_bgra_and_forces_opaque_alpha() {
        let rgba = bgra_to_rgba(&[0, 0, 255, 0, 255, 0, 0, 128]);
        assert_eq!(rgba, vec![255, 0, 0, 255, 0, 0, 255, 255]);
    }

    #[test]
    fn decodes_a_little_endian_24bit_pixel() {
        // Memory order B, G, R for masks 0xff0000 / 0x00ff00 / 0x0000ff when the
        // server is LSB-first and we stored a 3-byte pixel. One red pixel.
        let rgba = pixmap_to_rgba(
            &[0x00, 0x00, 0xff],
            1,
            1,
            3,
            0x00ff_0000,
            0x0000_ff00,
            0x0000_00ff,
            true,
        );
        assert_eq!(rgba, vec![255, 0, 0, 255]);
    }

    #[test]
    fn decodes_a_32bit_bgra_pixel() {
        let rgba = pixmap_to_rgba(
            &[0x10, 0x20, 0x30, 0xff],
            1,
            1,
            4,
            0x00ff_0000,
            0x0000_ff00,
            0x0000_00ff,
            true,
        );
        assert_eq!(rgba, vec![0x30, 0x20, 0x10, 255]);
    }
}
