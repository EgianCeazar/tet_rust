//! Every setting, described once in a table that drives both the config screen and the save file.
use crate::engine::{Action, Buffering, Handling, Rules, Spins};
use crate::kicks;
use crate::rng::Bag;
use macroquad::prelude::KeyCode;
use std::{fs, path::PathBuf};
use KeyCode::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode { Lines40, Blitz, Zen, Custom }

impl Mode {
    pub const ALL: [Mode; 4] = [Mode::Lines40, Mode::Blitz, Mode::Zen, Mode::Custom];
    pub fn title(self) -> &'static str { ["40 LINES", "BLITZ", "ZEN", "CUSTOM"][self as usize] }
    pub fn blurb(self) -> &'static str {
        [
            "Clear 40 lines as fast as you can.",
            "Score as much as you can in two minutes.",
            "Play forever. Topping out only clears the board.",
            "Your own rules: gravity, goal, bag, kicks and more.",
        ][self as usize]
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Page { Handling, Controls, Audio, Gameplay, Video, Lines40, Blitz, Custom }

impl Page {
    pub const ALL: [Page; 8] = [
        Page::Handling, Page::Controls, Page::Audio, Page::Gameplay, Page::Video, Page::Lines40, Page::Blitz, Page::Custom,
    ];
    pub fn title(self) -> &'static str {
        ["HANDLING", "CONTROLS", "VOLUME & AUDIO", "GAMEPLAY", "VIDEO", "40 LINES", "BLITZ", "CUSTOM GAME"][self as usize]
    }
}

#[derive(Clone, Copy)]
pub enum Kind {
    Slider { min: f64, max: f64, step: f64, unit: &'static str },
    Toggle,
    Choice(&'static [&'static str]),
}
use Kind::*;

