#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
//! An offline stacker that follows TETR.IO's solo rules, handling and piece generation.
mod audio;
mod config;
mod engine;
mod kicks;
mod rng;
mod ui;
mod view;

use audio::{Audio, Fx};
use config::*;
use engine::Game;
use macroquad::miniquad;
use macroquad::prelude::*;
use ui::*;
use view::View;

/// Keyboard events in the order they happened.
#[derive(Default)]
struct Keys { events: Vec<(KeyCode, Press)>, held: Vec<KeyCode> }
#[derive(Clone, Copy, PartialEq)]
enum Press { Down, Repeat, Up }

impl miniquad::EventHandler for Keys {
    fn update(&mut self) {}
    fn draw(&mut self) {}
    fn key_down_event(&mut self, k: KeyCode, _: miniquad::KeyMods, repeat: bool) {
        self.events.push((k, if repeat { Press::Repeat } else { Press::Down }));
    }
    fn key_up_event(&mut self, k: KeyCode, _: miniquad::KeyMods) { self.events.push((k, Press::Up)); }
}

#[derive(Clone, Copy, PartialEq)]
enum Screen { Menu, Config, Play, Results { record: bool } }

#[derive(Clone, Copy, PartialEq)]
enum Row { Opt(usize), Bind(usize) }

struct App {
    cfg: Config,
    audio: Audio,
    ui: Ui,
    screen: Screen,
    mode: Mode,
    game: Game,
    view: View,
    acc: f64,
    /// Seconds the retry and forfeit keys have been held.
    retry_t: Option<f32>,
    exit_t: Option<f32>,
    /// Started from the handling page, so leaving returns there.
    testing: bool,
    page: Page,
    sel: usize,
    scroll: f32,
    drag: Option<usize>,
    binding: Option<usize>,
    fullscreen: bool,
    time: f32,
}

const HOLD_TIME: f32 = 0.27; // 16F

fn new_seed() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64 / 100)
}

impl App {
    fn new(cfg: Config, audio: Audio, ui: Ui) -> Self {
        let game = Game::new(cfg.rules(Mode::Zen), cfg.handling(), 1);
        App {
            cfg, audio, ui, screen: Screen::Menu, mode: Mode::Lines40, game, view: View::default(), acc: 0.0, retry_t: None,
            exit_t: None, testing: false, page: Page::Handling, sel: 0, scroll: 0.0, drag: None, binding: None,
            fullscreen: false, time: 0.0,
        }
    }

    fn best(&self) -> Option<f64> {
        match self.mode { Mode::Lines40 => self.cfg.best_lines, Mode::Blitz => self.cfg.best_blitz, _ => None }
    }
    fn music_volume(&self) -> f32 { if self.cfg.on(K::Mute) { 0.0 } else { self.cfg.pct(K::Music) * 0.8 } }

    fn start(&mut self, mode: Mode, keys: &Keys) {
        self.mode = mode;
        let fixed = self.cfg.get(K::CSeed) as u64;
        let seed = if mode == Mode::Custom && fixed > 0 { fixed } else { new_seed() };
        self.game = Game::new(self.cfg.rules(mode), self.cfg.handling(), seed);
        // Directions held through a retry charge during the countdown.
        if self.game.countdown > 0.0 {
            for a in 0..2 { if self.cfg.binds[a].iter().any(|k| keys.held.contains(k)) { self.game.press(ACTIONS[a]); } }
        }
        self.view = View::default();
        self.acc = 0.0;
        self.retry_t = None;
        self.exit_t = None;
        let v = self.music_volume();
        self.audio.start_music(!self.cfg.on(K::NoReset), v);
        self.screen = Screen::Play;
    }

    fn leave(&mut self) {
        self.audio.stop_music();
        self.screen = if self.testing { Screen::Config } else { Screen::Menu };
        self.testing = false;
        self.sel = if self.screen == Screen::Menu { self.mode as usize } else { 0 };
    }

