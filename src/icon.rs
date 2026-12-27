//! Draw the same sight at native resolution for Explorer, the tray and the Dock.
use tiny_skia::Pixmap;

fn icon(size: u32, inset: f32) -> Pixmap {
    let mut image = Pixmap::new(size, size).unwrap();
    let scale = size as f32 * (0.5 - inset);
    // Keep the gaps open at tray sizes. Supersample the edges rather than
    // shrinking a large raster, which tends to erase the center dot.
    let small = size <= 24;
    let samples = if size < 128 { 8 } else { 3 };
    for (i, pixel) in image
        .data_mut()
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .enumerate()
    {
        let mut sum = [0u32; 4];
        for sy in 0..samples {
            for sx in 0..samples {
                let coord = |p: u32, j: u32| {
                    (p as f32 + (j as f32 + 0.5) / samples as f32 - size as f32 / 2.) / scale
                };
                let x = coord(i as u32 % size, sx);
                let y = coord(i as u32 / size, sy);
                let corner = (x.abs() - 0.52).max(0.).powi(2) + (y.abs() - 0.52).max(0.).powi(2);
                if corner > 0.48 * 0.48 {
                    continue;
                }
                let radius = (x * x + y * y).sqrt();
                let a = x.abs().max(y.abs());
                let b = x.abs().min(y.abs());
                let edge = 1. - a.max(0.52 + corner.sqrt());
                let arc = (radius - 0.545).abs() < if small { 0.09 } else { 0.073 }
                    && b > if small { 0.142 } else { 0.16 };
                let tick = (a - a.clamp(0.37, 0.758)).hypot(b) < if small { 0.074 } else { 0.061 };
                let dot = radius < if small { 0.147 } else { 0.123 };
                let color = if tick || dot {
                    [63, 243, 232]
                } else if arc {
                    [246, 249, 252]
                } else {
                    let light = (1. - y) * 7. + (1. - edge / 0.04).max(0.) * 39.;
                    let v = 13 + light as u32;
                    [v, v + 4, v + 9]
                };
                for k in 0..3 {
                    sum[k] += color[k];
                }
                sum[3] += 255;
            }
        }
        let count = samples * samples;
        pixel.copy_from_slice(&sum.map(|n| ((n + count / 2) / count) as u8));
    }
    image
}
#[test]
#[ignore = "Regenerate checked-in Windows and macOS icons"]
fn export_icon() {
    icon(1024, 0.0918).save_png("assets/icon.png").unwrap();
    let sizes = [16u32, 20, 24, 32, 40, 48, 64, 96, 128, 256];
    let mut directory = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut data = Vec::new();
    for size in sizes {
        let png = icon(size, 0.).encode_png().unwrap();
        directory.extend([size as u8, size as u8, 0, 0, 1, 0, 32, 0]);
        directory.extend((png.len() as u32).to_le_bytes());
        directory.extend(((6 + 16 * sizes.len() + data.len()) as u32).to_le_bytes());
        data.extend(png);
    }
    directory.extend(data);
    std::fs::write("assets/pinpoint.ico", directory).unwrap();
}