pub struct Opt { pub tab: Page, pub key: &'static str, pub label: &'static str, pub help: &'static str, pub kind: Kind, pub default: f64 }

const PCT: Kind = Slider { min: 0.0, max: 100.0, step: 1.0, unit: "%" };
const fn slide(min: f64, max: f64, step: f64, unit: &'static str) -> Kind { Slider { min, max, step, unit } }
const BUFFER: Kind = Choice(&["OFF", "HOLD", "TAP"]);

macro_rules! opts {
    ($($id:ident $tab:ident $key:literal $label:literal $kind:expr, $default:expr, $help:literal;)*) => {
        #[derive(Clone, Copy, PartialEq, Debug)]
        pub enum K { $($id),* }
        pub const OPTS: &[Opt] = &[$(Opt { tab: Page::$tab, key: $key, label: $label, help: $help, kind: $kind, default: $default as f64 }),*];
    };
}

opts! {
    Arr Handling "arr" "ARR" slide(0.0, 5.0, 0.1, "F"), 2, "Auto repeat rate: time between moves while a direction is held. 0 is instant.";
    Das Handling "das" "DAS" slide(1.0, 20.0, 0.1, "F"), 10, "Delayed auto shift: how long to hold a direction before it repeats.";
    Dcd Handling "dcd" "DCD" slide(0.0, 20.0, 0.1, "F"), 0, "DAS cut delay: pauses a charged DAS after a rotation or a new piece. 0 is off.";
    Sdf Handling "sdf" "SDF" slide(5.0, 41.0, 1.0, "X"), 6, "Soft drop factor: how much faster soft drop falls. All the way right is infinite.";
    SafeLock Handling "safelock" "prevent accidental hard drops" Toggle, 1, "Ignores hard drop for a moment after a piece locks by itself.";
    Cancel Handling "cancel" "cancel DAS when changing directions" Toggle, 0, "Pressing or releasing one direction restarts the charge of the other.";
    PreferSoft Handling "may20g" "prefer soft drop over movement" Toggle, 1, "At very high soft drop speed, pieces fall before they move sideways.";
    Irs Handling "irs" "ROTATION BUFFERING (IRS)" BUFFER, 2, "Rotate a piece before it appears, by holding or tapping.";
    Ihs Handling "ihs" "HOLD BUFFERING (IHS)" BUFFER, 2, "Hold a piece before it appears, by holding or tapping.";

    Style Controls "style" "CONTROL SCHEME" Choice(&["GUIDELINE", "WASD", "CUSTOM"]), 0, "Pick a ready-made layout, or change any key below to make your own.";

    Mute Audio "mute" "disable sound entirely" Toggle, 0, "Turns off all music and effects.";
    Music Audio "music" "MUSIC" PCT, 40, "Music volume.";
    Sfx Audio "sfx" "SFX" PCT, 60, "Sound effect volume.";
    Stereo Audio "stereo" "STEREO" PCT, 50, "How far left and right movement sounds are placed.";
    HearNext Audio "next" "hear next pieces" Toggle, 0, "Every piece type plays its own note when it enters the queue.";
    NoReset Audio "noreset" "do not reset music when retrying" Toggle, 1, "Keeps the music playing through a retry.";

    ActionText Gameplay "actiontext" "ACTION TEXT" Choice(&["OFF", "SOME", "ALL"]), 2, "SOME shows only quads, spins and all clears.";
    Bounce Gameplay "bounciness" "board bounciness" PCT, 100, "How much the board moves when pieces hit walls or drop.";
    Shake Gameplay "shakiness" "board shakiness" PCT, 100, "How much big clears shake the board.";
    Grid Gameplay "gridopacity" "grid visibility" PCT, 10, "Lines between the cells of the board.";
    Board Gameplay "boardopacity" "board visibility" PCT, 85, "How solid the board's backdrop is.";
    Shadow Gameplay "shadowopacity" "shadow visibility" PCT, 25, "The piece showing where yours will land.";
    ColorShadow Gameplay "colorshadow" "colored shadow piece" Toggle, 1, "Off makes the shadow gray.";
    Zoom Gameplay "zoom" "board zoom" slide(50.0, 120.0, 1.0, "%"), 100, "Size of the board.";
    SpinBoard Gameplay "spin" "spin board when you T-spin" Toggle, 1, "The board tilts with the spin.";
    Danger Gameplay "danger" "warn me when i'm in danger" Toggle, 1, "The board glows red when the stack is high.";
    GrayHold Gameplay "grayhold" "gray out locked HOLD piece" Toggle, 1, "Shows when hold has been used on this piece.";

    Fullscreen Video "fullscreen" "fullscreen" Toggle, 0, "Fill the whole screen. F11 also switches this.";
    Vsync Video "vsync" "vertical sync" Toggle, 0, "Off has the lowest input delay. Takes effect after a restart.";
    Particles Video "particles" "particle count" PCT, 60, "Sparks from drops and line clears.";
    Background Video "background" "background visibility" PCT, 50, "The moving backdrop behind the board.";
    Flash Video "flashwave" "flash power" PCT, 60, "Brightness of line clear flashes.";
    Fps Video "fps" "show frame rate" Toggle, 0, "Shown in the top left corner.";

    Pro40 Lines40 "pro_40l" "pro mode" Toggle, 0, "Shows inputs, finesse faults and lines left in large type.";
    Alert40 Lines40 "pro_40l_alert" "alert me on finesse faults" Toggle, 0, "Plays a sound when a piece took more key presses than needed.";
    Retry40 Lines40 "pro_40l_retry" "retry on finesse faults" Toggle, 0, "Restarts the run at the first wasted key press.";
    Stride40 Lines40 "stride_40l" "stride mode" Toggle, 0, "Faster countdown, tap to retry, and never an S, Z or O first.";

    ProBlitz Blitz "pro_blitz" "pro mode" Toggle, 0, "Shows finesse faults and time left in large type.";
    AlertBlitz Blitz "pro_blitz_alert" "alert me on finesse faults" Toggle, 0, "Plays a sound when a piece took more key presses than needed.";
    RetryBlitz Blitz "pro_blitz_retry" "retry on finesse faults" Toggle, 0, "Restarts the run at the first wasted key press.";
    StrideBlitz Blitz "stride_blitz" "stride mode" Toggle, 0, "Faster countdown, tap to retry, and never an S, Z or O first.";

    CGoal Custom "c_goal" "line goal" slide(0.0, 400.0, 5.0, " lines"), 150, "Finish after this many lines. 0 is endless.";
    CTime Custom "c_time" "time limit" slide(0.0, 600.0, 10.0, " s"), 0, "Finish after this many seconds. 0 is no limit.";
    CTopOut Custom "c_endless" "keep playing after a top out" Toggle, 0, "Clears the board instead of ending the game.";
    CGravity Custom "c_g" "gravity" slide(0.0, 20.5, 0.01, "G"), 0.02, "Rows fallen per frame. Above 20G pieces appear on the floor.";
    CIncrease Custom "c_gincrease" "gravity increase" slide(0.0, 0.1, 0.001, "G/s"), 0.002, "Added to gravity every second.";
    CLock Custom "c_locktime" "lock delay" slide(1.0, 120.0, 1.0, "F"), 30, "How long a piece rests on the stack before it locks.";
    CResets Custom "c_lockresets" "lock resets" slide(0.0, 30.0, 1.0, ""), 15, "Moves and rotations that restart the lock delay.";
    CInfinite Custom "c_infinite" "infinite movement" Toggle, 0, "Removes the limit on lock resets.";
    CAre Custom "c_are" "ARE" slide(0.0, 60.0, 1.0, "F"), 0, "Pause between a placement and the next piece.";
    CLineAre Custom "c_lineare" "line clear ARE" slide(0.0, 60.0, 1.0, "F"), 0, "The same pause, after a line clear.";
    CBag Custom "c_bag" "RANDOM BAG TYPE" Choice(&["7-BAG", "14-BAG", "CLASSIC", "PAIRS", "TOTAL MAYHEM"]), 0, "How the next pieces are chosen.";
    CKicks Custom "c_kicks" "KICK TABLE" Choice(&["SRS+", "SRS-X", "NONE"]), 0, "How blocked rotations find room. SRS-X has stronger 180 spins.";
    CSpins Custom "c_spins" "SPIN BONUSES" Choice(&["NONE", "T-SPINS", "ALL-MINI+"]), 2, "Which spins score extra.";
    CNext Custom "c_next" "next pieces" slide(0.0, 6.0, 1.0, ""), 5, "Pieces shown in the queue.";
    CShadow Custom "c_shadow" "show shadow piece" Toggle, 1, "Shows where the piece will land.";
    CHold Custom "c_hold" "use HOLD queue" Toggle, 1, "Allows holding a piece.";
    CHard Custom "c_harddrop" "use hard drop" Toggle, 1, "Allows hard drops.";
    C180 Custom "c_180" "allow 180 spins" Toggle, 1, "Allows the rotate 180 key.";
    CClutch Custom "c_clutch" "enable clutch clears" Toggle, 1, "A line clear can save you from a blocked spawn.";
    CWidth Custom "c_width" "board width" slide(4.0, 20.0, 1.0, ""), 10, "Columns.";
    CHeight Custom "c_height" "board height" slide(8.0, 30.0, 1.0, ""), 20, "Rows.";
    CSeed Custom "c_seed" "seed" slide(0.0, 9999.0, 1.0, ""), 0, "The same seed always deals the same pieces. 0 is random.";
}

/// Things a key can do. The first eight match `engine::Action`.
pub const BINDS: [(&str, &str); 10] = [
    ("moveLeft", "move falling piece left"), ("moveRight", "move falling piece right"), ("softDrop", "soft drop"),
    ("hardDrop", "hard drop"), ("rotateCCW", "rotate counterclockwise"), ("rotateCW", "rotate clockwise"),
    ("rotate180", "rotate 180"), ("hold", "swap hold piece"), ("exit", "forfeit game"), ("retry", "retry game"),
];
pub const EXIT: usize = 8;
pub const RETRY: usize = 9;
pub const MAX_KEYS: usize = 5;
pub const ACTIONS: [Action; 8] = [
    Action::Left, Action::Right, Action::Soft, Action::Hard, Action::Ccw, Action::Cw, Action::Flip, Action::Hold,
];

pub const KEYS: &[KeyCode] = &[
    A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, Q, R, S, T, U, V, W, X, Y, Z,
    Key0, Key1, Key2, Key3, Key4, Key5, Key6, Key7, Key8, Key9, Left, Right, Up, Down, Space, Enter, Escape,
    LeftShift, RightShift, LeftControl, RightControl, LeftAlt, RightAlt, Tab, Backspace, Delete, Insert, Home, End,
    PageUp, PageDown, Comma, Period, Slash, Backslash, Semicolon, Apostrophe, LeftBracket, RightBracket, Minus, Equal,
    GraveAccent, CapsLock, F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F12,
    Kp0, Kp1, Kp2, Kp3, Kp4, Kp5, Kp6, Kp7, Kp8, Kp9, KpDecimal, KpDivide, KpMultiply, KpSubtract, KpAdd, KpEnter,
];

pub fn key_name(k: KeyCode) -> String {
    let s = format!("{k:?}").to_uppercase();
    if let Some(n) = s.strip_prefix("KEY") { return n.into(); }
    if let Some(n) = s.strip_prefix("KP") { return format!("NUM {n}"); }
    for side in ["LEFT", "RIGHT"] {
        if let Some(n) = s.strip_prefix(side) {
            if !n.is_empty() { return format!("{} {}", &side[..1], n.replace("CONTROL", "CTRL")); }
        }
    }
    s
}

type Binds = [Vec<KeyCode>; 10];

fn preset(style: usize) -> Binds {
    if style == 1 {
        [vec![A, Kp4], vec![D, Kp6], vec![W, Kp8], vec![S, Kp5], vec![Left, Kp7], vec![Right, Kp9],
            vec![Up, Kp2], vec![LeftShift, RightShift, KpEnter], vec![Escape], vec![R]]
    } else {
        [vec![Left, Kp4], vec![Right, Kp6], vec![Down, Kp2], vec![Space, Kp8], vec![LeftControl, Z, Kp3, Kp7],
            vec![Up, X, Kp1, Kp5, Kp9], vec![A], vec![LeftShift, C, RightShift, Kp0], vec![Escape], vec![R]]
    }
}

pub struct Config {
    values: Vec<f64>,
    pub binds: Binds,
    /// Best 40 LINES time in seconds and best BLITZ score.
    pub best_lines: Option<f64>,
    pub best_blitz: Option<f64>,
    /// Off while running automated checks, so they cannot touch real settings.
    pub persist: bool,
}

fn path() -> PathBuf {
    let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = if dev.is_dir() { dev } else {
        std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.to_path_buf())).unwrap_or_default()
    };
    dir.join("tet_rust.cfg")
}

