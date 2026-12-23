//! All sound is synthesised at startup. There are no audio files.
use macroquad::audio::*;
use std::f32::consts::TAU;

const RATE: usize = 44100;
const BEAT: f32 = 60.0 / 132.0;

#[derive(Clone, Copy, PartialEq)]
pub enum Fx { Move, Wall, Rotate, Spin, Hold, Drop, Lock, Clear, Quad, SpinClear, AllClear, LevelUp, Count, Go, Finish, TopOut, Fault, Click }
const FX: usize = 18;

struct Buf { l: Vec<f32>, r: Vec<f32> }

impl Buf {
    fn new(secs: f32) -> Self {
        let n = (secs * RATE as f32) as usize;
        Buf { l: vec![0.0; n], r: vec![0.0; n] }
    }
    fn put(&mut self, i: usize, s: f32, pan: f32) {
        let i = i % self.l.len();
        self.l[i] += s * (1.0 - pan).min(1.0);
        self.r[i] += s * (1.0 + pan).min(1.0);
    }
    /// A decaying tone sliding from one pitch to another. Wraps at the end so loops have no seam.
    fn tone(&mut self, at: f32, from: f32, to: f32, len: f32, vol: f32, bright: f32, pan: f32) {
        let start = (at * RATE as f32) as usize;
        let n = (len * RATE as f32) as usize;
        let mut ph = 0.0f32;
        for i in 0..n {
            let k = i as f32 / n as f32;
            ph = (ph + (from + (to - from) * k) / RATE as f32).fract();
            let env = (i as f32 / 90.0).min(1.0) * (1.0 - k).powi(2);
            let s = (TAU * ph).sin() + bright * (1.0 - k) * ((TAU * ph * 2.0).sin() + 0.5 * (TAU * ph * 3.0).sin());
            self.put(start + i, s * env * vol, pan);
        }
    }
    fn noise(&mut self, at: f32, len: f32, vol: f32, soft: f32, pan: f32) {
        let start = (at * RATE as f32) as usize;
        let n = (len * RATE as f32) as usize;
        let (mut x, mut low) = (0x1234_5678u32, 0.0f32);
        for i in 0..n {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            low += (x as f32 / u32::MAX as f32 * 2.0 - 1.0 - low) * soft;
            self.put(start + i, low * vol * (1.0 - i as f32 / n as f32).powi(3), pan);
        }
    }
    fn wav(&self) -> Vec<u8> {
        let n = (self.l.len() * 4) as u32;
        let mut o = Vec::with_capacity(44 + n as usize);
        o.extend(b"RIFF");
        o.extend((36 + n).to_le_bytes());
        o.extend(b"WAVEfmt ");
        o.extend(16u32.to_le_bytes());
        o.extend(1u16.to_le_bytes());
        o.extend(2u16.to_le_bytes());
        o.extend((RATE as u32).to_le_bytes());
        o.extend((RATE as u32 * 4).to_le_bytes());
        o.extend(4u16.to_le_bytes());
        o.extend(16u16.to_le_bytes());
        o.extend(b"data");
        o.extend(n.to_le_bytes());
        for (l, r) in self.l.iter().zip(&self.r) {
            for s in [l, r] { o.extend(((s.tanh() * 32000.0) as i16).to_le_bytes()); }
        }
        o
    }
}

/// Semitones above A3.
fn hz(semi: i32) -> f32 { 220.0 * 2f32.powf(semi as f32 / 12.0) }

