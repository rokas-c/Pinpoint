//! Timed drills use editor-local hit testing. They never send input to another app.
use std::time::{Duration, Instant};
pub const ROUND: f32 = 20.;
pub const RADIUS: i32 = 21;
pub const CENTER: (i32, i32) = (540, 344);
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Drill {
    #[default]
    Stationary,
    Moving,
    PopUp,
}
#[derive(Default)]
pub struct Round {
    pub started: Option<Instant>,
    pub elapsed: f32,
    pub hits: u32,
    pub shots: u32,
    pub expired: u32,
    total_ms: u64,
    pub last_hit: Option<(Instant, i32, i32)>,
    spawn: Option<Instant>,
    seed: u32,
    base: (i32, i32),
    speed: f32,
}
impl Round {
    pub fn start(&mut self, now: Instant) {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .subsec_nanos();
        *self = Self {
            started: Some(now),
            seed,
            ..Default::default()
        };
        self.place(now);
    }
    fn random(&mut self, n: u32) -> i32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        ((self.seed >> 8) % n) as i32
    }
    fn place(&mut self, now: Instant) {
        self.base = (184 + self.random(713), 200 + self.random(289));
        self.speed = if self.random(2) == 0 { 2.3 } else { -2.3 };
        self.spawn = Some(now + Duration::from_millis(150 + self.random(200) as u64));
    }
    pub fn tick(&mut self, now: Instant, drill: Drill) {
        let Some(start) = self.started else { return };
        self.elapsed = now
            .saturating_duration_since(start)
            .as_secs_f32()
            .min(ROUND);
        if self.elapsed >= ROUND {
            self.started = None;
        } else if drill == Drill::PopUp
            && self
                .spawn
                .is_some_and(|s| now.saturating_duration_since(s) >= Duration::from_millis(900))
        {
            self.expired += 1;
            self.place(now);
        }
    }
    pub fn target(&self, now: Instant, drill: Drill) -> Option<(i32, i32)> {
        self.started?;
        let age = now.checked_duration_since(self.spawn?)?.as_secs_f32();
        let (x, y) = self.base;
        match drill {
            Drill::Moving => Some((
                x + (100. * (age * self.speed).sin()) as i32,
                y + (30. * (age * 3.).sin()) as i32,
            )),
            Drill::PopUp if age >= 0.9 => None,
            _ => Some((x, y)),
        }
    }
    pub fn shoot(&mut self, now: Instant, drill: Drill, x: i32, y: i32) {
        self.tick(now, drill);
        if self.started.is_none() {
            return;
        }
        self.shots += 1;
        if let Some((tx, ty)) = self.target(now, drill)
            && (tx - x).pow(2) + (ty - y).pow(2) <= RADIUS * RADIUS
        {
            self.hits += 1;
            self.total_ms += now.duration_since(self.spawn.unwrap()).as_millis() as u64;
            self.last_hit = Some((now, tx, ty));
            self.place(now);
        }
    }
    pub fn mean_ms(&self) -> Option<u64> {
        self.total_ms.checked_div(self.hits as u64)
    }
    pub fn accuracy(&self) -> Option<u32> {
        (self.hits * 100).checked_div(self.shots)
    }
}

pub fn movement(seconds: f32, mode: usize) -> (i32, i32) {
    let t = seconds.rem_euclid(2.4);
    let stride = if mode == 1 {
        0.
    } else {
        (seconds * 2.35).sin() * 234.
    };
    let (kick, sway) = if mode == 0 {
        (0., 0.)
    } else {
        // Five distinct impulses followed by exponential recovery.
        let mut kick = 0.;
        let mut sway = 0.;
        for i in 0..5 {
            let age = t - i as f32 * 0.135;
            if age >= 0. {
                let impulse = (1. - (-age * 65.).exp()) * (-age * 3.).exp();
                kick += 46. * impulse;
                sway += [-7., 11., -12., 18., 5.][i] * impulse;
            }
        }
        (kick, sway)
    };
    (
        CENTER.0 + (stride + sway).round() as i32,
        CENTER.1
            + (if mode == 1 {
                0.
            } else {
                (seconds * 6.).sin() * 14.
            } - kick)
                .round() as i32,
    )
}

#[test]
fn hit_timing_misses_and_round_end() {
    use Drill::*;
    let mut r = Round::default();
    let t = Instant::now();
    r.start(t);
    assert_eq!(r.target(t, Stationary), None);
    let spawn = r.spawn.unwrap();
    let (x, y) = r.target(spawn, Stationary).unwrap();
    let hit = spawn + Duration::from_millis(283);
    assert_ne!(r.target(spawn, Moving), r.target(hit, Moving));
    r.shoot(spawn, Stationary, x + 22, y);
    r.shoot(hit, Stationary, x, y);
    assert_eq!(r.accuracy(), Some(50));
    assert_eq!(r.mean_ms(), Some(283));
    assert_eq!(r.target(hit, Stationary), None);
    r.tick(hit + Duration::from_secs(2), PopUp);
    assert_eq!(r.expired, 1);
    r.shoot(t + Duration::from_secs(20), PopUp, x, y);
    assert!(r.started.is_none());
    assert_eq!(r.shots, 2);
    r.start(t);
    assert_eq!(r.accuracy(), None);
    assert_eq!(r.mean_ms(), None);
}
#[test]
fn simulated_recoil_recovers() {
    assert!(movement(0.6, 1).1 < CENTER.1 - 40);
    assert_eq!(movement(2.39, 1), CENTER);
    assert_ne!(movement(0.6, 0).0, CENTER.0);
}
