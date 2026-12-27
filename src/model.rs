use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tiny_skia::Pixmap;

pub const MAX: usize = 9;
pub const PALETTE: [u32; 7] = [
    0xffffff, 0x151720, 0xff495d, 0xffca35, 0x54f574, 0x36f4ef, 0xad83ff,
];
pub const LIMITS: [(i32, i32); 8] = [
    (1, 40),
    (1, 12),
    (0, 32),
    (0, 359),
    (1, 32),
    (2, 64),
    (1, 12),
    (1, 8),
];

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Layer {
    pub on: bool,
    pub rgb: u32,
    pub alpha: i32,
    pub shape: usize,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Design {
    pub layers: [Layer; 4],
    pub v: [i32; 8],
    pub arms: u8,
}
#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub struct Preset {
    pub name: String,
    pub design: Design,
    pub original: Design,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Target {
    pub id: String,
    pub name: String,
}
fn default_tint() -> i32 {
    56
}
#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub struct Config {
    pub presets: Vec<Preset>,
    pub selected: usize,
    pub enabled: bool,
    pub screen: usize,
    pub offset: [i32; 2],
    // A new field gives upgrades the Grid default without remapping old scene IDs.
    #[serde(rename = "preview", default)]
    pub scene: usize,
    #[serde(default = "default_tint")]
    pub tint: i32,
    #[serde(default)]
    pub frost: bool,
    #[serde(default)]
    pub target: Option<Target>,
    pub zoom: i32,
}
impl Default for Config {
    fn default() -> Self {
        let presets = [
            (
                "Classic",
                0x36f4ef,
                15,
                [8, 2, 4, 0, 3, 11, 2, 1],
                false,
                false,
                false,
                0,
            ),
            (
                "Pinprick",
                0xff495d,
                0,
                [6, 2, 3, 0, 5, 8, 2, 1],
                true,
                false,
                true,
                0,
            ),
            (
                "Halo",
                0x54f574,
                0,
                [6, 2, 4, 0, 2, 8, 2, 1],
                true,
                true,
                false,
                0,
            ),
            (
                "Split",
                0xffca35,
                15,
                [7, 3, 4, 45, 2, 8, 2, 1],
                false,
                false,
                false,
                1,
            ),
            (
                "Tactical",
                0xffffff,
                14,
                [8, 2, 3, 0, 2, 10, 1, 1],
                true,
                false,
                true,
                0,
            ),
            (
                "Orbit",
                0xad83ff,
                15,
                [5, 2, 9, 0, 3, 7, 2, 1],
                true,
                true,
                false,
                1,
            ),
        ]
        .into_iter()
        .map(|(name, rgb, arms, v, dot, ring, border, shape)| {
            let layer = Layer {
                on: true,
                rgb,
                alpha: 100,
                shape: 0,
            };
            let design = Design {
                v,
                arms: if arms == 0 { 15 } else { arms },
                layers: [
                    Layer {
                        on: arms != 0,
                        shape,
                        ..layer
                    },
                    Layer { on: dot, ..layer },
                    Layer { on: ring, ..layer },
                    Layer {
                        on: border,
                        rgb: 0x000000,
                        alpha: 80,
                        shape: 0,
                    },
                ],
            };
            Preset {
                name: name.into(),
                original: design.clone(),
                design,
            }
        })
        .collect();
        Self {
            presets,
            selected: 0,
            enabled: true,
            screen: 0,
            offset: [0, 0],
            scene: 0,
            tint: default_tint(),
            frost: false,
            target: None,
            zoom: 2,
        }
    }
}
impl Config {
    pub fn current(&self) -> &Preset {
        &self.presets[self.selected]
    }
    pub fn edit(&mut self) -> &mut Design {
        &mut self.presets[self.selected].design
    }
    fn path() -> PathBuf {
        #[cfg(windows)]
        let base = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default());
        #[cfg(target_os = "macos")]
        let base =
            PathBuf::from(std::env::var_os("HOME").unwrap()).join("Library/Application Support");
        base.join("Pinpoint").join("profiles.json")
    }
    pub fn load() -> Self {
        let mut settings: Self = std::fs::read(Self::path())
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        if settings.presets.is_empty() || settings.presets.len() > MAX {
            return Self::default();
        }
        settings.selected = settings.selected.min(settings.presets.len() - 1);
        settings.zoom = settings.zoom.clamp(1, 4);
        settings.scene = settings.scene.min(3);
        settings.tint = settings.tint.clamp(22, 100);
        settings.offset = settings.offset.map(|n| n.clamp(-500, 500));
        for p in &mut settings.presets {
            p.name = p.name.chars().take(18).collect();
            for d in [&mut p.design, &mut p.original] {
                d.arms &= 15;
                if d.arms == 0 {
                    d.arms = 15
                }
                for (n, (a, b)) in d.v.iter_mut().zip(LIMITS) {
                    *n = (*n).clamp(a, b)
                }
                for l in &mut d.layers {
                    l.alpha = l.alpha.clamp(0, 100);
                    l.rgb &= 0xffffff;
                    l.shape = l.shape.min(2)
                }
            }
        }
        settings
    }
    pub fn save(&self) -> std::io::Result<()> {
        let file = Self::path();
        std::fs::create_dir_all(file.parent().unwrap())?;
        let temp = file.with_extension("tmp");
        std::fs::write(&temp, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(temp, file)
    }
}

