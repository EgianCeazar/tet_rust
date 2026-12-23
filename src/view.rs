//! The playing screen: board, side panels, action text and effects.
use crate::audio::{Audio, Fx};
use crate::config::{Config, Mode, K};
use crate::engine::{cells, Event, Game, Spin, BUFFER, T};
use crate::ui::*;
use macroquad::prelude::*;

struct Spark { p: Vec2, v: Vec2, life: f32, c: Color }
struct Flash { row: usize, t: f32 }
struct Note { text: String, c: Color, size: f32, t: f32 }

/// A damped spring that always pulls back to zero.
#[derive(Default)]
struct Spring { x: f32, v: f32 }
impl Spring {
    fn update(&mut self, dt: f32) {
        self.v += (-420.0 * self.x - 26.0 * self.v) * dt;
        self.x += self.v * dt;
    }
}

/// Positions inside effects are in cells, with y counted up from the floor.
#[derive(Default)]
pub struct View {
    sparks: Vec<Spark>, flashes: Vec<Flash>, notes: Vec<Note>, sx: Spring, sy: Spring, tilt: Spring,
    shake: f32, danger: f32, time: f32, go: f32, last_count: i32, fault: f32,
}

fn piece_name(k: usize) -> char { "ZLOSIJT".as_bytes()[k] as char }

impl View {
    fn spark(&mut self, cfg: &Config, at: Vec2, c: Color, n: usize, speed: f32) {
        let n = n as f32 * cfg.pct(K::Particles);
        let n = n as usize + (rand::gen_range(0.0, 1.0) < n.fract()) as usize;
        for _ in 0..n {
            let a = rand::gen_range(0.0, std::f32::consts::TAU);
            self.sparks.push(Spark { p: at, v: vec2(a.cos(), a.sin()) * rand::gen_range(0.2, 1.0) * speed, life: rand::gen_range(0.3, 0.9), c });
        }
    }
    fn note(&mut self, text: String, c: Color, size: f32) { self.notes.push(Note { text, c, size, t: 0.0 }); }

    /// Turns what just happened in the game into sound and motion.
    pub fn react(&mut self, g: &Game, cfg: &Config, mode: Mode, audio: &Audio, events: &[Event]) {
        let words = cfg.get(K::ActionText) as u8;
        for e in events {
            match e {
                Event::Go => { self.go = 0.7; if mode != Mode::Zen { audio.play(Fx::Go); } }
                Event::Spawn(_) => if cfg.on(K::HearNext) {
                    let shown = if mode == Mode::Custom { cfg.get(K::CNext) as usize } else { 5 };
                    if let Some(k) = g.queue.peek(shown).last() { audio.note(k); }
                },
                Event::Move(d) => audio.play_side(Fx::Move, *d),
                Event::Wall(d) => { self.sx.v += *d as f32 * 5.0; audio.play_side(Fx::Wall, *d); }
                Event::Rotate { dir, spin } => {
                    audio.play(if *spin == Spin::None { Fx::Rotate } else { Fx::Spin });
                    if *spin != Spin::None && cfg.on(K::SpinBoard) && g.cur.is_some_and(|p| p.kind == T) {
                        self.tilt.v += if *dir == -1 { -1.1 } else { 1.1 };
                    }
                }
                Event::Hold => audio.play(Fx::Hold),
                Event::HardDrop(rows) => { self.sy.v += 5.0 + (*rows as f32).min(20.0) * 0.25; audio.play(Fx::Drop); }
                Event::Lock { cells, fault } => {
                    audio.play(Fx::Lock);
                    for (x, y) in cells {
                        let c = g.grid.get(*y as usize).map_or(0, |r| r[*x as usize]);
                        self.spark(cfg, vec2(*x as f32 + 0.5, *y as f32), color(c), 2, 5.0);
                    }
                    if *fault {
                        self.fault = 0.4;
                        if cfg.alert(mode) { audio.play(Fx::Fault); }
                    }
                }
                Event::SpinZero { spin, kind } => if words > 0 {
                    let mini = if *spin == Spin::Mini { "MINI " } else { "" };
                    self.note(format!("{mini}{}-SPIN", piece_name(*kind)), color(*kind as u8 + 1), 30.0);
                },
                Event::Clear { rows, spin, kind, b2b, combo, all_clear, points } => {
                    let n = rows.len();
                    let big = n >= 4 || *spin != Spin::None;
                    audio.play(if *all_clear { Fx::AllClear } else if *spin != Spin::None { Fx::SpinClear } else if n >= 4 { Fx::Quad } else { Fx::Clear });
                    self.shake += if big { 0.35 } else { 0.05 * n as f32 };
                    for (y, row) in rows {
                        self.flashes.push(Flash { row: *y, t: 0.0 });
                        for (x, c) in row.iter().enumerate() {
                            self.spark(cfg, vec2(x as f32 + 0.5, *y as f32 + 0.5), color(*c), if big { 6 } else { 3 }, 9.0);
                        }
                    }
                    if words == 2 || (words == 1 && (big || *all_clear)) {
                        self.notes.clear();
                        if *spin != Spin::None {
                            let mini = if *spin == Spin::Mini { "MINI " } else { "" };
                            self.note(format!("{mini}{}-SPIN", piece_name(*kind)), color(*kind as u8 + 1), 30.0);
                        }
                        self.note(["", "SINGLE", "DOUBLE", "TRIPLE", "QUAD"][n.min(4)].into(), INK, 44.0);
                        if *b2b > 0 { self.note(format!("BACK-TO-BACK x{b2b}"), AMBER, 22.0); }
                        if *combo > 0 { self.note(format!("{combo} COMBO"), TEAL, 28.0); }
                        if *all_clear { self.note("ALL CLEAR".into(), AMBER, 40.0); }
                        self.note(format!("+{}", commas(*points)), DIM, 22.0);
                    }
                }
                Event::LevelUp => { audio.play(Fx::LevelUp); if words > 0 { self.note(format!("LEVEL {}", g.stats.level), AMBER, 30.0); } }
                Event::Wipe => { self.shake += 0.5; audio.play(Fx::TopOut); self.note("BOARD CLEARED".into(), ALERT, 26.0); }
                Event::Over(won) => audio.play(if *won { Fx::Finish } else { Fx::TopOut }),
            }
        }
    }

