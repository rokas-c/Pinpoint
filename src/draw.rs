use ab_glyph::{Font, FontVec};
#[derive(Default)]
struct Metrics {
    advance_width: f32,
    xmin: i32,
    top: i32,
    width: usize,
    height: usize,
}
// Keep just the font file and rasterize glyphs on demand, in em pixels.
fn rasterize(font: &FontVec, ch: char, z: f32) -> (Metrics, Vec<u8>) {
    let id = font.glyph_id(ch);
    let scale = z / font.units_per_em().unwrap_or(1000.);
    let mut m = Metrics {
        advance_width: font.h_advance_unscaled(id) * scale,
        ..Default::default()
    };
    let Some(outline) = font.outline_glyph(id.with_scale(font.height_unscaled() * scale)) else {
        return (m, vec![]);
    };
    let bounds = outline.px_bounds();
    m.xmin = bounds.min.x as i32;
    m.top = bounds.min.y as i32;
    m.width = bounds.width() as usize;
    m.height = bounds.height() as usize;
    let mut alpha = vec![0; m.width * m.height];
    outline.draw(|x, y, a| alpha[y as usize * m.width + x as usize] = (a * 255.).round() as u8);
    (m, alpha)
}
use std::collections::HashMap;
use std::f32::consts::TAU;
use tiny_skia::*;

pub const BLUE: u32 = 0x78baff;
pub const INK: u32 = 0xf8f8fa;
pub const MUTED: u32 = 0xced0d4;
pub const WHITE: u32 = 0xffffff;
pub const EDGE: u32 = 0x515154;
pub const W: i32 = 1080;
pub const H: i32 = 732;
pub const SCENES: [&str; 7] = ["Grid", "Prism", "Graphite", "Snow", "CS2", "Rust", "Tarkov"];
pub const SCENE_ORDER: [usize; 7] = [0, 4, 5, 6, 2, 3, 1];

