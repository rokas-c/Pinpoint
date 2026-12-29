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
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub games: Vec<Game>,
    #[serde(default)]
    pub quick: u8,
    #[serde(default)]
    pub aimed: bool,
    pub name: String,
    pub design: Design,
    pub original: Design,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Target {
    pub id: String,
    pub name: String,
}
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Controls {
    pub hold: bool,
    pub wheel: bool,
    pub hide_ads: bool,
    pub controller: bool,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Game {
    #[serde(flatten)]
    pub app: Target,
    #[serde(default)]
    pub hidden: bool,
    #[serde(default)]
    pub offset: Option<[i32; 2]>,
    #[serde(default)]
    pub monitor: String,
}

#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub struct Config {
    pub presets: Vec<Preset>,
    pub selected: usize,
    pub enabled: bool,
    pub screen: usize,
    #[cfg(windows)]
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub monitor_id: String,
    pub offset: [i32; 2],
    // A new field gives upgrades the Grid default without remapping old scene IDs.
    #[serde(rename = "preview", default)]
    pub scene: usize,
    #[serde(default)]
    pub target: Option<Target>,
    pub zoom: i32,
    #[serde(default)]
    pub skip_updates: bool,
    #[serde(default)]
    pub reduce_motion: bool,
    #[serde(default)]
    pub compact: bool,
    #[serde(default)]
    pub controls: Controls,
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
                games: vec![],
                quick: 0,
                aimed: false,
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
            #[cfg(windows)]
            monitor_id: String::new(),
            offset: [0, 0],
            scene: 0,
            target: None,
            zoom: 2,
            skip_updates: false,
            reduce_motion: false,
            compact: false,
            controls: Controls::default(),
        }
    }
}
impl Config {
    pub fn current(&self) -> &Preset {
        &self.presets[self.selected]
    }
    pub fn assigned(&self, id: &str) -> Option<usize> {
        self.presets
            .iter()
            .position(|p| p.games.iter().any(|g| g.app.id == id))
    }
    pub fn toggle_game(&mut self, game: Target) {
        let remove = self.assigned(&game.id) == Some(self.selected);
        let mut profile = Game {
            app: game,
            hidden: false,
            offset: None,
            monitor: String::new(),
        };
        for p in &mut self.presets {
            if let Some(i) = p.games.iter().position(|g| g.app.id == profile.app.id) {
                profile = p.games.remove(i);
            }
        }
        if !remove {
            self.presets[self.selected].games.push(profile);
        }
    }
    pub fn profile(&self, id: &str) -> Option<&Game> {
        self.presets
            .iter()
            .flat_map(|p| &p.games)
            .find(|g| g.app.id == id)
    }
    pub fn sight(
        &self,
        front: Option<&str>,
        temporary: Option<usize>,
        aiming: bool,
    ) -> Option<usize> {
        if !self.enabled
            || self
                .target
                .as_ref()
                .is_some_and(|t| Some(t.id.as_str()) != front)
            || front
                .and_then(|id| self.profile(id))
                .is_some_and(|g| g.hidden)
            || (aiming && self.controls.hide_ads)
        {
            return None;
        }
        let ads = if aiming {
            self.presets.iter().position(|p| p.aimed)
        } else {
            None
        };
        Some(
            ads.or(temporary.filter(|&i| i < self.presets.len()))
                .or_else(|| front.and_then(|id| self.assigned(id)))
                .unwrap_or(self.selected),
        )
    }
    #[cfg(any(test, target_os = "macos"))]
    // A profile changes only the rendered sight. Never switch the editing
    // selection, history, or manual fallback just because focus changed.
    pub fn overlay_design(&self, front: Option<&str>) -> Option<&Design> {
        let index = self.sight(front, None, false)?;
        Some(&self.presets[index].design)
    }
    pub fn edit(&mut self) -> &mut Design {
        &mut self.presets[self.selected].design
    }
    #[cfg(windows)]
    pub(crate) fn path() -> PathBuf {
        crate::portable::profile()
    }
    #[cfg(target_os = "macos")]
    pub(crate) fn path() -> PathBuf {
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
        settings.scene = settings.scene.min(crate::draw::SCENES.len() - 1);
        settings.offset = settings.offset.map(|n| n.clamp(-500, 500));
        let mut keys = [false; 10];
        let mut aimed = settings.controls.hide_ads;
        for p in &mut settings.presets {
            if p.quick > 9 || keys[p.quick as usize] {
                p.quick = 0;
            }
            keys[p.quick as usize] = true;
            p.aimed &= !aimed;
            aimed |= p.aimed;
            for game in &mut p.games {
                game.offset = game.offset.map(|v| v.map(|n| n.clamp(-500, 500)));
            }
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
    // Interpolate the editor preview. The overlay always uses the exact saved design.
    pub fn between(&self, to: &Self, t: f32) -> Self {
        if t <= 0. {
            return self.clone();
        }
        if t >= 1. {
            return to.clone();
        }
        let blend = |a: i32, b: i32| (a as f32 + (b - a) as f32 * t).round() as i32;
        let mut d = if t < 0.5 { self.clone() } else { to.clone() };
        for i in 0..8 {
            let end = if i == 3 {
                self.v[i] + (to.v[i] - self.v[i] + 180).rem_euclid(360) - 180
            } else {
                to.v[i]
            };
            d.v[i] = blend(self.v[i], end);
        }
        d.v[3] = d.v[3].rem_euclid(360);
        for i in 0..4 {
            let (a, b) = (&self.layers[i], &to.layers[i]);
            let l = &mut d.layers[i];
            l.alpha = blend(
                if a.on { a.alpha } else { 0 },
                if b.on { b.alpha } else { 0 },
            );
            l.on = l.alpha > 0;
            l.rgb = [16, 8, 0]
                .into_iter()
                .map(|n| {
                    (blend(
                        ((a.rgb >> n) & 255u32) as i32,
                        ((b.rgb >> n) & 255u32) as i32,
                    ) as u32)
                        << n
                })
                .sum();
        }
        d
    }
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
