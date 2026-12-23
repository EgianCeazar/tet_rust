//! Game rules. No graphics, sound or wall clock in here, so everything is testable.
//!
//! Time is counted in frames (1F = 1/60 s) and simulated in fixed steps of 0.1F,
//! so results do not depend on the display's refresh rate.
//! Coordinates: x grows right, y grows up, row 0 is the floor.
use crate::kicks;
use crate::rng::{Bag, Queue};

pub const SUB: f64 = 0.1;
pub const STEPS_PER_SEC: f64 = 600.0;
pub const BUFFER: usize = 20;
/// Soft drop factor that means "infinite".
pub const SDF_INF: f64 = 41.0;
const EPS: f64 = 1e-7;

/// Piece ids follow the bag's input order: Z L O S I J T.
pub const T: usize = 6;
#[cfg(test)]
pub const I: usize = 4;

const SHAPES: [(i32, [(i32, i32); 4]); 7] = [
    (3, [(0, 0), (1, 0), (1, 1), (2, 1)]),
    (3, [(2, 0), (0, 1), (1, 1), (2, 1)]),
    (2, [(0, 0), (1, 0), (0, 1), (1, 1)]),
    (3, [(1, 0), (2, 0), (0, 1), (1, 1)]),
    (4, [(0, 1), (1, 1), (2, 1), (3, 1)]),
    (3, [(0, 0), (0, 1), (1, 1), (2, 1)]),
    (3, [(1, 0), (0, 1), (1, 1), (2, 1)]),
];

/// Cells inside the piece's box, with y pointing down from its top row.
pub fn cells(kind: usize, rot: usize) -> [(i32, i32); 4] {
    let (n, mut c) = SHAPES[kind];
    for _ in 0..rot % 4 {
        for p in &mut c { *p = (n - 1 - p.1, p.0); }
    }
    c
}

/// Blitz: total lines needed to leave each level, and seconds per row on it.
const BLITZ: [(u32, f64); 15] = [
    (3, 1.0), (8, 0.643), (15, 0.404), (24, 0.249), (35, 0.150), (48, 0.0880), (63, 0.0505), (80, 0.0283),
    (99, 0.0155), (120, 0.00827), (144, 0.00431), (170, 0.00219), (198, 0.00108), (228, 0.00052), (260, 0.00024),
];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Spins { None, TSpins, AllMiniPlus }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Spin { None, Mini, Full }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Buffering { Off, Hold, Tap }

#[derive(Clone, Debug)]
pub struct Rules {
    pub width: usize,
    pub height: usize,
    /// Rows per frame.
    pub gravity: f64,
    /// Added to gravity every second.
    pub gravity_increase: f64,
    /// Use the Blitz level table for gravity and score.
    pub blitz: bool,
    pub lock_time: f64,
    pub lock_resets: u32,
    pub infinite_movement: bool,
    pub are: f64,
    pub line_are: f64,
    pub bag: Bag,
    pub no_szo: bool,
    pub kicks: kicks::Set,
    pub spins: Spins,
    pub allow_180: bool,
    pub allow_hold: bool,
    pub allow_hard_drop: bool,
    pub clutch: bool,
    /// Zero means endless.
    pub goal_lines: u32,
    /// Seconds; zero means no limit.
    pub time_limit: f64,
    /// Topping out wipes the board instead of ending the game.
    pub endless: bool,
    pub countdown: f64,
}

impl Default for Rules {
    fn default() -> Self {
        Rules {
            width: 10, height: 20, gravity: 0.02, gravity_increase: 0.0, blitz: false, lock_time: 30.0,
            lock_resets: 15, infinite_movement: false, are: 0.0, line_are: 0.0, bag: Bag::Seven, no_szo: false,
            kicks: kicks::Set::SrsPlus, spins: Spins::AllMiniPlus, allow_180: true, allow_hold: true,
            allow_hard_drop: true, clutch: true, goal_lines: 0, time_limit: 0.0, endless: false, countdown: 0.0,
        }
    }
}

/// All times in frames.
#[derive(Clone, Copy, Debug)]
pub struct Handling {
    pub das: f64,
    pub arr: f64,
    pub dcd: f64,
    pub sdf: f64,
    /// Ignore hard drops for 7F after a piece locks by itself.
    pub safelock: bool,
    /// Changing direction discards the other key's charge.
    pub cancel: bool,
    /// With infinite soft drop held, fall before moving on.
    pub prefer_soft: bool,
    pub irs: Buffering,
    pub ihs: Buffering,
}

