use crate::{
    draw::{self, Canvas},
    model::Config,
};

#[derive(Default)]
pub(crate) struct Wheel {
    canvas: Option<Canvas>,
    pub delta: [f32; 2],
    pub selected: Option<usize>,
    pub painted: Option<usize>,
    pub base: usize,
}
impl Wheel {
    pub fn point(&mut self, dx: i32, dy: i32, count: usize) {
        let x = self.delta[0] + dx as f32;
        let y = self.delta[1] + dy as f32;
        let length = x.hypot(y);
        let k = (85. / length).min(1.);
        self.delta = [x * k, y * k];
        self.selected = if length < 12. {
            None
        } else {
            let turn = x.atan2(-y) / std::f32::consts::TAU;
            Some(((turn * count as f32).round() as i32).rem_euclid(count as i32) as usize)
        };
    }
    pub fn paint(&mut self, cfg: &Config, index: usize, scale: f32) -> &tiny_skia::Pixmap {
        let g = self
            .canvas
            .get_or_insert_with(|| Canvas::sized(scale, 384, 384));
        g.pix.fill(tiny_skia::Color::TRANSPARENT);
        g.translucent(2, 2, 380, 380, 190, 0x141418, 232);
        g.circle(192, 192, 189, 1., 0x59595d);
        g.circle(192, 192, 130, 1., 0x47474a);
        for (i, p) in cfg.presets.iter().enumerate() {
            let theta = i as f32 * std::f32::consts::TAU / cfg.presets.len() as f32;
            let (x, y) = (
                192 + (theta.sin() * 130.).round() as i32,
                192 - (theta.cos() * 130.).round() as i32,
            );
            g.dot(x, y, 34, if i == index { 0x295880 } else { 0x303035 });
            g.circle(
                x,
                y,
                34,
                if i == index { 2. } else { 1. },
                if i == index { draw::BLUE } else { draw::EDGE },
            );
            let pix = p.design.raster();
            g.reticle(&pix, x, y, g.s * (42. / pix.width() as f32).min(3.));
        }
        let name = &cfg.presets[index].name;
        let mut size = 19;
        while size > 10 && g.width(name, size, 1) > 176 {
            size -= 1;
        }
        g.center(
            192,
            168,
            &format!("{}  /  {}", index + 1, cfg.presets.len()),
            14,
            1,
            draw::BLUE,
        );
        g.center(192, 193, name, size, 1, draw::INK);
        g.center(192, 221, "Release W to select", 13, 0, draw::MUTED);
        self.painted = Some(index);
        &g.pix
    }
}