    fn finish(&mut self, won: bool) {
        self.audio.stop_music();
        let mut record = false;
        if won {
            match self.mode {
                Mode::Lines40 => {
                    let t = self.game.time();
                    record = self.cfg.best_lines.is_none_or(|b| t < b);
                    if record { self.cfg.best_lines = Some(t); }
                }
                Mode::Blitz => {
                    let p = self.game.stats.score as f64;
                    record = self.cfg.best_blitz.is_none_or(|b| p > b);
                    if record { self.cfg.best_blitz = Some(p); }
                }
                _ => {}
            }
        }
        if record { self.cfg.save(); }
        self.screen = Screen::Results { record };
    }

    fn action_of(&self, k: KeyCode) -> Option<usize> { self.cfg.binds.iter().position(|b| b.contains(&k)) }

    fn frame(&mut self, keys: &mut Keys, dt: f32) {
        self.time += dt;
        self.ui.begin();
        self.audio.sfx = if self.cfg.on(K::Mute) { 0.0 } else { self.cfg.pct(K::Sfx) };
        self.audio.stereo = self.cfg.pct(K::Stereo);
        let v = self.music_volume();
        self.audio.music_volume(v);
        if self.fullscreen != self.cfg.on(K::Fullscreen) {
            self.fullscreen = !self.fullscreen;
            set_fullscreen(self.fullscreen);
        }
        for (k, press) in std::mem::take(&mut keys.events) {
            match press {
                Press::Down => if !keys.held.contains(&k) { keys.held.push(k); },
                Press::Up => keys.held.retain(|h| *h != k),
                Press::Repeat => {}
            }
            if k == KeyCode::F11 && press == Press::Down {
                self.cfg.nudge(K::Fullscreen as usize, 1.0);
                self.cfg.save();
                continue;
            }
            match self.screen {
                Screen::Play => self.play_key(k, press, keys),
                Screen::Menu if press != Press::Up => self.menu_key(k, keys),
                Screen::Config if press != Press::Up => self.config_key(k, press, keys),
                Screen::Results { .. } if press == Press::Down => {
                    if k == KeyCode::Enter || self.action_of(k) == Some(RETRY) { self.start(self.mode, keys); }
                    else if k == KeyCode::Escape || self.action_of(k) == Some(EXIT) { self.leave(); }
                }
                _ => {}
            }
        }
        if self.screen == Screen::Play { self.play(keys, dt); }
        else if matches!(self.screen, Screen::Results { .. }) {
            self.view.update(&self.game, &self.cfg, &self.audio, false, dt);
        }
        self.draw(keys);
    }

    // ---- playing ----

    fn play_key(&mut self, k: KeyCode, press: Press, keys: &Keys) {
        let Some(a) = self.action_of(k) else { return };
        match (a, press) {
            (_, Press::Repeat) => {}
            (RETRY, Press::Down) => if self.cfg.stride(self.mode) { self.start(self.mode, keys) } else { self.retry_t = Some(0.0) },
            (RETRY, Press::Up) => self.retry_t = None,
            (EXIT, Press::Down) => if self.testing { self.leave() } else { self.exit_t = Some(0.0) },
            (EXIT, Press::Up) => self.exit_t = None,
            (_, Press::Down) => self.game.press(ACTIONS[a]),
            (_, Press::Up) => if !self.cfg.binds[a].iter().any(|b| keys.held.contains(b)) { self.game.release(ACTIONS[a]) },
        }
    }

    fn play(&mut self, keys: &Keys, dt: f32) {
        // After a stall, such as dragging the window, skip ahead at most a quarter second.
        self.acc += dt.min(0.25) as f64 * engine::STEPS_PER_SEC;
        while self.acc >= 1.0 {
            self.acc -= 1.0;
            self.game.step();
        }
        let events = std::mem::take(&mut self.game.events);
        self.view.react(&self.game, &self.cfg, self.mode, &self.audio, &events);
        self.view.update(&self.game, &self.cfg, &self.audio, self.cfg.stride(self.mode), dt);
        let fault = events.iter().any(|e| matches!(e, engine::Event::Lock { fault: true, .. }));
        for t in [&mut self.retry_t, &mut self.exit_t] { if let Some(t) = t { *t += dt; } }
        if (fault && self.cfg.fault_retry(self.mode)) || self.retry_t.is_some_and(|t| t >= HOLD_TIME) { self.start(self.mode, keys); }
        else if self.exit_t.is_some_and(|t| t >= HOLD_TIME) { self.leave(); }
        else if let Some(won) = self.game.over { self.finish(won); }
    }

