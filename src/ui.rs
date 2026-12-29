use crate::{draw::*, model::*};
use tiny_skia::Pixmap;
#[cfg(windows)]
#[path = "gaming_ui.rs"]
pub mod gaming;
#[cfg(windows)]
#[path = "studio.rs"]
pub mod studio;
#[cfg(windows)]
#[path = "testing.rs"]
pub mod testing;
#[cfg(windows)]
use gaming::{Command, View};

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
    #[cfg(windows)]
    Palette,
    #[cfg(windows)]
    Run(usize),
    #[cfg(windows)]
    Mini,
    #[cfg(windows)]
    Sidebar,
    #[cfg(windows)]
    Dropper,
    #[cfg(windows)]
    Welcome,
    #[cfg(windows)]
    Choose(usize),
    #[cfg(windows)]
    Cycle(i32),
    ReduceMotion,
    #[cfg(windows)]
    Play(Command),
    #[cfg(windows)]
    Lab(testing::Cmd),
    Profiles,
    Share,
    CopyCode,
    ImportCode,
    Updates,
    AutoCheck,
    CheckNow,
    ReleasePage,
    Scope,
    #[cfg(windows)]
    Startup,
    ExitApp,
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
    #[cfg(windows)]
    Commands,
    #[cfg(windows)]
    Gallery,
    #[cfg(windows)]
    Sampling,
    Apps,
    Games,
    #[cfg(windows)]
    Play(View),
    #[cfg(windows)]
    Testing,
    Sharing,
    Software,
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
#[derive(Clone, Default)]
pub struct Screen {
    #[cfg(windows)]
    pub id: String,
    #[cfg(windows)]
    pub hz: u32,
    #[cfg(windows)]
    pub x: i32,
    #[cfg(windows)]
    pub y: i32,
    pub w: i32,
    pub h: i32,
}
pub struct Ui {
    #[cfg(windows)]
    pub play: gaming::State,
    #[cfg(windows)]
    pub studio: studio::Studio,
    #[cfg(windows)]
    pub testing: testing::Testing,
    pub cfg: Config,
    pub screens: Vec<Screen>,
    pub apps: Vec<Target>,
    page: usize,
    pub shortcuts: [Option<char>; 3],
    pointer: (i32, i32),
    reorder: Option<(usize, i32, i32)>,
    pending_delete: usize,
    history: Vec<(Vec<Preset>, usize, bool)>,
    cursor: usize,
    pub hover: Action,
    pub drag: Option<Hit>,
    pub panel: Panel,
    pub input: Action,
    pub tab: usize,
    pub failed: bool,
    #[cfg(windows)]
    pub startup: bool,
    #[cfg(windows)]
    pub startup_error: bool,
    feedback: &'static str,
    buffer: String,
    fresh: bool,
    hsv: [f32; 3],
    hits: Vec<Hit>,
    thumbs: Vec<(Design, Pixmap)>,
}
// Blend premultiplied RGBA in place with integer arithmetic. Both layers
// have identical scale and stride, so there is no need for texture sampling.
fn blend_sheet(frame: &mut Pixmap, sheet: &Pixmap, offset: usize, opacity: f32) {
    let alpha = (opacity * 256.).round() as u32;
    let skip = offset * frame.width() as usize * 4;
    for (dst, src) in frame.data_mut()[skip..]
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(sheet.data().as_chunks::<4>().0)
    {
        // Blend two channels at once, leaving a byte per channel for the product.
        const MASK: u32 = 0x00ff00ff;
        let s = u32::from_le_bytes(*src);
        let d = u32::from_le_bytes(*dst);
        let keep = 256 - ((s >> 24) * alpha + 127) / 255;
        let rb = (((s & MASK) * alpha + (d & MASK) * keep) >> 8) & MASK;
        let ga = (((s >> 8) & MASK) * alpha + ((d >> 8) & MASK) * keep) & !MASK;
        *dst = (rb | ga).to_le_bytes();
    }
}

#[cfg(windows)]
pub fn resolve_display(cfg: &mut Config, screens: &[Screen]) {
    // Keep an unplugged monitor's identity, even when saving other edits.
    if !cfg.monitor_id.is_empty() {
        cfg.screen = screens
            .iter()
            .position(|s| s.id == cfg.monitor_id)
            .unwrap_or(0);
    } else {
        if cfg.screen >= screens.len() {
            cfg.screen = 0;
        }
        cfg.monitor_id = screens[cfg.screen].id.clone();
    }
}

