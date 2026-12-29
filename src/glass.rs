//! CPU material for the editor. No timers, GPU context or desktop capture.
//! CPU adaptation of OverShifted/LiquidGlass, commit 3797fa541c1f026c521a75885ee271f03bdf9f0f.
//! BatchRenderer2D.glsl: sdSuperellipse, f, Glow, and LiquidGlass.
//! Copyright (c) 2026 Sepehr Kalanaki, MIT. See licenses/LiquidGlass-MIT.txt.
use crate::draw::Canvas;

// The shader normalizes the implicit superellipse by its gradient. Use the
// n=4 specialization in the corner quadrants, with straight spans between.
// Use n=2 for circular knobs and pills to match their rounded tracks.
fn inside_distance(a: f32, b: f32, r: f32, pill: bool) -> f32 {
    let (a2, b2) = (a * a, b * b);
    if pill {
        return r - (a2 + b2).sqrt();
    }
    let (a4, b4) = (a2 * a2, b2 * b2);
    (r.powi(4) - a4 - b4) / (4. * (a4 * a2 + b4 * b2).sqrt() + 0.00001)
}
fn lens(distance: f32) -> f32 {
    if distance > 0.65 {
        return 1.;
    }
    let f = 1. - 2.3 * (5.2 * std::f32::consts::E).powf(-6.9 * distance - 0.7);
    f.powi(3)
}
fn glow(x: f32, y: f32, d: f32) -> f32 {
    // sin(atan2(y,x)-0.5), evaluated using the normalized direction.
    let t = (1. - d / 0.06).clamp(0., 1.);
    let wave = (0.87758255 * y - 0.47942555 * x) / (x * x + y * y + 0.00001).sqrt();
    wave * 0.3 * t * t * (3. - 2. * t)
}
use tiny_skia::Pixmap;

fn grain(i: usize) -> f32 {
    let n = (i as u32).wrapping_mul(0x9e3779b9);
    ((n ^ (n >> 15)).wrapping_mul(0x85ebca6b) >> 24) as f32 / 255. - 0.5
}

// Parametric bands of colored light with a bright grazing edge and a soft falloff.
pub fn prism(w: u32, h: u32) -> Pixmap {
    let mut img = Pixmap::new(w, h).unwrap();
    let data = img.data_mut();
    for i in 0..w {
        let x = i as f32 / w as f32;
        let f = (x - 0.5) * 2.;
        let t = 0.5 + 0.5 * (f * 2.7).sin();
        let folds = [
            (0.27 + 0.47 * (x * 4.6 - 0.62).sin(), 0.20, [28., 57., 153.]),
            (
                0.44 + 0.31 * (x * 6.2 - 0.65).sin() - 0.35 * f * f,
                0.115,
                [25., 76., 156.],
            ),
            (
                0.58 + 0.29 * (x * 6.2 - 0.76).sin() - 0.39 * f * f,
                0.19,
                [27. + 74. * t, 125. - 55. * t, 205.],
            ),
            (
                0.80 + 0.30 * (x * 5.2 - 0.70).sin() - 0.47 * f * f,
                0.11,
                [8. + 130. * t, 96. - 26. * t, 196.],
            ),
            (1.25 - 1.6 * (x - 0.25).powi(2), 0.17, [133., 65., 199.]),
        ];
        for j in 0..h {
            let y = j as f32 / h as f32;
            let index = (j * w + i) as usize;
            let value = 0.3 + 0.72 * f.abs();
            let mut c = [8. + 24. * t, 12. + 12. * (1. - t), 35. + 30. * t];
            for (k, (y0, b, col)) in folds.iter().enumerate() {
                let d = y - y0;
                let haze = 1. / (1. + (d / (b * 1.1)).powi(2));
                let rim = 1. / (1. + (d / 0.0045).powi(2));
                let l = if d > 0. {
                    0.86 / (1. + (d / b).powi(2))
                } else {
                    0.12 * haze
                };
                let light = (l + 0.21 * haze) * value;
                let shine = rim * value * (if k == 2 { 95. } else { 48. });
                for chan in 0..3 {
                    c[chan] = c[chan] * if d > 0. { 0.46 } else { 1. } + col[chan] * light + shine;
                }
            }
            let n = grain(index) * 3.;
            data[index * 4..index * 4 + 4].copy_from_slice(&[
                (c[0] + n) as u8,
                (c[1] + n) as u8,
                (c[2] + n) as u8,
                255,
            ]);
        }
    }
    img
}