    // ---- menus ----

    fn menu_key(&mut self, k: KeyCode, keys: &Keys) {
        match k {
            KeyCode::Up => self.sel = (self.sel + 5) % 6,
            KeyCode::Down => self.sel = (self.sel + 1) % 6,
            KeyCode::Enter | KeyCode::Space => return self.choose(self.sel, keys),
            _ => return,
        }
        self.audio.play(Fx::Click);
    }

    fn choose(&mut self, i: usize, keys: &Keys) {
        self.audio.play(Fx::Click);
        match i {
            0..=2 => self.start(Mode::ALL[i], keys),
            3 => self.open(Page::Custom),
            4 => self.open(Page::Handling),
            _ => miniquad::window::quit(),
        }
    }

    fn open(&mut self, page: Page) {
        self.screen = Screen::Config;
        self.page = page;
        self.sel = 0;
        self.scroll = 0.0;
    }

    fn rows(&self) -> Vec<Row> {
        let mut r: Vec<Row> = OPTS.iter().enumerate().filter(|(_, o)| o.tab == self.page).map(|(i, _)| Row::Opt(i)).collect();
        if self.page == Page::Controls { r.extend((0..BINDS.len()).map(Row::Bind)); }
        r
    }

    fn config_key(&mut self, k: KeyCode, press: Press, keys: &Keys) {
        if let Some(b) = self.binding {
            if press == Press::Down && KEYS.contains(&k) {
                self.cfg.bind(b, k);
                self.cfg.save();
                self.binding = None;
                self.audio.play(Fx::Click);
            }
            return;
        }
        let rows = self.rows();
        let row = rows[self.sel.min(rows.len() - 1)];
        let turn = |d: i32| Page::ALL[(self.page as i32 + d).rem_euclid(8) as usize];
        match (k, row) {
            (KeyCode::Escape, _) => {
                self.screen = Screen::Menu;
                self.sel = if self.page == Page::Custom { 3 } else { 4 };
            }
            (KeyCode::Tab, _) => { let p = turn(if keys.held.contains(&KeyCode::LeftShift) { -1 } else { 1 }); self.open(p); }
            (KeyCode::Up, _) => { self.sel = (self.sel + rows.len() - 1) % rows.len(); self.reveal(); }
            (KeyCode::Down, _) => { self.sel = (self.sel + 1) % rows.len(); self.reveal(); }
            (KeyCode::Left | KeyCode::Right, Row::Opt(i)) => {
                self.cfg.nudge(i, if k == KeyCode::Left { -1.0 } else { 1.0 });
                self.cfg.save();
            }
            (KeyCode::Enter | KeyCode::Space, Row::Opt(i)) if !matches!(OPTS[i].kind, Kind::Slider { .. }) => {
                self.cfg.nudge(i, 1.0);
                self.cfg.save();
                self.audio.play(Fx::Click);
            }
            (KeyCode::Enter | KeyCode::Space, Row::Bind(b)) => self.binding = Some(b),
            (KeyCode::Backspace | KeyCode::Delete, Row::Bind(b)) => { self.cfg.unbind(b); self.cfg.save(); }
            _ => {}
        }
    }

    const ROW: f32 = 64.0;
    const LIST_TOP: f32 = 170.0;
    const LIST_H: f32 = 770.0;

    fn reveal(&mut self) {
        let y = self.sel as f32 * Self::ROW;
        self.scroll = self.scroll.clamp((y + Self::ROW - Self::LIST_H).max(0.0), y);
    }

