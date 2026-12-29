//! Short, interruptible editor transitions. The overlay has no animation clock.
use crate::{
    model::Design,
    ui::{Panel, Ui},
};
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct Track {
    pub value: f32,
    start: f32,
    end: f32,
    since: Option<Instant>,
}
impl Track {
    // When interrupted, depart from the last displayed position.
    fn update(&mut self, now: Instant, target: f32, duration: u64, snap: bool) -> bool {
        if snap {
            self.end = target;
            self.since = None;
        } else if target != self.end {
            self.start = self.value;
            self.end = target;
            self.since = Some(now);
        }
        if let Some(start) = self.since {
            let t = now.saturating_duration_since(start).as_secs_f32() * 1000. / duration as f32;
            if t < 1. {
                // Critically damped spring, normalized to reach rest at the end.
                self.value = self.start + (self.end - self.start) * spring(t);
                return true;
            }
        }
        self.since = None;
        self.value = self.end;
        false
    }
    pub fn offset(&self, stride: i32) -> i32 {
        (self.value * stride as f32).round() as i32
    }
}

fn spring(t: f32) -> f32 {
    let x = 8. * t.clamp(0., 1.);
    (1. - (1. + x) * (-x).exp()) / (1. - 9. * (-8f32).exp())
}
#[derive(Default)]
pub struct Motion {
    pub enabled: bool,
    pub active: bool,
    pub panel_only: bool,
    pub row: Track,
    pub tab: Track,
    pub zoom: Track,
    pub overlay: Track,
    pub layer: Track,
    #[cfg(windows)]
    pub startup: Track,
    pub shape: Track,
    pub panel: Track,
    pub focus: f32,
    pub scene: f32,
    pub color: f32,
    previous: Option<(usize, usize, usize, u32, Panel)>,
    sight_time: Option<Instant>,
    last: Option<Design>,
    morph: Option<(Instant, Design, Design)>,
    pub preview: Option<(Design, tiny_skia::Pixmap)>,
    scene_time: Option<Instant>,
    color_time: Option<Instant>,
}
fn progress(start: &mut Option<Instant>, now: Instant, ms: u64) -> f32 {
    if let Some(t) = *start {
        let age = now.saturating_duration_since(t);
        if age < Duration::from_millis(ms) {
            return age.as_secs_f32() * 1000. / ms as f32;
        }
    }
    *start = None;
    1.
}

impl Motion {
    pub fn advance(&mut self, u: &Ui, now: Instant) {
        let cfg = &u.cfg;
        let layer = cfg.current().design.layers[u.tab];
        let state = (cfg.selected, u.tab, cfg.scene, layer.rgb, u.panel);
        let animate = self.enabled && !cfg.reduce_motion;
        let snap = self.previous.is_none() || !animate;
        let old = self.previous.replace(state).unwrap_or(state);
        let changed = old.0 != state.0 || old.1 != state.1;
        let current = &cfg.current().design;
        if !animate {
            self.morph = None;
            self.preview = None;
        } else if old.0 != state.0
            && let Some(from) = self.last.take()
        {
            let from = self.preview.take().map_or(from, |p| p.0);
            self.morph = Some((now, from, current.clone()));
        }
        self.last = Some(current.clone());
        if let Some((since, from, to)) = &self.morph {
            let t = now.saturating_duration_since(*since).as_secs_f32() / 0.245;
            if t >= 1. || current != to {
                self.morph = None;
                self.preview = None;
            } else {
                let d = from.between(to, spring(t));
                if self.preview.as_ref().is_none_or(|(prev, _)| *prev != d) {
                    let pix = d.raster();
                    self.preview = Some((d, pix));
                }
            }
        }
        if !animate {
            self.sight_time = None;
            self.scene_time = None;
            self.color_time = None;
        } else {
            if snap || old.0 != state.0 || old.2 != state.2 {
                self.sight_time = Some(now);
            }
            if old.2 != state.2 {
                self.scene_time = Some(now);
            }
            if old.3 != state.3 && !changed {
                self.color_time = Some(now);
            }
        }
        self.focus = progress(&mut self.sight_time, now, 340);
        self.scene = progress(&mut self.scene_time, now, 200);
        self.color = progress(&mut self.color_time, now, 215);
        self.active = self.morph.is_some() || self.focus < 1. || self.scene < 1. || self.color < 1.;
        self.active |= self.row.update(now, cfg.selected as f32, 210, snap);
        self.active |= self.tab.update(now, u.tab as f32, 215, snap);
        self.active |= self.zoom.update(now, cfg.zoom as f32, 180, snap);
        self.active |= self
            .overlay
            .update(now, cfg.enabled as u8 as f32, 165, snap);
        self.active |= self
            .layer
            .update(now, layer.on as u8 as f32, 165, snap || changed);
        self.active |= self
            .shape
            .update(now, layer.shape as f32, 180, snap || changed);
        #[cfg(windows)]
        {
            self.active |=
                self.startup
                    .update(now, u.startup as u8 as f32, 165, snap || old.4 != state.4);
        }
        self.panel_only = !self.active;
        let open = u.panel != Panel::Main;
        #[cfg(windows)]
        let open = open && u.panel != Panel::Sampling;
        self.active |= self.panel.update(
            now,
            open as u8 as f32,
            if open { 235 } else { 155 },
            snap || u.sampling_or_leaving(old.4),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        model::Config,
        ui::{Action, Screen},
    };
    #[test]
    fn transitions_are_interruptible_and_settle() {
        let mut m = Motion {
            enabled: true,
            ..Default::default()
        };
        let mut u = Ui::new(Config::default(), vec![Screen::default()]);
        let t = Instant::now();
        m.advance(&u, t);
        assert!(m.active);
        u.click(Action::Tab(3));
        m.advance(&u, t);
        m.advance(&u, t + Duration::from_millis(70));
        let mid = m.tab.value;
        assert!(mid > 0. && mid < 3.);
        u.click(Action::Tab(0));
        m.advance(&u, t + Duration::from_millis(70));
        assert_eq!(m.tab.value, mid);
        m.advance(&u, t + Duration::from_secs(1));
        assert_eq!(m.tab.value, 0.);
        assert!(!m.active);
        m.enabled = false;
        u.click(Action::Toggle);
        m.advance(&u, t + Duration::from_secs(2));
        assert_eq!(m.overlay.value, 0.);
        assert!(!m.active);
    }
}
