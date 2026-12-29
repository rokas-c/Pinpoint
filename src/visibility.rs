use std::path::Path;
use std::sync::LazyLock;
use tiny_skia::{Pixmap, PremultipliedColorU8};

// Bound both compressed input and decoded size before allocating pixel buffers.
pub fn local_image(path: &Path) -> Option<Pixmap> {
    use std::io::Read;
    let file = std::fs::File::open(path).ok()?;
    const MAX: u64 = 24 * 1024 * 1024;
    if !file.metadata().ok()?.is_file() || file.metadata().ok()?.len() > MAX {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(MAX + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() > MAX as usize {
        return None;
    }
    decode(&bytes)
}
fn decode(bytes: &[u8]) -> Option<Pixmap> {
    let valid = |w: u32, h: u32| w > 0 && h > 0 && w <= 8192 && h <= 8192 && w * h <= 16_777_216;
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        let w = u32::from_be_bytes(bytes.get(16..20)?.try_into().ok()?);
        let h = u32::from_be_bytes(bytes.get(20..24)?.try_into().ok()?);
        if !valid(w, h) {
            return None;
        }
        return Pixmap::decode_png(bytes).ok();
    }
    let mut jpeg = jpeg_decoder::Decoder::new(bytes);
    jpeg.read_info().ok()?;
    let size = jpeg.info()?;
    if !valid(size.width.into(), size.height.into()) {
        return None;
    }
    jpeg.set_max_decoding_buffer_size(64 * 1024 * 1024);
    let channels = match size.pixel_format {
        jpeg_decoder::PixelFormat::RGB24 => 3,
        jpeg_decoder::PixelFormat::L8 => 1,
        _ => return None,
    };
    let data = jpeg.decode().ok()?;
    let mut pix = Pixmap::new(size.width.into(), size.height.into())?;
    for (dst, src) in pix
        .data_mut()
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(data.chunks_exact(channels))
    {
        dst.copy_from_slice(&[src[0], src[channels / 2], src[channels - 1], 255]);
    }
    Some(pix)
}

// Machado, Oliveira & Fernandes (2009), severity 1, applied in linear sRGB.
// These are approximations for comparing designs, not diagnostic tests.
const FILTERS: [[[f32; 3]; 3]; 3] = [
    [
        [0.152286, 1.052583, -0.204868],
        [0.114503, 0.786281, 0.099216],
        [-0.003882, -0.048116, 1.051998],
    ],
    [
        [0.367322, 0.860646, -0.227968],
        [0.280085, 0.672501, 0.047413],
        [-0.01182, 0.04294, 0.968881],
    ],
    [
        [1.255528, -0.076749, -0.178779],
        [-0.078411, 0.930809, 0.147602],
        [0.004733, 0.691367, 0.3039],
    ],
];
static LINEAR: LazyLock<[f32; 256]> = LazyLock::new(|| {
    std::array::from_fn(|i| {
        let s = i as f32 / 255.;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    })
});
static SRGB: LazyLock<[u8; 4097]> = LazyLock::new(|| {
    std::array::from_fn(|i| {
        let l = i as f32 / 4096.;
        let s = if l <= 0.0031308 {
            12.92 * l
        } else {
            1.055 * l.powf(1. / 2.4) - 0.055
        };
        (s * 255.).round() as u8
    })
});
pub fn simulate(image: &mut Pixmap, filter: usize) {
    let Some(matrix) = filter.checked_sub(1).and_then(|i| FILTERS.get(i)) else {
        return;
    };
    let linear = &*LINEAR;
    let srgb = &*SRGB;
    for p in image.data_mut().as_chunks_mut::<4>().0 {
        if p[3] == 0 || (p[0] == p[1] && p[1] == p[2]) {
            continue;
        }
        let a = p[3] as f32 / 255.;
        let [r, g, b] =
            [p[0], p[1], p[2]].map(|v| linear[(v as f32 / a).round().min(255.) as usize]);
        for (c, [x, y, z]) in matrix.iter().enumerate() {
            let l = (x * r + y * g + z * b).clamp(0., 1.);
            p[c] = (srgb[(l * 4096.).round() as usize] as f32 * a).round() as u8;
        }
    }
}

fn luma(rgb: [u8; 3]) -> f32 {
    let [r, g, b] = rgb.map(|v| LINEAR[v as usize]);
    0.2126 * r + 0.7152 * g + 0.0722 * b
}
// Score the visible design at native size, weighting edge coverage. A 7:1
// luminance contrast ratio is the ceiling of this in-app comparison scale.
pub fn score(sight: &Pixmap, background: impl Fn(i32, i32) -> [u8; 3]) -> u32 {
    let mut weight = 0.;
    let mut sum = 0.;
    let w = sight.width() as i32;
    for (i, p) in sight.pixels().iter().enumerate() {
        if p.alpha() == 0 {
            continue;
        }
        let bg = background(
            i as i32 % w - w / 2,
            i as i32 / w - sight.height() as i32 / 2,
        );
        let color = [p.red(), p.green(), p.blue()];
        let a = p.alpha() as f32 / 255.;
        let visible =
            std::array::from_fn(|i| (color[i] as f32 + (1. - a) * bg[i] as f32).round() as u8);
        let (u, v) = (luma(visible), luma(bg));
        let ratio = (u.max(v) + 0.05) / (u.min(v) + 0.05);
        sum += a * ((ratio - 1.) / 6.).min(1.);
        weight += a;
    }
    if weight == 0. {
        0
    } else {
        (sum * 100. / weight).round() as u32
    }
}
pub fn rgb(p: PremultipliedColorU8) -> [u8; 3] {
    [p.red(), p.green(), p.blue()]
}
#[test]
fn contrast_and_filter_are_alpha_aware() {
    let mut image = Pixmap::new(1, 1).unwrap();
    assert_eq!(score(&image, |_, _| [0; 3]), 0);
    image.data_mut().copy_from_slice(&[255; 4]);
    assert_eq!(score(&image, |_, _| [0; 3]), 100);
    assert_eq!(score(&image, |_, _| [255; 3]), 0);
    image.data_mut().copy_from_slice(&[64; 4]);
    assert!(score(&image, |_, _| [0; 3]) < 30);
    for mode in 1..4 {
        image.data_mut().copy_from_slice(&[110, 0, 0, 110]);
        simulate(&mut image, mode);
        let expected = [[47, 41, 0, 110], [70, 62, 0, 110], [110, 0, 6, 110]];
        assert_eq!(image.data(), &expected[mode - 1]);
        assert!(image.data().iter().all(|v| *v <= 110));
    }
}
#[test]
fn image_limits_and_png_roundtrip() {
    let mut data = Pixmap::new(12, 9).unwrap().encode_png().unwrap();
    assert_eq!(decode(&data).unwrap().height(), 9);
    data[16..20].copy_from_slice(&9000u32.to_be_bytes());
    assert!(decode(&data).is_none());
    assert!(decode(b"not an image").is_none());
}
