//! Small drawing helpers shared by the menus and the game view.
use macroquad::prelude::*;

pub const INK: Color = Color::new(0.94, 0.96, 1.0, 1.0);
pub const DIM: Color = Color::new(0.56, 0.61, 0.72, 1.0);
pub const PANEL: Color = Color::new(0.075, 0.085, 0.12, 0.92);
pub const ALERT: Color = Color::new(1.0, 0.3, 0.33, 1.0);
pub const AMBER: Color = Color::new(1.0, 0.82, 0.35, 1.0);
pub const TEAL: Color = Color::new(0.3, 0.88, 0.8, 1.0);

/// Colors by board value: piece id + 1, in Z L O S I J T order.
pub fn color(c: u8) -> Color {
    match c {
        1 => Color::from_rgba(226, 62, 74, 255),
        2 => Color::from_rgba(232, 128, 52, 255),
        3 => Color::from_rgba(230, 196, 62, 255),
        4 => Color::from_rgba(112, 196, 62, 255),
        5 => Color::from_rgba(56, 190, 178, 255),
        6 => Color::from_rgba(82, 98, 214, 255),
        7 => Color::from_rgba(178, 74, 196, 255),
        _ => Color::from_rgba(104, 110, 124, 255),
    }
}
pub fn fade(c: Color, a: f32) -> Color { Color { a: c.a * a, ..c } }
pub fn mix(a: Color, b: Color, t: f32) -> Color {
    Color::new(a.r + (b.r - a.r) * t, a.g + (b.g - a.g) * t, a.b + (b.b - a.b) * t, a.a)
}

pub fn mino(x: f32, y: f32, u: f32, c: Color, a: f32) {
    draw_rectangle(x, y, u, u, fade(mix(c, BLACK, 0.28), a));
    draw_rectangle(x, y, u, u * 0.86, fade(c, a));
    draw_rectangle(x, y, u, u * 0.13, fade(mix(c, WHITE, 0.42), a));
    draw_rectangle(x + u * 0.24, y + u * 0.32, u * 0.52, u * 0.34, fade(mix(c, WHITE, 0.12), a));
}

pub fn commas(n: u64) -> String {
    let s = n.to_string();
    let mut o = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 { o.push(','); }
        o.push(c);
    }
    o
}
pub fn clock(t: f64) -> String {
    let ms = (t.max(0.0) * 1000.0).round() as u64;
    format!("{}:{:02}.{:03}", ms / 60000, ms / 1000 % 60, ms % 1000)
}

pub struct Ui {
    pub font: Option<Font>,
    /// Pixels per design unit; layouts are drawn for a 1080-unit-tall screen.
    pub s: f32,
    pub mouse: Vec2,
    pub moved: bool,
    pub clicked: bool,
    pub down: bool,
    pub wheel: f32,
}

impl Ui {
    pub async fn new() -> Self {
        // A Windows system font; anywhere else the built-in one is used.
        let mut font = load_ttf_font("C:/Windows/Fonts/segoeuib.ttf").await.ok();
        if let Some(f) = &mut font { f.set_filter(FilterMode::Linear); }
        Ui { font, s: 1.0, mouse: Vec2::ZERO, moved: false, clicked: false, down: false, wheel: 0.0 }
    }
    pub fn begin(&mut self) {
        self.s = (screen_height() / 1080.0).min(screen_width() / 1500.0).max(0.1);
        let m: Vec2 = mouse_position().into();
        // A pointer already resting on the menu at launch does not count as moving.
        self.moved = m != self.mouse && self.mouse != Vec2::ZERO;
        self.mouse = m;
        self.clicked = is_mouse_button_pressed(MouseButton::Left);
        self.down = is_mouse_button_down(MouseButton::Left);
        self.wheel = mouse_wheel().1.signum() * (mouse_wheel().1 != 0.0) as u8 as f32;
    }
    /// `align` is 0 for left, 0.5 for centered and 1 for right. `y` is the baseline.
    pub fn text(&self, s: &str, x: f32, y: f32, size: f32, c: Color, align: f32) {
        let size = size.round().max(1.0) as u16;
        let w = if align > 0.0 { measure_text(s, self.font.as_ref(), size, 1.0).width } else { 0.0 };
        draw_text_ex(s, x - w * align, y, TextParams { font: self.font.as_ref(), font_size: size, color: c, ..Default::default() });
    }
    pub fn hover(&self, r: Rect) -> bool { r.contains(self.mouse) }
    pub fn button(&self, label: &str, r: Rect, lit: bool) -> bool {
        let h = self.hover(r);
        draw_rectangle(r.x, r.y, r.w, r.h, if lit { fade(TEAL, 0.22) } else if h { Color::new(0.16, 0.19, 0.26, 0.95) } else { PANEL });
        if lit { draw_rectangle(r.x, r.y, 4.0 * self.s, r.h, TEAL); }
        self.text(label, r.x + 24.0 * self.s, r.y + r.h * 0.5 + 9.0 * self.s, 25.0 * self.s, if lit || h { INK } else { DIM }, 0.0);
        h && self.clicked
    }
}