fn box_distance(x: f32, y: f32, w: f32, h: f32, r: f32) -> f32 {
    let dx = x.abs() - w + r;
    let dy = y.abs() - h + r;
    dx.max(dy).min(0.) + (dx.max(0.).powi(2) + dy.max(0.).powi(2)).sqrt() - r
}
impl Design {
    pub fn radius(&self) -> i32 {
        let [len, width, gap, _, dot, r, t, b] = self.v;
        let mut outer = 1;
        if self.layers[0].on {
            outer = gap + len + width / 2 + 1
        }
        if self.layers[1].on {
            outer = outer.max(dot / 2 + 1)
        }
        if self.layers[2].on {
            outer = outer.max(r + t / 2 + 1)
        }
        outer + if self.layers[3].on { b } else { 0 } + 1
    }
    // Render physical pixels once. Four-by-four subpixel coverage keeps tilted edges smooth.
    pub fn raster(&self) -> Pixmap {
        let r = self.radius();
        let size = 2 * r;
        let mut img = Pixmap::new(size as u32, size as u32).unwrap();
        let [len, width, gap, deg, dot, rad, t, b] = self.v.map(|x| x as f32);
        let [lines, point, ring, border] = self.layers;
        let (sin, cos) = deg.to_radians().sin_cos();
        let shift = (self.v[1] % 2) as f32 * 0.5;
        let dot_shift = (self.v[4] % 2) as f32 * 0.5;
        let round = if lines.shape == 1 {
            len.min(width) / 2.
        } else {
            0.
        };
        let rgba = self.layers.map(|l| {
            let a = l.alpha as f32 / 100.;
            [
                (l.rgb >> 16) as f32 * a,
                ((l.rgb >> 8) & 255) as f32 * a,
                (l.rgb & 255) as f32 * a,
                255. * a,
            ]
        });
        for (i, pixel) in img.data_mut().as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let mut sum = [0.; 4];
            for sample in 0..16 {
                let x = (i as i32 % size - r) as f32 + ((sample % 4) as f32 + 0.5) * 0.25;
                let y = (i as i32 / size - r) as f32 + ((sample / 4) as f32 + 0.5) * 0.25;
                let mut dist = [1000.; 3];
                if lines.on && lines.alpha > 0 {
                    let u = cos * (x - shift) + sin * (y - shift);
                    let v = cos * (y - shift) - sin * (x - shift);
                    for (bit, a, c) in [(1, -v, u), (2, u, v), (4, v, u), (8, -u, v)] {
                        if self.arms & bit != 0 {
                            dist[0] = f32::min(
                                dist[0],
                                box_distance(
                                    a - gap - if gap > 0. { shift } else { 0. } - len / 2.,
                                    c,
                                    len / 2.,
                                    width / 2.,
                                    round,
                                ),
                            );
                        }
                    }
                }
                if point.on && point.alpha > 0 {
                    let (u, v) = ((x - dot_shift).abs(), (y - dot_shift).abs());
                    dist[1] = match point.shape {
                        1 => box_distance(u, v, dot / 2., dot / 2., 0.),
                        2 => (u + v - dot / 2.) * std::f32::consts::FRAC_1_SQRT_2,
                        _ => (u * u + v * v).sqrt() - dot / 2.,
                    };
                }
                if ring.on && ring.alpha > 0 {
                    let d = match ring.shape {
                        1 => x.abs().max(y.abs()),
                        2 => x.abs() + y.abs(),
                        _ => (x * x + y * y).sqrt(),
                    };
                    dist[2] = (d - rad).abs() - t / 2.;
                }
                let mut out = [0.; 4];
                if border.on && dist.iter().all(|d| *d > 0.) && dist.iter().any(|d| *d <= b) {
                    out = rgba[3];
                }
                for k in [2, 0, 1] {
                    if dist[k] <= 0. {
                        let inv = 1. - rgba[k][3] / 255.;
                        for (c, v) in out.iter_mut().enumerate() {
                            *v = rgba[k][c] + *v * inv
                        }
                    }
                }
                for j in 0..4 {
                    sum[j] += out[j]
                }
            }
            for j in 0..4 {
                pixel[j] = (sum[j] / 16.).round() as u8
            }
        }
        img
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn defaults_render() {
        for preset in Config::default().presets {
            let p = preset.design.raster();
            assert!(p.pixels().iter().any(|c| c.alpha() > 200));
            assert!(
                p.pixels().iter().all(|c| c.red() <= c.alpha()
                    && c.green() <= c.alpha()
                    && c.blue() <= c.alpha())
            );
        }
    }
    #[test]
    fn odd_arms_are_crisp() {
        let mut d = Config::default().current().design.clone();
        d.v[1] = 1;
        let p = d.raster();
        assert_eq!(p.pixels().iter().filter(|c| c.alpha() == 255).count(), 32);
        assert!(p.pixels().iter().all(|c| matches!(c.alpha(), 0 | 255)));
    }
    #[test]
    fn aligned_cross() {
        let mut d = Config::default().current().design.clone();
        let p = d.raster();
        assert_eq!(p.pixels().iter().filter(|c| c.alpha() != 0).count(), 64);
        d.layers[0].on = false;
        assert!(d.raster().pixels().iter().all(|c| c.alpha() == 0));
    }
}