fn effect(fx: Fx, pan: f32) -> Buf {
    let mut b = Buf::new(match fx { Fx::Quad | Fx::AllClear | Fx::Finish | Fx::TopOut => 1.4, Fx::Clear | Fx::SpinClear | Fx::LevelUp | Fx::Go => 0.7, _ => 0.22 });
    match fx {
        Fx::Move => b.tone(0.0, 620.0, 560.0, 0.045, 0.22, 0.2, pan),
        Fx::Wall => { b.tone(0.0, 150.0, 90.0, 0.08, 0.3, 0.3, pan); b.noise(0.0, 0.03, 0.2, 0.4, pan); }
        Fx::Rotate => b.tone(0.0, 480.0, 760.0, 0.07, 0.24, 0.3, 0.0),
        Fx::Spin => { b.tone(0.0, 500.0, 1300.0, 0.16, 0.3, 0.6, 0.0); b.tone(0.03, 750.0, 1900.0, 0.16, 0.15, 0.3, 0.0); }
        Fx::Hold => { b.tone(0.0, 440.0, 660.0, 0.09, 0.25, 0.2, 0.0); b.tone(0.05, 880.0, 880.0, 0.1, 0.15, 0.1, 0.0); }
        Fx::Drop => { b.tone(0.0, 170.0, 50.0, 0.14, 0.75, 0.3, 0.0); b.noise(0.0, 0.05, 0.45, 0.35, 0.0); }
        Fx::Lock => b.tone(0.0, 240.0, 190.0, 0.06, 0.28, 0.2, 0.0),
        Fx::Clear => { for (i, s) in [12, 16, 19].iter().enumerate() { b.tone(i as f32 * 0.035, hz(*s), hz(*s), 0.4, 0.22, 0.4, 0.0); } b.noise(0.0, 0.25, 0.25, 0.7, 0.0); }
        Fx::Quad => { for (i, s) in [0, 7, 12, 16, 19, 24].iter().enumerate() { b.tone(i as f32 * 0.04, hz(*s), hz(*s), 1.0, 0.22, 0.6, 0.0); } b.noise(0.0, 0.6, 0.45, 0.6, 0.0); b.tone(0.0, 110.0, 40.0, 0.5, 0.7, 0.2, 0.0); }
        Fx::SpinClear => { for (i, s) in [9, 14, 18, 21, 26].iter().enumerate() { b.tone(i as f32 * 0.03, hz(*s), hz(*s), 0.5, 0.2, 0.7, 0.0); } b.noise(0.0, 0.3, 0.3, 0.8, 0.0); }
        Fx::AllClear => for (i, s) in [12, 16, 19, 24, 28, 31, 36].iter().enumerate() { b.tone(i as f32 * 0.07, hz(*s), hz(*s), 0.9, 0.22, 0.4, (i as f32 - 3.0) * 0.2); },
        Fx::LevelUp => for (i, s) in [12, 19, 24].iter().enumerate() { b.tone(i as f32 * 0.08, hz(*s), hz(*s), 0.4, 0.25, 0.3, 0.0); },
        Fx::Count => b.tone(0.0, hz(12), hz(12), 0.2, 0.35, 0.3, 0.0),
        Fx::Go => for s in [12, 19, 24] { b.tone(0.0, hz(s), hz(s), 0.6, 0.25, 0.4, 0.0); },
        Fx::Finish => for (i, s) in [12, 16, 19, 24, 24].iter().enumerate() { b.tone(i as f32 * 0.11, hz(*s), hz(*s), 0.8, 0.26, 0.4, 0.0); },
        Fx::TopOut => { b.tone(0.0, 330.0, 45.0, 1.2, 0.5, 0.6, 0.0); b.noise(0.0, 0.7, 0.4, 0.2, 0.0); }
        Fx::Fault => { b.tone(0.0, 190.0, 170.0, 0.18, 0.4, 0.9, 0.0); b.tone(0.0, 201.0, 180.0, 0.18, 0.3, 0.9, 0.0); }
        Fx::Click => b.tone(0.0, 900.0, 1100.0, 0.05, 0.18, 0.1, 0.0),
    }
    b
}