pub fn screenshot(id: usize, small: bool) -> Option<Pixmap> {
    if !(4..=10).contains(&id) {
        return None;
    }
    let path = crate::scenes::path(id);
    if std::fs::metadata(&path).ok()?.len() > 4 * 1024 * 1024 {
        return None;
    }
    decode(&std::fs::read(path).ok()?, small)
}
pub fn decode(source: &[u8], small: bool) -> Option<Pixmap> {
    let mut jpeg = jpeg_decoder::Decoder::new(source);
    jpeg.read_info().ok()?;
    let size = jpeg.info()?;
    if (size.width, size.height) != (1920, 1080) {
        return None;
    }
    jpeg.set_max_decoding_buffer_size(16 * 1024 * 1024);
    if small {
        jpeg.scale(100, 56).ok()?;
    }
    let rgb = jpeg.decode().ok()?;
    let info = jpeg.info()?;
    if info.pixel_format != jpeg_decoder::PixelFormat::RGB24 {
        return None;
    }
    let mut image = Pixmap::new(info.width.into(), info.height.into())?;
    for (out, p) in image
        .data_mut()
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(rgb.as_chunks::<3>().0)
    {
        out.copy_from_slice(&[p[0], p[1], p[2], 255]);
    }
    Some(image)
}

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
pub(crate) fn rounded(x: f32, y: f32, w: f32, h: f32, r: f32) -> Path {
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
    pub inset: i32,
    pub s: f32,
    fonts: Vec<FontVec>,
    pub split: bool,
    pub reused: bool,
    glyphs: HashMap<(usize, u32, char), (Metrics, Vec<u8>)>,
    scene: Option<(usize, Pixmap)>,
    missing: bool,
    previous_scene: Option<Pixmap>,
    pub sheet: Option<Pixmap>,
    pub backdrop: Option<Pixmap>,
    pub motion: crate::motion::Motion,
    tiles: [Option<Pixmap>; 11],
}
impl Canvas {
    pub fn new(s: f32) -> Self {
        Self::sized(s, W, H)
    }
    pub fn sized(s: f32, w: i32, h: i32) -> Self {
        #[cfg(windows)]
        let fonts = ["segoeui.ttf", "seguisb.ttf"]
            .iter()
            .map(|name| {
                let path = std::path::PathBuf::from(std::env::var_os("WINDIR").unwrap())
                    .join("Fonts")
                    .join(name);
                FontVec::try_from_vec(std::fs::read(path).unwrap()).unwrap()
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
                .find_map(|p| FontVec::try_from_vec(std::fs::read(p).ok()?).ok())
                .expect("A system TrueType font is required")
            })
            .into_iter()
            .collect();
        Self {
            pix: Pixmap::new((w as f32 * s).round() as u32, (h as f32 * s).round() as u32).unwrap(),
            s,
            fonts,
            glyphs: HashMap::new(),
            split: false,
            reused: false,
            scene: None,
            missing: false,
            previous_scene: None,
            sheet: None,
            backdrop: None,
            motion: Default::default(),
            tiles: std::array::from_fn(|_| None),
            pointer: (-500, -500),
            inset: 0,
        }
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
                    (i + self.inset as usize, j),
                    (w - 1 - i, j),
                    (i + self.inset as usize, h - 1 - j),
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
        // Alpha zero makes layered windows click-through. At zero tint keep
        // a single alpha step so the title bar and empty areas still work.
        if self.glyphs.len() > 2048 {
            self.glyphs.clear();
        }
        self.pix.fill(Color::from_rgba8(0, 0, 0, 1));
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
        if r == 0 {
            self.pix.fill_rect(
                Rect::from_xywh(x as f32, y as f32, w as f32, h as f32).unwrap(),
                &p,
                self.transform(),
                None,
            );
            return;
        }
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
            "sidebar" => {
                self.border(x - 9, y - 7, 18, 14, 3, c);
                l!((-3, -7), (-3, 6))
            }
            "mini" => {
                self.border(x - 9, y - 7, 18, 14, 3, c);
                self.rect(x - 1, y, 8, 5, 1, c)
            }
            "expand" => {
                l!((-2, -7), (-8, -7), (-8, -1));
                l!((2, 7), (8, 7), (8, 1));
                l!((-8, -7), (8, 7))
            }
            "search" => {
                self.circle(x - 2, y - 2, 6, 1.7, c);
                l!((3, 3), (8, 8))
            }
            "dropper" => {
                l!((-7, 7), (-6, 3), (2, -5), (5, -2), (-3, 6), (-7, 7));
                l!((0, -7), (7, 0));
                self.line(&[(x + 4, y - 4), (x + 7, y - 7)], 4., c)
            }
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
            "download" => {
                self.line(&[(x, y - 7), (x, y + 3)], 1.5, c);
                self.line(&[(x - 4, y - 1), (x, y + 3), (x + 4, y - 1)], 1.5, c);
                self.line(
                    &[
                        (x - 6, y + 4),
                        (x - 6, y + 7),
                        (x + 6, y + 7),
                        (x + 6, y + 4),
                    ],
                    1.5,
                    c,
                );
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
            "share" => {
                l!((-7, -1), (-7, 7), (7, 7), (7, -1));
                l!((0, 2), (0, -9));
                l!((-4, -5), (0, -9), (4, -5));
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
        let (x, y) = (x + 19, y + 19);
        self.dot(x, y, 2, 0x3ff3e8);
        for i in 0..4 {
            let points: Vec<_> = (0..=10)
                .map(|j| {
                    let angle = TAU * (i as f32 / 4. + 0.048 + 0.0154 * j as f32);
                    (
                        x + (9. * angle.cos()).round() as i32,
                        y + (9. * angle.sin()).round() as i32,
                    )
                })
                .collect();
            self.line(&points, 2.4, WHITE);
        }
        for (i, j) in [(0, 1), (1, 0), (-1, 0), (0, -1)] {
            self.line(
                &[(x + i * 6, y + j * 6), (x + i * 12, y + j * 12)],
                2.,
                0x3ff3e8,
            );
        }
    }
    pub fn width(&self, t: &str, size: i32, f: usize) -> i32 {
        let font = &self.fonts[f];
        (t.chars()
            .map(|ch| font.h_advance_unscaled(font.glyph_id(ch)))
            .sum::<f32>()
            * size as f32
            / font.units_per_em().unwrap_or(1000.))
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
                .or_insert_with(|| rasterize(&self.fonts[f], ch, z));
            let x0 = pen.round() as i32 + m.xmin;
            let y0 = base + m.top;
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
    pub fn scene_tile(&mut self, id: usize, x: i32, y: i32) {
        if id == 0 {
            self.translucent(x, y - 11, 40, 22, 4, 0, 124);
            for k in 1..5 {
                self.translucent(x + k * 8, y - 11, 1, 22, 0, WHITE, 44);
            }
            for k in [-4, 4] {
                self.translucent(x, y + k, 40, 1, 0, WHITE, 44);
            }
            return;
        }
        if id >= 4 && self.tiles[id].is_none() {
            self.tiles[id] = screenshot(id, true);
            if self.tiles[id].is_none() {
                self.icon(x + 20, y, "download", MUTED);
                return;
            }
        }
        let m = self.transform();
        let tile = self.tiles[id].get_or_insert_with(|| match id {
            1 => crate::glass::prism(96, 54),
            2 | 3 => {
                let mut p = Pixmap::new(1, 1).unwrap();
                p.fill(color(if id == 2 { 0x37373a } else { 0xe6e9ed }));
                p
            }
            _ => unreachable!(),
        });
        let mut brush = paint(0);
        brush.shader = Pattern::new(
            tile.as_ref(),
            SpreadMode::Pad,
            FilterQuality::Bilinear,
            1.,
            Transform::from_row(
                40. / tile.width() as f32,
                0.,
                0.,
                22. / tile.height() as f32,
                x as f32,
                (y - 11) as f32,
            ),
        );
        self.pix.fill_path(
            &rounded(x as f32, (y - 11) as f32, 40., 22., 5.),
            &brush,
            FillRule::Winding,
            m,
            None,
        );
    }
    pub fn reload_scenes(&mut self) {
        if self.missing {
            self.scene = None;
        }
    }
    pub fn preview(&mut self, id: usize) {
        let (w, h) = (792., 272.);
        let s = self.s;
        let (x, y) = ((256. * s).round() as i32, (80. * s).round() as i32);
        if self.scene.as_ref().map(|p| p.0) != Some(id) {
            let mut bg = Pixmap::new((w * s).round() as u32, (h * s).round() as u32).unwrap();
            let path = rounded(0., 0., w, h, 14.);
            let mut p = paint([0, 0, 0x232325, 0xe6e9ed][id.min(3)]);
            if id == 0 {
                p.set_color_rgba8(10, 10, 12, 104)
            }
            let image = if id == 1 {
                Some(crate::glass::prism(bg.width(), bg.height()))
            } else {
                screenshot(id, false)
            };
            self.missing = id >= 4 && image.is_none();
            if self.missing {
                p.set_color_rgba8(20, 20, 22, 125);
            }
            if let Some(ref src) = image {
                let (a, tx, ty) = if id == 4 {
                    // Frame Mirage mid so the live reticle lands on the player by the boxes.
                    let a = w / 1480.;
                    (a, w * 0.5 - 754. * a, h * 0.5 - 554. * a)
                } else {
                    let a = w / src.width() as f32;
                    (a, 0., (h - src.height() as f32 * a) / 2.)
                };
                p.shader = Pattern::new(
                    src.as_ref(),
                    SpreadMode::Pad,
                    FilterQuality::Bilinear,
                    1.,
                    Transform::from_row(a, 0., 0., a, tx, ty),
                );
            }
            bg.fill_path(&path, &p, FillRule::Winding, self.transform(), None);
            if id == 0 {
                // The exact center lies in a cell, clear of the grid lines.
                for (vertical, n, span) in [(true, 16i32, 272.), (false, 5, 792.)] {
                    for i in -n..n {
                        let mid = if vertical { w / 2. } else { h / 2. };
                        let at = mid + (i as f32 + 0.5) * 24.;
                        let mut grid = paint(WHITE);
                        grid.set_color_rgba8(
                            240,
                            240,
                            244,
                            if (2 * i + 1).abs() % 8 == 3 { 29 } else { 16 },
                        );
                        let line = if vertical {
                            Rect::from_xywh(at, 1., 1., span - 2.)
                        } else {
                            Rect::from_xywh(1., at, span - 2., 1.)
                        };
                        bg.fill_rect(line.unwrap(), &grid, self.transform(), None)
                    }
                }
            }
            self.previous_scene = self.scene.take().map(|(_, image)| image);
            self.scene = Some((id, bg));
        }
        // The preview sits over an empty rectangle. Copy the cached rows
        // at native resolution instead of filtering the same texture each tick.
        let image = &self.scene.as_ref().unwrap().1;
        let stride = self.pix.width() as usize * 4;
        let width = image.width() as usize * 4;
        let dest = &mut self.pix.data_mut()[y as usize * stride + x as usize * 4..];
        for (row, data) in dest
            .chunks_mut(stride)
            .zip(image.data().chunks_exact(width))
        {
            row[..width].copy_from_slice(data);
        }
        let t = self.motion.scene;
        if t >= 1. {
            self.previous_scene = None;
        } else if let Some(old) = &self.previous_scene {
            let paint = PixmapPaint {
                opacity: 1. - t * t * (3. - 2. * t),
                ..Default::default()
            };
            self.pix
                .draw_pixmap(x, y, old.as_ref(), &paint, Transform::identity(), None);
        }
        if self.missing {
            self.center(652, 124, crate::scenes::message(id), 14, 1, WHITE);
        }
        // Sight marks share the reticle's exact physical center.
        for (x, y, w, h) in [
            (651i32, 80i32, 2, 9),
            (651, 343, 2, 9),
            (256, 215, 9, 2),
            (1039, 215, 9, 2),
        ] {
            let t = self.motion.focus;
            let travel = (48. * (1. - t).powi(3)).round() as i32;
            let (x, y) = if w > h {
                (x + (652 - x).signum() * travel, y)
            } else {
                (x, y + (216 - y).signum() * travel)
            };
            self.translucent(x - 1, y - 1, w + 2, h + 2, 1, 0, 66);
            self.translucent(x, y, w, h, 1, WHITE, 180);
        }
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
    fn color_roundtrip() {
        for c in [0x00ff88, 0x35384d, 0xeeeeee, 0x856afe, 0xffbb33] {
            let [h, s, v] = rgb(c);
            assert_eq!(hsv(h, s, v), c)
        }
    }

    #[test]
    fn game_scenes_are_valid() {
        assert!(decode(b"invalid", false).is_none());
        if std::env::var_os("PINPOINT_SCENES").is_none() {
            return;
        }
        for id in 4..=6 {
            let full = screenshot(id, false).expect("Invalid embedded game screenshot");
            assert!(full.width() >= 1280 && full.height() >= 720);
            let tile = screenshot(id, true).unwrap();
            assert!(tile.width() < full.width());
        }
    }

    #[test]
    fn clear_surface_keeps_the_title_bar_draggable() {
        let mut canvas = Canvas::new(1.);
        canvas.clear();
        assert!(
            canvas
                .pix
                .data()
                .as_chunks::<4>()
                .0
                .iter()
                .all(|&p| p == [0, 0, 0, 1])
        );
    }
}