    fn draw(&mut self, keys: &Keys) {
        clear_background(Color::new(0.035, 0.04, 0.06, 1.0));
        self.backdrop();
        match self.screen {
            Screen::Menu => self.draw_menu(keys),
            Screen::Config => self.draw_config(keys),
            Screen::Play => {
                self.view.draw(&self.game, &self.cfg, self.mode, &self.ui, self.best());
                self.draw_holds();
            }
            Screen::Results { record } => {
                self.view.draw(&self.game, &self.cfg, self.mode, &self.ui, self.best());
                self.draw_results(record);
            }
        }
        if self.cfg.on(K::Fps) { self.ui.text(&format!("{} fps", get_fps()), 10.0, 24.0 * self.ui.s, 20.0 * self.ui.s, DIM, 0.0); }
    }

    fn backdrop(&self) {
        let a = self.cfg.pct(K::Background);
        if a <= 0.0 { return; }
        let (w, h) = (screen_width(), screen_height());
        for i in 0..14 {
            let f = i as f32;
            let size = h * (0.12 + 0.05 * (f * 1.7).sin().abs() + 0.02 * f);
            let x = (f * 0.271 + self.time * 0.006 * (1.0 + f % 3.0)).fract() * (w + size * 2.0) - size;
            let y = h * (0.5 + 0.55 * (f * 2.4 + self.time * 0.05).sin());
            draw_poly(x, y, 4, size, 45.0 + self.time * (2.0 + f % 4.0) * if i % 2 == 0 { 1.0 } else { -1.0 }, fade(color(i as u8 % 7 + 1), 0.09 * a));
        }
    }

    fn draw_holds(&self) {
        for (t, word) in [(self.retry_t, "KEEP HOLDING TO RETRY"), (self.exit_t, "KEEP HOLDING TO FORFEIT")] {
            let Some(t) = t else { continue };
            let (cx, s) = (screen_width() / 2.0, self.ui.s);
            draw_rectangle(cx - 220.0 * s, 24.0 * s, 440.0 * s, 58.0 * s, PANEL);
            draw_rectangle(cx - 220.0 * s, 76.0 * s, 440.0 * s * (t / HOLD_TIME).min(1.0), 6.0 * s, ALERT);
            self.ui.text(word, cx, 61.0 * s, 25.0 * s, INK, 0.5);
        }
    }

    fn draw_menu(&mut self, keys: &Keys) {
        let s = self.ui.s;
        let x = screen_width() / 2.0 - 420.0 * s;
        let top = screen_height() / 2.0 - 400.0 * s;
        for (i, k) in [0, 1, 2, 3, 4, 5, 6].iter().enumerate() { mino(x + i as f32 * 34.0 * s, top, 34.0 * s, color(k + 1), 1.0); }
        self.ui.text("TET_RUST", x, top + 108.0 * s, 72.0 * s, INK, 0.0);
        let pb = |m: Mode| match m {
            Mode::Lines40 => self.cfg.best_lines.map(clock),
            Mode::Blitz => self.cfg.best_blitz.map(|b| commas(b as u64)),
            _ => None,
        };
        let mut items: Vec<(String, String, String)> = Mode::ALL.iter()
            .map(|m| (m.title().into(), m.blurb().into(), pb(*m).map_or(String::new(), |b| format!("PB  {b}")))).collect();
        items.push(("CONFIG".into(), "Handling, controls, audio, gameplay and video.".into(), String::new()));
        items.push(("EXIT".into(), "Your settings and bests are already saved.".into(), String::new()));
        let mut hit = None;
        for (i, (title, blurb, best)) in items.iter().enumerate() {
            let r = Rect::new(x, top + (155.0 + i as f32 * 106.0) * s, 840.0 * s, 94.0 * s);
            let over = self.ui.hover(r);
            if over && self.ui.moved { self.sel = i; }
            if over && self.ui.clicked { hit = Some(i); }
            let lit = self.sel == i;
            let c = if i < 4 { color([5, 1, 7, 2][i]) } else { DIM };
            draw_rectangle(r.x, r.y, r.w, r.h, if lit { Color::new(0.14, 0.16, 0.22, 0.96) } else { PANEL });
            draw_rectangle(r.x, r.y, if lit { 16.0 } else { 7.0 } * s, r.h, c);
            self.ui.text(title, r.x + 40.0 * s, r.y + 45.0 * s, 38.0 * s, if lit { INK } else { mix(INK, DIM, 0.6) }, 0.0);
            self.ui.text(blurb, r.x + 40.0 * s, r.y + 76.0 * s, 21.0 * s, DIM, 0.0);
            self.ui.text(best, r.x + r.w - 26.0 * s, r.y + 58.0 * s, 30.0 * s, AMBER, 1.0);
        }
        if let Some(i) = hit { self.choose(i, keys); }
    }

