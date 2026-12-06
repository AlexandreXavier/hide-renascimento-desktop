//! The pixels ImageIO gives for each test image, kept next to the images in
//! tests/fixtures/imageio, so that HIDE para Windows and HIDE para Linux prove that their decoder in
//! Rust gives the same (#27, ADR-0007). They are written once, on a Mac:
//!
//! ```sh
//! HIDE_IMAGEIO_PIXELS=write cargo test -p hide-macos --test imageio_pixels
//! ```
//!
//! Without the variable, the test checks that what is kept is still what ImageIO gives: the PNG
//! exactly, the JPEG within a small difference per channel, should a newer macOS round otherwise.
//!
//! The images that only the decoder sees (tests/fixtures/descodificador) are made by the test
//! `write_the_decoder_images`, run by hand: `cargo test -p hide-macos --test imageio_pixels --
//! --ignored`. The WebP need `cwebp`.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use hide_core::{ImageDecoder, PixelImage};
use hide_macos::ImageIODecoder;
use objc2_core_foundation::{
    CFBoolean, CFDictionary, CFMutableData, CFNumber, CFRetained, CFString, CFType,
};
use objc2_core_graphics::{
    CGBitmapContextCreate, CGBitmapContextCreateImage, CGColorSpace, CGImage, CGImageAlphaInfo,
    CGImageByteOrderInfo, kCGColorSpaceAdobeRGB1998, kCGColorSpaceDisplayP3,
    kCGColorSpaceGenericGrayGamma2_2, kCGColorSpaceSRGB,
};
use objc2_image_io::{
    CGImageDestination, kCGImageDestinationLossyCompressionQuality, kCGImagePropertyJFIFDictionary,
    kCGImagePropertyJFIFIsProgressive, kCGImagePropertyOrientation,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

/// The largest difference allowed in any channel of a JPEG, between what ImageIO gives now and
/// what was kept. hide-pc's tests/same_pixels_as_the_mac.rs has its own, against another decoder.
const JPEG_TOLERANCE: u8 = 8;

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

/// Every test image a decoder opens, as `folder/name`: the HIDE web's and the decoder's own,
/// apart from the HEIC that hide-pc refuses and the WebP that the Mac never needs to match.
fn test_images() -> Vec<String> {
    let mut names = Vec::new();
    for folder in ["web", "descodificador"] {
        names.extend(
            fs::read_dir(fixtures().join(folder))
                .unwrap()
                .map(|entry| entry.unwrap().file_name().into_string().unwrap())
                .filter(|name| name.ends_with(".png") || name.ends_with(".jpg"))
                .map(|name| format!("{folder}/{name}")),
        );
    }
    // In the order of index.json.
    names.sort();
    names
}

fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The name of the PNG that keeps the pixels of an image.
fn pixels_file(image: &str) -> String {
    format!("{}.rgba.png", image.replace('/', "-"))
}

fn decoded(image: &str) -> PixelImage {
    let file = fs::read(fixtures().join(image)).unwrap();
    let size = ImageIODecoder.size(&file).expect("ImageIO opens it");
    let decoded = ImageIODecoder
        .decode(&file, None)
        .expect("ImageIO decodes it");
    assert_eq!(decoded.size, size, "{image}");
    decoded
}

#[test]
fn what_is_kept_is_what_imageio_gives() {
    let folder = fixtures().join("imageio");
    let write = std::env::var("HIDE_IMAGEIO_PIXELS").as_deref() == Ok("write");
    if write {
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        let mut images = BTreeMap::new();
        for image in test_images() {
            let pixels = decoded(&image);
            // The HIDE web's PNG are large, and the engine reads them itself: the hash is enough.
            let kept = !(image.starts_with("web/") && image.ends_with(".png"));
            if kept {
                fs::write(folder.join(pixels_file(&image)), png(&pixels)).unwrap();
            }
            images.insert(
                image.clone(),
                json!({
                    "width": pixels.size.width,
                    "height": pixels.size.height,
                    "sha256": sha256(&pixels.rgba),
                    "pixels": kept.then(|| pixels_file(&image)),
                }),
            );
        }
        let index = json!({ "macOS": macos_version(), "images": images });
        let text = serde_json::to_string_pretty(&index).unwrap() + "\n";
        fs::write(folder.join("index.json"), text).unwrap();
    }

    let index: Value =
        serde_json::from_slice(&fs::read(folder.join("index.json")).expect("the pixels are kept"))
            .unwrap();
    let kept = index["images"].as_object().unwrap();
    assert_eq!(
        kept.keys().cloned().collect::<Vec<_>>(),
        test_images(),
        "every test image has its pixels"
    );
    let mut wrong = Vec::new();
    for (image, expected) in kept {
        let pixels = decoded(image);
        let size = (
            expected["width"].as_u64().unwrap() as usize,
            expected["height"].as_u64().unwrap() as usize,
        );
        if (pixels.size.width, pixels.size.height) != size {
            wrong.push(format!("{image}: {:?}, kept {size:?}", pixels.size));
            continue;
        }
        if image.ends_with(".png") {
            if sha256(&pixels.rgba) != expected["sha256"] {
                wrong.push(format!("{image}: other pixels"));
            }
            continue;
        }
        let file = expected["pixels"].as_str().unwrap();
        let kept = read_png(&fs::read(folder.join(file)).unwrap());
        let most = pixels
            .rgba
            .iter()
            .zip(&kept)
            .map(|(a, b)| a.abs_diff(*b))
            .max()
            .unwrap();
        if most > JPEG_TOLERANCE {
            wrong.push(format!("{image}: a channel differs by {most}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

fn macos_version() -> String {
    let output = Command::new("sw_vers")
        .arg("-productVersion")
        .output()
        .unwrap();
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

// The pixels as a PNG, 8-bit RGBA with straight alpha, and read back, by the PNG specification.

fn png(image: &PixelImage) -> Vec<u8> {
    let samples: Vec<u16> = image.rgba.iter().map(|&v| u16::from(v)).collect();
    png_file(
        &Png::new(image.size.width, image.size.height, 8, 6),
        &samples,
    )
}

fn read_png(file: &[u8]) -> Vec<u8> {
    let mut at = 8;
    let mut compressed = Vec::new();
    let mut width = 0;
    while at < file.len() {
        let length = u32::from_be_bytes(file[at..at + 4].try_into().unwrap()) as usize;
        let body = &file[at + 8..at + 8 + length];
        match &file[at + 4..at + 8] {
            b"IHDR" => {
                width = u32::from_be_bytes(body[0..4].try_into().unwrap()) as usize;
                assert_eq!(&body[8..13], &[8, 6, 0, 0, 0]);
            }
            b"IDAT" => compressed.extend_from_slice(body),
            _ => {}
        }
        at += length + 12;
    }
    let rows = miniz_oxide::inflate::decompress_to_vec_zlib(&compressed).unwrap();
    // Written here with filter 0 on every row.
    rows.chunks(width * 4 + 1)
        .flat_map(|row| {
            assert_eq!(row[0], 0);
            row[1..].to_vec()
        })
        .collect()
}

/// The header of a PNG to write.
struct Png {
    width: usize,
    height: usize,
    depth: u8,
    colour: u8,
    interlaced: bool,
    /// Chunks before the image data, PLTE and tRNS among them.
    chunks: Vec<([u8; 4], Vec<u8>)>,
}

impl Png {
    fn new(width: usize, height: usize, depth: u8, colour: u8) -> Self {
        Png {
            width,
            height,
            depth,
            colour,
            interlaced: false,
            chunks: Vec::new(),
        }
    }

    fn channels(&self) -> usize {
        match self.colour {
            0 | 3 => 1,
            4 => 2,
            2 => 3,
            _ => 4,
        }
    }
}

/// A PNG of `samples` (`channels` per pixel, rows from the top), by the PNG specification: any
/// depth, any colour type, Adam7 when interlaced, and filter 0 on every row.
fn png_file(header: &Png, samples: &[u16]) -> Vec<u8> {
    let channels = header.channels();
    assert_eq!(samples.len(), header.width * header.height * channels);
    // The passes of Adam7: first column and row, and the steps between them.
    let passes: &[(usize, usize, usize, usize)] = if header.interlaced {
        &[
            (0, 0, 8, 8),
            (4, 0, 8, 8),
            (0, 4, 4, 8),
            (2, 0, 4, 4),
            (0, 2, 2, 4),
            (1, 0, 2, 2),
            (0, 1, 1, 2),
        ]
    } else {
        &[(0, 0, 1, 1)]
    };
    let mut rows = Vec::new();
    for &(x0, y0, dx, dy) in passes {
        if x0 >= header.width || y0 >= header.height {
            continue;
        }
        for y in (y0..header.height).step_by(dy) {
            rows.push(0);
            let mut bits = Vec::new();
            for x in (x0..header.width).step_by(dx) {
                for c in 0..channels {
                    bits.push(samples[(y * header.width + x) * channels + c]);
                }
            }
            rows.extend(packed(&bits, header.depth));
        }
    }
    let chunk = |kind: &[u8], body: &[u8]| {
        let mut out = (body.len() as u32).to_be_bytes().to_vec();
        out.extend_from_slice(kind);
        out.extend_from_slice(body);
        out.extend_from_slice(&crc32fast::hash(&out[4..]).to_be_bytes());
        out
    };
    let mut ihdr = (header.width as u32).to_be_bytes().to_vec();
    ihdr.extend_from_slice(&(header.height as u32).to_be_bytes());
    ihdr.extend_from_slice(&[
        header.depth,
        header.colour,
        0,
        0,
        u8::from(header.interlaced),
    ]);
    let mut file = vec![137, 80, 78, 71, 13, 10, 26, 10];
    file.extend(chunk(b"IHDR", &ihdr));
    for (kind, body) in &header.chunks {
        file.extend(chunk(kind, body));
    }
    file.extend(chunk(
        b"IDAT",
        &miniz_oxide::deflate::compress_to_vec_zlib(&rows, 6),
    ));
    file.extend(chunk(b"IEND", &[]));
    file
}

/// One row's samples as bytes: big-endian at 16 bits, packed from the high bit below 8.
fn packed(samples: &[u16], depth: u8) -> Vec<u8> {
    match depth {
        16 => samples.iter().flat_map(|s| s.to_be_bytes()).collect(),
        8 => samples.iter().map(|&s| s as u8).collect(),
        _ => {
            let per_byte = 8 / depth as usize;
            samples
                .chunks(per_byte)
                .map(|group| {
                    group.iter().enumerate().fold(0u8, |byte, (i, &s)| {
                        byte | ((s as u8) << (8 - depth as usize * (i + 1)))
                    })
                })
                .collect()
        }
    }
}

// The images only the decoder sees. Small, odd-sized and busy, so that every rounding shows.

const WIDTH: usize = 61;
const HEIGHT: usize = 47;

/// A sample at full scale `max`: values that land between the 8-bit steps.
fn busy(x: usize, y: usize, c: usize, max: u32) -> u16 {
    ((x * 1031 + y * 517 + c * 7919 + x * y * 13) as u32 % (max + 1)) as u16
}

/// An alpha that takes every value, 0 and 255 included.
fn alpha(x: usize, y: usize, max: u32) -> u16 {
    let step = ((x * 13 + y * 7) % 256) as u32;
    (step * max / 255) as u16
}

fn samples(channels: usize, max: u32, with_alpha: bool) -> Vec<u16> {
    let mut out = Vec::new();
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            for c in 0..channels {
                if with_alpha && c == channels - 1 {
                    out.push(alpha(x, y, max));
                } else {
                    out.push(busy(x, y, c, max));
                }
            }
        }
    }
    out
}

fn write(name: &str, file: &[u8]) {
    let folder = fixtures().join("descodificador");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join(name), file).unwrap();
}

/// Something like a photo, as 8-bit RGB: saturated colours that change smoothly, a soft disc,
/// and one saturated square with sharp edges, like a sign.
fn photo(width: usize, height: usize) -> Vec<u8> {
    let mut rgb = Vec::with_capacity(width * height * 3);
    let (cx, cy, radius) = (width as f64 * 0.7, height as f64 * 0.4, height as f64 * 0.3);
    for y in 0..height {
        for x in 0..width {
            let (u, v) = (x as f64 / width as f64, y as f64 / height as f64);
            let mut pixel = [
                255.0 * u,
                255.0 * (1.0 - u) * v + 30.0,
                255.0 * (1.0 - v) * (0.3 + 0.7 * u),
            ];
            // The disc fades out over a few pixels at its edge.
            let distance = ((x as f64 - cx).powi(2) + (y as f64 - cy).powi(2)).sqrt();
            let cover = ((radius - distance) / 3.0).clamp(0.0, 1.0);
            for (channel, disc) in pixel.iter_mut().zip([20.0, 220.0, 60.0]) {
                *channel = *channel * (1.0 - cover) + disc * cover;
            }
            if (width / 8..width / 3).contains(&x) && (height / 4..height * 3 / 4).contains(&y) {
                pixel = [235.0, 25.0, 20.0];
            }
            rgb.extend(pixel.map(|v| v.clamp(0.0, 255.0).round() as u8));
        }
    }
    rgb
}

/// RGB pixels in the colour space named `space` as a JPEG by ImageIO, with an EXIF orientation
/// and progressive when asked. ImageIO embeds the profile of any space but sRGB's.
fn jpeg(
    rgb: &[u8],
    width: usize,
    height: usize,
    space: &CFString,
    orientation: Option<i32>,
    progressive: bool,
) -> Vec<u8> {
    let mut rgba: Vec<u8> = rgb
        .chunks(3)
        .flat_map(|p| [p[0], p[1], p[2], 255])
        .collect();
    let space = CGColorSpace::with_name(Some(space)).unwrap();
    let info = CGImageAlphaInfo::NoneSkipLast.0 | CGImageByteOrderInfo::Order32Big.0;
    // SAFETY: `rgba` holds `height` rows of `width * 4` bytes and outlives the context.
    let context = unsafe {
        CGBitmapContextCreate(
            rgba.as_mut_ptr().cast(),
            width,
            height,
            8,
            width * 4,
            Some(&space),
            info,
        )
    }
    .unwrap();
    let image = CGBitmapContextCreateImage(Some(&context)).unwrap();
    encoded_jpeg(&image, orientation, progressive)
}

fn grey_jpeg(width: usize, height: usize) -> Vec<u8> {
    let mut grey: Vec<u8> = (0..width * height)
        .map(|i| (busy(i % width, i / width, 0, 127) as usize + i % width) as u8)
        .collect();
    // SAFETY: a constant name of a colour space.
    let space = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceGenericGrayGamma2_2 })).unwrap();
    // SAFETY: `grey` holds `height` rows of `width` bytes and outlives the context.
    let context = unsafe {
        CGBitmapContextCreate(
            grey.as_mut_ptr().cast(),
            width,
            height,
            8,
            width,
            Some(&space),
            CGImageAlphaInfo::None.0,
        )
    }
    .unwrap();
    let image = CGBitmapContextCreateImage(Some(&context)).unwrap();
    encoded_jpeg(&image, None, false)
}

fn encoded_jpeg(image: &CGImage, orientation: Option<i32>, progressive: bool) -> Vec<u8> {
    let data = CFMutableData::new(None, 0).unwrap();
    let kind = CFString::from_str("public.jpeg");
    // SAFETY: no options dictionary.
    let destination = unsafe { CGImageDestination::with_data(&data, &kind, 1, None) }.unwrap();
    let quality = CFNumber::new_f64(0.85);
    // SAFETY: ImageIO's constant keys.
    let (quality_key, orientation_key, jfif_key, progressive_key) = unsafe {
        (
            kCGImageDestinationLossyCompressionQuality,
            kCGImagePropertyOrientation,
            kCGImagePropertyJFIFDictionary,
            kCGImagePropertyJFIFIsProgressive,
        )
    };
    let jfif: CFRetained<CFDictionary<CFString, CFType>> =
        CFDictionary::from_slices(&[progressive_key], &[CFBoolean::new(true).as_ref()]);
    let orientation = orientation.map(CFNumber::new_i32);
    let mut keys: Vec<&CFString> = vec![quality_key];
    let mut values: Vec<&CFType> = vec![quality.as_ref()];
    if let Some(orientation) = &orientation {
        keys.push(orientation_key);
        values.push(orientation.as_ref());
    }
    if progressive {
        keys.push(jfif_key);
        values.push(jfif.as_ref());
    }
    let options = CFDictionary::from_slices(&keys, &values);
    // SAFETY: the options are the CFString keys and the values ImageIO documents for them.
    unsafe {
        destination.add_image(image, Some(options.as_opaque()));
        assert!(destination.finalize());
    }
    data.to_vec()
}

fn cwebp(png: &[u8], arguments: &[&str], name: &str) {
    let folder = std::env::temp_dir().join(format!("hide-cwebp-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let (input, output) = (folder.join("in.png"), folder.join("out.webp"));
    fs::write(&input, png).unwrap();
    let status = Command::new("cwebp")
        .args(arguments)
        .arg(&input)
        .arg("-o")
        .arg(&output)
        .arg("-quiet")
        .status()
        .expect("cwebp runs");
    assert!(status.success());
    write(name, &fs::read(&output).unwrap());
    fs::remove_dir_all(&folder).unwrap();
}

fn rgb_png(rgb: &[u8], width: usize, height: usize) -> Vec<u8> {
    let samples: Vec<u16> = rgb.iter().map(|&v| u16::from(v)).collect();
    png_file(&Png::new(width, height, 8, 2), &samples)
}

#[test]
#[ignore = "makes the decoder's test images, once"]
fn write_the_decoder_images() {
    // PNG the engine's own reader leaves to the decoder: 16 bits, a palette, low depths, Adam7.
    write(
        "rgb-16-bits.png",
        &png_file(&Png::new(WIDTH, HEIGHT, 16, 2), &samples(3, 65535, false)),
    );
    write(
        "rgba-16-bits.png",
        &png_file(&Png::new(WIDTH, HEIGHT, 16, 6), &samples(4, 65535, true)),
    );
    write(
        "cinzento-16-bits.png",
        &png_file(&Png::new(WIDTH, HEIGHT, 16, 0), &samples(1, 65535, false)),
    );
    write(
        "cinzento-alfa-16-bits.png",
        &png_file(&Png::new(WIDTH, HEIGHT, 16, 4), &samples(2, 65535, true)),
    );
    write(
        "cinzento-4-bits.png",
        &png_file(&Png::new(WIDTH, HEIGHT, 4, 0), &samples(1, 15, false)),
    );
    write(
        "cinzento-1-bit.png",
        &png_file(&Png::new(WIDTH, HEIGHT, 1, 0), &samples(1, 1, false)),
    );
    write(
        "rgba-transparente.png",
        &png_file(&Png::new(WIDTH, HEIGHT, 8, 6), &samples(4, 255, true)),
    );

    let mut palette = Png::new(WIDTH, HEIGHT, 8, 3);
    let colours: Vec<u8> = (0..200u32)
        .flat_map(|i| {
            [
                (i * 37 % 256) as u8,
                (i * 91 % 256) as u8,
                (i * 53 % 256) as u8,
            ]
        })
        .collect();
    let opacity: Vec<u8> = (0..150u32).map(|i| (i * 255 / 149) as u8).collect();
    palette.chunks = vec![(*b"PLTE", colours.clone()), (*b"tRNS", opacity)];
    let indices: Vec<u16> = (0..WIDTH * HEIGHT)
        .map(|i| busy(i % WIDTH, i / WIDTH, 0, 199))
        .collect();
    write("paleta-transparente.png", &png_file(&palette, &indices));

    let mut small_palette = Png::new(WIDTH, HEIGHT, 2, 3);
    small_palette.chunks = vec![(*b"PLTE", colours[..12].to_vec())];
    write(
        "paleta-2-bits.png",
        &png_file(&small_palette, &samples(1, 3, false)),
    );

    let mut key = Png::new(WIDTH, HEIGHT, 8, 2);
    // The colour of the first pixel is transparent.
    let rgb = samples(3, 255, false);
    key.chunks = vec![(
        *b"tRNS",
        rgb[..3].iter().flat_map(|&v| v.to_be_bytes()).collect(),
    )];
    write("rgb-cor-transparente.png", &png_file(&key, &rgb));

    let mut interlaced = Png::new(WIDTH, HEIGHT, 8, 2);
    interlaced.interlaced = true;
    write(
        "entrelacada-rgb.png",
        &png_file(&interlaced, &samples(3, 255, false)),
    );
    let mut interlaced = Png::new(WIDTH, HEIGHT, 8, 6);
    interlaced.interlaced = true;
    write(
        "entrelacada-rgba.png",
        &png_file(&interlaced, &samples(4, 255, true)),
    );
    let mut interlaced = Png::new(WIDTH, HEIGHT, 16, 6);
    interlaced.interlaced = true;
    write(
        "entrelacada-rgba-16-bits.png",
        &png_file(&interlaced, &samples(4, 65535, true)),
    );

    // JPEG as cameras and phones write them: a Display P3 or Adobe RGB profile, grey, progressive,
    // and turned by each EXIF orientation.
    let (width, height) = (120, 80);
    let rgb = photo(width, height);
    // SAFETY: constant names of colour spaces.
    let (srgb, p3, adobe) = unsafe {
        (
            kCGColorSpaceSRGB,
            kCGColorSpaceDisplayP3,
            kCGColorSpaceAdobeRGB1998,
        )
    };
    write("foto.jpg", &jpeg(&rgb, width, height, srgb, None, false));
    write(
        "perfil-display-p3.jpg",
        &jpeg(&rgb, width, height, p3, None, false),
    );
    write(
        "perfil-adobe-rgb.jpg",
        &jpeg(&rgb, width, height, adobe, None, false),
    );
    write(
        "perfil-display-p3-orientacao-6.jpg",
        &jpeg(&rgb, width, height, p3, Some(6), false),
    );
    write(
        "progressiva.jpg",
        &jpeg(&rgb, width, height, srgb, None, true),
    );
    write("cinzento.jpg", &grey_jpeg(width, height));
    let (width, height) = (48, 32);
    let small = photo(width, height);
    for orientation in 2..=8 {
        write(
            &format!("orientacao-{orientation}.jpg"),
            &jpeg(&small, width, height, srgb, Some(orientation), false),
        );
    }

    // WebP, lossy and lossless with alpha: only covers, never compared with the Mac.
    let (width, height) = (120, 80);
    cwebp(
        &rgb_png(&photo(width, height), width, height),
        &["-q", "80"],
        "foto.webp",
    );
    cwebp(
        &png_file(&Png::new(WIDTH, HEIGHT, 8, 6), &samples(4, 255, true)),
        &["-lossless", "-exact"],
        "transparente.webp",
    );

    // A photo as an iPhone keeps it, which HIDE para Windows and HIDE para Linux refuse.
    let heic = Path::new("/usr/bin/sips");
    assert!(heic.exists(), "sips makes the HEIC");
    let folder = std::env::temp_dir().join(format!("hide-heic-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("in.png"), rgb_png(&rgb, width, height)).unwrap();
    let status = Command::new(heic)
        .args(["-s", "format", "heic"])
        .arg(folder.join("in.png"))
        .arg("--out")
        .arg(folder.join("foto.heic"))
        .output()
        .unwrap()
        .status;
    assert!(status.success());
    write("foto.heic", &fs::read(folder.join("foto.heic")).unwrap());
    fs::remove_dir_all(&folder).unwrap();
}