impl Ui {
    pub fn new(mut cfg: Config, screens: Vec<Screen>) -> Self {
        #[cfg(windows)]
        resolve_display(&mut cfg, &screens);
        if cfg.screen >= screens.len() {
            cfg.screen = 0
        }
        let mut ui = Self {
            #[cfg(windows)]
            play: Default::default(),
            #[cfg(windows)]
            studio: Default::default(),
            #[cfg(windows)]
            testing: Default::default(),
            history: vec![(cfg.presets.clone(), cfg.selected, cfg.controls.hide_ads)],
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
            #[cfg(windows)]
            startup: false,
            #[cfg(windows)]
            startup_error: false,
            feedback: "",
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
        if self.history[self.cursor].0 == self.cfg.presets
            && self.history[self.cursor].2 == self.cfg.controls.hide_ads
        {
            self.history[self.cursor].1 = self.cfg.selected;
            return;
        }
        self.history.truncate(self.cursor + 1);
        self.history.push((
            self.cfg.presets.clone(),
            self.cfg.selected,
            self.cfg.controls.hide_ads,
        ));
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
        (
            self.cfg.presets,
            self.cfg.selected,
            self.cfg.controls.hide_ads,
        ) = self.history[self.cursor].clone();
        self.best_tab()
    }
    pub fn press(&mut self, hit: Hit, x: i32, y: i32) {
        #[cfg(windows)]
        if hit.action == Lab(testing::Cmd::Field) {
            self.pointer = (x, y);
            self.hover = hit.action;
        }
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
        ((y - 132 + 22) / 44).clamp(0, self.cfg.presets.len() as i32 - 1) as usize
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
            9 | 10 => (-500, 500),
            _ => LIMITS[k],
        }
    }
    fn get(&self, k: usize) -> i32 {
        let d = &self.cfg.current().design;
        match k {
            8 => d.layers[self.tab].alpha,
            #[cfg(windows)]
            9 | 10 if self.panel == Panel::Play(View::Align) => self.alignment()[k - 9],
            9 | 10 => self.cfg.offset[k - 9],
            _ => d.v[k],
        }
    }
    fn set(&mut self, k: usize, n: i32) {
        let (lo, hi) = self.range(k);
        let value = n.clamp(lo, hi);
        match k {
            8 => self.cfg.edit().layers[self.tab].alpha = value,
            #[cfg(windows)]
            9 | 10 if self.panel == Panel::Play(View::Align) => {
                let mut xy = self.alignment();
                xy[k - 9] = value;
                self.set_alignment(Some(xy))
            }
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
        #[cfg(windows)]
        if self.panel == Panel::Commands {
            if ch == '\u{8}' {
                self.studio.query.pop();
            } else if !ch.is_control() && self.studio.query.chars().count() < 44 {
                self.studio.query.push(ch);
            }
            self.studio.row = 0;
            return;
        }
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
        #[cfg(windows)]
        if self.panel == Panel::Commands {
            if self.studio.row >= self.commands().len() {
                return;
            }
            self.click(Run(self.studio.row));
            return;
        }
        if matches!(self.input, Value(_)) {
            self.commit()
        } else if !matches!(self.panel, Panel::Main | Panel::Menu) {
            self.click(Confirm)
        }
    }
    pub fn escape(&mut self) {
        #[cfg(windows)]
        if self.panel == Panel::Sampling {
            self.panel = Panel::Color;
            self.studio.sample = Option::None;
            return;
        }
        #[cfg(windows)]
        if self.panel == Panel::Testing {
            self.lab_escape();
            return;
        }
        #[cfg(windows)]
        if matches!(self.panel, Panel::Play(_)) && self.input == None {
            self.play_command(Command::Back);
            return;
        }
        if matches!(self.input, Value(_)) {
            self.input = None
        } else {
            self.dismiss()
        }
    }
    fn dismiss(&mut self) {
        #[cfg(windows)]
        if self.panel == Panel::Testing {
            self.testing = Default::default();
            self.hover = None;
        }
        self.panel = Panel::Main;
        self.input = None;
        self.drag = Option::None;
        self.reorder = Option::None
    }
    fn include_profiles(&mut self) {
        let mut apps = std::mem::take(&mut self.apps);
        for game in self.cfg.presets.iter().flat_map(|p| &p.games) {
            if !apps.iter().any(|a| a.id == game.app.id) {
                apps.push(game.app.clone());
            }
        }
        self.set_apps(apps);
        self.apps
            .sort_by_key(|a| self.cfg.assigned(&a.id).is_none());
        #[cfg(windows)]
        self.merge_installed();
    }
    fn import(&mut self, code: &str) {
        if self.cfg.presets.len() >= MAX {
            self.feedback = "Delete a preset first. All nine slots are in use.";
            return;
        }
        let Some(design) = crate::share::decode(code) else {
            self.feedback = "Copy a complete PP1 code, then try again.";
            return;
        };
        self.cfg.presets.push(Preset {
            name: format!("Imported {}", self.cfg.presets.len() + 1),
            games: vec![],
            quick: 0,
            aimed: false,
            original: design.clone(),
            design,
        });
        self.cfg.selected = self.cfg.presets.len() - 1;
        self.best_tab();
        self.click(Rename);
    }
    pub fn click(&mut self, a: Action) {
        #[cfg(windows)]
        if self.studio.mini
            && matches!(
                a,
                Palette
                    | Rename
                    | Add
                    | Trash
                    | Picker
                    | Settings
                    | Welcome
                    | Share
                    | Profiles
                    | Scope
                    | Lab(_)
                    | Play(_)
            )
        {
            self.studio.mini = false;
        }
        if a == Toggle {
            self.cfg.enabled ^= true;
            return;
        }
        #[cfg(windows)]
        if a == Play(Command::Align) && self.panel == Panel::Main {
            self.play_command(Command::Open);
        }
        if self.panel == Panel::Menu && !matches!(a, Background(_) | Select(_)) {
            self.dismiss();
            return;
        }
        if self.panel == Panel::Color && a == Confirm && self.input == Hex && self.hex().is_none() {
            return;
        }
        self.commit();
        #[cfg(windows)]
        if let Panel::Play(_) = self.panel
            && a == Confirm
        {
            self.play_command(Command::Back);
            return;
        }
        match a {
            #[cfg(windows)]
            Play(cmd) => self.play_command(cmd),
            #[cfg(windows)]
            Lab(cmd) => self.lab_action(cmd, std::time::Instant::now()),
            #[cfg(windows)]
            Palette => {
                self.dismiss();
                self.panel = Panel::Commands;
                self.studio.query.clear();
                self.studio.row = 0;
                self.input = Palette;
            }
            #[cfg(windows)]
            Run(i) => {
                if let Some((_, action)) = self.commands().get(i).cloned() {
                    self.dismiss();
                    self.click(action);
                }
            }
            #[cfg(windows)]
            Sidebar => self.cfg.compact ^= true,
            #[cfg(windows)]
            Mini => {
                self.dismiss();
                self.studio.mini ^= true;
            }
            #[cfg(windows)]
            Cycle(step) => self.click(Select(
                (self.cfg.selected as i32 + step).rem_euclid(self.cfg.presets.len() as i32)
                    as usize,
            )),
            #[cfg(windows)]
            Dropper => {
                self.studio.sample = Option::None;
                self.panel = Panel::Sampling;
            }
            #[cfg(windows)]
            Welcome => {
                self.panel = Panel::Gallery;
                self.studio.choice = self.cfg.selected;
            }
            #[cfg(windows)]
            Choose(i) => self.studio.choice = i,
            ReduceMotion => self.cfg.reduce_motion ^= true,
            Select(i) => {
                self.dismiss();
                self.cfg.selected = i;
                self.best_tab()
            }

            Add if self.cfg.presets.len() < MAX => {
                let mut p = self.cfg.current().clone();
                p.name = format!("Custom {}", self.cfg.presets.len() + 1);
                p.games.clear();
                p.quick = 0;
                p.aimed = false;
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
            Scope => {
                self.page = 0;
                self.panel = Panel::Apps
            }
            Profiles => {
                self.include_profiles();
                self.panel = Panel::Games;
            }
            Refresh if self.panel == Panel::Games => self.include_profiles(),
            Refresh => self.page = 0,
            Share => {
                self.feedback = "";
                self.panel = Panel::Sharing;
            }
            CopyCode => {
                self.feedback = if crate::platform::copy_code(&crate::share::encode(
                    &self.cfg.current().design,
                )) {
                    "Copied. Send this code to another Pinpoint user."
                } else {
                    "Couldn’t copy to the clipboard. Try again."
                };
            }
            ImportCode => match crate::platform::paste_code() {
                Some(code) => self.import(&code),
                Option::None => self.feedback = "Copy a Pinpoint code to the clipboard first.",
            },
            Updates => {
                self.feedback = "";
                self.panel = Panel::Software;
            }
            AutoCheck => {
                self.cfg.skip_updates ^= true;
                if !self.cfg.skip_updates {
                    crate::updates::check();
                }
            }
            CheckNow => {
                self.feedback = "";
                crate::updates::check();
            }
            ReleasePage => {
                if !crate::platform::open_release() {
                    self.feedback = "Couldn’t open your browser."
                }
            }
            Pick(i) if self.panel == Panel::Games && i < self.apps.len() => {
                self.cfg.toggle_game(self.apps[i].clone());
            }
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
                    #[cfg(windows)]
                    Panel::Gallery => {
                        self.cfg.selected = self.studio.choice.min(self.cfg.presets.len() - 1);
                        self.best_tab();
                    }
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
                crate::scenes::request(i);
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
                    (self.cfg.screen as i32 + step).rem_euclid(self.screens.len() as i32) as usize;
                #[cfg(windows)]
                {
                    self.cfg.monitor_id = self.screens[self.cfg.screen].id.clone();
                }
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
                Zoom(_)
                    | Scope
                    | Scene
                    | Confirm
                    | Close
                    | Global
                    | Reset
                    | Tab(_)
                    | Select(_)
                    | Swatch(_)
                    | Picker
                    | Settings
                    | Profiles
                    | Share
            ) && !self.cfg.reduce_motion;
            #[cfg(windows)]
            let lit = lit
                || (matches!(a, Mini | Sidebar | Palette | Choose(_) | Run(_))
                    && !self.cfg.reduce_motion);
            #[cfg(windows)]
            if a == Lab(testing::Cmd::Field)
                && self.panel == Panel::Testing
                && self.testing.tracking()
            {
                self.hover = a;
                let moved = self.pointer != (x, y);
                self.pointer = (x, y);
                return moved;
            }
            #[cfg(windows)]
            let lit = lit
                || (!self.cfg.reduce_motion
                    && self.panel == Panel::Main
                    && !self.studio.mini
                    && x >= 256
                    && (y - 80).abs().min((y - 352).abs()).min((y - 432).abs()) < 72);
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
        let t = match a {
            Toggle => g.motion.overlay.value,
            Layer => g.motion.layer.value,
            #[cfg(windows)]
            Startup => g.motion.startup.value,
            _ => on as u8 as f32,
        };
        g.rect(
            x,
            y - 12,
            42,
            24,
            12,
            if hover { 0x737375 } else { 0x59595c },
        );
        g.translucent(
            x,
            y - 12,
            42,
            24,
            12,
            if hover { 0x399cff } else { 0x1482ff },
            (t * 255.) as u8,
        );
        let stretch = (12. * t * (1. - t)).round() as i32;
        let center = x + 12 + (18. * t).round() as i32;
        g.rect(
            center - 10 - stretch,
            y - 10,
            20 + 2 * stretch,
            20,
            10,
            WHITE,
        )
    }
    fn slider(&mut self, g: &mut Canvas, x: i32, y: i32, w: i32, label: &str, k: usize) {
        let v = self.get(k);
        let (lo, hi) = self.range(k);
        let start = x + 96;
        let end = x + w - 76;
        let pos = start + ((end - start) * (v - lo) + (hi - lo) / 2) / (hi - lo);
        let active = self.hit(start, y - 15, end - start, 30, Slide(k));
        g.text(x, y, label, 15, 0, INK);
        g.translucent(start, y - 2, end - start, 4, 2, WHITE, 58);
        if pos > start {
            g.rect(
                start,
                y - 2,
                pos - start,
                4,
                2,
                if active { BLUE } else { 0xd6d7da },
            );
        }
        if active || self.drag.is_some_and(|h| h.action == Slide(k)) {
            g.translucent(pos - 13, y - 13, 26, 26, 13, WHITE, 38);
        }
        g.dot(pos, y, 9, WHITE);
        let x = x + w - 56;
        let hover = self.hit(x, y - 15, 56, 30, Value(k));
        let edit = self.input == Value(k);
        g.translucent(
            x,
            y - 14,
            56,
            28,
            7,
            0x101012,
            if edit {
                208
            } else if hover {
                162
            } else {
                90
            },
        );
        if edit {
            g.border(x, y - 14, 56, 28, 7, BLUE)
        }
        let unit = match k {
            3 => "°",
            8 => "%",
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
        g.translucent(0, 0, 224, H, 0, 0x0c0c0e, 48);
        g.translucent(223, 0, 1, H, 0, WHITE, 28);
        #[cfg(windows)]
        if self.cfg.compact {
            self.rail(g);
            return;
        }
        g.logo(16, 21);
        #[cfg(windows)]
        self.tool_icon(g, 188, 40, "sidebar", Sidebar);
        g.text(60, 40, "Pinpoint", 20, 1, INK);
        g.text(24, 92, "Presets", 14, 1, MUTED);
        if self.cfg.presets.len() < MAX {
            if self.hit(172, 76, 32, 32, Add) {
                g.translucent(172, 76, 32, 32, 8, WHITE, 26)
            }
            g.icon(188, 92, "plus", INK);
        } else {
            g.text(164, 92, "9 / 9", 13, 1, MUTED)
        }
        let dragging = self
            .reorder
            .filter(|(_, start, end)| (start - end).abs() >= 4);
        self.thumbs.truncate(self.cfg.presets.len());
        let selected_y = 132 + g.motion.row.offset(44);
        g.translucent(12, selected_y - 20, 200, 40, 10, WHITE, 36);
        g.rect(12, selected_y - 8, 3, 16, 2, BLUE);
        for i in 0..self.cfg.presets.len() {
            let y = 132 + i as i32 * 44;
            let chosen = i == self.cfg.selected;
            let hover = self.hit(12, y - 20, 200, 40, Select(i)) || self.hover == Remove(i);
            if hover && !chosen {
                g.translucent(12, y - 20, 200, 40, 10, WHITE, 18);
            }
            let p = &self.cfg.presets[i];
            if self.thumbs.len() <= i {
                self.thumbs.push((p.design.clone(), p.design.raster()))
            }
            if self.thumbs[i].0 != p.design {
                self.thumbs[i] = (p.design.clone(), p.design.raster())
            }
            let pix = &self.thumbs[i].1;
            g.reticle(pix, 36, y, g.s * (22. / pix.width() as f32).min(1.5));
            let tools = hover && dragging.is_none() && self.cfg.presets.len() > 1;
            let mut t = p.name.clone();
            let limit = if tools { 88 } else { 122 };
            if g.width(&t, 15, chosen as usize) > limit {
                while g.width(&t, 15, chosen as usize) > limit - 15 {
                    t.pop();
                }
                t.push('…')
            }
            g.text(60, y, &t, 15, chosen as usize, INK);
            if tools {
                let hot = self.hit(148, y - 16, 28, 32, Remove(i));
                g.icon(162, y, "trash", if hot { 0xff807b } else { MUTED });
            }
            for dx in [-2, 2] {
                for dy in [-4, 0, 4] {
                    g.translucent(
                        187 + dx,
                        y + dy - 1,
                        2,
                        2,
                        1,
                        WHITE,
                        if hover { 200 } else { 92 },
                    );
                }
            }
            if dragging.is_some_and(|(from, _, _)| from == i) {
                g.translucent(12, y - 20, 200, 40, 10, 0x151515, 145)
            }
        }
        if let Some((from, start, y)) = dragging {
            let to = self.drop_index(y);
            let line = 132 + to as i32 * 44 + if to > from { 22 } else { -22 };
            g.rect(16, line - 1, 192, 2, 1, BLUE);
            g.dot(16, line, 3, BLUE);
            let yy = (132 + from as i32 * 44 + y - start).clamp(112, 548);
            g.glass([16, yy - 20, 200, 40], 10, 0x343436, 0.96);
            let pix = &self.thumbs[from].1;
            g.reticle(pix, 40, yy, g.s * (24. / pix.width() as f32).min(1.5));
            let mut name = self.cfg.presets[from].name.clone();
            while g.width(&name, 15, 1) > 128 {
                name.pop();
            }
            g.text(64, yy, &name, 15, 1, WHITE);
        }
        for (yy, icon, title, action) in [
            (528, "window", "Game profiles", Profiles),
            #[cfg(windows)]
            (608, "cross", "Gaming", Play(Command::Open)),
            #[cfg(windows)]
            (648, "outline", "Testing", Lab(testing::Cmd::Open)),
            (568, "share", "Share preset", Share),
        ] {
            if self.hit(12, yy - 18, 200, 36, action) {
                g.translucent(12, yy - 18, 200, 36, 9, WHITE, 22);
            }
            g.icon(36, yy, icon, MUTED);
            g.text(60, yy, title, 15, 1, INK);
            g.icon(188, yy, "next", MUTED);
        }
        #[cfg(windows)]
        g.translucent(24, 671, 176, 1, 0, WHITE, 28);
        #[cfg(not(windows))]
        {
            g.translucent(24, 596, 176, 1, 0, WHITE, 32);
            g.text(24, 620, "Toggle overlay", 13, 1, MUTED);
            if let Some(key) = self.shortcuts[0] {
                let mut x = 24;
                for k in shortcut_label(key).split('+') {
                    let w = g.width(k.trim(), 13, 1) + 20;
                    g.translucent(x, 636, w, 24, 6, WHITE, 24);
                    g.center(x + w / 2, 648, k.trim(), 13, 1, INK);
                    x += w + 4;
                }
            } else {
                g.text(24, 648, "Shortcut unavailable", 14, 0, MUTED)
            }
        }
        if self.hit(12, 676, 200, 40, Settings) {
            g.translucent(12, 676, 200, 40, 10, WHITE, 22)
        }
        g.icon(36, 696, "tune", MUTED);
        g.text(60, 696, "Settings", 15, 1, INK);
        if matches!(crate::updates::state(), crate::updates::State::Available(_)) {
            g.text(136, 696, "Update", 13, 1, BLUE);
        }
        g.icon(188, 696, "next", MUTED);
    }
    fn header(&mut self, g: &mut Canvas) {
        let mut name = self.cfg.current().name.clone();
        let limit = if cfg!(windows) { 129 } else { 206 };
        if g.width(&name, 24, 1) > limit {
            while g.width(&name, 24, 1) > limit - 24 {
                name.pop();
            }
            name.push('…')
        }
        let end = 256 + g.width(&name, 24, 1);
        if self.hit(253, 16, end - 210, 48, Rename) {
            g.dot(end + 23, 41, 15, 0x444447)
        }
        g.text(256, 40, &name, 24, 1, INK);
        g.icon(end + 23, 41, "edit", MUTED);
        if self.cfg.presets.len() > 1 {
            let hot = self.hit(end + 42, 24, 32, 32, Trash);
            g.icon(end + 58, 40, "trash", if hot { 0xe73949 } else { MUTED })
        }
        #[cfg(windows)]
        {
            self.tool_icon(g, 478, 40, "search", Palette);
            self.tool_icon(g, 518, 40, "mini", Mini);
        }
        let hot = self.hit(544, 22, 232, 36, Scope);
        g.glass(
            [544, 22, 232, 36],
            10,
            0x353538,
            if hot { 0.91 } else { 0.72 },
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
            MUTED,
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
                    if a == Quit { 0xf14850 } else { 0x444447 },
                )
            }
            g.icon(x, 40, ic, if hot && a == Quit { WHITE } else { INK })
        }
        g.preview(self.cfg.scene);
        let morph = g.motion.preview.take();
        let pix = morph
            .as_ref()
            .map_or(&self.thumbs[self.cfg.selected].1, |p| &p.1);
        let z = self.cfg.zoom;
        let max_scale = 244. * g.s / pix.height() as f32;
        let scale = g.motion.zoom.value.min(max_scale);
        g.reticle(pix, 652, 216, scale);
        g.motion.preview = morph;
        let hot = self.hit(272, 304, 128, 32, Scene);
        g.glass(
            [272, 304, 128, 32],
            9,
            0x18181a,
            if hot { 0.88 } else { 0.70 },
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
        g.glass([908, 304, 124, 32], 9, 0x18181a, 0.70);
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
        let t = if z as f32 <= max_scale {
            format!("{z}×")
        } else {
            "Fit".into()
        };
        g.center(969, 319, &t, 14, 1, WHITE);
    }
    #[cfg(windows)]
    pub fn release_previews(&mut self) {
        self.thumbs.clear();
    }
    pub fn sampling_or_leaving(&self, old: Panel) -> bool {
        #[cfg(windows)]
        {
            self.panel == Panel::Sampling || old == Panel::Sampling
        }
        #[cfg(not(windows))]
        {
            let _ = old;
            false
        }
    }
    pub fn draw(&mut self, g: &mut Canvas) {
        g.backdrop = Option::None;
        g.reused = false;
        self.draw_at(g, std::time::Instant::now())
    }
    pub fn draw_at(&mut self, g: &mut Canvas, now: std::time::Instant) {
        #[cfg(windows)]
        if self.panel == Panel::Testing {
            self.draw_testing(g, now);
            return;
        }
        g.motion.advance(self, now);
        #[cfg(windows)]
        if self.studio.mini {
            self.mini_editor(g);
            return;
        }
        #[cfg(windows)]
        {
            g.inset = (self.inset() as f32 * g.s).round() as i32;
        }
        if g.split && g.reused && g.motion.panel_only {
            if self.panel == Panel::Main && g.motion.panel.value == 0. {
                g.sheet = Option::None;
            }
            return;
        }
        // Only clock ticks can reuse a frame. Input and state changes call draw().
        if g.motion.panel_only
            && let Some(base) = &g.backdrop
        {
            g.pix.data_mut().copy_from_slice(base.data());
            self.composite(g);
            return;
        }
        self.hits.clear();
        g.clear();
        g.pointer = if self.cfg.reduce_motion {
            (-500, -500)
        } else {
            self.pointer
        };
        self.hit(0, 0, W, 78, Move);
        self.sidebar(g);
        self.header(g);
        #[cfg(windows)]
        if self.panel == Panel::Main && !self.cfg.reduce_motion && g.motion.enabled {
            g.highlight(256, 80, 792);
            g.highlight(256, 352, 792);
        }
        g.translucent(256, 376, 496, 36, 10, 0x101012, 72);
        g.translucent(260 + g.motion.tab.offset(122), 379, 122, 30, 7, WHITE, 44);
        let names = ["Lines", "Dot", "Ring", "Outline"];
        for i in 0..4 {
            let x = 260 + i as i32 * 122;
            let hot = self.hit(x, 376, 122, 36, Tab(i));
            if self.tab != i && hot {
                g.translucent(x, 379, 122, 30, 7, WHITE, 18)
            }
            let c = if i == self.tab { INK } else { MUTED };
            let t = x + 61 - (g.width(names[i], 15, 1) + 26) / 2;
            g.icon(t + 8, 394, ["cross", "dot", "ring", "outline"][i], c);
            g.text(t + 25, 394, names[i], 15, 1, c)
        }
        for (x, a, ic, enabled) in [
            (850, Undo, "undo", self.cursor > 0),
            (899, Redo, "redo", self.cursor + 1 < self.history.len()),
        ] {
            if enabled && self.hit(x - 20, 375, 40, 37, a) {
                g.translucent(x - 20, 376, 40, 36, 8, WHITE, 24)
            }
            g.icon(x, 394, ic, if enabled { INK } else { 0x646a7d })
        }
        if self.hit(947, 375, 101, 37, Reset) {
            g.rect(947, 375, 101, 37, 9, 0x38383b)
        }
        g.icon(975, 394, "reset", MUTED);
        g.text(992, 394, "Reset", 15, 1, MUTED);
        g.translucent(256, 432, 792, 268, 16, 0x101012, 54);
        #[cfg(windows)]
        if self.panel == Panel::Main && !self.cfg.reduce_motion && g.motion.enabled {
            g.highlight(256, 432, 792);
        }
        g.translucent(652, 452, 1, 228, 0, WHITE, 30);
        let tab = self.tab;
        let layer = self.cfg.current().design.layers[tab];
        g.text(
            280,
            462,
            ["Crosshair lines", "Center dot", "Outer ring", "Outline"][tab],
            17,
            1,
            INK,
        );
        self.toggle(g, 579, 462, layer.on, Layer);
        g.translucent(280, 488, 340, 1, 0, WHITE, 28);
        let params: &[(usize, &str)] = match tab {
            0 => &[(0, "Length"), (1, "Thickness"), (2, "Gap"), (3, "Rotation")],
            1 => &[(4, "Diameter")],
            2 => &[(5, "Radius"), (6, "Thickness")],
            _ => &[(7, "Thickness")],
        };
        for (idx, &(k, label)) in params.iter().enumerate() {
            self.slider(g, 280, 522 + idx as i32 * 48, 340, label, k)
        }
        if tab != 0 {
            let y = if tab == 2 { 645 } else { 602 };
            let (title, sub) = match tab {
                1 => ("Center dot", "Add a precise point at the center."),
                2 => ("Outer ring", "Frame the center with a separate shape."),
                _ => ("Edge contrast", "Outline all visible layers in one color."),
            };
            g.rect(280, y - 32, 340, 65, 11, 0x303032);
            g.text(293, y - 11, title, 14, 1, MUTED);
            g.text(293, y + 11, sub, 14, 0, MUTED)
        }
        g.text(684, 462, "Color", 17, 1, INK);
        if self.hit(913, 447, 112, 30, Picker) {
            g.rect(913, 447, 112, 30, 8, 0x47474a)
        } else {
            g.rect(913, 447, 112, 30, 8, 0x38383a)
        }
        g.rect(923, 454, 16, 16, 5, layer.rgb);
        g.border(923, 454, 16, 16, 5, 0x70727d);
        g.text(946, 462, &format!("#{:06X}", layer.rgb), 14, 1, INK);
        for (i, c) in PALETTE.iter().copied().enumerate() {
            let x = 699 + i as i32 * 44;
            let hot = self.hit(x - 19, 486, 38, 38, Swatch(i));
            if layer.rgb == c && g.motion.color < 1. {
                let t = g.motion.color;
                let r = 17 + (t * 11.) as i32;
                g.translucent(x - r, 505 - r, 2 * r, 2 * r, r, c, ((1. - t) * 115.) as u8);
            }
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
        self.slider(g, 684, 551, 340, "Opacity", 8);
        g.translucent(684, 582, 340, 1, 0, WHITE, 28);
        if tab < 3 {
            g.text(
                684,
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
            g.translucent(779, 598, 246, 36, 9, 0x101012, 96);
            g.translucent(
                782 + g.motion.shape.offset(width),
                601,
                width - 6,
                30,
                7,
                WHITE,
                48,
            );
            for (i, label) in shapes.iter().enumerate() {
                let x = 779 + width * i as i32;
                let hot = self.hit(x, 598, width, 36, Shape(i));
                let on = i == layer.shape;
                if !on && hot {
                    g.translucent(x + 3, 601, width - 6, 30, 7, WHITE, 18)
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
                g.text(684, 666, "Arms", 15, 0, INK);
                for (i, (a, b, mask)) in [(-1, 0, 8), (0, -1, 1), (0, 1, 4), (1, 0, 2)]
                    .into_iter()
                    .enumerate()
                {
                    let x = 806 + 64 * i as i32;
                    let hot = self.hit(x - 27, 650, 54, 32, Arm(mask));
                    let on = self.cfg.current().design.arms & mask != 0;
                    g.translucent(
                        x - 27,
                        650,
                        54,
                        32,
                        8,
                        if on { WHITE } else { 0 },
                        if on { 34 } else { 76 },
                    );
                    if hot {
                        g.border(x - 27, 650, 54, 32, 8, BLUE)
                    }
                    let c = if on { INK } else { 0x818184 };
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
            g.text(684, 617, "For busy backgrounds", 15, 1, INK);
            g.text(
                684,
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
        #[cfg(windows)]
        if self.panel == Panel::Sampling {
            self.sampling_hud(g);
            g.sheet = Option::None;
            g.round_window();
            return;
        }
        #[cfg(windows)]
        self.tip(g);
        // A separate sheet lets the menu follow the same easing in both
        // directions. Discard its buffer as soon as the closing frame settles.
        if self.panel != Panel::Main {
            let mut layer = g
                .sheet
                .take()
                .unwrap_or_else(|| Pixmap::new(g.pix.width(), g.pix.height()).unwrap());
            layer.fill(tiny_skia::Color::TRANSPARENT);
            std::mem::swap(&mut g.pix, &mut layer);
            self.modal(g);
            #[cfg(windows)]
            if self.cfg.compact && self.panel != Panel::Menu {
                self.center_sheet(g);
            }
            if g.split {
                g.round_window();
            }
            std::mem::swap(&mut g.pix, &mut layer);
            g.sheet = Some(layer);
        }
        if !g.split && g.motion.panel_only && g.motion.active && g.sheet.is_some() {
            g.backdrop = Some(g.pix.clone());
        }
        self.composite(g);
    }

    fn composite(&self, g: &mut Canvas) {
        let opacity = g.motion.panel.value;
        if !g.motion.active {
            g.backdrop = Option::None;
        }
        if self.panel == Panel::Main && opacity == 0. {
            g.sheet = Option::None;
        }
        if !g.split
            && let Some(sheet) = &g.sheet
        {
            let offset = ((1. - opacity) * 10. * g.s).round() as usize;
            blend_sheet(&mut g.pix, sheet, offset, opacity);
        }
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
            if hover { 0x48484a } else { 0x404042 }
        } else if self.panel == Panel::Delete {
            if hover { 0xdb2635 } else { 0xed3b48 }
        } else if hover {
            0x006be0
        } else {
            BLUE
        };
        g.glass(
            [x, y, w, 38],
            10,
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
        self.hit(958, 20, 42, 40, Minimize);
        self.hit(1011, 20, 42, 40, Quit);
        if self.panel == Panel::Menu {
            g.translucent(272, 52, 188, 244, 16, 0x202022, 248);
            for (row, i) in SCENE_ORDER.into_iter().enumerate() {
                let y = 72 + row as i32 * 34;
                if self.hit(276, y - 16, 180, 32, Background(i)) {
                    g.translucent(276, y - 16, 180, 32, 8, WHITE, 28);
                }
                g.scene_tile(i, 286, y);
                g.text(
                    338,
                    y,
                    SCENES[i],
                    15,
                    if self.cfg.scene == i { 1 } else { 0 },
                    WHITE,
                );
                if self.cfg.scene == i {
                    g.icon(438, y, "check", BLUE);
                }
            }
            return;
        }
        #[cfg(windows)]
        match self.panel {
            Panel::Commands => {
                self.palette(g);
                return;
            }
            Panel::Gallery => {
                self.gallery(g);
                return;
            }
            _ => {}
        }
        let (title, h, button) = match self.panel {
            Panel::DisplayOptions => ("Settings", 536, "Done"),
            Panel::Games => ("Game profiles", 554, "Done"),
            #[cfg(windows)]
            Panel::Play(view) => view.header(),
            Panel::Sharing => ("Share preset", 288, "Done"),
            Panel::Software => ("Software updates", 300, "Done"),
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
            0x060607,
            if self.panel == Panel::DisplayOptions {
                56
            } else {
                140
            },
        );
        self.hit(306, y, 468, h, Block);
        g.translucent(302, y + 2, 476, h + 6, 25, 0, 19);
        // The sheet sits on a uniform scrim. No need to sample or refract
        // a quarter-million copies of the same background pixel.
        g.translucent(306, y, 468, h, 20, 0x222224, 243);
        g.translucent(307, y + 1, 466, h - 2, 19, 0x1e1e20, 60);
        g.text(334, y + 39, title, 21, 1, INK);
        match self.panel {
            #[cfg(windows)]
            Panel::Play(view) => {
                self.play_sheet(g, y, h, view);
                self.button(g, 636, y + h - 61, 110, button, Confirm, true);
                return;
            }
            Panel::Sharing => {
                let p = self.cfg.current();
                let pix = &self.thumbs[self.cfg.selected].1;
                g.reticle(pix, 350, y + 85, g.s * (28. / pix.width() as f32).min(1.5));
                g.text(380, y + 85, &p.name, 16, 1, INK);
                let code = crate::share::encode(&p.design);
                g.rect(334, y + 113, 412, 40, 9, 0x151517);
                let mut size = 15;
                while size > 10 && g.width(&code, size, 1) > 392 {
                    size -= 1;
                }
                g.center(540, y + 133, &code, size, 1, INK);
                g.text(
                    334,
                    y + 184,
                    if self.feedback.is_empty() {
                        "Import adds a new preset from your clipboard."
                    } else {
                        self.feedback
                    },
                    14,
                    0,
                    MUTED,
                );
                self.button(g, 334, y + h - 61, 132, "Copy code", CopyCode, false);
                self.button(g, 476, y + h - 61, 148, "Import code", ImportCode, false);
            }
            Panel::Software => {
                use crate::updates::{State, state};
                g.text(334, y + 86, "Check automatically", 15, 1, INK);
                self.toggle(g, 704, y + 86, !self.cfg.skip_updates, AutoCheck);
                g.text(
                    334,
                    y + 113,
                    "At launch and daily while Pinpoint is running.",
                    14,
                    0,
                    MUTED,
                );
                g.rect(334, y + 142, 412, 1, 0, EDGE);
                g.text(
                    334,
                    y + 169,
                    concat!("Pinpoint ", env!("CARGO_PKG_VERSION")),
                    16,
                    1,
                    INK,
                );
                let status = state();
                let text = match status {
                    State::Idle => "Check GitHub for a newer version.".to_string(),
                    State::Checking => "Checking GitHub…".into(),
                    State::Failed => "Can’t reach GitHub. Try again later.".into(),
                    State::Current => "You’re up to date.".into(),
                    State::Available([a, b, c]) => {
                        format!("Version {a}.{b}.{c} is available on GitHub.")
                    }
                };
                g.text(
                    334,
                    y + 198,
                    if self.feedback.is_empty() {
                        &text
                    } else {
                        self.feedback
                    },
                    14,
                    0,
                    MUTED,
                );
                self.button(g, 334, y + h - 61, 144, "Check now", CheckNow, false);
                if matches!(status, State::Available(_)) {
                    self.button(g, 490, y + h - 61, 134, "Get update", ReleasePage, true);
                }
            }
            Panel::Apps | Panel::Games => {
                let games = self.panel == Panel::Games;
                if games {
                    let pix = &self.thumbs[self.cfg.selected].1;
                    g.reticle(pix, 352, y + 87, g.s * (28. / pix.width() as f32).min(1.5));
                    g.text(380, y + 87, &self.cfg.current().name, 16, 1, INK);
                    g.text(
                        334,
                        y + 119,
                        if cfg!(windows) {
                            "Click to link or unlink. Use the sliders icon to fine-tune."
                        } else {
                            "Click a game to assign this preset. Click again to unlink."
                        },
                        14,
                        0,
                        MUTED,
                    );
                } else {
                    let global = self.cfg.target.is_none();
                    let hover = self.hit(332, y + 71, 416, 58, Global);
                    g.glass(
                        [332, y + 71, 416, 58],
                        10,
                        if global {
                            0x34506b
                        } else if hover {
                            0x454547
                        } else {
                            0x39393b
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
                }
                g.text(
                    335,
                    y + 161,
                    if games {
                        if cfg!(windows) {
                            "Games and apps"
                        } else {
                            "Running apps"
                        }
                    } else {
                        "Only while an app is in front"
                    },
                    16,
                    1,
                    INK,
                );
                if self.hit(643, y + 142, 103, 36, Refresh) {
                    g.translucent(643, y + 142, 103, 36, 16, WHITE, 20)
                }
                g.icon(662, y + 160, "reset", BLUE);
                g.text(679, y + 160, "Refresh", 14, 1, BLUE);
                if self.apps.is_empty() {
                    g.border(509, y + 204, 48, 31, 6, MUTED);
                    g.rect(522, y + 214, 48, 31, 6, 0x202024);
                    g.border(522, y + 214, 48, 31, 6, BLUE);
                    g.icon(546, y + 230, "cross", BLUE);
                    g.center(540, y + 268, "No running apps found", 16, 1, INK);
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
                    let linked = self.cfg.assigned(&item.id);
                    let selected = if games {
                        linked == Some(self.cfg.selected)
                    } else {
                        self.cfg.target.as_ref().is_some_and(|t| t.id == item.id)
                    };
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
                    let max = if games { 154 } else { 315 };
                    if g.width(&name, 15, 1) > max {
                        while g.width(&name, 15, 1) > max - 17 {
                            name.pop();
                        }
                        name.push('…')
                    }
                    g.text(380, yy, &name, 15, 1, INK);
                    if games && let Some(idx) = linked {
                        let mut label = self.cfg.presets[idx].name.clone();
                        if g.width(&label, 14, 1) > 120 {
                            while g.width(&label, 14, 1) > 104 {
                                label.pop();
                            }
                            label.push('…');
                        }
                        g.text(544, yy, &label, 14, 1, if selected { INK } else { MUTED });
                        #[cfg(windows)]
                        {
                            let hot = self.hit(704, yy - 18, 40, 36, Play(Command::Profile(i)));
                            if hot {
                                g.translucent(704, yy - 18, 40, 36, 9, WHITE, 32);
                            }
                            g.icon(724, yy, "tune", BLUE);
                        }
                    }
                    if selected {
                        g.icon(
                            if games && cfg!(windows) { 683 } else { 722 },
                            yy,
                            "check",
                            BLUE,
                        )
                    } else if games && linked.is_none() {
                        #[cfg(windows)]
                        if self.play.installed.iter().any(|a| a.id == self.apps[i].id) {
                            g.text(614, yy, "Installed", 14, 1, MUTED);
                        }
                    }
                }
                g.rect(334, y + 444, 412, 1, 0, EDGE);
                g.text(
                    335,
                    y + 465,
                    if !games {
                        "The crosshair follows the active window’s center."
                    } else if self.cfg.target.is_some() {
                        "Switch to Global to use profiles across games."
                    } else {
                        "Other apps use your manually selected preset."
                    },
                    14,
                    0,
                    MUTED,
                );
                #[cfg(windows)]
                if games {
                    self.button(
                        g,
                        516,
                        y + h - 61,
                        106,
                        "Guide",
                        Play(Command::Guide),
                        false,
                    );
                }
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
                    g.text(334, y + 252, "Launch at Windows sign-in", 15, 0, INK);
                    self.toggle(g, 704, y + 252, self.startup, Startup);
                    if self.startup_error {
                        g.text(
                            334,
                            y + 276,
                            "Couldn’t change startup. Check the app path and permissions",
                            13,
                            0,
                            0xff9a91,
                        );
                    }
                }
                #[cfg(target_os = "macos")]
                g.text(
                    334,
                    y + 252,
                    "Use the menu bar icon to reopen Pinpoint",
                    15,
                    0,
                    INK,
                );
                let label =
                    if matches!(crate::updates::state(), crate::updates::State::Available(_)) {
                        "Update available"
                    } else {
                        "Updates"
                    };
                let hot = self.hit(588, y + 19, 158, 40, Updates);
                if hot {
                    g.translucent(588, y + 19, 158, 40, 10, WHITE, 20);
                }
                let width = g.width(label, 15, 1);
                g.text(718 - width, y + 39, label, 15, 1, BLUE);
                g.icon(734, y + 39, "next", BLUE);
                self.button(g, 494, y + h - 61, 132, "Quit Pinpoint", ExitApp, false);
                let m = &self.screens[self.cfg.screen];
                let label = format!("{}     {} × {}", self.cfg.screen + 1, m.w, m.h);
                #[cfg(windows)]
                let label = if m.hz > 1 {
                    format!("{label}    {} Hz", m.hz)
                } else {
                    label
                };
                g.text(334, y + 96, "Monitor", 15, 1, INK);
                g.rect(427, y + 76, 319, 40, 9, 0x18181a);
                g.center(587, y + 96, &label, 15, 1, INK);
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
                g.rect(334, y + 324, 412, 1, 0, EDGE);
                g.text(334, y + 352, "Global shortcuts", 17, 1, INK);
                for (i, name) in ["Toggle overlay", "Next preset", "Show or minimize editor"]
                    .iter()
                    .enumerate()
                {
                    let yy = y + 384 + i as i32 * 32;
                    g.text(334, yy, name, 15, 0, INK);
                    let t = if let Some(key) = self.shortcuts[i] {
                        shortcut_label(key)
                    } else {
                        "Unavailable".into()
                    };
                    g.center(678, yy, &t, 14, 1, MUTED)
                }
                g.text(334, y + 295, "Reduce motion", 15, 0, INK);
                self.toggle(g, 704, y + 295, self.cfg.reduce_motion, ReduceMotion);
                self.button(g, 334, y + h - 61, 145, "Center overlay", Center, false);
            }
            Panel::Name => {
                g.rect(334, y + 78, 412, 47, 10, 0x18181a);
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
                #[cfg(windows)]
                {
                    let old = self.cfg.current().design.layers[self.tab].rgb;
                    g.rect(334, y + 317, 17, 28, 5, old);
                    let hover = self.hit(382, y + 312, 176, 38, Dropper);
                    if hover {
                        g.translucent(382, y + 312, 176, 38, 9, WHITE, 20);
                    }
                    g.icon(400, y + 331, "dropper", BLUE);
                    g.text(420, y + 331, "Eyedropper", 15, 1, BLUE);
                }
                #[cfg(not(windows))]
                g.text(378, y + 331, "Hex color", 15, 1, INK);
                self.hit(593, y + 312, 153, 38, Hex);
                g.rect(593, y + 312, 153, 38, 9, 0x18181a);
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
                        "You can undo this until you quit Pinpoint"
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
        if !matches!(
            self.panel,
            Panel::DisplayOptions | Panel::Apps | Panel::Games | Panel::Sharing | Panel::Software
        ) {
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
    #[ignore = "Manual editor render benchmark"]
    fn measure_frames() {
        use std::time::{Duration, Instant};
        for scale in [1., 2.] {
            let mut u = ui();
            let mut g = Canvas::new(scale);
            g.motion.enabled = true;
            u.draw(&mut g);
            for action in [Tab(2), Settings] {
                let mut times = vec![];
                let mut now = Instant::now();
                for i in 0..36 {
                    if i % 12 == 0 {
                        u.click(action);
                    }
                    if i % 12 == 6 {
                        u.click(if action == Settings { Close } else { Tab(0) });
                    }
                    now += Duration::from_millis(16);
                    let start = Instant::now();
                    if i % 6 == 0 {
                        g.backdrop = Option::None;
                    }
                    u.draw_at(&mut g, now);
                    times.push(start.elapsed().as_micros());
                }
                times.sort_unstable();
                println!(
                    "{scale}x {action:?} median {} us, p95 {} us",
                    times[18], times[34]
                );
            }
        }
    }
    // Use a simulated clock so tests do not sleep or depend on refresh rate.
    // Set PINPOINT_FRAMES to an existing folder to export the README demo.
    #[test]
    fn editor_motion_finishes_and_releases_the_sheet() {
        use std::time::{Duration, Instant};
        let out = std::env::var_os("PINPOINT_FRAMES").map(std::path::PathBuf::from);
        let mut u = ui();
        u.shortcuts = [Some('X'), Some('N'), Some('E')];
        u.screens[0].w = 2560;
        u.screens[0].h = 1440;
        let mut g = Canvas::new(1.);
        g.motion.enabled = true;
        let start = Instant::now();
        for i in 0..165 {
            let action = match i {
                17 => Tab(1),
                26 => Layer,
                39 => Select(2),
                54 => Tab(2),
                65 => Zoom(1),
                75 => Swatch(3),
                88 => Select(3),
                103 => Settings,
                124 => Close,
                133 => Select(0),
                143 => Tab(0),
                144 => Zoom(-1),
                _ => None,
            };
            if action != None {
                u.click(action);
            }
            if out.is_none() && action == None && !matches!(i, 0 | 19 | 105 | 130 | 164) {
                continue;
            }
            let before = u.cfg.clone();
            u.draw_at(&mut g, start + Duration::from_millis(i * 40));
            assert!(u.cfg == before);
            match i {
                19 => assert!(g.motion.tab.value > 0. && g.motion.tab.value < 1.),
                105 => assert!(
                    g.motion.panel.value > 0. && g.motion.panel.value < 1. && g.sheet.is_some()
                ),
                130 => assert!(g.sheet.is_none()),
                164 => assert!(!g.motion.active),
                _ => {}
            }
            if let Some(dir) = &out {
                let mut frame = Pixmap::new(g.pix.width(), g.pix.height()).unwrap();
                frame.fill(color(0x28292c));
                frame.draw_pixmap(
                    0,
                    0,
                    g.pix.as_ref(),
                    &Default::default(),
                    tiny_skia::Transform::identity(),
                    Option::None,
                );
                frame.save_png(dir.join(format!("{i:03}.png"))).unwrap();
            }
        }
    }
    #[test]
    fn editor_views() {
        let mut u = ui();
        u.screens[0] = Screen {
            w: 2560,
            h: 1440,
            ..Default::default()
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
            ("profiles", Profiles),
            ("sharing", Share),
            ("updates", Updates),
            ("scenes", Scene),
            ("cs2", Background(4)),
            ("rust", Background(5)),
            ("tarkov", Background(6)),
            ("grid", Background(0)),
            ("apps", Scope),
            ("picker", Picker),
            ("ring", Tab(2)),
            ("dot", Tab(1)),
            ("outline", Tab(3)),
        ] {
            u.escape();
            u.click(action);
            u.draw(&mut g);
            if let Background(i @ 4..=6) = action {
                assert_eq!(u.cfg.scene, i);
                if crate::scenes::path(i).is_file() {
                    assert_eq!(g.pix.pixel(432, 124).unwrap().alpha(), 255);
                }
            }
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
        u.press(hit, 187, 132);
        u.motion(187, 264);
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
            308,
        );
        u.motion(187, 132);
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
        assert_eq!(u.at(188, 176).action, Select(1));
        u.motion(161, 176);
        u.draw(&mut g);
        assert_eq!(u.at(161, 176).action, Remove(1));
        u.press(u.at(161, 176), 161, 176);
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
        for key in ["target", "preview", "skip_updates"] {
            data.remove(key);
        }
        data.insert("scene".to_string(), serde_json::json!(0));
        data.insert("tint".to_string(), serde_json::json!(100));
        data.insert("frost".to_string(), serde_json::json!(false));
        let cfg: Config = serde_json::from_value(old).unwrap();
        assert_eq!(SCENES[cfg.scene], "Grid");
        assert!(cfg.target.is_none());
        assert!(cfg == Config::default());
        let new_profile = serde_json::to_value(&cfg).unwrap();
        assert!(new_profile.get("tint").is_none() && new_profile.get("frost").is_none());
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
    fn new_panels_have_working_hit_targets() {
        let mut u = ui();
        let mut g = Canvas::new(1.);
        g.motion.enabled = false;
        u.set_apps(vec![Target {
            id: "test".into(),
            name: "Test".into(),
        }]);
        for (x, y, expected) in [
            (80, 696, Settings),
            (688, 137, Updates),
            (725, 302, AutoCheck),
            (690, 474, Confirm),
            (80, 528, Profiles),
            (460, 291, Pick(0)),
            (685, 600, Confirm),
            (80, 568, Share),
        ] {
            u.draw(&mut g);
            let hit = u.at(x, y);
            assert_eq!(hit.action, expected);
            u.press(hit, x, y);
        }
        assert!(u.cfg.skip_updates);
        assert_eq!(u.cfg.assigned("test"), Some(0));
        u.draw(&mut g);
        assert_eq!(u.at(400, 468).action, CopyCode);
        assert_eq!(u.at(550, 468).action, ImportCode);
    }
    #[test]
    fn game_profiles_follow_focus_and_survive_reordering() {
        let mut u = ui();
        let game = Target {
            id: "test.exe".into(),
            name: "Test".into(),
        };
        u.set_apps(vec![game.clone()]);
        let linked = u.cfg.current().design.clone();
        u.click(Profiles);
        u.click(Pick(0));
        u.checkpoint();
        u.click(Confirm);
        u.click(Select(1));
        let manual = u.cfg.current().design.clone();
        assert_eq!(u.cfg.overlay_design(Some("test.exe")), Some(&linked));
        assert_eq!(u.cfg.overlay_design(Some("other.exe")), Some(&manual));
        assert_eq!(u.cfg.overlay_design(Option::None), Some(&manual));
        assert_eq!(u.cfg.selected, 1);
        u.cfg.presets.swap(0, 2);
        u.checkpoint();
        let saved: Config = serde_json::from_slice(&serde_json::to_vec(&u.cfg).unwrap()).unwrap();
        assert_eq!(saved.assigned("test.exe"), Some(2));
        u.cfg.target = Some(game);
        assert_eq!(u.cfg.overlay_design(Some("other.exe")), Option::None);
        assert_eq!(u.cfg.overlay_design(Some("test.exe")), Some(&linked));
        u.set_apps(vec![]);
        u.click(Profiles);
        assert_eq!(u.apps.len(), 1);
        u.click(Pick(0));
        assert_eq!(u.cfg.assigned("test.exe"), Some(1));
        u.click(Pick(0));
        assert_eq!(u.cfg.assigned("test.exe"), Option::None);
        u.click(Confirm);
        u.click(Undo);
        assert_eq!(u.cfg.assigned("test.exe"), Some(2));
        u.click(Select(2));
        u.click(Add);
        assert!(u.cfg.current().games.is_empty());
    }
    #[test]
    fn import_is_additive_and_undoable() {
        let mut u = ui();
        let original = u.cfg.clone();
        let code = crate::share::encode(&u.cfg.presets[2].design);
        u.click(Share);
        u.import("not a code");
        assert!(u.cfg == original);
        u.import(&code);
        assert_eq!(u.cfg.current().design, original.presets[2].design);
        assert!(u.cfg.current().games.is_empty());
        u.enter();
        u.checkpoint();
        u.click(Undo);
        assert!(u.cfg == original);
        while u.cfg.presets.len() < MAX {
            u.import(&code);
            u.enter();
        }
        u.click(Share);
        u.import(&code);
        assert_eq!(u.cfg.presets.len(), MAX);
        assert!(u.feedback.contains("nine"));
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