    fn draw_config(&mut self, keys: &Keys) {
        let s = self.ui.s;
        let left = screen_width() / 2.0 - 700.0 * s;
        let top = screen_height() / 2.0 - 540.0 * s;
        self.ui.text("CONFIG", left, top + 92.0 * s, 56.0 * s, INK, 0.0);
        let mut open = None;
        for (i, p) in Page::ALL.iter().enumerate() {
            let r = Rect::new(left, top + (Self::LIST_TOP + i as f32 * 62.0) * s, 300.0 * s, 54.0 * s);
            if self.ui.button(p.title(), r, *p == self.page) { open = Some(*p); }
        }
        let back = self.ui.button("BACK", Rect::new(left, top + 886.0 * s, 300.0 * s, 54.0 * s), false);

        let lx = left + 340.0 * s;
        let lw = 1060.0 * s;
        let ly = top + Self::LIST_TOP * s;
        self.ui.text(self.page.title(), lx, top + 92.0 * s, 40.0 * s, TEAL, 0.0);
        let reset = self.ui.button("RESET", Rect::new(lx + lw - 150.0 * s, top + 56.0 * s, 150.0 * s, 50.0 * s), false);
        let action = match self.page { Page::Handling => Some("TEST"), Page::Custom | Page::Lines40 | Page::Blitz => Some("PLAY"), _ => None };
        let go = action.is_some_and(|a| self.ui.button(a, Rect::new(lx + lw - 320.0 * s, top + 56.0 * s, 150.0 * s, 50.0 * s), true));

        let rows = self.rows();
        self.sel = self.sel.min(rows.len() - 1);
        let max = (rows.len() as f32 * Self::ROW - Self::LIST_H).max(0.0);
        self.scroll = (self.scroll - self.ui.wheel * Self::ROW * 1.5).clamp(0.0, max);
        if !self.ui.down { if self.drag.take().is_some() { self.cfg.save(); } }
        for (n, row) in rows.iter().enumerate() {
            let y = n as f32 * Self::ROW - self.scroll;
            // Rows only appear when they fit completely, so nothing needs clipping.
            if y < -1.0 || y + Self::ROW > Self::LIST_H + 1.0 { continue; }
            let r = Rect::new(lx, ly + y * s, lw, (Self::ROW - 6.0) * s);
            let over = self.ui.hover(r) && self.binding.is_none() && self.drag.is_none();
            if over && self.ui.moved { self.sel = n; }
            draw_rectangle(r.x, r.y, r.w, r.h, if self.sel == n { Color::new(0.14, 0.16, 0.22, 0.96) } else { PANEL });
            match *row {
                Row::Opt(i) => self.draw_option(i, r, over),
                Row::Bind(b) => {
                    let mid = r.y + r.h * 0.5 + 8.0 * s;
                    self.ui.text(BINDS[b].1, r.x + 20.0 * s, mid, 23.0 * s, INK, 0.0);
                    let names = if self.binding == Some(b) { "PRESS A KEY...".to_string() }
                        else if self.cfg.binds[b].is_empty() { "not set".into() }
                        else { self.cfg.binds[b].iter().map(|k| key_name(*k)).collect::<Vec<_>>().join(",  ") };
                    self.ui.text(&names, r.x + r.w - 20.0 * s, mid, 22.0 * s, if self.binding == Some(b) { AMBER } else { TEAL }, 1.0);
                    if over && self.ui.clicked { self.binding = Some(b); }
                    if over && is_mouse_button_pressed(MouseButton::Right) { self.cfg.unbind(b); self.cfg.save(); }
                }
            }
        }
        if max > 0.0 {
            let track = Self::LIST_H * s;
            let h = track * Self::LIST_H / (Self::LIST_H + max);
            draw_rectangle(lx + lw + 10.0 * s, ly + (track - h) * self.scroll / max, 6.0 * s, h, DIM);
        }
        let help = match rows[self.sel] {
            Row::Opt(i) => OPTS[i].help,
            Row::Bind(_) => "Enter or click adds a key. Backspace or right click clears them. Up to five keys each.",
        };
        self.ui.text(help, lx, top + 986.0 * s, 23.0 * s, INK, 0.0);
        self.ui.text("Arrows to change   Tab for the next page   Esc to go back", lx, top + 1022.0 * s, 19.0 * s, DIM, 0.0);

        if self.binding.is_some() { return; }
        if let Some(p) = open { self.audio.play(Fx::Click); self.open(p); }
        if reset {
            self.audio.play(Fx::Click);
            self.cfg.reset(self.page);
            self.cfg.save();
        }
        if back {
            self.audio.play(Fx::Click);
            self.screen = Screen::Menu;
            self.sel = if self.page == Page::Custom { 3 } else { 4 };
        }
        if go {
            self.testing = self.page != Page::Lines40 && self.page != Page::Blitz && self.page != Page::Custom;
            let m = match self.page { Page::Custom => Mode::Custom, Page::Lines40 => Mode::Lines40, Page::Blitz => Mode::Blitz, _ => Mode::Zen };
            self.start(m, keys);
        }
    }

