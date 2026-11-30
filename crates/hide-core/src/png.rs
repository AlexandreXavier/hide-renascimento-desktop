//! Writes and reads the pixels of a PNG exactly as they are stored. A system decoder or encoder may
//! premultiply by alpha or convert colour on the way, and the engine needs the stored values; so
//! the PNG that every HIDE writes is written and read here, byte for byte.

use crate::HideError;
use crate::image::{EXTRACT_LIMITS, PixelImage, Size, check_dimensions};

pub(crate) const SIGNATURE: [u8; 8] = [137, 80, 78, 71, 13, 10, 26, 10];

fn uint32(bytes: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

/// `None` for a PNG this reader does not cover (16-bit, palette, interlaced), which the caller
/// hands to the system decoder.
pub(crate) fn pixels(file: &[u8]) -> Result<Option<PixelImage>, HideError> {
    let mut at = SIGNATURE.len();
    let (mut width, mut height, mut channels) = (0, 0, 0);
    let mut compressed = Vec::new();
    let mut ended = false;

    while at + 12 <= file.len() {
        let length = uint32(file, at) as usize;
        if length > file.len() - at - 12 {
            return Err(HideError::InvalidImage);
        }
        let kind = &file[at + 4..at + 8];
        let body = &file[at + 8..at + 8 + length];
        if crc32fast::hash(&file[at + 4..at + 8 + length]) != uint32(file, at + 8 + length) {
            return Err(HideError::InvalidImage);
        }
        match kind {
            b"IHDR" => {
                if at != SIGNATURE.len() || length != 13 {
                    return Err(HideError::InvalidImage);
                }
                width = uint32(body, 0) as usize;
                height = uint32(body, 4) as usize;
                check_dimensions(Size { width, height }, EXTRACT_LIMITS)?;
                if body[10] != 0 || body[11] != 0 || body[12] > 1 {
                    return Err(HideError::InvalidImage);
                }
                channels = match (body[8], body[9], body[12]) {
                    (8, 0, 0) => 1, // grey
                    (8, 2, 0) => 3, // RGB
                    (8, 4, 0) => 2, // grey and alpha
                    (8, 6, 0) => 4, // RGBA
                    _ => return Ok(None),
                };
            }
            b"IDAT" => compressed.extend_from_slice(body),
            b"IEND" => {
                if length != 0 {
                    return Err(HideError::InvalidImage);
                }
                ended = true;
                break;
            }
            _ => {}
        }
        at += length + 12;
    }
    if channels == 0 || !ended || compressed.is_empty() {
        return Err(HideError::InvalidImage);
    }

    let stride = width * channels;
    let expected = (stride + 1) * height;
    let rows = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(&compressed, expected)
        .map_err(|_| HideError::InvalidImage)?;
    if rows.len() != expected {
        return Err(HideError::InvalidImage);
    }

    let mut rgba = vec![255u8; width * height * 4];
    let mut previous = vec![0u8; stride];
    let mut current = vec![0u8; stride];
    for y in 0..height {
        let start = y * (stride + 1);
        let filter = rows[start];
        if filter > 4 {
            return Err(HideError::InvalidImage);
        }
        for x in 0..stride {
            let left = if x >= channels {
                current[x - channels]
            } else {
                0
            };
            let up = previous[x];
            let up_left = if x >= channels {
                previous[x - channels]
            } else {
                0
            };
            let predicted = match filter {
                1 => left,
                2 => up,
                3 => ((u16::from(left) + u16::from(up)) / 2) as u8,
                4 => paeth(left, up, up_left),
                _ => 0,
            };
            current[x] = rows[start + 1 + x].wrapping_add(predicted);
        }
        for x in 0..width {
            let from = x * channels;
            let to = (y * width + x) * 4;
            match channels {
                1 | 2 => {
                    rgba[to..to + 3].fill(current[from]);
                    if channels == 2 {
                        rgba[to + 3] = current[from + 1];
                    }
                }
                _ => {
                    rgba[to..to + 3].copy_from_slice(&current[from..from + 3]);
                    if channels == 4 {
                        rgba[to + 3] = current[from + 3];
                    }
                }
            }
        }
        std::mem::swap(&mut previous, &mut current);
    }
    Ok(Some(PixelImage {
        size: Size { width, height },
        rgba,
    }))
}

/// A PNG holding exactly these pixels: 8-bit RGBA, not interlaced, nothing about colour added.
pub(crate) fn data(image: &PixelImage) -> Vec<u8> {
    let Size { width, height } = image.size;
    let stride = width * 4;
    let pixels = &image.rgba;
    let mut rows = Vec::with_capacity((stride + 1) * height);
    let mut candidate = vec![0u8; stride];
    let mut best = vec![0u8; stride];
    for y in 0..height {
        let row = y * stride;
        // Whichever filter leaves the smallest residue compresses best; none changes a pixel.
        let (mut best_filter, mut best_cost) = (0u8, usize::MAX);
        for filter in 0..=4u8 {
            let mut cost = 0;
            for x in 0..stride {
                let left = if x >= 4 { pixels[row + x - 4] } else { 0 };
                let up = if y > 0 { pixels[row - stride + x] } else { 0 };
                let up_left = if x >= 4 && y > 0 {
                    pixels[row - stride + x - 4]
                } else {
                    0
                };
                let predicted = match filter {
                    1 => left,
                    2 => up,
                    3 => ((u16::from(left) + u16::from(up)) / 2) as u8,
                    4 => paeth(left, up, up_left),
                    _ => 0,
                };
                let residue = pixels[row + x].wrapping_sub(predicted);
                candidate[x] = residue;
                cost += usize::from(if residue < 128 {
                    residue
                } else {
                    residue.wrapping_neg()
                });
            }
            if cost < best_cost {
                (best_cost, best_filter) = (cost, filter);
                std::mem::swap(&mut best, &mut candidate);
            }
        }
        rows.push(best_filter);
        rows.extend_from_slice(&best);
    }

    let mut header = (width as u32).to_be_bytes().to_vec();
    header.extend_from_slice(&(height as u32).to_be_bytes());
    header.extend_from_slice(&[8, 6, 0, 0, 0]);
    let mut file = SIGNATURE.to_vec();
    chunk(&mut file, b"IHDR", &header);
    chunk(
        &mut file,
        b"IDAT",
        &miniz_oxide::deflate::compress_to_vec_zlib(&rows, 6),
    );
    chunk(&mut file, b"IEND", &[]);
    file
}

/// `length | type | body | CRC-32 of type and body`
fn chunk(file: &mut Vec<u8>, kind: &[u8; 4], body: &[u8]) {
    file.extend_from_slice(&(body.len() as u32).to_be_bytes());
    let start = file.len();
    file.extend_from_slice(kind);
    file.extend_from_slice(body);
    let crc = crc32fast::hash(&file[start..]);
    file.extend_from_slice(&crc.to_be_bytes());
}

fn paeth(left: u8, up: u8, up_left: u8) -> u8 {
    let (a, b, c) = (i16::from(left), i16::from(up), i16::from(up_left));
    let estimate = a + b - c;
    let (to_left, to_up, to_up_left) = (
        (estimate - a).abs(),
        (estimate - b).abs(),
        (estimate - c).abs(),
    );
    if to_left <= to_up && to_left <= to_up_left {
        left
    } else if to_up <= to_up_left {
        up
    } else {
        up_left
    }
}