    pub fn update(&mut self, g: &Game, cfg: &Config, audio: &Audio, stride: bool, dt: f32) {
        // Springs are stiff, so take small steps even after a slow frame.
        let dt = dt.min(0.1);
        for _ in 0..(dt / 0.004).ceil() as usize {
            let d = dt / (dt / 0.004).ceil();
            for s in [&mut self.sx, &mut self.sy, &mut self.tilt] { s.update(d); }
        }
        self.time += dt;
        self.go = (self.go - dt).max(0.0);
        self.fault = (self.fault - dt).max(0.0);
        self.shake *= (-9.0 * dt).exp();
        for s in &mut self.sparks { s.life -= dt; s.v.y -= 22.0 * dt; s.p += s.v * dt; }
        self.sparks.retain(|s| s.life > 0.0);
        for f in &mut self.flashes { f.t += dt; }
        self.flashes.retain(|f| f.t < 0.35);
        for n in &mut self.notes { n.t += dt; }
        self.notes.retain(|n| n.t < 1.6);
        let top = g.grid.iter().rposition(|r| r.iter().any(|c| *c != 0)).map_or(0, |y| y + 1);
        let want = (cfg.on(K::Danger) && top + 4 > g.rules.height) as u8 as f32;
        self.danger += (want - self.danger) * (1.0 - (-6.0 * dt).exp());
        let count = (g.countdown / if stride { 30.0 } else { 60.0 }).ceil() as i32;
        if count != self.last_count && count > 0 { audio.play(Fx::Count); }
        self.last_count = count;
    }