impl Config {
    pub fn defaults() -> Self {
        Config { values: OPTS.iter().map(|o| o.default).collect(), binds: preset(0), best_lines: None, best_blitz: None, persist: true }
    }

    pub fn get(&self, k: K) -> f64 { self.values[k as usize] }
    pub fn on(&self, k: K) -> bool { self.get(k) > 0.5 }
    /// A percentage as 0 to 1.
    pub fn pct(&self, k: K) -> f32 { (self.get(k) / 100.0) as f32 }
    pub fn value(&self, i: usize) -> f64 { self.values[i] }

    pub fn set(&mut self, i: usize, v: f64) {
        if !v.is_finite() { return; }
        self.values[i] = match OPTS[i].kind {
            Slider { min, max, step, .. } => {
                let digits = if step < 0.01 { 1000.0 } else if step < 1.0 { 100.0 } else { 1.0 };
                (((v.clamp(min, max) / step).round() * step * digits).round() / digits).clamp(min, max)
            }
            Toggle => (v > 0.5) as u8 as f64,
            Choice(c) => v.round().clamp(0.0, c.len() as f64 - 1.0),
        };
        if i == K::Style as usize && self.values[i] < 2.0 { self.binds = preset(self.values[i] as usize); }
    }

    /// Moves a value one notch; toggles and choices wrap around.
    pub fn nudge(&mut self, i: usize, dir: f64) {
        let v = self.values[i];
        match OPTS[i].kind {
            Slider { step, .. } => self.set(i, v + step * dir),
            Toggle => self.set(i, 1.0 - v),
            Choice(c) => self.set(i, (v + dir).rem_euclid(c.len() as f64)),
        }
    }