    fn draw_option(&mut self, i: usize, r: Rect, over: bool) {
        let s = self.ui.s;
        let o = &OPTS[i];
        let mid = r.y + r.h * 0.5 + 8.0 * s;
        self.ui.text(o.label, r.x + 20.0 * s, mid, 23.0 * s, INK, 0.0);
        let right = r.x + r.w - 20.0 * s;
        match o.kind {
            Kind::Slider { min, max, .. } => {
                let bar = Rect::new(right - 600.0 * s, r.y + r.h * 0.5 - 4.0 * s, 380.0 * s, 8.0 * s);
                let k = ((self.cfg.value(i) - min) / (max - min)) as f32;
                draw_rectangle(bar.x, bar.y, bar.w, bar.h, Color::new(0.25, 0.28, 0.36, 1.0));
                draw_rectangle(bar.x, bar.y, bar.w * k, bar.h, TEAL);
                draw_rectangle(bar.x + bar.w * k - 7.0 * s, r.y + r.h * 0.5 - 14.0 * s, 14.0 * s, 28.0 * s, INK);
                self.ui.text(&self.cfg.show(i), right, mid, 23.0 * s, TEAL, 1.0);
                let grab = Rect::new(bar.x - 14.0 * s, r.y, bar.w + 28.0 * s, r.h);
                if over && self.ui.clicked && self.ui.hover(grab) { self.drag = Some(i); }
                if self.drag == Some(i) {
                    self.cfg.set(i, min + (max - min) * ((self.ui.mouse.x - bar.x) / bar.w).clamp(0.0, 1.0) as f64);
                }
            }
            Kind::Toggle => {
                let on = self.cfg.value(i) > 0.5;
                let b = Rect::new(right - 62.0 * s, r.y + r.h * 0.5 - 14.0 * s, 62.0 * s, 28.0 * s);
                draw_rectangle(b.x, b.y, b.w, b.h, if on { TEAL } else { Color::new(0.25, 0.28, 0.36, 1.0) });
                draw_rectangle(b.x + if on { 36.0 } else { 4.0 } * s, b.y + 4.0 * s, 22.0 * s, 20.0 * s, INK);
                if over && self.ui.clicked { self.flip(i, 1.0); }
            }
            Kind::Choice(list) => {
                let w = 150.0 * s;
                let x0 = right - w * list.len() as f32;
                for (n, name) in list.iter().enumerate() {
                    let b = Rect::new(x0 + n as f32 * w, r.y + 8.0 * s, w - 6.0 * s, r.h - 16.0 * s);
                    let on = self.cfg.value(i) as usize == n;
                    draw_rectangle(b.x, b.y, b.w, b.h, if on { TEAL } else { Color::new(0.2, 0.23, 0.3, 1.0) });
                    let size = if name.len() > 10 { 16.0 } else { 19.0 } * s;
                    self.ui.text(name, b.x + b.w / 2.0, mid - 1.0 * s, size, if on { Color::new(0.04, 0.07, 0.09, 1.0) } else { INK }, 0.5);
                    if over && self.ui.clicked && self.ui.hover(b) {
                        self.cfg.set(i, n as f64);
                        self.flip(i, 0.0);
                    }
                }
            }
        }
    }