    pub fn draw(&self, g: &Game, cfg: &Config, mode: Mode, ui: &Ui, best: Option<f64>) {
        let (w, h) = (g.rules.width as f32, g.rules.height as f32);
        let zoom = cfg.get(K::Zoom) as f32 / 100.0;
        let u = ((screen_height() * 0.76 / h).min(screen_width() / (w + 15.0)) * zoom).floor().max(4.0);
        let s = ui.s * zoom;
        let bounce = cfg.pct(K::Bounce);
        let jolt = self.shake * cfg.pct(K::Shake) * u;
        let cx = screen_width() / 2.0 + self.sx.x * bounce * u + jolt * (self.time * 71.0).sin();
        let cy = screen_height() * 0.49 + self.sy.x * bounce * u + jolt * (self.time * 83.0).cos();
        let (bw, bh) = (w * u, h * u);
        let m = Mat4::from_translation(vec3(cx, cy, 0.0)) * Mat4::from_rotation_z(self.tilt.x)
            * Mat4::from_translation(vec3(-bw / 2.0, -bh / 2.0, 0.0));
        // From here on the origin is the top left corner of the board.
        unsafe { get_internal_gl().quad_gl.push_model_matrix(m) };
        let sy = |row: f32| bh - row * u;

        draw_rectangle(0.0, 0.0, bw, bh, Color::new(0.02, 0.025, 0.04, cfg.pct(K::Board)));
        let line = Color::new(1.0, 1.0, 1.0, cfg.pct(K::Grid) * 0.8);
        for x in 1..g.rules.width { draw_line(x as f32 * u, 0.0, x as f32 * u, bh, 1.0, line); }
        for y in 1..g.rules.height { draw_line(0.0, y as f32 * u, bw, y as f32 * u, 1.0, line); }

        let dead = g.over == Some(false);
        for (y, row) in g.grid.iter().enumerate().take(g.rules.height + BUFFER) {
            for (x, c) in row.iter().enumerate() {
                if *c != 0 { mino(x as f32 * u, sy(y as f32 + 1.0), u, color(if dead { 0 } else { *c }), 1.0); }
            }
        }
        if let (Some(p), None) = (g.cur, g.over) {
            let c = color(p.kind as u8 + 1);
            let visible = mode != Mode::Custom || cfg.on(K::CShadow);
            if let (true, Some(cells)) = (visible, g.ghost()) {
                let gc = if cfg.on(K::ColorShadow) { c } else { Color::new(0.8, 0.82, 0.88, 1.0) };
                for (x, y) in cells { mino(x as f32 * u, sy(y as f32 + 1.0), u, gc, cfg.pct(K::Shadow)); }
            }
            // The piece pales as its lock delay runs out.
            let c = mix(c, WHITE, p.lock_progress(&g.rules) as f32 * 0.4);
            for (x, y) in p.blocks() { mino(x as f32 * u, sy(y as f32 + 1.0), u, c, 1.0); }
        }
        for f in &self.flashes {
            let k = 1.0 - f.t / 0.35;
            let grow = (1.0 - k) * u * 0.8;
            draw_rectangle(-grow, sy(f.row as f32 + 1.0) + u * (1.0 - k) * 0.5, bw + grow * 2.0, u * k, Color::new(1.0, 1.0, 1.0, k * cfg.pct(K::Flash)));
        }
        for p in &self.sparks {
            let r = u * 0.13 * p.life.min(0.6) / 0.6;
            draw_rectangle(p.p.x * u - r, sy(p.p.y) - r, r * 2.0, r * 2.0, fade(p.c, (p.life * 2.0).min(1.0)));
        }

        // Frame: open at the top, red in danger or after a finesse fault.
        let alarm = (self.danger * (0.65 + 0.35 * (self.time * 7.0).sin())).max(if cfg.pro(mode) { self.fault * 2.0 } else { 0.0 });
        let edge = mix(Color::new(0.75, 0.8, 0.9, 1.0), ALERT, alarm.min(1.0));
        let e = (u * 0.09).max(2.0);
        draw_rectangle(-e, 0.0, e, bh + e, edge);
        draw_rectangle(bw, 0.0, e, bh + e, edge);
        draw_rectangle(0.0, bh, bw, e, edge);
        if self.danger > 0.02 { draw_rectangle(0.0, 0.0, bw, bh, fade(ALERT, alarm * 0.06)); }

        self.draw_sides(g, cfg, mode, ui, u, s, bw, bh, best);
        self.draw_center(g, cfg, mode, ui, s, bw, bh);
        unsafe { get_internal_gl().quad_gl.pop_model_matrix() };
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_sides(&self, g: &Game, cfg: &Config, mode: Mode, ui: &Ui, u: f32, s: f32, bw: f32, bh: f32, best: Option<f64>) {
        let gap = u * 0.45;
        let pw = u * 4.8;
        let head = u * 1.0;
        let panel = |x: f32, title: &str, ph: f32| {
            draw_rectangle(x, 0.0, pw, ph, Color::new(0.02, 0.025, 0.04, cfg.pct(K::Board)));
            draw_rectangle(x, 0.0, pw, head, Color::new(0.75, 0.8, 0.9, 1.0));
            ui.text(title, x + u * 0.25, head * 0.77, u * 0.78, Color::new(0.05, 0.06, 0.09, 1.0), 0.0);
        };
        let icon = |k: usize, cx: f32, cy: f32, c: Color| {
            let v = u * 0.88;
            let b = cells(k, 0);
            let span = |f: fn(&(i32, i32)) -> i32| (b.iter().map(f).min().unwrap() as f32, b.iter().map(f).max().unwrap() as f32 + 1.0);
            let ((x0, x1), (y0, y1)) = (span(|c| c.0), span(|c| c.1));
            for (x, y) in b { mino(cx + (x as f32 - (x0 + x1) / 2.0) * v, cy + (y as f32 - (y0 + y1) / 2.0) * v, v, c, 1.0); }
        };
        let custom = mode == Mode::Custom;
        if !custom || cfg.on(K::CHold) {
            let x = -gap - pw;
            panel(x, "HOLD", head + u * 2.9);
            if let Some(k) = g.hold {
                icon(k, x + pw / 2.0, head + u * 1.45, color(if g.hold_locked && cfg.on(K::GrayHold) { 0 } else { k as u8 + 1 }));
            }
        }
        let n = if custom { cfg.get(K::CNext) as usize } else { 5 };
        if n > 0 {
            let x = bw + gap;
            panel(x, "NEXT", head + u * (2.7 * n as f32 + 0.2));
            for (i, k) in g.queue.peek(n).enumerate() { icon(k, x + pw / 2.0, head + u * (1.45 + 2.7 * i as f32), color(k as u8 + 1)); }
        }

        // Left column, from the bottom up.
        let st = &g.stats;
        let t = g.time().max(0.001);
        let x = -gap - u * 0.1;
        let mut y = bh - u * 0.1;
        let mut stat = |label: &str, value: String, small: String| {
            ui.text(&small, x, y, 22.0 * s, DIM, 1.0);
            let w = measure_text(&small, ui.font.as_ref(), (22.0 * s).round().max(1.0) as u16, 1.0).width;
            ui.text(&value, x - w - if small.is_empty() { 0.0 } else { 8.0 * s }, y, 34.0 * s, INK, 1.0);
            ui.text(label, x, y - 36.0 * s, 18.0 * s, DIM, 1.0);
            y -= 82.0 * s;
        };
        if mode != Mode::Blitz { stat("TIME", clock(g.time()), String::new()); }
        let goal = if g.rules.goal_lines > 0 { format!("/ {}", g.rules.goal_lines) } else { String::new() };
        stat("LINES", st.lines.to_string(), goal);
        stat("PIECES", st.pieces.to_string(), format!("{:.2}/s", st.pieces as f64 / t));
        if mode == Mode::Blitz { stat("LEVEL", st.level.to_string(), format!("{} to go", g.level_left())); }
        if cfg.pro(mode) {
            stat("INPUTS", st.keys.to_string(), format!("{:.2}/p", st.keys as f64 / st.pieces.max(1) as f64));
            stat("FINESSE FAULTS", st.faults.to_string(), String::new());
        }

        // Action text sits above the stats, newest group only.
        let mut ny = u * 6.2;
        for n in &self.notes {
            let k = (n.t * 9.0).min(1.0);
            let a = ((1.6 - n.t) * 2.5).min(1.0);
            ny += n.size * s * 1.05;
            ui.text(&n.text, x - (1.0 - k) * 30.0 * s, ny, n.size * s, fade(n.c, a * k), 1.0);
        }

        // Under the board.
        let by = bh + 64.0 * s;
        if g.rules.time_limit > 0.0 {
            let left = g.rules.time_limit - g.time();
            let c = if left < 10.0 { ALERT } else { INK };
            ui.text(&clock(left), bw + gap, bh - u * 0.1, 34.0 * s, c, 0.0);
            ui.text("TIME LEFT", bw + gap, bh - u * 0.1 - 36.0 * s, 18.0 * s, DIM, 0.0);
        }
        if mode != Mode::Lines40 { ui.text(&commas(st.score), bw / 2.0, by, 52.0 * s, INK, 0.5); }
        else { ui.text(&clock(g.time()), bw / 2.0, by, 52.0 * s, INK, 0.5); }
        let pb = match (mode, best) {
            (Mode::Lines40, Some(b)) => format!("40 LINES   PB {}", clock(b)),
            (Mode::Blitz, Some(b)) => format!("BLITZ   PB {}", commas(b as u64)),
            _ => mode.title().into(),
        };
        ui.text(&pb, bw / 2.0, by + 32.0 * s, 20.0 * s, DIM, 0.5);
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_center(&self, g: &Game, cfg: &Config, mode: Mode, ui: &Ui, s: f32, bw: f32, bh: f32) {
        if cfg.pro(mode) && g.over.is_none() {
            let big = match mode {
                Mode::Lines40 => 40u32.saturating_sub(g.stats.lines).to_string(),
                _ => format!("{:.0}", (g.rules.time_limit - g.time()).ceil()),
            };
            ui.text(&big, bw / 2.0, bh * 0.2, 130.0 * s, Color::new(1.0, 1.0, 1.0, 0.13), 0.5);
        }
        let stride = cfg.stride(mode);
        if g.countdown > 0.0 {
            let len = if stride { 30.0 } else { 60.0 };
            let i = (g.countdown / len).ceil().clamp(1.0, 3.0) as usize;
            let k = ((i as f64 * len - g.countdown) / len) as f32;
            let word = if stride { ["", "GO", "SET", "READY"][i] } else { ["", "1", "2", "3"][i] };
            ui.text(word, bw / 2.0, bh * 0.45, (if stride { 90.0 } else { 150.0 }) * s, fade(AMBER, 1.0 - k * 0.6), 0.5);
        } else if self.go > 0.0 && mode != Mode::Zen && !stride {
            ui.text("GO!", bw / 2.0, bh * 0.45, 130.0 * s, fade(AMBER, self.go / 0.7), 0.5);
        }
    }
}