impl Canvas {
    // Refract the pixels already painted behind a control. Read from a separate
    // patch so that the sampling order cannot smear the edge.
    #[cfg(windows)]
    pub fn highlight(&mut self, x: i32, y: i32, w: i32) {
        let (mx, my) = self.pointer;
        let proximity = 1. - ((my - y).abs() as f32 / 72.).min(1.);
        if proximity <= 0. {
            return;
        }
        let mut start = (mx - 92).max(x + 16);
        let end = (mx + 92).min(x + w - 16);
        while start < end {
            let intensity = (1. - ((start + 2 - mx) as f32 / 94.).powi(2)).max(0.);
            self.translucent(
                start,
                y,
                4,
                1,
                0,
                crate::draw::WHITE,
                (72. * intensity * intensity * proximity) as u8,
            );
            start += 4;
        }
    }
    pub fn glass(&mut self, rect: [i32; 4], radius: i32, tint: u32, opacity: f32) {
        let s = self.s;
        let [x, y, w, h] = rect.map(|a| (a as f32 * s).round() as usize);
        let stride = self.pix.width() as usize;
        let pixels = self.pix.data_mut();
        let mut src = Vec::with_capacity(w * h * 4);
        for j in y..y + h {
            let idx = (j * stride + x) * 4;
            src.extend_from_slice(&pixels[idx..idx + w * 4]);
        }
        let col = [tint >> 16, (tint >> 8) & 255, tint & 255].map(|v| v as f32);
        let r = (radius as f32 * s).min(h as f32 / 2.);
        let (mx, my) = self.pointer;
        for j in 0..h {
            let dy = j as f32 + 0.5;
            let fy = dy / h as f32;
            for i in 0..w {
                let dx = i as f32 + 0.5;
                let fx = dx / w as f32;
                let a = dx - dx.clamp(r, w as f32 - r);
                let b = dy - dy.clamp(r, h as f32 - r);
                let d = inside_distance(a, b, r, 2. * r >= h as f32 - 2.);
                if d <= -0.5 {
                    continue;
                }
                let edge = (1. - d / (s * 6.)).clamp(0., 1.).powi(2);
                let rim = (1.35 - d / s).clamp(0., 1.);
                let unit = d.max(0.) / r;
                let bend = 1. - lens(unit);
                let sx = (dx - a * bend).clamp(0., w as f32 - 1.) as usize;
                let sy = (dy - b * bend).clamp(0., h as f32 - 1.) as usize;
                let directional = glow(fx * 2. - 1., 1. - fy * 2., unit);
                let proximity = 1.
                    / (1.
                        + ((x as f32 + dx - mx as f32 * s) / (85. * s)).powi(2)
                        + ((y as f32 + dy - my as f32 * s) / (65. * s)).powi(2));
                let shine = edge * 2. + rim * (10. + 10. * proximity) + proximity * 3.;
                let idx = ((j + y) * stride + i + x) * 4;
                let radius = (s * 3.) as usize;
                let samples = [
                    (sx, sy),
                    (sx.saturating_sub(radius), sy),
                    ((sx + radius).min(w - 1), sy),
                    (sx, sy.saturating_sub(radius)),
                    (sx, (sy + radius).min(h - 1)),
                ];
                let mask = (d + 0.5).clamp(0., 1.);
                let alpha = pixels[idx + 3] as f32;
                pixels[idx + 3] = (alpha + (255. - alpha) * opacity * mask).round() as u8;
                for c in 0..3 {
                    let blurred = samples
                        .iter()
                        .map(|(xx, yy)| src[(yy * w + xx) * 4 + c] as f32)
                        .sum::<f32>()
                        * 0.2;
                    let light = (blurred * (1. - opacity) + col[c] * opacity)
                        * (1. + directional * 0.16)
                        + shine;
                    let base = pixels[idx + c] as f32;
                    pixels[idx + c] = ((base + (light - base) * mask) as u8).min(pixels[idx + 3]);
                }
            }
        }
    }
}
