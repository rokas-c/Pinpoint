use fontdue::{Font, Metrics};
use std::collections::HashMap;
use std::f32::consts::TAU;
use tiny_skia::*;

pub const BLUE: u32 = 0x51aaff;
pub const INK: u32 = 0xf5f6fb;
pub const MUTED: u32 = 0xb6bac9;
pub const WHITE: u32 = 0xffffff;
pub const EDGE: u32 = 0x3c404b;
pub const W: i32 = 1080;
pub const H: i32 = 732;
pub const SCENES: [&str; 4] = ["Grid", "Prism", "Graphite", "Snow"];

pub fn color(c: u32) -> Color {
    Color::from_rgba8((c >> 16) as u8, (c >> 8) as u8, c as u8, 255)
}
pub fn hsv(h: f32, s: f32, v: f32) -> u32 {
    let f = |k: f32| {
        let p = (k + h * 6.) % 6.;
        (v * (1. - s * p.min(4. - p).clamp(0., 1.)) * 255.).round() as u32
    };
    (f(5.) << 16) | (f(3.) << 8) | f(1.)
}
pub fn rgb(c: u32) -> [f32; 3] {
    let [r, g, b] = [c >> 16, (c >> 8) & 255, c & 255].map(|a| a as f32 / 255.);
    let v = r.max(g).max(b);
    let delta = v - r.min(g).min(b);
    if delta == 0. {
        return [0., 0., v];
    }
    let h = if v == r {
        (g - b) / delta
    } else if v == g {
        2. + (b - r) / delta
    } else {
        4. + (r - g) / delta
    };
    [h.rem_euclid(6.) / 6., delta / v, v]
}
fn rounded(x: f32, y: f32, w: f32, h: f32, r: f32) -> Path {
    let r = r.min(w / 2.).min(h / 2.);
    let k = r * 0.552285;
    let (a, b) = (x + w, y + h);
    let mut p = PathBuilder::new();
    p.move_to(x + r, y);
    p.line_to(a - r, y);
    p.cubic_to(a - r + k, y, a, y + r - k, a, y + r);
    p.line_to(a, b - r);
    p.cubic_to(a, b - r + k, a - r + k, b, a - r, b);
    p.line_to(x + r, b);
    p.cubic_to(x + r - k, b, x, b - r + k, x, b - r);
    p.line_to(x, y + r);
    p.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    p.close();
    p.finish().unwrap()
}
fn paint(c: u32) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(color(c));
    p
}
pub struct Canvas {
    pub pix: Pixmap,
    pub pointer: (i32, i32),
    base: Pixmap,
    tint: i32,
    pub s: f32,
    fonts: Vec<Font>,
    glyphs: HashMap<(usize, u32, char), (Metrics, Vec<u8>)>,
    scene: Option<(usize, Pixmap)>,
}
impl Canvas {
    pub fn new(s: f32) -> Self {
        #[cfg(windows)]
        let fonts = ["segoeui.ttf", "seguisb.ttf", "segoeuib.ttf"]
            .iter()
            .map(|name| {
                let path = std::path::PathBuf::from(std::env::var_os("WINDIR").unwrap())
                    .join("Fonts")
                    .join(name);
                Font::from_bytes(
                    std::fs::read(path).unwrap(),
                    fontdue::FontSettings::default(),
                )
                .unwrap()
            })
            .collect();
        #[cfg(target_os = "macos")]
        let fonts = ["Arial.ttf", "Arial Bold.ttf", "Arial Bold.ttf"]
            .map(|name| {
                let path = std::path::Path::new("/System/Library/Fonts/Supplemental").join(name);
                [
                    path,
                    "/System/Library/Fonts/Helvetica.ttc".into(),
                    "/System/Library/Fonts/SFNS.ttf".into(),
                ]
                .iter()
                .find_map(|p| {
                    Font::from_bytes(std::fs::read(p).ok()?, fontdue::FontSettings::default()).ok()
                })
                .expect("A system TrueType font is required")
            })
            .into_iter()
            .collect();
        let mut canvas = Self {
            pix: Pixmap::new((W as f32 * s).round() as u32, (H as f32 * s).round() as u32).unwrap(),
            s,
            fonts,
            glyphs: HashMap::new(),
            scene: None,
            tint: 0,
            base: crate::glass::backdrop(
                (W as f32 * s).round() as u32,
                (H as f32 * s).round() as u32,
            ),
            pointer: (-500, -500),
        };
        canvas.set_tint(56);
        canvas
    }
    pub fn set_tint(&mut self, percent: i32) {
        if self.tint == percent {
            return;
        }
        if self.tint != 0 {
            self.base = crate::glass::backdrop(self.pix.width(), self.pix.height())
        }
        self.tint = percent;
        self.clear();
        // Bake refraction once per tint / DPI change. Desktop content itself
        // is composited by the OS through this premultiplied surface.
        for x in [256, 660] {
            self.glass([x, 432, 388, 270], 30, 0x262730, 0.59)
        }
        crate::glass::window_surface(&mut self.pix, self.s, percent);
        std::mem::swap(&mut self.base, &mut self.pix);
    }
    pub fn round_window(&mut self) {
        let w = self.pix.width() as usize;
        let h = self.pix.height() as usize;
        let r = 22. * self.s;
        let data = self.pix.data_mut();
        for j in 0..r.ceil() as usize {
            for i in 0..r.ceil() as usize {
                let d = ((r - i as f32 - 0.5).powi(2) + (r - j as f32 - 0.5).powi(2)).sqrt();
                if d <= r - 0.5 {
                    continue;
                }
                let mask = (r + 0.5 - d).clamp(0., 1.);
                for (x, y) in [
                    (i, j),
                    (w - 1 - i, j),
                    (i, h - 1 - j),
                    (w - 1 - i, h - 1 - j),
                ] {
                    let n = (x + y * w) * 4;
                    for v in &mut data[n..n + 4] {
                        *v = (*v as f32 * mask).round() as u8
                    }
                }
            }
        }
    }
    pub fn clear(&mut self) {
        self.pix.data_mut().copy_from_slice(self.base.data())
    }
    fn transform(&self) -> Transform {
        Transform::from_scale(self.s, self.s)
    }
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32, c: u32) {
        self.translucent(x, y, w, h, r, c, 255)
    }
    #[allow(clippy::too_many_arguments)]
    pub fn translucent(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32, c: u32, a: u8) {
        if w <= 0 || h <= 0 {
            return;
        }
        let mut p = paint(c);
        p.set_color_rgba8((c >> 16) as u8, (c >> 8) as u8, c as u8, a);
        let path = rounded(x as f32, y as f32, w as f32, h as f32, r as f32);
        self.pix
            .fill_path(&path, &p, FillRule::Winding, self.transform(), None)
    }
    pub fn border(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32, c: u32) {
        let path = rounded(
            x as f32 + 0.5,
            y as f32 + 0.5,
            w as f32 - 1.,
            h as f32 - 1.,
            r as f32,
        );
        self.stroke(path, 1., c)
    }
    pub fn dot(&mut self, x: i32, y: i32, r: i32, c: u32) {
        self.rect(x - r, y - r, 2 * r, 2 * r, r, c)
    }
    fn stroke(&mut self, path: Path, width: f32, c: u32) {
        let pen = Stroke {
            width,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Default::default()
        };
        self.pix
            .stroke_path(&path, &paint(c), &pen, self.transform(), None)
    }
    pub fn line(&mut self, pts: &[(i32, i32)], width: f32, c: u32) {
        let mut p = PathBuilder::new();
        p.move_to(pts[0].0 as f32, pts[0].1 as f32);
        for &(x, y) in &pts[1..] {
            p.line_to(x as f32, y as f32)
        }
        self.stroke(p.finish().unwrap(), width, c)
    }
    pub fn circle(&mut self, x: i32, y: i32, r: i32, width: f32, c: u32) {
        self.stroke(
            PathBuilder::from_circle(x as f32, y as f32, r as f32).unwrap(),
            width,
            c,
        )
    }
    pub fn icon(&mut self, x: i32, y: i32, id: &str, c: u32) {
        let w = 1.65;
        macro_rules! l {($(($a:expr,$b:expr)),+) => {self.line(&[$((x+$a,y+$b)),+],w,c)}}
        match id {
            "plus" => {
                l!((-6, 0), (6, 0));
                l!((0, -6), (0, 6))
            }
            "minus" => l!((-6, 0), (6, 0)),
            "x" => {
                l!((-5, -5), (5, 5));
                l!((-5, 5), (5, -5))
            }
            "check" => self.line(&[(x - 5, y), (x - 1, y + 4), (x + 6, y - 4)], 2., c),
            "down" => l!((-4, -2), (0, 2), (4, -2)),
            "next" => l!((-2, -4), (2, 0), (-2, 4)),
            "edit" => {
                l!((-6, 6), (-5, 2), (4, -7), (7, -4), (-2, 5), (-6, 6));
                l!((2, -5), (5, -2))
            }
            "mountain" => {
                l!((-8, 6), (-2, -4), (4, 6), (-8, 6));
                l!((1, 1), (4, -2), (9, 6), (4, 6));
                self.dot(x + 3, y - 6, 2, c)
            }
            "tune" => {
                for (i, dx) in [3, -4, 2].into_iter().enumerate() {
                    let t = i as i32 * 6 - 6;
                    l!((-8, t), (dx - 2, t));
                    l!((dx + 2, t), (8, t));
                    self.circle(x + dx, y + t, 2, 1.5, c)
                }
            }
            "cross" => {
                for (a, b) in [(-1, 0), (0, 1), (1, 0), (0, -1)] {
                    l!((a * 3, b * 3), (a * 7, b * 7))
                }
            }
            "dot" => self.dot(x, y, 4, c),
            "ring" => self.circle(x, y, 6, w, c),
            "outline" => {
                self.circle(x, y, 7, 1.5, c);
                self.circle(x, y, 3, 1.5, c)
            }
            "reset" => {
                l!((-7, -6), (-7, -1), (-2, -1));
                let pts: Vec<_> = (0..23)
                    .map(|i| {
                        let a = 3.45 + i as f32 * 0.23;
                        (
                            x + (a.cos() * 6.6).round() as i32,
                            y + (a.sin() * 6.6).round() as i32,
                        )
                    })
                    .collect();
                self.line(&pts, w, c)
            }
            "undo" | "redo" => {
                let d = if id == "undo" { 1 } else { -1 };
                l!((-3 * d, -7), (-7 * d, -3), (-3 * d, 1));
                l!(
                    (-7 * d, -3),
                    (3 * d, -3),
                    (6 * d, -1),
                    (7 * d, 2),
                    (6 * d, 5),
                    (3 * d, 7),
                    (-3 * d, 7)
                );
            }
            "grid" => {
                for a in [-4, 4] {
                    for b in [-4, 4] {
                        self.border(x + a - 3, y + b - 3, 7, 7, 2, c)
                    }
                }
            }
            "screen" => {
                self.border(x - 9, y - 7, 18, 12, 3, c);
                l!((-4, 8), (4, 8));
                l!((0, 5), (0, 8))
            }
            "window" => {
                self.border(x - 9, y - 7, 18, 15, 3, c);
                l!((-8, -2), (8, -2))
            }
            "trash" => {
                l!((-7, -4), (7, -4));
                l!((-5, -4), (-4, 7), (4, 7), (5, -4));
                l!((-2, -6), (-2, -7), (2, -7), (2, -6));
                l!((-2, 0), (-2, 4));
                l!((2, 0), (2, 4))
            }
            _ => {}
        }
    }
    pub fn logo(&mut self, x: i32, y: i32) {
        let shader = LinearGradient::new(
            Point::from_xy(x as f32, y as f32),
            Point::from_xy((x + 15) as f32, (y + 38) as f32),
            vec![
                GradientStop::new(0., color(0x49baff)),
                GradientStop::new(1., color(0x0756f6)),
            ],
            SpreadMode::Pad,
            Transform::identity(),
        )
        .unwrap();
        let p = Paint {
            shader,
            ..Default::default()
        };
        self.pix.fill_path(
            &rounded(x as f32, y as f32, 38., 38., 11.),
            &p,
            FillRule::Winding,
            self.transform(),
            None,
        );
        let (x, y) = (x + 19, y + 19);
        self.circle(x, y, 10, 2., WHITE);
        self.dot(x, y, 2, WHITE);
        for (i, j) in [(0, 1), (1, 0), (-1, 0), (0, -1)] {
            self.line(
                &[(x + i * 7, y + j * 7), (x + i * 13, y + j * 13)],
                2.,
                WHITE,
            )
        }
    }
    pub fn width(&self, t: &str, size: i32, f: usize) -> i32 {
        (t.chars()
            .map(|ch| {
                self.fonts[f]
                    .metrics(ch, size as f32 * self.s)
                    .advance_width
            })
            .sum::<f32>()
            / self.s)
            .round() as i32
    }
    pub fn center(&mut self, x: i32, y: i32, t: &str, size: i32, f: usize, c: u32) {
        self.text(x - self.width(t, size, f) / 2, y, t, size, f, c)
    }
    pub fn text(&mut self, x: i32, y: i32, t: &str, size: i32, f: usize, c: u32) {
        let z = size as f32 * self.s;
        let mut pen = x as f32 * self.s;
        let base = (y as f32 * self.s + z * 0.35).round() as i32;
        let stride = self.pix.width() as i32;
        let height = self.pix.height() as i32;
        let data = self.pix.data_mut();
        let col = [c >> 16, (c >> 8) & 255, c & 255];
        for ch in t.chars() {
            let (m, b) = self
                .glyphs
                .entry((f, z.to_bits(), ch))
                .or_insert_with(|| self.fonts[f].rasterize(ch, z));
            let x0 = pen.round() as i32 + m.xmin;
            let y0 = base - m.ymin - m.height as i32;
            for j in 0..m.height {
                let yy = y0 + j as i32;
                if yy < 0 || yy >= height {
                    continue;
                }
                for i in 0..m.width {
                    let xx = x0 + i as i32;
                    if xx < 0 || xx >= stride {
                        continue;
                    }
                    let a = b[j * m.width + i] as u32;
                    if a == 0 {
                        continue;
                    }
                    let idx = ((yy * stride + xx) * 4) as usize;
                    data[idx + 3] = (a + (data[idx + 3] as u32 * (255 - a) + 127) / 255) as u8;
                    for k in 0..3 {
                        data[idx + k] =
                            ((data[idx + k] as u32 * (255 - a) + col[k] * a + 127) / 255) as u8
                    }
                }
            }
            pen += m.advance_width;
        }
    }
    pub fn preview(&mut self, id: usize) {
        let (w, h) = (792., 272.);
        let s = self.s;
        let (x, y) = ((256. * s).round() as i32, (80. * s).round() as i32);
        if self.scene.as_ref().map(|p| p.0) != Some(id) {
            let mut bg = Pixmap::new((w * s).round() as u32, (h * s).round() as u32).unwrap();
            let path = rounded(0., 0., w, h, 18.);
            let mut p = paint([0, 0, 0x262832, 0xe6e9ed][id]);
            if id == 0 {
                p.set_color_rgba8(10, 17, 30, 87)
            }
            let src;
            if id == 1 {
                src = crate::glass::prism(bg.width(), bg.height());
                let a = w / src.width() as f32;
                p.shader = Pattern::new(
                    src.as_ref(),
                    SpreadMode::Pad,
                    FilterQuality::Bilinear,
                    1.,
                    Transform::from_row(a, 0., 0., a, 0., (h - src.height() as f32 * a) / 2.),
                );
            }
            bg.fill_path(&path, &p, FillRule::Winding, self.transform(), None);
            if id == 0 {
                // The exact center lies in a cell, clear of the grid lines.
                for (vertical, n, span) in [(true, 16, 272.), (false, 5, 792.)] {
                    for i in -n..n {
                        let mid = if vertical { w / 2. } else { h / 2. };
                        let at = mid + (i as f32 + 0.5) * 24.;
                        let mut grid = paint(WHITE);
                        grid.set_color_rgba8(194, 220, 255, if i % 4 == 0 { 39 } else { 23 });
                        let line = if vertical {
                            Rect::from_xywh(at, 1., 1., span - 2.)
                        } else {
                            Rect::from_xywh(1., at, span - 2., 1.)
                        };
                        bg.fill_rect(line.unwrap(), &grid, self.transform(), None)
                    }
                }
            }
            self.scene = Some((id, bg));
        }
        self.pix.draw_pixmap(
            x,
            y,
            self.scene.as_ref().unwrap().1.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
    }
    pub fn reticle(&mut self, p: &Pixmap, x: i32, y: i32, scale: f32) {
        let a = scale;
        let dx = (x as f32 * self.s - p.width() as f32 * a / 2.).round();
        let dy = (y as f32 * self.s - p.height() as f32 * a / 2.).round();
        let pp = PixmapPaint {
            quality: if a.fract() == 0. {
                FilterQuality::Nearest
            } else {
                FilterQuality::Bilinear
            },
            ..Default::default()
        };
        self.pix.draw_pixmap(
            0,
            0,
            p.as_ref(),
            &pp,
            Transform::from_row(a, 0., 0., a, dx, dy),
            None,
        )
    }
    pub fn spectrum(&mut self, x: i32, y: i32, r: i32) {
        for i in 0..72 {
            let h = i as f32 / 72.;
            let a = TAU * h;
            self.line(
                &[
                    (x, y),
                    (
                        x + (r as f32 * a.cos()).round() as i32,
                        y + (r as f32 * a.sin()).round() as i32,
                    ),
                ],
                1.8,
                hsv(h, 0.86, 1.),
            )
        }
        self.dot(x, y, 6, WHITE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "Regenerate the application icon after changing the logo"]
    fn export_icon() {
        let mut chunks = vec![];
        for size in [16u32, 24, 32, 48, 64, 128, 256] {
            let mut canvas = Canvas::new(1.);
            canvas.s = size as f32 / 38.;
            canvas.pix = Pixmap::new(size, size).unwrap();
            canvas.logo(0, 0);
            chunks.push((size, canvas.pix.encode_png().unwrap()));
        }
        let mut ico = vec![0, 0, 1, 0, chunks.len() as u8, 0];
        let mut offset = 6 + chunks.len() * 16;
        for (size, chunk) in &chunks {
            ico.extend([*size as u8, *size as u8, 0, 0, 1, 0, 32, 0]);
            ico.extend((chunk.len() as u32).to_le_bytes());
            ico.extend((offset as u32).to_le_bytes());
            offset += chunk.len();
        }
        for (_, v) in chunks {
            ico.extend(v)
        }
        std::fs::write("assets/pinpoint.ico", ico).unwrap()
    }
    #[test]
    fn color_roundtrip() {
        for c in [0x00ff88, 0x35384d, 0xeeeeee, 0x856afe, 0xffbb33] {
            let [h, s, v] = rgb(c);
            assert_eq!(hsv(h, s, v), c)
        }
    }
}