    pub fn reset(&mut self, tab: Page) {
        for (i, o) in OPTS.iter().enumerate() { if o.tab == tab { self.set(i, o.default); } }
    }

    pub fn show(&self, i: usize) -> String {
        let v = self.values[i];
        match OPTS[i].kind {
            _ if i == K::Sdf as usize && v >= 41.0 => "INFINITE".into(),
            Slider { step, unit, .. } => {
                let p = if step < 0.01 { 3 } else if step < 0.1 { 2 } else if step < 1.0 { 1 } else { 0 };
                let ms = if step < 1.0 && unit == "F" { format!("  ({:.0} ms)", v / 0.06) } else { String::new() };
                format!("{v:.p$}{unit}{ms}")
            }
            Toggle => if v > 0.5 { "ON" } else { "OFF" }.into(),
            Choice(c) => c[v as usize].into(),
        }
    }

    /// Adds a key to an action, taking it away from any other.
    pub fn bind(&mut self, action: usize, key: KeyCode) {
        self.customise();
        for b in &mut self.binds { b.retain(|k| *k != key); }
        let b = &mut self.binds[action];
        if b.len() >= MAX_KEYS { b.remove(0); }
        b.push(key);
    }
    pub fn unbind(&mut self, action: usize) {
        self.customise();
        self.binds[action].clear();
    }
    fn customise(&mut self) { self.values[K::Style as usize] = 2.0; }