/// A sixteen-bar loop: bass, chords, arpeggio and light drums.
fn music() -> Buf {
    let mut b = Buf::new(64.0 * BEAT);
    let chords: [(i32, [i32; 3]); 8] = [
        (-12, [0, 3, 7]), (-16, [-4, 0, 3]), (-9, [3, 7, 10]), (-14, [-2, 2, 5]),
        (-12, [0, 3, 7]), (-7, [5, 8, 12]), (-16, [-4, 0, 3]), (-5, [-5, -1, 2]),
    ];
    for bar in 0..16 {
        let (root, ch) = chords[bar % 8];
        let at = bar as f32 * 4.0 * BEAT;
        for (i, n) in ch.iter().enumerate() { b.tone(at, hz(*n), hz(*n), 4.2 * BEAT, 0.07, 0.3, (i as f32 - 1.0) * 0.5); }
        for s in 0..8 {
            let t = at + s as f32 * BEAT / 2.0;
            b.tone(t, hz(root), hz(root), BEAT * 0.45, if s % 2 == 0 { 0.2 } else { 0.13 }, 0.5, 0.0);
            b.noise(t, 0.035, if s % 2 == 1 { 0.13 } else { 0.05 }, 0.95, 0.2);
        }
        for s in 0..16 {
            if bar < 4 && s % 2 == 1 { continue; }
            let n = ch[[0, 1, 2, 1, 2, 0, 1, 2][s % 8]] + if s % 8 > 3 { 24 } else { 12 };
            b.tone(at + s as f32 * BEAT / 4.0, hz(n), hz(n), 0.3, 0.055, 0.4, if s % 2 == 0 { -0.5 } else { 0.5 });
        }
        for q in 0..4 {
            let t = at + q as f32 * BEAT;
            b.tone(t, 130.0, 42.0, 0.2, 0.32, 0.0, 0.0);
            if q % 2 == 1 { b.noise(t, 0.13, 0.22, 0.6, 0.0); }
        }
    }
    b
}

pub struct Audio { fx: Vec<Sound>, sides: Vec<[Sound; 2]>, notes: Vec<Sound>, music: Sound, playing: bool, pub sfx: f32, pub stereo: f32 }

async fn load(b: Buf) -> Sound { load_sound_from_bytes(&b.wav()).await.expect("generated audio") }

impl Audio {
    pub async fn new() -> Self {
        const LIST: [Fx; FX] = [
            Fx::Move, Fx::Wall, Fx::Rotate, Fx::Spin, Fx::Hold, Fx::Drop, Fx::Lock, Fx::Clear, Fx::Quad, Fx::SpinClear,
            Fx::AllClear, Fx::LevelUp, Fx::Count, Fx::Go, Fx::Finish, Fx::TopOut, Fx::Fault, Fx::Click,
        ];
        let mut fx = vec![];
        for f in LIST { fx.push(load(effect(f, 0.0)).await); }
        let mut sides = vec![];
        for f in [Fx::Move, Fx::Wall] { sides.push([load(effect(f, -1.0)).await, load(effect(f, 1.0)).await]); }
        let mut notes = vec![];
        for s in [0, 2, 4, 7, 9, 12, 14] {
            let mut b = Buf::new(0.35);
            b.tone(0.0, hz(s + 12), hz(s + 12), 0.33, 0.25, 0.2, 0.0);
            notes.push(load(b).await);
        }
        Audio { fx, sides, notes, music: load(music()).await, playing: false, sfx: 1.0, stereo: 0.5 }
    }

    fn one(&self, s: &Sound, v: f32) {
        if v > 0.001 { play_sound(s, PlaySoundParams { looped: false, volume: v }); }
    }
    pub fn play(&self, f: Fx) { self.one(&self.fx[f as usize], self.sfx); }
    /// Movement sounds sit to the side the piece moved to.
    pub fn play_side(&self, f: Fx, dir: i32) {
        self.one(&self.fx[f as usize], self.sfx * (1.0 - self.stereo));
        self.one(&self.sides[(f == Fx::Wall) as usize][(dir > 0) as usize], self.sfx * self.stereo);
    }
    pub fn note(&self, kind: usize) { self.one(&self.notes[kind], self.sfx); }

    pub fn start_music(&mut self, restart: bool, volume: f32) {
        if self.playing && !restart { return; }
        stop_sound(&self.music);
        play_sound(&self.music, PlaySoundParams { looped: true, volume });
        self.playing = true;
    }
    pub fn stop_music(&mut self) {
        if self.playing { stop_sound(&self.music); }
        self.playing = false;
    }
    pub fn music_volume(&self, v: f32) { if self.playing { set_sound_volume(&self.music, v); } }
}
