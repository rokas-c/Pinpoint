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

pub fn backdrop(w: u32, h: u32) -> Pixmap {
    let mut p = Pixmap::new(w, h).unwrap();
    for (i, pixel) in p.data_mut().as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let x = (i as u32 % w) as f32 / w as f32;
        let y = (i as u32 / w) as f32 / h as f32;
        let left = 1. / (1. + ((x - 0.18) * 3.9).powi(2) + ((y - 0.28) * 3.).powi(2));
        let right = 1. / (1. + ((x - 0.93) * 3.1).powi(2) + ((y - 0.42) * 3.4).powi(2));
        let blue = 1. / (1. + ((x - 0.31) * 5.5).powi(2) + ((y - 0.46) * 6.5).powi(2));
        let violet = 1. / (1. + ((x - 0.84) * 5.5).powi(2) + ((y - 0.52) * 6.5).powi(2));
        let n = grain(i) * 2.;
        pixel.copy_from_slice(&[
            (7. + 5. * left + 16. * right + 55. * violet + 6. * blue + n) as u8,
            (8. + 17. * left + 6. * right + 55. * blue + 8. * violet + n) as u8,
            (13. + 39. * left + 23. * right + 92. * blue + 76. * violet + n) as u8,
            255,
        ]);
    }
    p
}

// Shape the outer lens and premultiply the entire editor, including the
// sidebar and headers. Text is composited over this layer independently.
pub fn window_surface(p: &mut Pixmap, s: f32, tint: i32) {
    let (w, h) = (p.width() as usize, p.height() as usize);
    let r = 22. * s;
    for (i, c) in p.data_mut().as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let x = (i % w) as f32 + 0.5;
        let y = (i / w) as f32 + 0.5;
        let a = x - x.clamp(r, w as f32 - r);
        let b = y - y.clamp(r, h as f32 - r);
        let d = r - (a * a + b * b).sqrt();
        let coverage = (d + 0.5).clamp(0., 1.);
        let rim = (1.35 - d / s).clamp(0., 1.);
        let reflection = (1. - x / w as f32 - y / h as f32).abs();
        let edge = (1. - d / (6. * s)).clamp(0., 1.).powi(3);
        let highlight = rim * (33. + 101. * reflection) + edge * 14.;
        let panel_x = if x < 652. * s { 450. } else { 854. };
        let panel = inside_distance(
            ((x / s - panel_x).abs() - 164.).max(0.),
            ((y / s - 567.).abs() - 105.).max(0.),
            30.,
            false,
        )
        .clamp(0., 1.);
        let a = ((tint as f32 / 100. + (panel * 0.09) + 0.25 * rim).min(1.) * coverage * 255.)
            .round() as u8;
        for v in &mut c[..3] {
            *v = (((*v as f32 + highlight).min(255.) * a as f32 / 255.).round()) as u8
        }
        c[3] = a
    }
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
                let shine = (1. - fy).powi(4) * 12.
                    + fy.powi(6) * 4.
                    + edge * 12.
                    + rim * (23. + 70. * (fx + fy - 1.).abs() + 95. * proximity)
                    + proximity * 17.
                    + directional * 82.
                    + grain(i + j * w) * 1.6;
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
                    let light =
                        (blurred * (1. - opacity) + col[c] * opacity) * (1. + directional) + shine;
                    let base = pixels[idx + c] as f32;
                    pixels[idx + c] = ((base + (light - base) * mask) as u8).min(pixels[idx + 3]);
                }
            }
        }
    }
}