    pub fn handling(&self) -> Handling {
        let buffer = |k| [Buffering::Off, Buffering::Hold, Buffering::Tap][self.get(k) as usize];
        Handling {
            das: self.get(K::Das), arr: self.get(K::Arr), dcd: self.get(K::Dcd), sdf: self.get(K::Sdf),
            safelock: self.on(K::SafeLock), cancel: self.on(K::Cancel), prefer_soft: self.on(K::PreferSoft),
            irs: buffer(K::Irs), ihs: buffer(K::Ihs),
        }
    }

    pub fn stride(&self, m: Mode) -> bool {
        match m { Mode::Lines40 => self.on(K::Stride40), Mode::Blitz => self.on(K::StrideBlitz), _ => false }
    }
    pub fn pro(&self, m: Mode) -> bool {
        match m { Mode::Lines40 => self.on(K::Pro40), Mode::Blitz => self.on(K::ProBlitz), _ => false }
    }
    pub fn alert(&self, m: Mode) -> bool {
        match m { Mode::Lines40 => self.on(K::Alert40), Mode::Blitz => self.on(K::AlertBlitz), _ => false }
    }
    pub fn fault_retry(&self, m: Mode) -> bool {
        match m { Mode::Lines40 => self.on(K::Retry40), Mode::Blitz => self.on(K::RetryBlitz), _ => false }
    }

    pub fn rules(&self, m: Mode) -> Rules {
        let stride = self.stride(m);
        let base = Rules { countdown: if stride { 90.0 } else { 180.0 }, no_szo: stride, ..Rules::default() };
        match m {
            Mode::Lines40 => Rules { goal_lines: 40, ..base },
            Mode::Blitz => Rules { blitz: true, time_limit: 120.0, spins: Spins::TSpins, ..base },
            Mode::Zen => Rules { endless: true, countdown: 0.0, ..base },
            Mode::Custom => Rules {
                width: self.get(K::CWidth) as usize, height: self.get(K::CHeight) as usize,
                gravity: self.get(K::CGravity), gravity_increase: self.get(K::CIncrease),
                lock_time: self.get(K::CLock), lock_resets: self.get(K::CResets) as u32,
                infinite_movement: self.on(K::CInfinite), are: self.get(K::CAre), line_are: self.get(K::CLineAre),
                bag: [Bag::Seven, Bag::Fourteen, Bag::Classic, Bag::Pairs, Bag::Mayhem][self.get(K::CBag) as usize],
                kicks: [kicks::Set::SrsPlus, kicks::Set::SrsX, kicks::Set::NoKicks][self.get(K::CKicks) as usize],
                spins: [Spins::None, Spins::TSpins, Spins::AllMiniPlus][self.get(K::CSpins) as usize],
                allow_180: self.on(K::C180), allow_hold: self.on(K::CHold), allow_hard_drop: self.on(K::CHard),
                clutch: self.on(K::CClutch), goal_lines: self.get(K::CGoal) as u32, time_limit: self.get(K::CTime),
                endless: self.on(K::CTopOut), ..base
            },
        }
    }

