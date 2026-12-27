use crate::{draw::*, model::*};
use tiny_skia::Pixmap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Action {
    #[default]
    None,
    Move,
    Minimize,
    Quit,
    Toggle,
    Select(usize),
    Remove(usize),
    Undo,
    Redo,
    Add,
    Rename,
    Trash,
    Settings,
    Scope,
    #[cfg(windows)]
    Frost,
    Global,
    Pick(usize),
    Page(i32),
    Refresh,
    Close,
    Confirm,
    Reset,
    Scene,
    Background(usize),
    Zoom(i32),
    Tab(usize),
    Layer,
    Slide(usize),
    Value(usize),
    Swatch(usize),
    Shape(usize),
    Arm(u8),
    Picker,
    Hue,
    SV,
    Hex,
    Display(i32),
    Center,
    Block,
}
use Action::*;
fn shortcut_label(key: char) -> String {
    if cfg!(target_os = "macos") {
        format!("Ctrl  +  Opt  +  {key}")
    } else {
        format!("Ctrl  +  Alt  +  {key}")
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Panel {
    Main,
    Menu,
    DisplayOptions,
    Apps,
    Name,
    Delete,
    Revert,
    Color,
}
#[derive(Clone, Copy)]
pub struct Hit {
    pub rect: [i32; 4],
    pub action: Action,
}
impl Hit {
    fn contains(&self, x: i32, y: i32) -> bool {
        let [a, b, w, h] = self.rect;
        x >= a && x < a + w && y >= b && y < b + h
    }
}
#[derive(Clone, Copy, Default)]
pub struct Screen {
    #[cfg(windows)]
    pub x: i32,
    #[cfg(windows)]
    pub y: i32,
    pub w: i32,
    pub h: i32,
}
pub struct Ui {
    pub cfg: Config,
    pub screens: Vec<Screen>,
    pub apps: Vec<Target>,
    page: usize,
    pub shortcuts: [Option<char>; 3],
    pointer: (i32, i32),
    reorder: Option<(usize, i32, i32)>,
    pending_delete: usize,
    history: Vec<(Vec<Preset>, usize)>,
    cursor: usize,
    pub hover: Action,
    pub drag: Option<Hit>,
    pub panel: Panel,
    pub input: Action,
    pub tab: usize,
    pub failed: bool,
    buffer: String,
    fresh: bool,
    hsv: [f32; 3],
    hits: Vec<Hit>,
    thumbs: Vec<(Design, Pixmap)>,
}
impl Ui {
    pub fn new(mut cfg: Config, screens: Vec<Screen>) -> Self {
        if cfg.screen >= screens.len() {
            cfg.screen = 0
        }
        let mut ui = Self {
            history: vec![(cfg.presets.clone(), cfg.selected)],
            cursor: 0,
            reorder: Option::None,
            pending_delete: 0,
            cfg,
            screens,
            apps: Vec::new(),
            page: 0,
            hover: None,
            drag: Option::None,
            shortcuts: [Option::None; 3],
            pointer: (-500, -500),
            panel: Panel::Main,
            input: None,
            tab: 0,
            failed: false,
            buffer: String::new(),
            fresh: false,
            hsv: [0.; 3],
            hits: vec![],
            thumbs: vec![],
        };
        ui.best_tab();
        ui
    }
    // Coalesce a whole pointer gesture into a single history entry.
    pub fn checkpoint(&mut self) {
        if self.drag.is_some() {
            return;
        }
        if self.history[self.cursor].0 == self.cfg.presets {
            self.history[self.cursor].1 = self.cfg.selected;
            return;
        }
        self.history.truncate(self.cursor + 1);
        self.history
            .push((self.cfg.presets.clone(), self.cfg.selected));
        if self.history.len() > 41 {
            self.history.remove(0);
        }
        self.cursor = self.history.len() - 1
    }
    fn history_step(&mut self, delta: isize) {
        self.checkpoint();
        self.cursor = self
            .cursor
            .saturating_add_signed(delta)
            .min(self.history.len() - 1);
        (self.cfg.presets, self.cfg.selected) = self.history[self.cursor].clone();
        self.best_tab()
    }
    pub fn press(&mut self, hit: Hit, x: i32, y: i32) {
        self.checkpoint();
        match hit.action {
            Select(i) => {
                self.finish_number();
                self.reorder = Some((i, y, y));
                self.drag = Some(hit)
            }
            Slide(_) | SV | Hue => {
                self.click(hit.action);
                self.drag = Some(hit);
                self.motion(x, y);
            }
            Block => {}
            a => self.click(a),
        }
    }
    fn drop_index(&self, y: i32) -> usize {
        ((y - 148 + 26) / 53).clamp(0, self.cfg.presets.len() as i32 - 1) as usize
    }
    pub fn release(&mut self, commit: bool) {
        self.drag = Option::None;
        if let Some((from, start, y)) = self.reorder.take()
            && commit
        {
            let to = self.drop_index(y);
            if (start - y).abs() < 4 {
                self.click(Select(from))
            } else if to != from {
                let p = self.cfg.presets.remove(from);
                self.cfg.presets.insert(to, p);
                let current = self.cfg.selected;
                self.cfg.selected = if current == from {
                    to
                } else if from < current && current <= to {
                    current - 1
                } else if to <= current && current < from {
                    current + 1
                } else {
                    current
                };
            }
        }
        self.checkpoint()
    }
    pub fn shortcut(&mut self, key: char) {
        if self.panel != Panel::Main || self.input != None || self.drag.is_some() {
            return;
        }
        match key {
            'z' => self.click(Undo),
            'y' => self.click(Redo),
            'd' => self.click(Add),
            'r' => self.click(Rename),
            'x' if self.cfg.presets.len() > 1 => self.click(Trash),
            '1'..='9' => {
                let i = key as usize - '1' as usize;
                if i < self.cfg.presets.len() {
                    self.click(Select(i))
                }
            }
            _ => {}
        }
    }
    fn best_tab(&mut self) {
        self.tab = self
            .cfg
            .current()
            .design
            .layers
            .iter()
            .position(|l| l.on)
            .unwrap_or(0)
            .min(2)
    }
    fn hit(&mut self, x: i32, y: i32, w: i32, h: i32, action: Action) -> bool {
        self.hits.push(Hit {
            rect: [x, y, w, h],
            action,
        });
        self.hover == action
    }
    pub fn at(&self, x: i32, y: i32) -> Hit {
        self.hits
            .iter()
            .rev()
            .copied()
            .find(|h| h.contains(x, y))
            .unwrap_or(Hit {
                rect: [0; 4],
                action: None,
            })
    }
    pub fn set_apps(&mut self, mut items: Vec<Target>) {
        items.sort_by_key(|a| (a.name.to_lowercase(), a.id.clone()));
        items.dedup_by(|a, b| a.id == b.id);
        self.page = 0;
        self.apps = items;
    }
    fn range(&self, k: usize) -> (i32, i32) {
        match k {
            8 => (0, 100),
            11 => (22, 100),
            9 | 10 => (-500, 500),
            _ => LIMITS[k],
        }
    }
    fn get(&self, k: usize) -> i32 {
        let d = &self.cfg.current().design;
        match k {
            8 => d.layers[self.tab].alpha,
            11 => self.cfg.tint,
            9 | 10 => self.cfg.offset[k - 9],
            _ => d.v[k],
        }
    }
    fn set(&mut self, k: usize, n: i32) {
        let (lo, hi) = self.range(k);
        let value = n.clamp(lo, hi);
        match k {
            8 => self.cfg.edit().layers[self.tab].alpha = value,
            11 => self.cfg.tint = value,
            9 | 10 => self.cfg.offset[k - 9] = value,
            _ => self.cfg.edit().v[k] = value,
        }
    }
    pub fn adjust(&mut self, k: usize, step: i32) {
        self.commit();
        self.set(k, self.get(k) + step);
    }
    fn begin(&mut self, a: Action, t: String) {
        self.buffer = t;
        self.input = a;
        self.fresh = true
    }
    pub fn finish_number(&mut self) {
        if matches!(self.input, Value(_)) {
            self.commit()
        }
    }
    fn commit(&mut self) {
        match self.input {
            Value(i) => {
                if let Ok(v) = self.buffer.parse() {
                    self.set(i, v)
                }
            }
            Hex => {
                if let Some(c) = self.hex() {
                    self.hsv = rgb(c)
                }
            }
            _ => {}
        }
        self.input = None;
    }
    fn hex(&self) -> Option<u32> {
        if self.buffer.len() != 6 {
            return Option::None;
        }
        u32::from_str_radix(&self.buffer, 16).ok()
    }
    pub fn type_char(&mut self, ch: char) {
        if self.input == None {
            return;
        }
        if ch == '\u{8}' {
            if self.fresh {
                self.buffer.clear()
            } else {
                self.buffer.pop();
            }
            self.fresh = false;
            return;
        }
        if ch.is_control() {
            return;
        }
        let len = if self.fresh {
            0
        } else {
            self.buffer.chars().count()
        };
        let allowed = match self.input {
            Rename => len < 18,
            Value(i) => len < 4 && (ch.is_ascii_digit() || i >= 9 && ch == '-' && len == 0),
            Hex => len < 6 && ch.is_ascii_hexdigit(),
            _ => false,
        };
        if allowed {
            if self.fresh {
                self.buffer.clear();
                self.fresh = false
            }
            self.buffer.push(ch);
            if self.input == Hex
                && let Some(c) = self.hex()
            {
                self.hsv = rgb(c)
            }
        }
    }
    pub fn enter(&mut self) {
        if matches!(self.input, Value(_)) {
            self.commit()
        } else if !matches!(self.panel, Panel::Main | Panel::Menu) {
            self.click(Confirm)
        }
    }
    pub fn escape(&mut self) {
        if matches!(self.input, Value(_)) {
            self.input = None
        } else {
            self.dismiss()
        }
    }
    fn dismiss(&mut self) {
        self.panel = Panel::Main;
        self.input = None;
        self.drag = Option::None;
        self.reorder = Option::None
    }
    pub fn click(&mut self, a: Action) {
        if a == Toggle {
            self.cfg.enabled ^= true;
            return;
        }
        if self.panel == Panel::Menu && !matches!(a, Background(_) | Select(_)) {
            self.dismiss();
            return;
        }
        if self.panel == Panel::Color && a == Confirm && self.input == Hex && self.hex().is_none() {
            return;
        }
        self.commit();
        match a {
            Select(i) => {
                self.dismiss();
                self.cfg.selected = i;
                self.best_tab()
            }

            Add if self.cfg.presets.len() < MAX => {
                let mut p = self.cfg.current().clone();
                p.name = format!("Custom {}", self.cfg.presets.len() + 1);
                p.original = p.design.clone();
                self.cfg.presets.push(p);
                self.cfg.selected = self.cfg.presets.len() - 1;
                self.click(Rename)
            }
            Rename => {
                self.panel = Panel::Name;
                self.begin(Rename, self.cfg.current().name.clone())
            }
            Trash | Remove(_) if self.cfg.presets.len() > 1 => {
                self.pending_delete = if let Remove(i) = a {
                    i
                } else {
                    self.cfg.selected
                };
                self.panel = Panel::Delete
            }
            Undo => self.history_step(-1),
            Redo => self.history_step(1),
            Reset => self.panel = Panel::Revert,
            Settings => self.panel = Panel::DisplayOptions,
            #[cfg(windows)]
            Frost => self.cfg.frost ^= true,
            Scope => {
                self.page = 0;
                self.panel = Panel::Apps
            }
            Refresh => self.page = 0,
            Page(step) => {
                self.page = (self.page as i32 + step)
                    .clamp(0, self.apps.len().saturating_sub(1) as i32 / 6)
                    as usize
            }
            Global => {
                self.cfg.target = Option::None;
                self.dismiss()
            }
            Pick(i) if i < self.apps.len() => {
                self.cfg.target = Some(self.apps[i].clone());
                self.dismiss()
            }
            Close => self.dismiss(),
            Confirm => {
                match self.panel {
                    Panel::Name => {
                        if self.buffer.trim().is_empty() {
                            self.begin(Rename, self.cfg.current().name.clone());
                            return;
                        }
                        self.cfg.presets[self.cfg.selected].name = self.buffer.trim().into()
                    }
                    Panel::Delete if self.cfg.presets.len() > 1 => {
                        self.cfg.presets.remove(self.pending_delete);
                        if self.cfg.selected > self.pending_delete {
                            self.cfg.selected -= 1
                        } else if self.cfg.selected == self.pending_delete {
                            self.cfg.selected = self.cfg.selected.min(self.cfg.presets.len() - 1);
                            self.best_tab()
                        }
                    }
                    Panel::Revert => {
                        *self.cfg.edit() = self.cfg.current().original.clone();
                        self.best_tab()
                    }
                    Panel::Color => {
                        let [h, s, v] = self.hsv;
                        self.cfg.edit().layers[self.tab].rgb = hsv(h, s, v)
                    }
                    _ => {}
                }
                self.dismiss()
            }
            Scene => self.panel = Panel::Menu,
            Background(i) => {
                self.cfg.scene = i;
                self.dismiss()
            }
            Zoom(step) => self.cfg.zoom = (self.cfg.zoom + step).clamp(1, 4),
            Tab(i) => self.tab = i,
            Layer => self.cfg.edit().layers[self.tab].on ^= true,
            Value(i) => self.begin(a, self.get(i).to_string()),
            Swatch(i) => self.cfg.edit().layers[self.tab].rgb = PALETTE[i],
            Shape(i) => self.cfg.edit().layers[self.tab].shape = i,
            Arm(mask) => {
                if self.cfg.current().design.arms != mask {
                    self.cfg.edit().arms ^= mask
                }
            }
            Picker => {
                self.panel = Panel::Color;
                self.hsv = rgb(self.cfg.current().design.layers[self.tab].rgb);
                self.click(Hex)
            }
            Hex => {
                let [h, s, v] = self.hsv;
                self.begin(Hex, format!("{:06X}", hsv(h, s, v)))
            }
            Display(step) => {
                self.cfg.screen =
                    (self.cfg.screen as i32 + step).rem_euclid(self.screens.len() as i32) as usize
            }
            Center => self.cfg.offset = [0, 0],
            _ => {}
        }
    }
    pub fn motion(&mut self, x: i32, y: i32) -> bool {
        if let Some((_, _, last)) = self.reorder.as_mut() {
            let changed = *last != y;
            *last = y;
            return changed;
        }
        if let Some(hit) = self.drag {
            let [a, b, w, h] = hit.rect;
            let fx = ((x - a) as f32 / w as f32).clamp(0., 1.);
            let fy = ((y - b) as f32 / h as f32).clamp(0., 1.);
            match hit.action {
                Slide(k) => {
                    let (lo, hi) = self.range(k);
                    self.set(k, lo + (fx * (hi - lo) as f32).round() as i32)
                }
                Hue => self.hsv[0] = fx,
                SV => {
                    self.hsv[1] = fx;
                    self.hsv[2] = 1. - fy
                }
                _ => {}
            }
            true
        } else {
            let a = self.at(x, y).action;
            let lit = matches!(
                a,
                Scope | Zoom(_) | Scene | Tab(_) | Select(_) | Toggle | Layer | Shape(_) | Settings
            );
            let changed = self.hover != a
                || (lit && ((x - self.pointer.0).abs() + (y - self.pointer.1).abs() >= 5));
            if changed {
                self.pointer = (x, y);
            }
            self.hover = a;
            changed
        }
    }
    fn toggle(&mut self, g: &mut Canvas, x: i32, y: i32, on: bool, a: Action) {
        let hover = self.hit(x - 4, y - 16, 50, 32, a);
        g.rect(
            x,
            y - 12,
            42,
            24,
            12,
            if on {
                if hover { 0x399cff } else { 0x1482ff }
            } else if hover {
                0x656877
            } else {
                0x505260
            },
        );
        g.dot(x + if on { 30 } else { 12 }, y, 10, WHITE)
    }
    fn slider(&mut self, g: &mut Canvas, x: i32, y: i32, w: i32, label: &str, k: usize) {
        let v = self.get(k);
        let (lo, hi) = self.range(k);
        let start = x + 96;
        let end = x + w - 76;
        let pos = start + ((end - start) * (v - lo) + (hi - lo) / 2) / (hi - lo);
        let active = self.hit(start, y - 15, end - start, 30, Slide(k));
        g.text(x, y, label, 15, 0, INK);
        g.rect(start, y - 2, end - start, 4, 2, 0x50535f);
        g.rect(start, y - 2, pos - start, 4, 2, BLUE);
        g.translucent(pos - 11, y - 9, 22, 22, 11, 0, 19);
        g.glass(
            [pos - 11, y - 11, 22, 22],
            11,
            if active { 0x98d4ff } else { 0xdde8ff },
            0.84,
        );
        let x = x + w - 56;
        let hover = self.hit(x, y - 15, 56, 30, Value(k));
        let edit = self.input == Value(k);
        g.rect(
            x,
            y - 15,
            56,
            30,
            8,
            if edit {
                0x141724
            } else if hover {
                0x3d4353
            } else {
                0x343742
            },
        );
        if edit {
            g.border(x, y - 15, 56, 30, 8, BLUE)
        }
        let unit = match k {
            3 => "°",
            8 | 11 => "%",
            _ => " px",
        };
        let t = if edit {
            self.buffer.clone()
        } else {
            format!("{v}{unit}")
        };
        g.center(
            x + 28,
            y,
            &t,
            if t.len() > 6 { 12 } else { 14 },
            1,
            if edit { BLUE } else { INK },
        );
    }
    fn sidebar(&mut self, g: &mut Canvas) {
        g.translucent(0, 0, 224, H, 22, 0x293142, 48);
        g.rect(223, 0, 1, H, 0, 0x353b4b);
        g.logo(23, 21);
        g.text(72, 40, "Pinpoint", 23, 2, INK);
        g.text(24, 99, "Presets", 16, 1, MUTED);
        if self.cfg.presets.len() < MAX {
            if self.hit(171, 84, 32, 30, Add) {
                g.rect(171, 84, 32, 30, 8, 0x354156)
            }
            g.icon(187, 99, "plus", BLUE);
        } else {
            g.text(159, 99, "9 / 9", 13, 1, MUTED)
        }
        for i in 0..self.cfg.presets.len() {
            let y = 148 + i as i32 * 53;
            let chosen = i == self.cfg.selected;
            let dragging = self
                .reorder
                .filter(|(_, start, end)| (start - end).abs() >= 4);
            let hover = self.hit(12, y - 24, 199, 48, Select(i));
            if chosen {
                g.glass([12, y - 24, 199, 48], 16, 0x177ee1, 0.52)
            } else if hover {
                g.translucent(12, y - 24, 199, 48, 16, WHITE, 19)
            }
            let p = &self.cfg.presets[i];
            g.rect(22, y - 17, 34, 34, 9, 0x11151e);
            g.border(22, y - 17, 34, 34, 9, 0x393e4a);
            if self.thumbs.len() <= i {
                self.thumbs.push((p.design.clone(), p.design.raster()))
            }
            if self.thumbs[i].0 != p.design {
                self.thumbs[i] = (p.design.clone(), p.design.raster())
            }
            let pix = &self.thumbs[i].1;
            g.reticle(pix, 39, y, g.s * (28. / pix.width() as f32).min(1.5));
            let mut t = p.name.clone();
            let max_name = if self.cfg.presets.len() > 1 { 78 } else { 105 };
            if g.width(&t, 15, 1) > max_name {
                while g.width(&t, 15, 1) > max_name - 15 {
                    t.pop();
                }
                t.push('…')
            }
            g.text(68, y, &t, 15, 1, if chosen { WHITE } else { INK });
            if dragging.is_none() && self.cfg.presets.len() > 1 {
                let hot = self.hit(146, y - 17, 30, 34, Remove(i));
                if hot {
                    g.dot(161, y, 14, 0x632837)
                }
                g.icon(
                    161,
                    y,
                    "trash",
                    if hot {
                        0xff8090
                    } else if hover || chosen {
                        0xc4d8f2
                    } else {
                        0x77809a
                    },
                );
            }
            {
                for dx in [-2, 2] {
                    for dy in [-5, 0, 5] {
                        g.dot(
                            188 + dx,
                            y + dy,
                            1,
                            if chosen { 0xbadaff } else { 0x838b9d },
                        )
                    }
                }
            }
            if dragging.is_some_and(|(from, _, _)| from == i) {
                g.translucent(12, y - 24, 199, 48, 16, 0x11151e, 174)
            }
        }
        if let Some((from, start, y)) = self
            .reorder
            .filter(|(_, start, end)| (start - end).abs() >= 4)
        {
            let to = self.drop_index(y);
            let line = 148 + to as i32 * 53 + if to > from { 26 } else { -27 };
            g.rect(15, line - 1, 194, 3, 1, BLUE);
            g.dot(15, line, 4, BLUE);
            let yy = (148 + from as i32 * 53 + y - start).clamp(125, 578);
            g.translucent(16, yy - 21, 199, 51, 17, 0, 130);
            g.glass([15, yy - 24, 199, 48], 16, 0x234f81, 0.93);
            let pix = &self.thumbs[from].1;
            g.reticle(pix, 42, yy, g.s * (28. / pix.width() as f32).min(1.5));
            let mut name = self.cfg.presets[from].name.clone();
            while g.width(&name, 15, 1) > 128 {
                name.pop();
            }
            g.text(68, yy, &name, 15, 1, WHITE);
        }
        g.rect(22, 608, 179, 1, 0, 0x373d49);
        g.text(23, 635, "Toggle overlay", 13, 1, MUTED);
        g.text(
            23,
            657,
            &self.shortcuts[0]
                .map(shortcut_label)
                .unwrap_or_else(|| "Shortcut unavailable".into()),
            14,
            1,
            INK,
        );
        if self.hit(12, 678, 199, 42, Settings) {
            g.rect(12, 678, 199, 42, 10, 0x353c4e)
        }
        g.icon(34, 699, "tune", MUTED);
        g.text(54, 699, "Settings", 15, 1, INK);
        g.icon(188, 699, "next", MUTED)
    }
    fn header(&mut self, g: &mut Canvas) {
        let mut name = self.cfg.current().name.clone();
        if g.width(&name, 28, 2) > 206 {
            while g.width(&name, 28, 2) > 177 {
                name.pop();
            }
            name.push('…')
        }
        let end = 256 + g.width(&name, 28, 2);
        if self.hit(253, 16, end - 210, 48, Rename) {
            g.dot(end + 23, 41, 15, 0x333847)
        }
        g.text(256, 40, &name, 28, 2, INK);
        g.icon(end + 23, 41, "edit", MUTED);
        if self.cfg.presets.len() > 1 {
            let hot = self.hit(end + 42, 24, 32, 32, Trash);
            g.icon(end + 58, 40, "trash", if hot { 0xe73949 } else { MUTED })
        }
        let hot = self.hit(546, 21, 229, 38, Scope);
        g.glass(
            [546, 21, 229, 38],
            19,
            if hot { 0x405976 } else { 0x212e47 },
            0.60,
        );
        let mut target = if let Some(t) = &self.cfg.target {
            t.name.clone()
        } else {
            format!("Global  ·  Display {}", self.cfg.screen + 1)
        };
        if g.width(&target, 15, 1) > 155 {
            while g.width(&target, 15, 1) > 138 {
                target.pop();
            }
            target.push('…')
        }
        g.icon(
            569,
            40,
            if self.cfg.target.is_some() {
                "window"
            } else {
                "screen"
            },
            0x9bd5ff,
        );
        g.text(589, 40, &target, 15, 1, INK);
        g.icon(754, 40, "down", MUTED);
        g.text(802, 40, "Overlay", 15, 1, INK);
        self.toggle(g, 873, 40, self.cfg.enabled, Toggle);
        g.rect(941, 28, 1, 24, 0, EDGE);
        for (x, a, ic) in [(979, Minimize, "minus"), (1032, Quit, "x")] {
            let hot = self.hit(x - 21, 20, 42, 40, a);
            if hot {
                g.rect(
                    x - 21,
                    20,
                    42,
                    40,
                    9,
                    if a == Quit { 0xf14850 } else { 0x333847 },
                )
            }
            g.icon(x, 40, ic, if hot && a == Quit { WHITE } else { INK })
        }
        g.preview(self.cfg.scene);
        let pix = &self.thumbs[self.cfg.selected].1;
        let z = self.cfg.zoom;
        let scale = (z as f32).min(244. * g.s / pix.height() as f32);
        g.reticle(pix, 652, 216, scale);
        let hot = self.hit(272, 302, 128, 34, Scene);
        g.glass(
            [272, 302, 128, 34],
            17,
            0x263855,
            if hot { 0.32 } else { 0.46 },
        );
        g.icon(
            292,
            319,
            if self.cfg.scene == 0 {
                "grid"
            } else {
                "mountain"
            },
            WHITE,
        );
        g.text(310, 319, SCENES[self.cfg.scene], 14, 1, WHITE);
        g.icon(382, 320, "down", WHITE);
        g.glass([906, 302, 126, 34], 17, 0x251e44, 0.42);
        for (x, step, icon) in [(925, -1, "minus"), (1013, 1, "plus")] {
            if self.hit(x - 16, 304, 32, 30, Zoom(step)) {
                g.translucent(x - 15, 305, 30, 28, 8, WHITE, 38)
            }
            g.icon(
                x,
                319,
                icon,
                if (1..=4).contains(&(z + step)) {
                    WHITE
                } else {
                    0xa2a3ae
                },
            )
        }
        let t = if scale == z as f32 {
            format!("{z}×")
        } else {
            "Fit".into()
        };
        g.center(969, 319, &t, 14, 1, WHITE);
    }
    pub fn draw(&mut self, g: &mut Canvas) {
        self.hits.clear();
        g.set_tint(self.cfg.tint);
        g.clear();
        g.pointer = self.pointer;
        self.hit(0, 0, W, 78, Move);
        self.sidebar(g);
        self.header(g);
        g.glass([256, 373, 508, 41], 21, 0x151927, 0.65);
        let names = ["Lines", "Dot", "Ring", "Outline"];
        for i in 0..4 {
            let x = 259 + i as i32 * 125;
            let hot = self.hit(x, 376, 125, 35, Tab(i));
            if self.tab == i {
                g.glass([x, 376, 125, 35], 18, 0x667ca7, 0.54)
            } else if hot {
                g.rect(x, 376, 125, 35, 18, 0x343949)
            }
            let c = if i == self.tab { INK } else { MUTED };
            let t = x + 63 - (g.width(names[i], 15, 1) + 26) / 2;
            g.icon(
                t + 8,
                394,
                ["cross", "dot", "ring", "outline"][i],
                if i == self.tab { BLUE } else { c },
            );
            g.text(t + 25, 394, names[i], 15, 1, c)
        }
        for (x, a, ic, enabled) in [
            (850, Undo, "undo", self.cursor > 0),
            (899, Redo, "redo", self.cursor + 1 < self.history.len()),
        ] {
            if enabled && self.hit(x - 20, 375, 40, 37, a) {
                g.glass([x - 20, 375, 40, 37], 18, 0x3c465e, 0.6)
            }
            g.icon(x, 394, ic, if enabled { INK } else { 0x646a7d })
        }
        if self.hit(947, 375, 101, 37, Reset) {
            g.rect(947, 375, 101, 37, 9, 0x343744)
        }
        g.icon(975, 394, "reset", MUTED);
        g.text(992, 394, "Reset", 15, 1, MUTED);
        let tab = self.tab;
        let layer = self.cfg.current().design.layers[tab];
        g.text(
            279,
            462,
            ["Crosshair lines", "Center dot", "Outer ring", "Outline"][tab],
            17,
            1,
            INK,
        );
        self.toggle(g, 579, 462, layer.on, Layer);
        g.rect(279, 489, 342, 1, 0, EDGE);
        let params: &[(usize, &str)] = match tab {
            0 => &[(0, "Length"), (1, "Thickness"), (2, "Gap"), (3, "Rotation")],
            1 => &[(4, "Diameter")],
            2 => &[(5, "Radius"), (6, "Thickness")],
            _ => &[(7, "Thickness")],
        };
        for (idx, &(k, label)) in params.iter().enumerate() {
            self.slider(g, 279, 522 + idx as i32 * 48, 342, label, k)
        }
        if tab != 0 {
            let y = if tab == 2 { 645 } else { 602 };
            let (title, sub) = match tab {
                1 => ("Center dot", "Add a precise point at the center."),
                2 => ("Outer ring", "Frame the center with a separate shape."),
                _ => ("Edge contrast", "Outline all visible layers in one color."),
            };
            g.rect(279, y - 32, 342, 65, 11, 0x303342);
            g.text(293, y - 11, title, 14, 1, MUTED);
            g.text(293, y + 11, sub, 14, 0, MUTED)
        }
        g.text(683, 462, "Color", 17, 1, INK);
        if self.hit(913, 447, 112, 30, Picker) {
            g.rect(913, 447, 112, 30, 8, 0x3d4353)
        } else {
            g.rect(913, 447, 112, 30, 8, 0x343744)
        }
        g.rect(923, 454, 16, 16, 5, layer.rgb);
        g.border(923, 454, 16, 16, 5, 0x70727d);
        g.text(946, 462, &format!("#{:06X}", layer.rgb), 14, 1, INK);
        for (i, c) in PALETTE.iter().copied().enumerate() {
            let x = 699 + i as i32 * 44;
            let hot = self.hit(x - 19, 486, 38, 38, Swatch(i));
            g.dot(x, 505, 14, c);
            if i == 1 {
                g.circle(x, 505, 14, 1.3, 0x606572)
            }
            if layer.rgb == c || hot {
                g.circle(x, 505, 17, 2., if c == layer.rgb { BLUE } else { 0xbec5ce })
            }
        }
        if self.hit(989, 486, 38, 38, Picker) || !PALETTE.contains(&layer.rgb) {
            g.circle(1007, 505, 17, 2., BLUE)
        }
        g.spectrum(1007, 505, 13);
        self.slider(g, 683, 551, 342, "Opacity", 8);
        g.rect(683, 582, 342, 1, 0, EDGE);
        if tab < 3 {
            g.text(
                683,
                616,
                if tab == 0 { "Line ends" } else { "Shape" },
                15,
                0,
                INK,
            );
            let shapes: &[&str] = if tab == 0 {
                &["Flat", "Round"]
            } else {
                &["Circle", "Square", "Diamond"]
            };
            let width = 246 / shapes.len() as i32;
            g.rect(779, 598, 246, 36, 18, 0x17191f);
            for (i, label) in shapes.iter().enumerate() {
                let x = 779 + width * i as i32;
                let hot = self.hit(x, 598, width, 36, Shape(i));
                let on = i == layer.shape;
                if on || hot {
                    g.glass(
                        [x + 3, 601, width - 6, 30],
                        15,
                        if on { 0x535869 } else { 0x303443 },
                        0.7,
                    )
                }
                g.center(
                    x + width / 2,
                    616,
                    label,
                    14,
                    1,
                    if on { INK } else { MUTED },
                )
            }
            if tab == 0 {
                g.text(683, 666, "Arms", 15, 0, INK);
                for (i, (a, b, mask)) in [(-1, 0, 8), (0, -1, 1), (0, 1, 4), (1, 0, 2)]
                    .into_iter()
                    .enumerate()
                {
                    let x = 806 + 64 * i as i32;
                    let hot = self.hit(x - 27, 650, 54, 32, Arm(mask));
                    let on = self.cfg.current().design.arms & mask != 0;
                    g.glass(
                        [x - 27, 650, 54, 32],
                        15,
                        if on { 0x21568c } else { 0x333541 },
                        0.62,
                    );
                    if hot {
                        g.border(x - 27, 650, 54, 32, 8, BLUE)
                    }
                    let c = if on { BLUE } else { 0xaab0bc };
                    g.line(
                        &[(x - a * 6, 666 - b * 6), (x + a * 6, 666 + b * 6)],
                        1.8,
                        c,
                    );
                    g.line(
                        &[
                            (x + a * 2 + b * 4, 666 + b * 2 + a * 4),
                            (x + a * 6, 666 + b * 6),
                            (x + a * 2 - b * 4, 666 + b * 2 - a * 4),
                        ],
                        1.8,
                        c,
                    )
                }
            }
        } else {
            g.text(683, 617, "For busy backgrounds", 15, 1, INK);
            g.text(
                683,
                646,
                "Try a dark outline around a bright reticle.",
                14,
                0,
                MUTED,
            )
        }
        if self.failed {
            g.text(256, 716, "Unable to save settings", 13, 1, 0xd62d45)
        } else if !self.cfg.current().design.layers[..3]
            .iter()
            .any(|l| l.on && l.alpha > 0)
        {
            g.text(
                256,
                716,
                "Enable lines, dot or ring to make the crosshair visible.",
                13,
                1,
                MUTED,
            )
        }
        self.modal(g);
        g.round_window();
    }

    #[allow(clippy::too_many_arguments)]
    fn button(
        &mut self,
        g: &mut Canvas,
        x: i32,
        y: i32,
        w: i32,
        t: &str,
        a: Action,
        primary: bool,
    ) {
        let hover = self.hit(x, y, w, 38, a);
        let c = if !primary {
            if hover { 0x434857 } else { 0x353946 }
        } else if self.panel == Panel::Delete {
            if hover { 0xdb2635 } else { 0xed3b48 }
        } else if hover {
            0x006be0
        } else {
            BLUE
        };
        g.glass(
            [x, y, w, 38],
            19,
            if c == BLUE { 0x1174ec } else { c },
            0.91,
        );
        g.center(
            x + w / 2,
            y + 19,
            t,
            15,
            1,
            if primary { WHITE } else { INK },
        );
    }
    fn modal(&mut self, g: &mut Canvas) {
        if self.panel == Panel::Main {
            return;
        }
        self.hits.clear();
        self.hit(0, 0, W, H, Close);
        if self.panel == Panel::Menu {
            g.glass([272, 121, 156, 175], 20, 0x10131e, 0.84);
            for (i, t) in SCENES.iter().enumerate() {
                let y = 145 + i as i32 * 42;
                if self.hit(277, y - 19, 146, 38, Background(i)) {
                    g.translucent(277, y - 19, 146, 38, 10, WHITE, 38)
                }
                g.text(290, y, t, 15, 1, WHITE);
                if self.cfg.scene == i {
                    g.icon(403, y, "check", WHITE)
                }
            }
            return;
        }
        let (title, h, button) = match self.panel {
            Panel::DisplayOptions => ("Settings", 546, "Done"),
            Panel::Apps => ("Show crosshair", 554, "Close"),
            Panel::Name => ("Rename preset", 216, "Save"),
            Panel::Color => ("Custom color", 422, "Apply"),
            Panel::Delete => ("Delete preset?", 212, "Delete"),
            Panel::Revert => ("Reset preset?", 212, "Reset"),
            _ => return,
        };
        let y = (H - h) / 2;
        g.translucent(
            0,
            0,
            W,
            H,
            0,
            0x05060d,
            if self.panel == Panel::DisplayOptions {
                56
            } else {
                140
            },
        );
        self.hit(306, y, 468, h, Block);
        g.translucent(302, y + 2, 476, h + 6, 25, 0, 19);
        g.glass([306, y, 468, h], 32, 0x191d29, 0.93);
        g.text(334, y + 39, title, 23, 2, INK);
        match self.panel {
            Panel::Apps => {
                let global = self.cfg.target.is_none();
                let hover = self.hit(332, y + 71, 416, 58, Global);
                g.glass(
                    [332, y + 71, 416, 58],
                    19,
                    if global {
                        0x195d9e
                    } else if hover {
                        0x414b63
                    } else {
                        0x2d3243
                    },
                    0.79,
                );
                g.icon(357, y + 100, "screen", INK);
                g.text(
                    381,
                    y + 89,
                    &format!("Global  ·  Display {}", self.cfg.screen + 1),
                    16,
                    1,
                    INK,
                );
                g.text(
                    381,
                    y + 111,
                    "Always on the selected monitor",
                    14,
                    0,
                    0xd4e1f4,
                );
                if global {
                    g.icon(722, y + 100, "check", WHITE)
                }
                g.text(335, y + 161, "Only while an app is in front", 16, 1, INK);
                if self.hit(643, y + 142, 103, 36, Refresh) {
                    g.translucent(643, y + 142, 103, 36, 16, WHITE, 20)
                }
                g.icon(662, y + 160, "reset", BLUE);
                g.text(679, y + 160, "Refresh", 14, 1, BLUE);
                if self.apps.is_empty() {
                    g.center(540, y + 264, "No running apps found", 16, 1, INK);
                    g.center(
                        540,
                        y + 296,
                        "Open a game or app, then click Refresh.",
                        14,
                        0,
                        MUTED,
                    )
                }
                for row in 0..6 {
                    let i = self.page * 6 + row;
                    if i >= self.apps.len() {
                        break;
                    }
                    let yy = y + 202 + row as i32 * 42;
                    let hot = self.hit(332, yy - 20, 416, 40, Pick(i));
                    let item = &self.apps[i];
                    let selected = self.cfg.target.as_ref().is_some_and(|t| t.id == item.id);
                    if selected || hot {
                        g.translucent(
                            332,
                            yy - 20,
                            416,
                            40,
                            13,
                            if selected { BLUE } else { WHITE },
                            if selected { 62 } else { 22 },
                        )
                    }
                    g.icon(355, yy, "window", if selected { BLUE } else { MUTED });
                    let mut name = item.name.clone();
                    if g.width(&name, 15, 1) > 315 {
                        while g.width(&name, 15, 1) > 298 {
                            name.pop();
                        }
                        name.push('…')
                    }
                    g.text(380, yy, &name, 15, 1, INK);
                    if selected {
                        g.icon(722, yy, "check", BLUE)
                    }
                }
                g.rect(334, y + 444, 412, 1, 0, EDGE);
                g.text(
                    335,
                    y + 465,
                    "The crosshair follows the active window’s center.",
                    14,
                    0,
                    MUTED,
                );
                let pages = self.apps.len().div_ceil(6).max(1);
                if pages > 1 {
                    for (xx, step) in [(352, -1), (486, 1)] {
                        let enabled = if step < 0 {
                            self.page > 0
                        } else {
                            self.page + 1 < pages
                        };
                        if enabled && self.hit(xx - 19, y + 492, 38, 38, Page(step)) {
                            g.dot(xx, y + 511, 17, 0x364459)
                        }
                        g.line(
                            &[
                                (xx - step * 2, y + 506),
                                (xx + step * 3, y + 511),
                                (xx - step * 2, y + 516),
                            ],
                            1.8,
                            if enabled { BLUE } else { MUTED },
                        );
                    }
                    g.center(
                        419,
                        y + 512,
                        &format!("{} / {}", self.page + 1, pages),
                        15,
                        1,
                        INK,
                    )
                }
            }
            Panel::DisplayOptions => {
                #[cfg(windows)]
                {
                    g.text(611, y + 40, "Frost blur", 15, 1, MUTED);
                    self.toggle(g, 704, y + 40, self.cfg.frost, Frost);
                }
                let m = self.screens[self.cfg.screen];
                g.text(334, y + 96, "Global", 15, 1, INK);
                g.rect(427, y + 76, 319, 40, 9, 0x171a24);
                g.center(
                    587,
                    y + 96,
                    &format!("{}     {} × {}", self.cfg.screen + 1, m.w, m.h),
                    15,
                    1,
                    INK,
                );
                for (x, a) in [(449, -1), (724, 1)] {
                    let active = self.screens.len() > 1;
                    if active && self.hit(x - 18, y + 77, 36, 38, Display(a)) {
                        g.dot(x, y + 96, 16, 0x334564)
                    }
                    g.line(
                        &[
                            (x - 2 * a, y + 91),
                            (x + 3 * a, y + 96),
                            (x - 2 * a, y + 101),
                        ],
                        1.8,
                        if active { BLUE } else { 0xb8bfca },
                    )
                }
                self.slider(g, 334, y + 155, 412, "Offset X", 9);
                self.slider(g, 334, y + 203, 412, "Offset Y", 10);
                self.slider(g, 334, y + 253, 412, "Glass tint", 11);
                g.rect(334, y + 294, 412, 1, 0, EDGE);
                g.text(334, y + 323, "Global shortcuts", 17, 1, INK);
                for (i, name) in ["Toggle overlay", "Next preset", "Show or minimize editor"]
                    .iter()
                    .enumerate()
                {
                    let yy = y + 358 + i as i32 * 33;
                    g.text(334, yy, name, 15, 0, INK);
                    let t = if let Some(key) = self.shortcuts[i] {
                        shortcut_label(key)
                    } else {
                        "Unavailable".into()
                    };
                    g.center(678, yy, &t, 14, 1, MUTED)
                }
                g.text(
                    334,
                    y + 459,
                    "Minimize to play. Closing Pinpoint stops the overlay.",
                    14,
                    0,
                    MUTED,
                );
                self.button(g, 334, y + h - 61, 145, "Center overlay", Center, false);
            }
            Panel::Name => {
                g.rect(334, y + 78, 412, 47, 10, 0x151a24);
                g.border(334, y + 78, 412, 47, 10, BLUE);
                g.text(
                    348,
                    y + 101,
                    &self.buffer,
                    17,
                    1,
                    if self.fresh { BLUE } else { INK },
                );
                if !self.fresh {
                    g.rect(350 + g.width(&self.buffer, 17, 1), y + 90, 1, 22, 0, BLUE)
                }
            }
            Panel::Color => {
                let [h, s, v] = self.hsv;
                let x = 334;
                let top = y + 76;
                let scale = g.s;
                let stride = g.pix.width() as usize;
                let data = g.pix.data_mut();
                for j in 0..(224. * scale) as usize {
                    let dy = j as f32 / scale;
                    if (178.0..204.0).contains(&dy) {
                        continue;
                    }
                    for i in 0..(412. * scale) as usize {
                        let fx = i as f32 / (412. * scale);
                        let c = if dy < 178. {
                            hsv(h, fx, 1. - dy / 178.)
                        } else {
                            hsv(fx, 1., 1.)
                        };
                        let idx = (((top as f32 * scale) as usize + j) * stride
                            + (x as f32 * scale) as usize
                            + i)
                            * 4;
                        data[idx + 3] = 255;
                        data[idx..idx + 3].copy_from_slice(&[
                            (c >> 16) as u8,
                            (c >> 8) as u8,
                            c as u8,
                        ])
                    }
                }
                self.hit(x, top, 412, 178, SV);
                self.hit(x, top + 202, 412, 24, Hue);
                for (px, py) in [
                    (x + (s * 412.) as i32, top + ((1. - v) * 178.) as i32),
                    (x + (h * 412.) as i32, top + 214),
                ] {
                    g.circle(px, py, 8, 2., 0x10141b);
                    g.circle(px, py, 7, 2., WHITE)
                }
                g.rect(x, y + 317, 32, 28, 8, hsv(h, s, v));
                g.border(x, y + 317, 32, 28, 8, EDGE);
                g.text(378, y + 331, "Hex color", 15, 1, INK);
                self.hit(593, y + 312, 153, 38, Hex);
                g.rect(593, y + 312, 153, 38, 9, 0x171a24);
                let edit = self.input == Hex;
                if edit {
                    g.border(
                        593,
                        y + 312,
                        153,
                        38,
                        9,
                        if self.hex().is_some() { BLUE } else { 0xd43043 },
                    )
                }
                let value = if edit {
                    self.buffer.clone()
                } else {
                    format!("{:06X}", hsv(h, s, v))
                };
                g.center(669, y + 331, &format!("#{value}"), 16, 1, INK)
            }
            Panel::Delete | Panel::Revert => {
                g.text(
                    334,
                    y + 88,
                    if self.panel == Panel::Delete {
                        &self.cfg.presets[self.pending_delete].name
                    } else {
                        &self.cfg.current().name
                    },
                    17,
                    1,
                    INK,
                );
                g.text(
                    334,
                    y + 115,
                    if self.panel == Panel::Delete {
                        "You can undo this until you close Pinpoint."
                    } else {
                        "Restore the design saved when this preset was created."
                    },
                    15,
                    0,
                    MUTED,
                );
            }
            _ => {}
        }
        if !matches!(self.panel, Panel::DisplayOptions | Panel::Apps) {
            self.button(g, 510, y + h - 61, 110, "Cancel", Close, false)
        }
        self.button(g, 636, y + h - 61, 110, button, Confirm, true)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn ui() -> Ui {
        Ui::new(Config::default(), vec![Screen::default()])
    }
    #[test]
    fn editor_views() {
        let mut u = ui();
        u.screens[0] = Screen {
            w: 2560,
            h: 1440,
            #[cfg(windows)]
            x: 0,
            #[cfg(windows)]
            y: 0,
        };
        u.set_apps(vec![
            Target {
                id: "example".into(),
                name: "Example game".into(),
            },
            Target {
                id: "other".into(),
                name: "Second app".into(),
            },
        ]);
        u.shortcuts = [Some('X'), Some('N'), Some('E')];
        let mut g = Canvas::new(1.);
        for (name, action) in [
            ("Pinpoint", None),
            ("settings", Settings),
            ("apps", Scope),
            ("picker", Picker),
            ("ring", Tab(2)),
            ("dot", Tab(1)),
            ("outline", Tab(3)),
        ] {
            u.escape();
            u.click(action);
            u.draw(&mut g);
            assert!(
                g.pix.pixels().iter().all(|p| p.red() <= p.alpha()
                    && p.green() <= p.alpha()
                    && p.blue() <= p.alpha())
            );
            assert!(
                g.pix
                    .pixels()
                    .iter()
                    .any(|p| p.alpha() > 0 && p.alpha() < 245)
            );
            if let Some(dir) = std::env::var_os("PINPOINT_PREVIEWS") {
                g.pix
                    .save_png(std::path::PathBuf::from(dir).join(format!("{name}.png")))
                    .unwrap();
            }
        }
    }
    #[test]
    fn reorder_and_undo() {
        let mut u = ui();
        let initial = u.cfg.presets.clone();
        let hit = Hit {
            rect: [0; 4],
            action: Select(0),
        };
        u.press(hit, 187, 148);
        u.motion(187, 307);
        u.release(true);
        assert_eq!(u.cfg.selected, 3);
        assert_eq!(u.cfg.current().name, "Classic");
        assert_eq!(u.cfg.presets[0].name, "Pinprick");
        u.shortcut('z');
        assert!(u.cfg.presets == initial);
        u.shortcut('y');
        assert_eq!(u.cfg.selected, 3);
        u.press(
            Hit {
                action: Select(4),
                ..hit
            },
            187,
            360,
        );
        u.motion(187, 148);
        u.release(true);
        assert_eq!(u.cfg.selected, 4);
        assert_eq!(u.cfg.presets[0].name, "Tactical");
        assert_eq!(u.cfg.current().name, "Classic");
    }
    #[test]
    fn cancelled_drag_and_delete() {
        let mut u = ui();
        let initial = u.cfg.presets.clone();
        u.press(
            Hit {
                action: Select(2),
                rect: [0; 4],
            },
            60,
            254,
        );
        u.motion(60, 0);
        u.release(false);
        assert!(u.cfg.presets == initial);
        u.click(Select(3));
        u.checkpoint();
        u.click(Remove(1));
        u.escape();
        assert!(u.cfg.presets == initial);
        u.click(Remove(1));
        u.enter();
        u.checkpoint();
        assert_eq!(u.cfg.selected, 2);
        assert_eq!(u.cfg.current().name, "Split");
        u.shortcut('z');
        assert!(u.cfg.presets == initial);
        for _ in 0..10 {
            u.click(Trash);
            u.enter();
            u.checkpoint();
        }
        assert_eq!(u.cfg.presets.len(), 1);
    }
    #[test]
    fn drag_slider_is_one_undo_step() {
        let mut u = ui();
        let d = u.cfg.current().design.clone();
        u.press(
            Hit {
                action: Slide(0),
                rect: [0, 0, 100, 10],
            },
            1,
            5,
        );
        for x in 2..101 {
            u.motion(x, 5);
            u.checkpoint();
        }
        u.release(true);
        assert_eq!(u.cfg.current().design.v[0], 40);
        u.shortcut('z');
        assert_eq!(u.cfg.current().design, d);
        u.click(Swatch(1));
        u.checkpoint();
        u.shortcut('y');
        assert_eq!(u.cfg.current().design.v[0], 8)
    }
    #[test]
    fn row_actions_use_separate_hit_areas() {
        let mut u = ui();
        let mut g = Canvas::new(1.);
        u.draw(&mut g);
        assert_eq!(u.at(188, 201).action, Select(1));
        assert_eq!(u.at(161, 201).action, Remove(1));
        u.press(u.at(161, 201), 161, 201);
        assert_eq!(u.panel, Panel::Delete);
        u.draw(&mut g);
        assert_eq!(u.at(690, 607).action, Close);
        u.enter();
        u.checkpoint();
        assert_eq!(u.cfg.presets.len(), 5);
        assert_eq!(u.cfg.presets[1].name, "Halo");
        u.click(Undo);
        assert_eq!(u.cfg.presets[1].name, "Pinprick");
    }
    #[test]
    fn legacy_defaults_and_targets() {
        let mut old = serde_json::to_value(Config::default()).unwrap();
        let data = old.as_object_mut().unwrap();
        for key in ["target", "preview", "tint"] {
            data.remove(key);
        }
        data.insert("scene".to_string(), serde_json::json!(0));
        let cfg: Config = serde_json::from_value(old).unwrap();
        assert_eq!(SCENES[cfg.scene], "Grid");
        assert!(cfg.target.is_none());
        assert_eq!(cfg.tint, 56);
        let mut u = ui();
        let target = Target {
            id: "app-test".into(),
            name: "Example".into(),
        };
        u.set_apps(vec![target.clone(), target.clone()]);
        assert_eq!(u.apps.len(), 1);
        u.click(Scope);
        u.click(Pick(0));
        let saved: Config = serde_json::from_slice(&serde_json::to_vec(&u.cfg).unwrap()).unwrap();
        assert_eq!(saved.target, Some(target));
        u.set_apps(vec![]);
        assert!(u.cfg.target.is_some());
        u.click(Scope);
        u.click(Global);
        assert!(u.cfg.target.is_none());
    }
    #[test]
    fn custom_preset_is_independent() {
        let mut u = ui();
        let d = u.cfg.current().design.clone();
        u.click(Add);
        u.type_char('A');
        u.enter();
        u.click(Swatch(1));
        u.adjust(0, 4);
        assert_eq!(u.cfg.current().name, "A");
        assert_ne!(u.cfg.current().design, d);
        assert_eq!(u.cfg.presets[0].design, d);
        u.click(Reset);
        u.enter();
        assert_eq!(u.cfg.current().design, d)
    }
    #[test]
    fn picker_and_numeric_input() {
        let mut u = ui();
        u.click(Picker);
        for c in "0123ef".chars() {
            u.type_char(c)
        }
        u.enter();
        assert_eq!(u.cfg.current().design.layers[0].rgb, 0x0123ef);
        u.click(Value(1));
        u.type_char('5');
        u.enter();
        assert_eq!(u.get(1), 5);
        u.adjust(9, -600);
        assert_eq!(u.get(9), -500)
    }
}