impl Default for Handling {
    fn default() -> Self {
        Handling {
            das: 10.0, arr: 2.0, dcd: 0.0, sdf: 6.0, safelock: true, cancel: false, prefer_soft: false,
            irs: Buffering::Tap, ihs: Buffering::Tap,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action { Left, Right, Soft, Hard, Ccw, Cw, Flip, Hold }

#[derive(Clone, PartialEq, Debug)]
pub enum Event {
    Go,
    Spawn(usize),
    Move(i32),
    Wall(i32),
    Rotate { dir: i32, spin: Spin },
    Hold,
    HardDrop(i32),
    Lock { cells: [(i32, i32); 4], fault: bool },
    Clear { rows: Vec<(usize, Vec<u8>)>, spin: Spin, kind: usize, b2b: i32, combo: i32, all_clear: bool, points: u64 },
    /// A spin that cleared nothing.
    SpinZero { spin: Spin, kind: usize },
    LevelUp,
    Wipe,
    Over(bool),
}

#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub kind: usize,
    pub rot: usize,
    pub x: i32,
    pub y: f64,
    lowest: f64,
    locking: f64,
    resets: u32,
    rot_resets: u32,
    rotations: u32,
    spin: Spin,
    keys: u32,
    softened: bool,
}

impl Piece {
    fn cells_at(&self, x: i32, row: i32, rot: usize) -> [(i32, i32); 4] {
        cells(self.kind, rot).map(|(cx, cy)| (x + cx, row - cy))
    }
    pub fn row(&self) -> i32 { self.y.floor() as i32 }
    pub fn blocks(&self) -> [(i32, i32); 4] { self.cells_at(self.x, self.row(), self.rot) }
    pub fn lock_progress(&self, rules: &Rules) -> f64 { (self.locking / rules.lock_time.max(1.0)).clamp(0.0, 1.0) }
}

#[derive(Default, Clone, Debug)]
pub struct Stats {
    pub lines: u32,
    pub pieces: u32,
    pub keys: u32,
    pub score: u64,
    pub level: u32,
    pub faults: u32,
    pub max_combo: i32,
    pub max_b2b: i32,
    pub quads: u32,
    pub tspins: u32,
    pub all_clears: u32,
}

#[derive(Clone, Copy, Default)]
struct Shift { held: bool, das: f64, arr: f64 }

pub struct Game {
    pub rules: Rules,
    pub handling: Handling,
    /// Bottom row first. 0 is empty, otherwise piece id + 1.
    pub grid: Vec<Vec<u8>>,
    pub cur: Option<Piece>,
    pub hold: Option<usize>,
    pub hold_locked: bool,
    pub queue: Queue,
    pub stats: Stats,
    pub combo: i32,
    pub b2b: i32,
    pub over: Option<bool>,
    pub events: Vec<Event>,
    pub countdown: f64,
    steps: u64,
    sleep: f64,
    safelock: f64,
    shifts: [Shift; 2],
    last_dir: usize,
    soft: bool,
    rot_held: [bool; 3],
    hold_held: bool,
    irs: i32,
    ihs: bool,
    hit_wall: bool,
    last_clear: bool,
}

impl Game {
    pub fn new(rules: Rules, handling: Handling, seed: u64) -> Self {
        let mut g = Game {
            grid: vec![vec![0; rules.width]; rules.height + BUFFER],
            queue: Queue::new(rules.bag, seed, rules.no_szo),
            countdown: rules.countdown, rules, handling, cur: None, hold: None, hold_locked: false,
            stats: Stats { level: 1, ..Default::default() }, combo: -1, b2b: -1, over: None, events: vec![],
            steps: 0, sleep: 0.0, safelock: 0.0, shifts: [Shift::default(); 2], last_dir: 0, soft: false,
            rot_held: [false; 3], hold_held: false, irs: 0, ihs: false, hit_wall: false, last_clear: false,
        };
        if g.countdown <= 0.0 { g.begin(); }
        g
    }

    fn begin(&mut self) {
        self.countdown = 0.0;
        self.events.push(Event::Go);
        self.spawn_next();
    }

    /// Seconds played, not counting the countdown.
    pub fn time(&self) -> f64 { self.steps as f64 / STEPS_PER_SEC }

    pub fn gravity(&self) -> f64 {
        if self.rules.blitz { 1.0 / (BLITZ[(self.stats.level as usize - 1).min(14)].1 * 60.0) }
        else { self.rules.gravity + self.rules.gravity_increase * self.time() }
    }

    /// Lines still needed for the next Blitz level.
    pub fn level_left(&self) -> u32 {
        BLITZ.get(self.stats.level as usize - 1).map_or(0, |l| l.0.saturating_sub(self.stats.lines))
    }

    fn legal(&self, c: &[(i32, i32)]) -> bool {
        c.iter().all(|&(x, y)| {
            x >= 0 && y >= 0 && (x as usize) < self.rules.width && (y as usize) < self.grid.len()
                && self.grid[y as usize][x as usize] == 0
        })
    }
    fn filled(&self, x: i32, y: i32) -> bool { !self.legal(&[(x, y)]) }

    fn grounded(&self, p: &Piece) -> bool { !self.legal(&p.cells_at(p.x, p.row() - 1, p.rot)) }

    /// Row the current piece would land on.
    pub fn ghost(&self) -> Option<[(i32, i32); 4]> {
        let p = self.cur?;
        let mut row = p.row();
        while self.legal(&p.cells_at(p.x, row - 1, p.rot)) { row -= 1; }
        Some(p.cells_at(p.x, row, p.rot))
    }

    // ---- input ----

    pub fn press(&mut self, a: Action) {
        if self.over.is_some() { return; }
        if self.countdown <= 0.0 { self.stats.keys += 1; }
        match a {
            Action::Left | Action::Right => {
                let d = (a == Action::Right) as usize;
                self.shifts[d] = Shift { held: true, das: 0.0, arr: self.handling.arr };
                self.last_dir = d;
                if self.handling.cancel {
                    self.shifts[1 - d].das = 0.0;
                    self.shifts[1 - d].arr = self.handling.arr;
                }
                if let Some(p) = &mut self.cur { p.keys += 1; }
                self.shift_once(true);
            }
            Action::Soft => self.soft = true,
            Action::Hard => self.hard_drop(),
            Action::Ccw => { self.rot_held[0] = true; self.rotate(-1); }
            Action::Cw => { self.rot_held[1] = true; self.rotate(1); }
            Action::Flip => if self.rules.allow_180 { self.rot_held[2] = true; self.rotate(2); },
            Action::Hold => {
                self.hold_held = true;
                if self.cur.is_some() { self.do_hold(); }
                else if self.handling.ihs == Buffering::Tap { self.ihs = !self.ihs; }
            }
        }
    }

    pub fn release(&mut self, a: Action) {
        match a {
            Action::Left | Action::Right => {
                let d = (a == Action::Right) as usize;
                self.shifts[d].held = false;
                self.shifts[d].das = 0.0;
                if self.shifts[1 - d].held { self.last_dir = 1 - d; }
                if self.handling.cancel {
                    self.shifts[1 - d].das = 0.0;
                    self.shifts[1 - d].arr = self.handling.arr;
                }
            }
            Action::Soft => self.soft = false,
            Action::Ccw => self.rot_held[0] = false,
            Action::Cw => self.rot_held[1] = false,
            Action::Flip => self.rot_held[2] = false,
            Action::Hold => self.hold_held = false,
            Action::Hard => {}
        }
    }

    // ---- simulation ----

    /// Advances the game by 0.1F.
    pub fn step(&mut self) {
        if self.over.is_some() { return; }
        if self.countdown > 0.0 {
            self.shift_held();
            self.countdown -= SUB;
            if self.countdown <= EPS { self.begin(); }
            return;
        }
        self.steps += 1;
        self.safelock = (self.safelock - SUB).max(0.0);
        self.shift_held();
        if self.cur.is_some() {
            self.fall();
        } else {
            self.sleep -= SUB;
            if self.sleep <= EPS { self.spawn_next(); }
        }
        if self.over.is_none() && self.rules.time_limit > 0.0 && self.time() + EPS >= self.rules.time_limit {
            self.finish(true);
        }
    }

    fn finish(&mut self, won: bool) {
        self.over = Some(won);
        self.events.push(Event::Over(won));
    }

    fn shift_held(&mut self) {
        let d = self.last_dir;
        if !self.shifts[d].held { return; }
        let (das, arr) = (self.handling.das, self.handling.arr);
        let s = &mut self.shifts[d];
        let past = (SUB - (das - s.das).max(0.0)).max(0.0);
        s.das = (s.das + SUB).min(das);
        if s.das + EPS < das || self.cur.is_none() { return; }
        s.arr += past;
        if s.arr + EPS < arr { return; }
        let n = if arr <= 0.0 { self.rules.width } else { ((s.arr + EPS) / arr) as usize };
        s.arr -= arr * n as f64;
        for _ in 0..n { if !self.shift_once(false) { break; } }
    }

    fn shift_once(&mut self, tapped: bool) -> bool {
        let Some(mut p) = self.cur else { return false };
        let dir = if self.last_dir == 1 { 1 } else { -1 };
        if !self.legal(&p.cells_at(p.x + dir, p.row(), p.rot)) {
            if !self.hit_wall || tapped { self.events.push(Event::Wall(dir)); }
            self.hit_wall = true;
            return false;
        }
        p.x += dir;
        p.resets = (p.resets + 1).min(31);
        p.spin = Spin::None;
        self.hit_wall = false;
        self.cur = Some(p);
        if self.slams() { self.slam(); }
        if !self.out_of_resets() { self.cur.as_mut().unwrap().locking = 0.0; }
        self.events.push(Event::Move(dir));
        true
    }

    /// True when gravity is so high that pieces are always on the floor.
    fn slams(&self) -> bool {
        let h = self.rules.height as f64;
        if self.gravity() > h { return true; }
        self.soft && self.handling.prefer_soft
            && (self.handling.sdf >= SDF_INF || self.gravity() * self.handling.sdf > h)
    }

    fn slam(&mut self) { while self.cur.is_some_and(|p| !self.grounded(&p)) { self.descend(1.0); } }

    fn out_of_resets(&self) -> bool {
        !self.rules.infinite_movement && self.cur.is_some_and(|p| p.resets >= self.rules.lock_resets)
    }

    /// Moves down by up to one row. The row below must be free.
    fn descend(&mut self, by: f64) {
        let infinite = self.rules.infinite_movement;
        let soft = self.soft;
        let Some(p) = &mut self.cur else { return };
        let before = p.row();
        // Keep off whole numbers so floor() never lands on a boundary.
        let mut y = ((p.y - by) * 1e6).round() / 1e6;
        if y.fract() == 0.0 { y -= 1e-6; }
        p.y = y.max((before - 1) as f64 + 1e-6);
        p.spin = Spin::None;
        if p.y < p.lowest || infinite {
            p.lowest = p.lowest.min(p.y.floor());
            p.resets = 0;
            p.rot_resets = 0;
        }
        if p.row() < before {
            p.locking = 0.0;
            if soft {
                p.softened = true;
                self.stats.score += 1;
            }
        }
    }

    fn fall(&mut self) {
        let p = self.cur.unwrap();
        let mut fall = self.gravity() * SUB;
        if self.soft {
            let sdf = self.handling.sdf;
            fall = if sdf >= SDF_INF { 400.0 * SUB } else { (fall * sdf).max(0.05 * sdf * SUB) };
        }
        if self.out_of_resets() && self.grounded(&p) { return self.lock(false); }
        // Endless spinning gets heavier and heavier.
        let limit = self.rules.lock_resets + 15;
        if !self.rules.infinite_movement && p.rot_resets > limit {
            fall += 0.5 * SUB * (p.rot_resets - limit) as f64;
        }
        while fall > 0.0 {
            let mut p = self.cur.unwrap();
            if self.grounded(&p) {
                p.locking += SUB;
                self.cur = Some(p);
                if p.locking > self.rules.lock_time + EPS { self.lock(false); }
                return;
            }
            self.descend(fall.min(1.0));
            fall -= 1.0;
        }
    }

    fn cut_das(&mut self) {
        if !self.hit_wall || self.handling.dcd <= 0.0 { return; }
        for s in &mut self.shifts {
            s.das = s.das.min(self.handling.das - self.handling.dcd);
            s.arr = self.handling.arr;
        }
    }

    fn rotate(&mut self, dir: i32) {
        let Some(mut p) = self.cur else {
            if self.handling.irs == Buffering::Tap { self.irs = (self.irs + dir).rem_euclid(4); }
            return;
        };
        p.keys += if dir == 2 { 2 } else { 1 };
        self.cur = Some(p);
        self.turn(dir);
    }

    fn turn(&mut self, dir: i32) {
        let Some(p) = self.cur else { return };
        let exhausted = !self.rules.infinite_movement && p.rotations > self.rules.lock_resets + 15;
        let Some((mut n, kick)) = self.kicked(p, dir, exhausted) else { return };
        n.resets = (n.resets + 1).min(31);
        n.rot_resets = (n.rot_resets + 1).min(63);
        n.rotations += 1;
        // Kicks that slide a T two rows down always count as full spins.
        let strong = match (p.rot, n.rot) {
            (2, 3) | (0, 3) => kick == (1, 2),
            (2, 1) | (0, 1) => kick == (-1, 2),
            _ => false,
        };
        n.spin = self.detect_spin(&n, strong);
        self.cur = Some(n);
        self.cut_das();
        if !self.out_of_resets() { self.cur.as_mut().unwrap().locking = 0.0; }
        self.events.push(Event::Rotate { dir, spin: n.spin });
    }

    /// The rotated piece and the kick used, if any test position fits.
    fn kicked(&self, p: Piece, dir: i32, exhausted: bool) -> Option<(Piece, (i32, i32))> {
        let to = (p.rot as i32 + dir).rem_euclid(4) as usize;
        let mut n = Piece { rot: to, ..p };
        if self.legal(&n.blocks()) { return Some((n, (0, 0))); }
        for &(dx, dy) in kicks::table(self.rules.kicks, p.kind, p.rot, to) {
            let y = if exhausted { p.y } else { p.y.ceil() - 0.1 } - dy as f64;
            n.x = p.x + dx;
            n.y = y;
            if self.legal(&n.blocks()) { return Some((n, (dx, dy))); }
        }
        None
    }

    fn detect_spin(&self, p: &Piece, strong: bool) -> Spin {
        if self.rules.spins == Spins::None { return Spin::None; }
        if p.kind == T && self.grounded(p) {
            // Corners clockwise from top left; the two a rotation faces are the front.
            let at = [(0, 0), (2, 0), (2, 2), (0, 2)].map(|(x, y)| self.filled(p.x + x, p.row() - y));
            let front = at[p.rot] as u32 + at[(p.rot + 1) % 4] as u32;
            if at.iter().filter(|c| **c).count() >= 3 {
                return if front == 2 || strong { Spin::Full } else { Spin::Mini };
            }
        }
        let stuck = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter()
            .all(|&(x, y)| !self.legal(&p.cells_at(p.x + x, p.row() + y, p.rot)));
        if self.rules.spins == Spins::AllMiniPlus && stuck { Spin::Mini } else { Spin::None }
    }

    fn do_hold(&mut self) {
        let Some(p) = self.cur else { return };
        if self.hold_locked || !self.rules.allow_hold { return; }
        let next = self.hold.replace(p.kind);
        self.events.push(Event::Hold);
        let kind = next.unwrap_or_else(|| self.queue.pop());
        self.spawn(kind, true);
        self.hold_locked = true;
    }

    fn hard_drop(&mut self) {
        if self.cur.is_none() || !self.rules.allow_hard_drop || self.safelock > EPS { return; }
        let from = self.cur.unwrap().row();
        let score = self.stats.score;
        self.slam();
        let rows = from - self.cur.unwrap().row();
        self.stats.score = score + 2 * rows as u64;
        self.events.push(Event::HardDrop(rows));
        self.lock(true);
    }

    fn spawn_next(&mut self) {
        let k = self.queue.pop();
        self.hold_locked = false;
        self.spawn(k, false);
    }

    fn piece(&self, kind: usize) -> Piece {
        let h = self.rules.height as f64;
        Piece {
            kind, rot: 0, x: (self.rules.width as i32 - SHAPES[kind].0).div_euclid(2), y: h + 2.04, lowest: h + 2.0,
            locking: 0.0, resets: 0, rot_resets: 0, rotations: 0, spin: Spin::None, keys: 0, softened: false,
        }
    }

    fn spawn(&mut self, kind: usize, from_hold: bool) {
        if self.handling.irs == Buffering::Hold {
            self.irs = (self.rot_held[1] as i32 - self.rot_held[0] as i32 + 2 * self.rot_held[2] as i32).rem_euclid(4);
        }
        let ihs = !from_hold && (std::mem::take(&mut self.ihs) || (self.handling.ihs == Buffering::Hold && self.hold_held));
        self.cut_das();
        self.hit_wall = false;
        self.cur = Some(self.piece(kind));
        self.events.push(Event::Spawn(kind));
        if ihs && self.rules.allow_hold { return self.do_hold(); }
        // Buffered rotation can save a blocked spawn.
        let irs = std::mem::take(&mut self.irs);
        if irs != 0 { self.turn(if irs == 3 { -1 } else { irs }); }
        if !self.legal(&self.cur.unwrap().blocks()) && !self.clutch() {
            if !self.rules.endless { return self.finish(false); }
            for r in &mut self.grid { r.fill(0); }
            self.combo = -1;
            self.b2b = -1;
            self.events.push(Event::Wipe);
        }
        if self.slams() { self.slam(); }
    }

    /// After a line clear, a blocked piece is pushed above the stack.
    fn clutch(&mut self) -> bool {
        if !self.rules.clutch || !self.last_clear { return false; }
        let mut p = self.cur.unwrap();
        while p.row() < self.grid.len() as i32 {
            p.y += 1.0;
            p.lowest += 1.0;
            if self.legal(&p.blocks()) {
                self.cur = Some(p);
                return true;
            }
        }
        false
    }

    fn lock(&mut self, hard: bool) {
        let p = self.cur.take().unwrap();
        if !hard && self.handling.safelock { self.safelock = 7.0; }
        let blocks = p.blocks();
        let fault = !p.softened && p.keys > self.fewest_keys(&p);
        for (x, y) in blocks { self.grid[y as usize][x as usize] = p.kind as u8 + 1; }
        self.stats.pieces += 1;
        self.stats.faults += fault as u32;
        self.events.push(Event::Lock { cells: blocks, fault });

        let mut rows = vec![];
        for y in 0..self.grid.len() { if self.grid[y].iter().all(|c| *c != 0) { rows.push((y, self.grid[y].clone())); } }
        let lines = rows.len() as u32;
        self.grid.retain(|r| r.contains(&0));
        self.grid.resize(self.rules.height + BUFFER, vec![0; self.rules.width]);
        self.last_clear = lines > 0;
        self.score_lock(p, rows);

        if self.rules.goal_lines > 0 && self.stats.lines >= self.rules.goal_lines { return self.finish(true); }
        self.sleep = if lines > 0 { self.rules.line_are } else { self.rules.are };
        if self.sleep <= 0.0 { self.spawn_next(); }
    }

    fn score_lock(&mut self, p: Piece, rows: Vec<(usize, Vec<u8>)>) {
        let lines = rows.len();
        let level = if self.rules.blitz { self.stats.level as u64 } else { 1 };
        if p.kind == T && p.spin != Spin::None { self.stats.tspins += 1; }
        let mut points = match p.spin {
            Spin::None => [0, 100, 300, 500, 800],
            Spin::Mini => [100, 200, 400, 800, 1600],
            Spin::Full => [400, 800, 1200, 1600, 2600],
        }[lines.min(4)] as u64;
        if lines == 0 {
            self.combo = -1;
            self.stats.score += points * level;
            if p.spin != Spin::None { self.events.push(Event::SpinZero { spin: p.spin, kind: p.kind }); }
            return;
        }
        if lines == 4 || p.spin != Spin::None {
            self.b2b += 1;
            if self.b2b > 0 { points = points * 3 / 2; }
        } else {
            self.b2b = -1;
        }
        self.combo += 1;
        points += 50 * self.combo as u64;
        let all_clear = self.grid.iter().all(|r| r.iter().all(|c| *c == 0));
        if all_clear { points += 3500; }
        points *= level;

        let s = &mut self.stats;
        s.score += points;
        s.lines += lines as u32;
        s.quads += (lines == 4) as u32;
        s.all_clears += all_clear as u32;
        s.max_combo = s.max_combo.max(self.combo);
        s.max_b2b = s.max_b2b.max(self.b2b);
        self.events.push(Event::Clear { rows, spin: p.spin, kind: p.kind, b2b: self.b2b, combo: self.combo, all_clear, points });
        if self.rules.blitz {
            let level = 1 + BLITZ.iter().take_while(|l| self.stats.lines >= l.0).count() as u32;
            if level > self.stats.level {
                self.stats.level = level;
                self.events.push(Event::LevelUp);
            }
        }
    }

    /// Fewest key presses that reach this column and orientation on an empty board.
    fn fewest_keys(&self, target: &Piece) -> u32 {
        let shape = |p: &Piece| {
            let mut b = p.blocks();
            let low = b.iter().map(|c| c.1).min().unwrap();
            for c in &mut b { c.1 -= low; }
            b.sort();
            b
        };
        let goal = shape(target);
        let empty = Game { grid: vec![vec![0; self.rules.width]; self.grid.len()], ..Game::blank(&self.rules) };
        let mut level = vec![empty.piece(target.kind)];
        let mut seen = vec![];
        for keys in 0..8 {
            let mut next = vec![];
            for p in level {
                if shape(&p) == goal { return keys; }
                if seen.contains(&(p.x, p.rot)) { continue; }
                seen.push((p.x, p.rot));
                for d in [-1, 1] {
                    let mut q = p;
                    let mut first = true;
                    while empty.legal(&q.cells_at(q.x + d, q.row(), q.rot)) {
                        q.x += d;
                        if std::mem::take(&mut first) { next.push(q); }
                    }
                    next.push(q);
                    // Kicks may change the height, which does not matter here.
                    if let Some((r, _)) = empty.kicked(p, d, false) { next.push(Piece { y: p.y, ..r }); }
                }
            }
            level = next;
        }
        u32::MAX
    }

    fn blank(rules: &Rules) -> Game {
        Game::new(Rules { countdown: 1.0, ..rules.clone() }, Handling::default(), 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(rules: Rules, h: Handling, kind: usize) -> Game {
        let mut g = Game::new(rules, h, 1);
        g.cur = Some(g.piece(kind));
        g.events.clear();
        g
    }
    fn run(g: &mut Game, frames: f64) { for _ in 0..(frames / SUB).round() as usize { g.step(); } }
    /// Rows are written top to bottom and end on the floor.
    fn paint(g: &mut Game, rows: &[&str]) {
        for (i, r) in rows.iter().rev().enumerate() {
            for (x, c) in r.bytes().enumerate() { g.grid[i][x] = if c == b'#' { 1 } else { 0 }; }
        }
    }
    fn still() -> Rules { Rules { gravity: 0.0, ..Default::default() } }

    #[test]
    fn das_and_arr_timing() {
        let mut g = game(still(), Handling::default(), T);
        g.press(Action::Right);
        assert_eq!(g.cur.unwrap().x, 4);
        run(&mut g, 9.9);
        assert_eq!(g.cur.unwrap().x, 4);
        run(&mut g, 0.1);
        assert_eq!(g.cur.unwrap().x, 5);
        run(&mut g, 1.9);
        assert_eq!(g.cur.unwrap().x, 5);
        run(&mut g, 0.1);
        assert_eq!(g.cur.unwrap().x, 6);
    }

    #[test]
    fn zero_arr_reaches_the_wall_at_once() {
        let mut g = game(still(), Handling { arr: 0.0, ..Default::default() }, T);
        g.press(Action::Left);
        run(&mut g, 10.0);
        assert_eq!(g.cur.unwrap().x, 0);
    }

    #[test]
    fn releasing_returns_to_the_other_direction() {
        let mut g = game(still(), Handling { arr: 0.0, ..Default::default() }, T);
        g.press(Action::Left);
        run(&mut g, 10.0);
        g.press(Action::Right);
        assert_eq!(g.cur.unwrap().x, 1);
        g.release(Action::Right);
        run(&mut g, 0.1);
        assert_eq!(g.cur.unwrap().x, 0, "left stays charged");
    }

    #[test]
    fn gravity_speed() {
        let mut g = game(Rules { gravity: 0.02, ..Default::default() }, Handling::default(), T);
        let y = g.cur.unwrap().row();
        run(&mut g, 501.0);
        assert_eq!(y - g.cur.unwrap().row(), 10);
        run(&mut g, 2.0);
        assert_eq!(y - g.cur.unwrap().row(), 11, "pieces start 0.04 of a row up");
    }

    #[test]
    fn locks_after_thirty_frames() {
        let mut g = game(still(), Handling::default(), T);
        g.slam();
        run(&mut g, 30.0);
        assert_eq!(g.stats.pieces, 0, "gravity zero never locks");
        let mut g = game(Rules::default(), Handling::default(), T);
        g.slam();
        run(&mut g, 30.0);
        assert_eq!(g.stats.pieces, 0);
        run(&mut g, 0.1);
        assert_eq!(g.stats.pieces, 1);
    }

    #[test]
    fn fifteen_resets_then_forced_lock() {
        let mut g = game(Rules::default(), Handling::default(), T);
        g.slam();
        for i in 0..14 {
            let a = if i % 2 == 0 { Action::Left } else { Action::Right };
            g.press(a);
            g.release(a);
            run(&mut g, 20.0);
        }
        assert_eq!(g.stats.pieces, 0);
        g.press(Action::Left);
        run(&mut g, 0.1);
        assert_eq!(g.stats.pieces, 1);
    }

    #[test]
    fn hard_drop_is_ignored_right_after_a_natural_lock() {
        let mut g = game(Rules::default(), Handling::default(), T);
        g.slam();
        run(&mut g, 30.1);
        g.press(Action::Hard);
        assert_eq!(g.stats.pieces, 1);
        run(&mut g, 7.0);
        g.press(Action::Hard);
        assert_eq!(g.stats.pieces, 2);
    }

    #[test]
    fn tspin_double() {
        let mut g = game(Rules { spins: Spins::TSpins, ..still() }, Handling::default(), T);
        paint(&mut g, &["###.......", "###...####", "####.#####"]);
        // Fill so the slot under the overhang is a proper T-spin double.
        g.grid[2] = vec![1, 1, 1, 0, 0, 1, 0, 0, 0, 0];
        g.press(Action::Cw);
        g.release(Action::Cw);
        while g.cur.unwrap().x + 1 != 4 { let a = if g.cur.unwrap().x + 1 > 4 { Action::Left } else { Action::Right }; g.press(a); g.release(a); }
        g.cur.as_mut().unwrap().rot = 3;
        g.slam();
        g.press(Action::Ccw);
        assert_eq!(g.cur.unwrap().rot, 2);
        assert_eq!(g.cur.unwrap().spin, Spin::Full);
        g.press(Action::Hard);
        assert_eq!((g.stats.lines, g.stats.score), (2, 1200));
        assert_eq!(g.b2b, 0);
    }

    #[test]
    fn i_kicks_mirror_left_and_right() {
        for (wall, dir) in [(0i32, -1), (9, 1)] {
            let mut g = game(still(), Handling::default(), I);
            let mut p = g.cur.unwrap();
            p.rot = if wall == 0 { 3 } else { 1 };
            p.x = if wall == 0 { -1 } else { 7 };
            g.cur = Some(p);
            g.turn(dir);
            let xs: Vec<i32> = g.cur.unwrap().blocks().iter().map(|c| c.0).collect();
            assert!(xs.contains(&wall), "{xs:?}");
            assert_eq!(g.cur.unwrap().rot % 2, 0);
        }
    }

    #[test]
    fn quads_score_back_to_back() {
        let mut g = game(still(), Handling::default(), I);
        for want in [800, 800 + 1200 + 50] {
            paint(&mut g, &["#########."; 4]);
            g.grid[10][0] = 1; // stops this being an all clear
            let mut p = g.piece(I);
            p.rot = 1;
            p.x = 7;
            g.cur = Some(p);
            g.slam();
            g.lock(true);
            assert_eq!(g.stats.score, want);
            for r in &mut g.grid { r.fill(0); }
        }
        assert_eq!(g.stats.quads, 2);
    }

    #[test]
    fn hold_once_per_piece() {
        let mut g = game(still(), Handling::default(), T);
        g.press(Action::Hold);
        assert_eq!(g.hold, Some(T));
        let k = g.cur.unwrap().kind;
        g.press(Action::Hold);
        assert_eq!((g.hold, g.cur.unwrap().kind), (Some(T), k));
        g.press(Action::Hard);
        g.press(Action::Hold);
        assert_eq!(g.hold.is_some() && g.cur.unwrap().kind == T, true);
    }

    #[test]
    fn blitz_levels_and_time_limit() {
        let mut g = game(Rules { blitz: true, time_limit: 120.0, endless: true, ..Default::default() }, Handling::default(), I);
        assert!((g.gravity() - 1.0 / 60.0).abs() < 1e-9);
        g.stats.lines = 2;
        paint(&mut g, &["######...."]);
        g.cur = Some(Piece { x: 6, ..g.piece(I) });
        g.press(Action::Hard);
        assert_eq!((g.stats.lines, g.stats.level, g.level_left()), (3, 2, 5));
        run(&mut g, 7200.0);
        assert_eq!(g.over, Some(true));
        assert!((g.time() - 120.0).abs() < 1e-6);
    }

    #[test]
    fn top_out_and_endless() {
        for endless in [false, true] {
            let mut g = Game::new(Rules { endless, ..still() }, Handling::default(), 5);
            for _ in 0..30 { g.press(Action::Hard); }
            assert_eq!(g.over, if endless { None } else { Some(false) });
        }
    }

    #[test]
    fn finesse() {
        let mut g = game(still(), Handling::default(), T);
        g.press(Action::Hard);
        assert_eq!(g.stats.faults, 0);
        g.cur = Some(g.piece(T));
        for _ in 0..3 { g.press(Action::Left); g.release(Action::Left); }
        g.press(Action::Hard);
        assert_eq!(g.stats.faults, 1, "three taps to the wall should have been one hold");
    }

    #[test]
    fn countdown_charges_das_and_buffers() {
        let mut g = Game::new(Rules { countdown: 60.0, ..still() }, Handling { arr: 0.0, ..Default::default() }, 1);
        g.press(Action::Left);
        g.press(Action::Cw);
        run(&mut g, 60.0);
        assert_eq!(g.cur.unwrap().rot, 1);
        assert_eq!(g.time(), 0.0);
        run(&mut g, 0.1);
        assert!(g.cur.unwrap().blocks().iter().any(|c| c.0 == 0));
    }

    #[test]
    fn random_play_never_breaks() {
        use Action::*;
        for seed in 1..60 {
            let mut r = crate::rng::Rng::new(seed * 7919);
            let rules = Rules { gravity: if seed % 3 == 0 { 30.0 } else { 0.1 }, endless: true, ..Default::default() };
            let mut g = Game::new(rules, Handling { arr: 0.0, sdf: 41.0, prefer_soft: seed % 2 == 0, dcd: 1.0, irs: Buffering::Hold, ihs: Buffering::Hold, ..Default::default() }, seed);
            for _ in 0..4000 {
                let a = [Left, Right, Soft, Hard, Ccw, Cw, Flip, Hold][(r.float() * 8.0) as usize];
                if r.float() < 0.5 { g.press(a) } else { g.release(a) }
                g.step();
                let p = g.cur.unwrap();
                assert!(g.legal(&p.blocks()), "piece overlaps the stack");
                assert!(g.grid.iter().all(|r| r.contains(&0)), "full row left behind");
            }
        }
    }
}