    fn flip(&mut self, i: usize, d: f64) {
        if d != 0.0 { self.cfg.nudge(i, d); }
        self.cfg.save();
        self.audio.play(Fx::Click);
    }

    fn draw_results(&self, record: bool) {
        let s = self.ui.s;
        let (cx, cy) = (screen_width() / 2.0, screen_height() / 2.0);
        draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.02, 0.025, 0.04, 0.72));
        let (x, y) = (cx - 330.0 * s, cy - 380.0 * s);
        draw_rectangle(x, y, 660.0 * s, 760.0 * s, Color::new(0.075, 0.085, 0.12, 0.98));
        let g = &self.game;
        let st = &g.stats;
        let won = g.over == Some(true);
        draw_rectangle(x, y, 660.0 * s, 8.0 * s, if won { TEAL } else { ALERT });
        self.ui.text(self.mode.title(), cx, y + 62.0 * s, 28.0 * s, DIM, 0.5);
        let main = match (self.mode, won) {
            (_, false) => "TOP OUT".to_string(),
            (Mode::Lines40, _) => clock(g.time()),
            _ => commas(st.score),
        };
        self.ui.text(&main, cx, y + 142.0 * s, 78.0 * s, if won { INK } else { ALERT }, 0.5);
        let sub = if record { "NEW PERSONAL BEST".to_string() } else {
            match (self.mode, self.best()) {
                (Mode::Lines40, Some(b)) => format!("PB {}", clock(b)),
                (Mode::Blitz, Some(b)) => format!("PB {}", commas(b as u64)),
                _ => String::new(),
            }
        };
        self.ui.text(&sub, cx, y + 184.0 * s, 25.0 * s, AMBER, 0.5);
        let t = g.time().max(0.001);
        let p = st.pieces.max(1) as f64;
        let lines = [
            ("TIME", clock(g.time())), ("SCORE", commas(st.score)), ("LINES", st.lines.to_string()),
            ("PIECES", format!("{}   {:.2}/s", st.pieces, st.pieces as f64 / t)),
            ("INPUTS", format!("{}   {:.2} per piece", st.keys, st.keys as f64 / p)),
            ("FINESSE", format!("{:.1}%   {} fault{}", 100.0 * (1.0 - st.faults as f64 / p), st.faults, if st.faults == 1 { "" } else { "s" })),
            ("QUADS / T-SPINS / ALL CLEARS", format!("{} / {} / {}", st.quads, st.tspins, st.all_clears)),
            ("LONGEST COMBO / B2B", format!("{} / {}", st.max_combo, st.max_b2b)),
        ];
        for (i, (k, v)) in lines.iter().enumerate() {
            let ly = y + (246.0 + i as f32 * 50.0) * s;
            self.ui.text(k, x + 44.0 * s, ly, 21.0 * s, DIM, 0.0);
            self.ui.text(v, x + 616.0 * s, ly, 25.0 * s, INK, 1.0);
        }
        let retry = self.cfg.binds[RETRY].first().map_or("ENTER".into(), |k| key_name(*k));
        self.ui.text(&format!("{retry} to retry      ESC for the menu"), cx, y + 716.0 * s, 23.0 * s, TEAL, 0.5);
    }
}

fn conf() -> Conf {
    let vsync = Config::load().on(K::Vsync);
    Conf {
        window_title: "tet_rust".into(), window_width: 1280, window_height: 860, high_dpi: true, sample_count: 4,
        platform: miniquad::conf::Platform { swap_interval: Some(vsync as i32), ..Default::default() },
        ..Default::default()
    }
}