    pub fn load() -> Self { Self::parse(&fs::read_to_string(path()).unwrap_or_default()) }

    fn parse(text: &str) -> Self {
        let mut c = Config::defaults();
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let num = v.parse::<f64>().ok().filter(|n| n.is_finite());
            if let (Some(i), Some(n)) = (OPTS.iter().position(|o| o.key == k), num) { c.set(i, n); }
            match k {
                "best_40l" => c.best_lines = num,
                "best_blitz" => c.best_blitz = num,
                _ => {}
            }
            if let Some(i) = k.strip_prefix("key_").and_then(|k| BINDS.iter().position(|b| b.0 == k)) {
                c.binds[i] = v.split(',').filter_map(|n| KEYS.iter().find(|k| format!("{k:?}") == n).copied()).collect();
            }
        }
        c
    }

    fn text(&self) -> String {
        let mut o = String::new();
        for (d, v) in OPTS.iter().zip(&self.values) { o += &format!("{}={v}\n", d.key); }
        // After the options, because reading `style` loads that preset.
        for ((name, _), keys) in BINDS.iter().zip(&self.binds) {
            o += &format!("key_{name}={}\n", keys.iter().map(|k| format!("{k:?}")).collect::<Vec<_>>().join(","));
        }
        if let Some(b) = self.best_lines { o += &format!("best_40l={b}\n"); }
        if let Some(b) = self.best_blitz { o += &format!("best_blitz={b}\n"); }
        o
    }

    pub fn save(&self) {
        if !self.persist { return; }
        if let Err(e) = fs::write(path(), self.text()) { eprintln!("could not save settings: {e}"); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_survives_saving() {
        let mut c = Config::defaults();
        c.set(K::Das as usize, 7.3);
        c.set(K::CIncrease as usize, 0.013);
        c.set(K::Irs as usize, 1.0);
        c.bind(0, J);
        c.unbind(6);
        c.best_lines = Some(31.4159);
        let d = Config::parse(&c.text());
        assert_eq!(c.values, d.values);
        assert_eq!(c.binds, d.binds);
        assert_eq!(d.best_lines, Some(31.4159));
        assert_eq!(d.get(K::Style), 2.0);
    }

    #[test]
    fn defaults_are_valid_and_keys_unique() {
        let mut c = Config::defaults();
        for (i, o) in OPTS.iter().enumerate() {
            c.set(i, o.default);
            assert_eq!(c.value(i), o.default, "{}", o.key);
            assert_eq!(OPTS.iter().filter(|p| p.key == o.key).count(), 1, "{}", o.key);
        }
    }

    #[test]
    fn bad_files_are_harmless() {
        let c = Config::parse("das=9999\narr=NaN\nc_bag=77\nnonsense\nkey_hold=Bogus,C");
        assert_eq!((c.get(K::Das), c.get(K::Arr), c.get(K::CBag)), (20.0, 2.0, 4.0));
        assert_eq!(c.binds[7], [C]);
    }

    #[test]
    fn a_key_only_does_one_thing() {
        let mut c = Config::defaults();
        c.bind(3, Left);
        assert!(!c.binds[0].contains(&Left) && c.binds[3].contains(&Left));
    }
}