/// `--selfcheck <dir>` drives every screen with fake key presses and saves screenshots.
/// It never reads or writes your settings.
async fn selfcheck(dir: String, audio: Audio, ui: Ui) {
    let mut cfg = Config::defaults();
    cfg.persist = false;
    cfg.set(K::Mute as usize, 1.0);
    let mut app = App::new(cfg, audio, ui);
    let mut keys = Keys::default();
    let shoot = |n: &str| get_screen_data().export_png(&format!("{dir}/{n}.png"));
    for _ in 0..3 { app.frame(&mut keys, 0.016); next_frame().await; }
    app.frame(&mut keys, 0.016);
    shoot("menu");
    next_frame().await;
    for p in Page::ALL {
        app.open(p);
        app.frame(&mut keys, 0.016);
        shoot(&format!("config_{p:?}"));
        next_frame().await;
    }
    for m in Mode::ALL {
        if m == Mode::Blitz { app.cfg.set(K::ProBlitz as usize, 1.0); }
        app.start(m, &keys);
        app.frame(&mut keys, 0.2);
        shoot(&format!("start_{m:?}"));
        next_frame().await;
        app.game.countdown = app.game.countdown.min(0.05);
        let mut r = rng::Rng::new(77);
        for i in 0..150 {
            if app.screen != Screen::Play { break; }
            let k = [KeyCode::Left, KeyCode::Right, KeyCode::X, KeyCode::Space, KeyCode::C][(r.float() * 5.0) as usize];
            keys.events.push((k, Press::Down));
            keys.events.push((k, Press::Up));
            if i == 30 {
                // A ready-made quad, to see the effects.
                for row in app.game.grid.iter_mut().take(4) { row.fill(1); row[0] = 0; }
                app.game.grid[4].fill(0);
            }
            app.frame(&mut keys, 0.016);
            if i == 28 { shoot(&format!("play_{m:?}")); }
            next_frame().await;
        }
        app.frame(&mut keys, 0.016);
        shoot(&format!("end_{m:?}"));
        next_frame().await;
    }
    app.start(Mode::Lines40, &keys);
    app.game.countdown = 0.05;
    app.frame(&mut keys, 0.016);
    app.game.stats.lines = 36;
    for row in app.game.grid.iter_mut().take(4) { row.fill(6); row[9] = 0; }
    let mut held = vec![];
    // Hold until an I piece arrives, then drop it down the right side.
    while app.game.cur.unwrap().kind != 4 { app.game.cur = None; app.game.step(); held.push(0); if held.len() > 20 { break; } }
    for k in [KeyCode::X, KeyCode::Right, KeyCode::Right, KeyCode::Right, KeyCode::Right, KeyCode::Space] {
        keys.events.push((k, Press::Down));
        keys.events.push((k, Press::Up));
    }
    app.frame(&mut keys, 0.016);
    app.frame(&mut keys, 0.05);
    shoot("won");
    println!("selfcheck finished: {:?} {:?}", app.game.over, app.cfg.best_lines);
}

#[macroquad::main(conf)]
async fn main() {
    rand::srand(new_seed());
    let ui = Ui::new().await;
    clear_background(BLACK);
    ui.text("LOADING", screen_width() / 2.0, screen_height() / 2.0, 30.0, DIM, 0.5);
    next_frame().await;
    let audio = Audio::new().await;
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() == Some("--selfcheck") { return selfcheck(args.next().expect("folder for screenshots"), audio, ui).await; }

    let mut app = App::new(Config::load(), audio, ui);
    let sub = macroquad::input::utils::register_input_subscriber();
    let mut keys = Keys::default();
    let vsync = app.cfg.on(K::Vsync);
    let mut last = std::time::Instant::now();
    loop {
        macroquad::input::utils::repeat_all_miniquad_input(&mut keys, sub);
        let now = std::time::Instant::now();
        let dt = (now - last).as_secs_f32();
        last = now;
        app.frame(&mut keys, dt);
        // Without vsync, stay near 500 fps instead of loading the GPU for nothing.
        if !vsync { if let Some(rest) = std::time::Duration::from_micros(2000).checked_sub(last.elapsed()) { std::thread::sleep(rest); } }
        next_frame().await;
    }
}
