//! Character faces for the notch: All Might, Optimus Prime (helmet), Modi (caricature),
//! plus the Cat and Dog pets (themed eyes only: the original eyes with ears, nose, whiskers...).
//! Vector art on the same tiny-skia layers as the eyes, driven by the face's state:
//! blink, gaze, mood, beat and a talking amount (voice playing -> mouth / vents move).
//!
//! Units: about the size of the default eyes (x within ±80, y within -76..+70), times `k`.
//! The robot draws the same designs in firmware/src/character.cpp; keep them in step.

use tiny_skia::{BlendMode, Color, Pixmap};

use crate::face::{line, oval, poly, rrect};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Character {
    AllMight,
    Prime,
    Modi,
    Cat,
    Dog,
}

impl Character {
    pub fn from_persona(p: &str) -> Option<Character> {
        match p {
            "allmight" => Some(Character::AllMight),
            "prime" => Some(Character::Prime),
            "modi" => Some(Character::Modi),
            "cat" => Some(Character::Cat),
            "dog" => Some(Character::Dog),
            _ => None,
        }
    }

    /// Has a full portrait. The pets are themed eyes only: "character" style shows them themed.
    pub fn portrait(self) -> bool {
        !matches!(self, Character::Cat | Character::Dog)
    }
}

/// Animation inputs, all computed by `Face`.
#[derive(Clone, Copy)]
pub struct Anim {
    pub now: f32,
    /// 1 = eyes open, ~0 = closed (blink / sleepy)
    pub open: f32,
    pub look_x: f32,
    pub look_y: f32,
    /// 0..1 mouth open right now (talking)
    pub mouth: f32,
    /// 0..1 how much it's talking (smoothed)
    pub talk: f32,
    /// 0..1 happy / excited / laughing
    pub joy: f32,
    pub sad: f32,
    pub sparkles: f32,
    /// 0..1 moods Prime draws (angry / sus) and "listening to you" (wake word / Alt+Space).
    pub angry: f32,
    pub sus: f32,
    pub hearing: f32,
}

const SS: BlendMode = BlendMode::SourceOver;

fn c(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgba8(r, g, b, 255)
}

fn ca(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color::from_rgba8(r, g, b, (a.clamp(0.0, 1.0) * 255.0) as u8)
}

/// Scaled helpers: coordinates in design units around (cx, cy).
struct Pen<'a> {
    s: &'a mut Pixmap,
    cx: f32,
    cy: f32,
    k: f32,
    mode: BlendMode,
}

impl Pen<'_> {
    fn p(&self, x: f32, y: f32) -> (f32, f32) {
        (self.cx + x * self.k, self.cy + y * self.k)
    }
    fn poly(&mut self, pts: &[(f32, f32)], col: Color) {
        let v: Vec<(f32, f32)> = pts.iter().map(|&(x, y)| self.p(x, y)).collect();
        poly(self.s, &v, col, self.mode);
    }
    fn oval(&mut self, x: f32, y: f32, rx: f32, ry: f32, col: Color) {
        let (px, py) = self.p(x, y);
        oval(self.s, px, py, rx * self.k, ry * self.k, col, self.mode);
    }
    fn rrect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, col: Color) {
        let (px, py) = self.p(x, y);
        rrect(self.s, px, py, w * self.k, h * self.k, r * self.k, col, self.mode);
    }
    fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, w: f32, col: Color) {
        let (a, b) = self.p(x0, y0);
        let (d, e) = self.p(x1, y1);
        line(self.s, a, b, d, e, (w * self.k).max(1.0), col);
    }
    fn paint(&self, col: Color) -> tiny_skia::Paint<'static> {
        let mut paint = tiny_skia::Paint::default();
        paint.set_color(col);
        paint.anti_alias = true;
        paint.blend_mode = self.mode;
        paint
    }
    /// Smooth filled shape through the points (Catmull-Rom). Several contours fill even-odd,
    /// so an inner contour cuts a hole (e.g. the face inside the hair + beard).
    fn blob(&mut self, contours: &[&[(f32, f32)]], col: Color) {
        let mut pb = tiny_skia::PathBuilder::new();
        for pts in contours {
            let v: Vec<(f32, f32)> = pts.iter().map(|&(x, y)| self.p(x, y)).collect();
            smooth_into(&mut pb, &v, true);
        }
        if let Some(path) = pb.finish() {
            let paint = self.paint(col);
            self.s.fill_path(&path, &paint, tiny_skia::FillRule::EvenOdd, tiny_skia::Transform::identity(), None);
        }
    }
    /// Smooth open stroke through the points, round caps.
    fn stroke(&mut self, pts: &[(f32, f32)], w: f32, col: Color) {
        let v: Vec<(f32, f32)> = pts.iter().map(|&(x, y)| self.p(x, y)).collect();
        let mut pb = tiny_skia::PathBuilder::new();
        smooth_into(&mut pb, &v, false);
        if let Some(path) = pb.finish() {
            let paint = self.paint(col);
            let st = tiny_skia::Stroke { width: (w * self.k).max(1.0), line_cap: tiny_skia::LineCap::Round, ..Default::default() };
            self.s.stroke_path(&path, &paint, &st, tiny_skia::Transform::identity(), None);
        }
    }
}

/// Catmull-Rom spline through `pts` as cubic Béziers (passes through every point).
fn smooth_into(pb: &mut tiny_skia::PathBuilder, pts: &[(f32, f32)], closed: bool) {
    let n = pts.len();
    if n < 2 {
        return;
    }
    let get = |i: isize| -> (f32, f32) {
        if closed {
            pts[i.rem_euclid(n as isize) as usize]
        } else {
            pts[i.clamp(0, n as isize - 1) as usize]
        }
    };
    pb.move_to(pts[0].0, pts[0].1);
    let segs = if closed { n } else { n - 1 };
    for i in 0..segs as isize {
        let (p0, p1, p2, p3) = (get(i - 1), get(i), get(i + 1), get(i + 2));
        pb.cubic_to(
            p1.0 + (p2.0 - p0.0) / 6.0,
            p1.1 + (p2.1 - p0.1) / 6.0,
            p2.0 - (p3.0 - p1.0) / 6.0,
            p2.1 - (p3.1 - p1.1) / 6.0,
            p2.0,
            p2.1,
        );
    }
    if closed {
        pb.close();
    }
}

/// Mirror a right-half outline (x >= 0, top centre to bottom centre) into a full closed loop.
fn mirrored(half: &[(f32, f32)]) -> Vec<(f32, f32)> {
    let mut v: Vec<(f32, f32)> = half.to_vec();
    let n = half.len();
    v.extend(half[1..n - 1].iter().rev().map(|&(x, y)| (-x, y)));
    v
}

pub fn draw(ch: Character, layer: &mut Pixmap, fx: &mut Pixmap, cx: f32, cy: f32, k: f32, a: &Anim) {
    match ch {
        Character::AllMight => all_might(layer, fx, cx, cy, k, a),
        Character::Prime => prime(layer, fx, cx, cy, k, a),
        Character::Modi => modi(layer, fx, cx, cy, k, a),
        Character::Cat | Character::Dog => {} // no portrait: drawn as themed eyes
    }
}

// ------------------------------------------------------------------ All Might

fn all_might(layer: &mut Pixmap, fx: &mut Pixmap, cx: f32, cy: f32, k: f32, a: &Anim) {
    let gold = c(250, 200, 45);
    let gold_dk = c(212, 146, 20);
    let skin = c(242, 198, 150);
    let skin_dk = c(198, 140, 96);
    let shadow = c(28, 28, 46);
    let ink = c(30, 22, 20);
    let blue = c(38, 72, 175);
    let red = c(205, 32, 48);
    // Antennae wobble while talking / laughing.
    let wob = (a.now / 85.0).sin() * 3.5 * (a.talk * 0.7 + a.joy * 0.6).min(1.0);

    let mut p = Pen { s: layer, cx, cy, k, mode: SS };
    // Suit shoulders + red collar
    p.rrect(-56.0, 52.0, 112.0, 22.0, 10.0, blue);
    p.poly(&[(-20.0, 52.0), (0.0, 68.0), (20.0, 52.0)], red);
    // Side hair behind the head
    p.poly(&[(-44.0, -34.0), (-62.0, 6.0), (-52.0, 36.0), (-36.0, 4.0)], gold);
    p.poly(&[(44.0, -34.0), (62.0, 6.0), (52.0, 36.0), (36.0, 4.0)], gold);
    // Head: round top, square heroic jaw
    p.oval(0.0, 2.0, 40.0, 42.0, skin);
    p.rrect(-37.0, 6.0, 74.0, 44.0, 15.0, skin);
    // The famous V antennae
    // Two long thin spikes from the middle of the fringe, curving out (his trademark).
    p.poly(&[(-2.0, -36.0), (-14.0, -40.0), (-30.0 + wob, -70.0), (-37.0 + wob, -82.0), (-22.0 + wob, -66.0), (-6.0, -46.0)], gold);
    p.poly(&[(2.0, -36.0), (14.0, -40.0), (30.0 - wob, -70.0), (37.0 - wob, -82.0), (22.0 - wob, -66.0), (6.0, -46.0)], gold);
    p.line(-8.0, -42.0, -32.0 + wob, -76.0, 1.6, gold_dk);
    p.line(8.0, -42.0, 32.0 - wob, -76.0, 1.6, gold_dk);
    // Hair cap + spiky fringe
    p.oval(0.0, -32.0, 39.0, 15.0, gold);
    p.poly(
        &[(-39.0, -34.0), (-31.0, -14.0), (-22.0, -30.0), (-12.0, -16.0), (0.0, -30.0), (12.0, -16.0), (22.0, -30.0),
          (31.0, -14.0), (39.0, -34.0), (30.0, -44.0), (-30.0, -44.0)],
        gold,
    );
    // Heavy brows
    p.line(-31.0, -15.0, -8.0, -9.0, 5.0, gold_dk);
    p.line(31.0, -15.0, 8.0, -9.0, 5.0, gold_dk);
    // Shadowed eye band with glowing pupils
    p.poly(&[(-33.0, -12.0), (-6.0, -6.0), (6.0, -6.0), (33.0, -12.0), (31.0, 4.0), (-31.0, 4.0)], shadow);
    let (lx, ly) = (a.look_x * 4.0, a.look_y * 2.0 + a.sad * 2.0);
    let ph = (3.6 * a.open).max(0.5);
    for side in [-1.0, 1.0] {
        p.oval(side * 17.0 + lx, -3.0 + ly, 4.6, ph, c(185, 228, 255));
    }
    // Cheek creases + nose
    p.line(-27.0, 8.0, -31.0, 24.0, 2.2, skin_dk);
    p.line(27.0, 8.0, 31.0, 24.0, 2.2, skin_dk);
    p.line(0.0, 0.0, 3.0, 11.0, 2.0, skin_dk);
    // The grin: upper teeth, open jaw, lower teeth
    let open = a.mouth * 11.0;
    let (mx, mw, top) = (-29.0, 58.0, 16.0);
    p.rrect(mx - 1.5, top - 1.5, mw + 3.0, 15.0 + open + 3.0, 7.0, ink);
    p.rrect(mx, top, mw, 15.0 + open, 6.0, c(250, 250, 250));
    if open > 1.0 {
        p.rrect(mx + 3.0, top + 6.5, mw - 6.0, open, 3.0, c(90, 20, 30));
    } else {
        p.line(mx + 2.0, top + 7.5, mx + mw - 2.0, top + 7.5, 1.4, ink);
    }
    for i in 1..6 {
        let x = mx + i as f32 * mw / 6.0;
        p.line(x, top + 1.0, x, top + 6.0, 1.2, ink);
        p.line(x, top + 9.0 + open, x, top + 14.0 + open, 1.2, ink);
    }
    // Shine + sparkles when excited
    if a.joy > 0.3 || a.sparkles > 0.1 {
        let amt = a.joy.max(a.sparkles);
        let mut f = Pen { s: fx, cx, cy, k, mode: SS };
        for i in 0..8 {
            let ang = i as f32 * std::f32::consts::PI / 4.0 + a.now / 1800.0;
            let tw = 0.5 + 0.5 * (a.now / 160.0 + i as f32 * 1.3).sin();
            let (r0, r1) = (70.0, 70.0 + 10.0 * tw * amt);
            f.line(ang.cos() * r0, ang.sin() * r0 * 0.75, ang.cos() * r1, ang.sin() * r1 * 0.75, 2.4, ca(255, 214, 60, amt));
        }
    }
}

// ------------------------------------------------------------------ Optimus Prime (helmet)

/// Open polyline as straight segments (same as the robot's version, so both match).
fn polyline(p: &mut Pen, pts: &[(f32, f32)], w: f32, col: Color) {
    for s in pts.windows(2) {
        p.line(s[0].0, s[0].1, s[1].0, s[1].1, w, col);
    }
}

/// Points along an ellipse arc (angles in radians, 0 = right, y down).
fn arc_pts(cx: f32, cy: f32, rx: f32, ry: f32, a0: f32, a1: f32, n: usize) -> Vec<(f32, f32)> {
    (0..=n).map(|i| a0 + (a1 - a0) * i as f32 / n as f32).map(|t| (cx + rx * t.cos(), cy + ry * t.sin())).collect()
}

/// Four-point sparkle star.
fn star4(p: &mut Pen, x: f32, y: f32, r: f32, col: Color) {
    let q = r * 0.28;
    p.poly(&[(x, y - r), (x + q, y - q), (x + r, y), (x + q, y + q), (x, y + r), (x - q, y + q), (x - r, y), (x - q, y - q)], col);
}

/// Prime's expression, from mood + listening (design: Arpit's helmet sheet, 2026-12-11).
#[derive(Clone, Copy, PartialEq)]
enum PrimeLook {
    Calm,
    Angry,
    Sus,
    Pumped, // motivational: sparkle eyes, smirk
    Hearing,
}

fn prime_look(a: &Anim) -> PrimeLook {
    if a.hearing > 0.5 {
        PrimeLook::Hearing
    } else if a.angry > 0.5 {
        PrimeLook::Angry
    } else if a.sus > 0.5 {
        PrimeLook::Sus
    } else if a.joy > 0.3 || a.sparkles > 0.3 {
        PrimeLook::Pumped
    } else {
        PrimeLook::Calm
    }
}

fn prime(layer: &mut Pixmap, fx: &mut Pixmap, cx: f32, cy: f32, k: f32, a: &Anim) {
    let blue = c(40, 86, 190);
    let blue_lt = c(70, 128, 220);
    let blue_dk = c(26, 56, 140);
    let red = c(214, 32, 56);
    let silver = c(196, 202, 210);
    let silver_dk = c(132, 140, 152);
    let visor = c(4, 6, 10);
    let white = c(250, 252, 255);
    let look = prime_look(a);
    let (gr, gg, gb) = if look == PrimeLook::Angry { (255u8, 70u8, 60u8) } else { (60u8, 210u8, 255u8) };
    let pulse = 0.8 + 0.2 * (a.now / 450.0).sin();
    let lx = a.look_x * 3.0 + if look == PrimeLook::Hearing { 3.0 * (a.now / 900.0).sin() } else { 0.0 };

    let mut p = Pen { s: layer, cx, cy, k, mode: SS };
    // Antennae: tall, leaning out, red stripe. Lit up while listening.
    for sd in [-1.0f32, 1.0] {
        p.poly(&[(sd * 44.0, -10.0), (sd * 56.0, -80.0), (sd * 62.0, -76.0), (sd * 54.0, -8.0)], blue);
        p.poly(&[(sd * 52.0, -28.0), (sd * 57.0, -60.0), (sd * 59.5, -58.0), (sd * 55.0, -26.0)], red);
        if look == PrimeLook::Hearing {
            p.line(sd * 55.0, -24.0, sd * 59.0, -72.0, 2.4, ca(120, 235, 255, pulse));
        }
        // Inner fins beside the dome
        p.poly(&[(sd * 34.0, -36.0), (sd * 40.0, -62.0), (sd * 44.0, -34.0)], blue);
        // Red ear cylinders + blue ear blocks
        p.rrect(if sd < 0.0 { -60.0 } else { 48.0 }, -4.0, 12.0, 34.0, 5.0, red);
        p.rrect(if sd < 0.0 { -52.0 } else { 40.0 }, -14.0, 12.0, 46.0, 4.0, blue_dk);
    }
    // Dome with red side bands
    p.rrect(-44.0, -52.0, 88.0, 60.0, 26.0, blue);
    p.rrect(-36.0, -44.0, 8.0, 34.0, 3.0, red);
    p.rrect(28.0, -44.0, 8.0, 34.0, 3.0, red);
    // Brow band: lighter top edge, V cut into the visor
    p.poly(&[(-48.0, -26.0), (48.0, -26.0), (48.0, -14.0), (0.0, -4.0), (-48.0, -14.0)], blue);
    p.poly(&[(-48.0, -26.0), (48.0, -26.0), (48.0, -23.0), (-48.0, -23.0)], blue_lt);
    // Crest: red shield, ribbed silver core
    p.poly(&[(-11.0, -64.0), (11.0, -64.0), (14.0, -24.0), (0.0, -8.0), (-14.0, -24.0)], red);
    p.poly(&[(-6.0, -58.0), (6.0, -58.0), (8.0, -26.0), (0.0, -16.0), (-8.0, -26.0)], silver);
    for y in [-48.0, -39.0, -30.0] {
        p.line(-6.5, y, 6.5, y, 1.4, silver_dk);
    }
    // Black visor
    p.poly(&[(-38.0, -14.0), (0.0, -4.0), (38.0, -14.0), (38.0, 30.0), (-38.0, 30.0)], visor);
    // Cheek blocks with vents, silver jaw, chin
    for sd in [-1.0f32, 1.0] {
        p.poly(&[(sd * 48.0, -14.0), (sd * 38.0, -14.0), (sd * 38.0, 30.0), (sd * 48.0, 34.0)], blue_dk);
        p.poly(&[(sd * 50.0, 16.0), (sd * 30.0, 22.0), (sd * 30.0, 52.0), (sd * 46.0, 46.0)], blue_lt);
        p.rrect(if sd < 0.0 { -44.0 } else { 36.0 }, 28.0, 8.0, 16.0, 1.5, silver);
        for y in [33.0, 38.0] {
            p.line(sd * 44.0, y, sd * 36.0, y, 1.0, silver_dk);
        }
    }
    p.poly(&[(-38.0, 26.0), (-24.0, 32.0), (-18.0, 44.0), (18.0, 44.0), (24.0, 32.0), (38.0, 26.0), (30.0, 38.0), (18.0, 52.0), (-18.0, 52.0), (-30.0, 38.0)], silver);
    p.poly(&[(-11.0, 46.0), (11.0, 46.0), (14.0, 58.0), (-14.0, 58.0)], silver);
    p.line(-18.0, 44.0, 18.0, 44.0, 1.2, silver_dk);

    // Eyes (glow first, on the fx layer)
    let open = a.open.clamp(0.0, 1.0);
    for sd in [-1.0f32, 1.0] {
        let gh = 26.0 * open.max(0.15);
        p.rrect(sd * 19.0 - 17.0 + lx, 7.0 - gh / 2.0, 34.0, gh, 9.0, ca(gr, gg, gb, 0.3 * pulse));
    }
    for sd in [-1.0f32, 1.0] {
        let ex = sd * 19.0 + lx; // eye centre
        let mut h = 18.0 * open;
        if look == PrimeLook::Sus && sd < 0.0 {
            h *= 0.4; // squint
        }
        let h = h.max(1.6);
        let top = 7.0 - h / 2.0;
        if look == PrimeLook::Angry {
            // top edge slants down toward the nose
            let inner = top + 3.5;
            let (outer, inn) = (ex + sd * 12.0, ex - sd * 12.0);
            p.poly(&[(outer, top), (inn, inner), (inn, top + h), (outer, top + h)], white);
        } else {
            p.rrect(ex - 12.0, top, 24.0, h, (h / 2.0).min(6.0), white);
        }
        // Iris: looks aside for sus / hearing, sparkles when pumped
        if open > 0.4 && matches!(look, PrimeLook::Sus | PrimeLook::Hearing | PrimeLook::Pumped) {
            let ix = ex + if look == PrimeLook::Pumped { 0.0 } else { 4.0 };
            p.oval(ix, 7.0, 7.0, (h / 2.0 - 1.5).max(1.0), c(70, 170, 235));
            if look == PrimeLook::Pumped {
                star4(&mut p, ix, 7.0, 6.5, c(255, 236, 150));
            } else {
                p.oval(ix + 2.0, 5.0, 1.8, 1.8, white);
            }
        }
        // Brows
        let (bo, bi) = match look {
            PrimeLook::Angry => (-12.0, -2.0),
            PrimeLook::Sus if sd > 0.0 => (-12.0, -10.0),
            PrimeLook::Sus => (-1.0, 0.0),
            PrimeLook::Pumped => (-9.0, -5.0),
            _ => (-7.0, -5.0),
        };
        let bc = if look == PrimeLook::Angry { c(255, 90, 80) } else { white };
        if look == PrimeLook::Sus && sd > 0.0 {
            polyline(&mut p, &arc_pts(ex, -3.0, 12.0, 7.0, 3.6, 5.9, 6), 2.4, bc); // raised, curved
        } else {
            p.line(ex + sd * 12.0, bo, ex - sd * 10.0, bi, 2.4, bc); // outer end, inner end
        }
    }
    // Mouth
    let mc = white;
    if a.talk > 0.05 {
        let mh = 1.6 + 5.0 * a.mouth * a.talk;
        p.rrect(-5.0, 21.0 - mh / 2.0, 10.0, mh, mh.min(3.0), mc);
    } else {
        match look {
            PrimeLook::Angry => polyline(&mut p, &[(-6.0, 24.0), (0.0, 20.5), (6.0, 24.0)], 2.0, mc),
            PrimeLook::Sus => polyline(&mut p, &[(-6.0, 23.0), (-1.0, 21.0), (2.0, 22.0), (6.0, 20.0)], 2.0, mc),
            PrimeLook::Pumped | PrimeLook::Hearing => polyline(&mut p, &[(-6.0, 21.0), (0.0, 23.0), (6.0, 20.5)], 2.0, mc),
            PrimeLook::Calm => p.line(-5.0, 21.5, 5.0, 21.5, 2.0, mc),
        }
    }

    // Extras on the fx layer (outside the helmet)
    let mut f = Pen { s: fx, cx, cy, k, mode: SS };
    match look {
        PrimeLook::Angry => {
            // steam puffs + spark
            let puff = 0.6 + 0.4 * (a.now / 300.0).sin();
            for (x, y) in [(-50.0, -66.0), (54.0, -46.0)] {
                for (dx, dy, r) in [(0.0, 0.0, 5.0), (5.0, -3.0, 4.0), (-4.0, -4.0, 3.5)] {
                    f.oval(x + dx, y + dy - puff * 2.0, r, r, ca(190, 196, 206, 0.8 * puff));
                }
            }
            polyline(&mut f, &[(-68.0, -30.0), (-62.0, -34.0), (-64.0, -28.0), (-58.0, -32.0)], 1.6, ca(200, 205, 215, 0.9));
        }
        PrimeLook::Sus => {
            // question mark + sweat drop
            polyline(&mut f, &arc_pts(66.0, -50.0, 5.0, 5.0, 3.4, 7.0, 8), 2.4, ca(205, 210, 220, 0.95));
            f.line(66.0 + 5.0 * 7.0f32.cos(), -50.0 + 5.0 * 7.0f32.sin(), 66.0, -40.0, 2.4, ca(205, 210, 220, 0.95));
            f.oval(66.0, -35.0, 1.6, 1.6, ca(205, 210, 220, 0.95));
            f.oval(46.0, -30.0, 2.2, 3.2, ca(90, 200, 255, 0.8));
        }
        PrimeLook::Pumped => {
            let tw = 0.5 + 0.5 * (a.now / 260.0).sin();
            star4(&mut f, 14.0, -62.0, 6.0 + 2.0 * tw, ca(255, 220, 110, 0.9));
            star4(&mut f, -60.0, -50.0, 3.0 * tw, ca(255, 230, 150, 0.7));
        }
        PrimeLook::Hearing => {
            // sound waves both sides
            for i in 0..3 {
                let ph = ((a.now / 700.0 + i as f32 / 3.0) % 1.0) as f32;
                let r = 10.0 + 12.0 * i as f32 + 4.0 * ph;
                let al = 0.85 * (1.0 - ph * 0.6);
                polyline(&mut f, &arc_pts(-56.0, 12.0, r * 0.6, r, 2.2, 4.08, 6), 2.0, ca(110, 200, 255, al));
                polyline(&mut f, &arc_pts(56.0, 12.0, r * 0.6, r, -0.94, 0.94, 6), 2.0, ca(110, 200, 255, al));
            }
        }
        PrimeLook::Calm => {}
    }
    if a.talk > 0.1 {
        let t = (a.now / 700.0) % 1.0;
        let y = -4.0 + t * 32.0;
        f.line(-34.0, y, 34.0, y, 1.2, ca(gr, gg, gb, 0.35 * a.talk));
    }
}

// ------------------------------------------------------------------ Modi (caricature)

fn modi(layer: &mut Pixmap, fx: &mut Pixmap, cx: f32, cy: f32, k: f32, a: &Anim) {
    let skin = c(214, 160, 120);
    let skin_dk = c(176, 124, 90);
    let white = c(240, 240, 238);
    let white_dk = c(206, 206, 204);
    let frame = c(255, 126, 20); // orange frames
    let ink = c(45, 32, 26);
    let lips = c(168, 92, 82);
    let saffron = c(255, 153, 51);
    // Namaste dip: a slow gentle nod when happy
    let dip = a.joy * 4.0 * (a.now / 900.0).sin().max(0.0);
    let cy = cy + dip * k;

    let mut p = Pen { s: layer, cx, cy, k, mode: SS };
    // Saffron jacket + white kurta collar
    p.rrect(-54.0, 54.0, 108.0, 20.0, 9.0, saffron);
    p.poly(&[(-14.0, 54.0), (0.0, 66.0), (14.0, 54.0)], white);
    // Hair behind (white, receding)
    p.oval(0.0, -30.0, 40.0, 22.0, white);
    p.oval(-36.0, -14.0, 10.0, 18.0, white);
    p.oval(36.0, -14.0, 10.0, 18.0, white);
    // Ears + head
    p.oval(-39.0, 2.0, 7.0, 11.0, skin_dk);
    p.oval(39.0, 2.0, 7.0, 11.0, skin_dk);
    p.oval(0.0, -2.0, 37.0, 45.0, skin);
    // Forehead lines
    p.line(-16.0, -34.0, 16.0, -34.0, 1.3, skin_dk);
    p.line(-12.0, -29.0, 12.0, -29.0, 1.3, skin_dk);
    // Full white beard from the sideburns round the chin
    p.poly(
        &[(-37.0, 0.0), (-35.0, 28.0), (-22.0, 48.0), (0.0, 56.0), (22.0, 48.0), (35.0, 28.0), (37.0, 0.0), (28.0, 16.0),
          (14.0, 24.0), (0.0, 26.0), (-14.0, 24.0), (-28.0, 16.0)],
        white,
    );
    p.line(-20.0, 36.0, -10.0, 44.0, 1.2, white_dk);
    p.line(20.0, 36.0, 10.0, 44.0, 1.2, white_dk);
    // Mouth (opens while talking), then moustache over it
    let open = a.mouth * 7.0;
    if open > 0.8 {
        p.oval(0.0, 30.0 + open / 2.0, 8.0, 1.5 + open / 2.0, c(70, 25, 25));
    } else {
        p.line(-7.0, 29.0, 0.0, 31.0 + a.joy * 1.5, 2.6, lips);
        p.line(0.0, 31.0 + a.joy * 1.5, 7.0, 29.0, 2.6, lips);
    }
    p.oval(-7.0, 24.0, 10.0, 4.5, white);
    p.oval(7.0, 24.0, 10.0, 4.5, white);
    // Nose
    p.line(0.0, -4.0, 2.5, 13.0, 2.0, skin_dk);
    p.oval(0.0, 15.0, 6.0, 2.6, skin_dk);
    // Brows (white-grey) + eyes behind glasses
    p.line(-25.0, -14.0, -7.0, -12.0, 4.0, white_dk);
    p.line(25.0, -14.0, 7.0, -12.0, 4.0, white_dk);
    let (lx, ly) = (a.look_x * 2.5, a.look_y * 1.5);
    let eh = (2.8 * a.open).max(0.5);
    p.oval(-15.0 + lx, -4.0 + ly, 4.2, eh, ink);
    p.oval(15.0 + lx, -4.0 + ly, 4.2, eh, ink);
    // Glasses: orange frame, faint lens
    for side in [-1.0f32, 1.0] {
        let x0 = if side < 0.0 { -28.0 } else { 5.0 };
        p.rrect(x0, -11.0, 23.0, 15.0, 5.0, ca(200, 225, 240, 0.22));
        p.line(x0 + 2.0, -11.0, x0 + 21.0, -11.0, 2.2, frame);
        p.line(x0 + 2.0, 4.0, x0 + 21.0, 4.0, 1.4, frame);
    }
    p.line(-5.0, -7.0, 5.0, -7.0, 1.4, frame);
    p.line(-28.0, -8.0, -37.0, -4.0, 1.4, frame);
    p.line(28.0, -8.0, 37.0, -4.0, 1.4, frame);
    // Saffron sparkle when excited
    if a.joy > 0.3 || a.sparkles > 0.1 {
        let amt = a.joy.max(a.sparkles);
        let mut f = Pen { s: fx, cx, cy, k, mode: SS };
        for (i, (x, y)) in [(-66.0, -40.0), (66.0, -34.0), (-60.0, 30.0), (62.0, 26.0)].iter().enumerate() {
            let tw = (a.now / 200.0 + i as f32 * 1.7).sin().abs();
            let sz = (2.0 + 5.0 * tw) * amt;
            f.line(x - sz, *y, x + sz, *y, 2.0, ca(255, 153, 51, amt));
            f.line(*x, y - sz, *x, y + sz, 2.0, ca(255, 153, 51, amt));
        }
    }
}

/// Modi's head offset (design units) and chin drop: the head lags the eyes (parallax),
/// drifts a little on its own, and the chin drops while he talks.
fn modi_head(a: &Anim) -> (f32, f32) {
    (-a.look_x * 13.0 + (a.now / 1900.0).sin() * 1.2, a.mouth * 7.0)
}

/// Modi's themed hair: (cap, sideburns + beard) outlines in design units around the eyes.
fn modi_hair(jaw: f32) -> (Vec<(f32, f32)>, Vec<(f32, f32)>) {
    let cap = mirrored(&[
        (0.0, -96.0), (52.0, -94.0), (94.0, -82.0), (120.0, -60.0), (128.0, -36.0), (116.0, -42.0), (92.0, -60.0),
        (50.0, -71.0), (0.0, -73.0),
    ]);
    let outer = [(130.0, -6.0), (127.0, 24.0), (114.0, 52.0), (88.0, 76.0), (48.0, 92.0 + jaw * 0.6)];
    let inner = [(118.0, -6.0), (117.0, 18.0), (107.0, 38.0), (86.0, 52.0), (50.0, 61.0)];
    let mut beard: Vec<(f32, f32)> = outer.to_vec();
    beard.push((0.0, 99.0 + jaw));
    beard.extend(outer.iter().rev().map(|&(x, y)| (-x, y)));
    beard.extend(inner.iter().map(|&(x, y)| (-x, y)));
    beard.push((0.0, 70.0 + jaw));
    beard.extend(inner.iter().rev().copied());
    (cap, beard)
}

// ------------------------------------------------------------------ Themed eyes
// The original (Taby) eyes stay; the character's features are built AROUND THE EYES'
// REAL POSITION each frame (EyeGeo), so helmet / hair / glasses move with the eyes.

/// Where the eyes are this frame (pixels). h = un-blinked height.
#[derive(Clone, Copy)]
pub struct EyeGeo {
    pub lx: f32,
    pub rx: f32,
    pub y: f32,
    pub lw: f32,
    pub lh: f32,
    pub rw: f32,
    pub rh: f32,
    /// face scale (same k the eyes use)
    pub k: f32,
}

impl EyeGeo {
    fn mid(&self) -> (f32, f32) {
        ((self.lx + self.rx) / 2.0, self.y)
    }
}

/// Eye colour for a themed face (None = keep the normal colour).
pub fn themed_tint(ch: Character) -> Option<[f32; 3]> {
    match ch {
        Character::Prime => Some([80.0, 222.0, 255.0]),
        Character::AllMight => Some([185.0, 228.0, 255.0]),
        Character::Modi => None,
        Character::Cat => Some([156.0, 226.0, 92.0]), // green cat eyes (slit pupils drawn on top)
        Character::Dog => Some([58.0, 36.0, 26.0]),   // dark puppy eyes (glints drawn on top)
    }
}

/// Eye size on a themed face (the face around them needs room).
pub fn themed_eye_scale(ch: Character) -> f32 {
    match ch {
        Character::AllMight => 0.72,
        Character::Modi => 0.88,
        Character::Prime => 0.92,
        Character::Cat => 0.82,
        Character::Dog => 0.8,
    }
}

/// Brow colour for a themed face (None = eye colour).
pub fn themed_brow(ch: Character) -> Option<[f32; 3]> {
    match ch {
        Character::Prime => None,
        Character::AllMight => Some([212.0, 146.0, 20.0]),
        Character::Modi => Some([214.0, 214.0, 212.0]),
        Character::Cat => Some([150.0, 74.0, 24.0]),
        Character::Dog => Some([112.0, 64.0, 32.0]),
    }
}

/// Points along a curve y = f(t), x from x0 to x1 (design units).
fn curve(x0: f32, x1: f32, n: usize, f: impl Fn(f32) -> f32) -> Vec<(f32, f32)> {
    (0..=n).map(|i| {
        let t = i as f32 / n as f32;
        let x = x0 + (x1 - x0) * t;
        (x, f(x))
    }).collect()
}

/// Stroked rounded rectangle in pixel coordinates.
fn rrect_stroke(s: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, r: f32, width: f32, col: Color) {
    if let Some(p) = crate::face::rrect_path(x, y, w, h, r) {
        let mut paint = tiny_skia::Paint::default();
        paint.set_color(col);
        paint.anti_alias = true;
        let st = tiny_skia::Stroke { width, ..Default::default() };
        s.stroke_path(&p, &paint, &st, tiny_skia::Transform::identity(), None);
    }
}

/// Behind the eyes. Call AFTER the eyes: DestinationOver paints only where nothing is yet,
/// so draw order here is FRONT-TO-BACK (first call ends up nearest the viewer).
pub fn themed_back(ch: Character, layer: &mut Pixmap, g: &EyeGeo, a: &Anim) {
    let (cx, cy) = g.mid();
    let k = g.k;
    let behind = BlendMode::DestinationOver;
    match ch {
        Character::Prime => {
            let (blue, blue_dk, silver, visor) = (c(42, 84, 205), c(24, 46, 132), c(204, 210, 218), c(12, 20, 44));
            let mut p = Pen { s: layer, cx, cy, k, mode: behind };
            p.rrect(-7.0, -48.0, 14.0, 62.0, 4.0, silver); // nose ridge between the eyes
            p.poly(&[(-10.0, -48.0), (0.0, -86.0), (10.0, -48.0)], silver); // crest
            // dark visor the eyes sit in, sized from the eyes themselves
            let vx0 = (g.lx - g.lw / 2.0 - cx) / k - 12.0;
            let vx1 = (g.rx + g.rw / 2.0 - cx) / k + 12.0;
            let vh = g.lh.max(g.rh) / k + 20.0;
            p.rrect(vx0, -vh / 2.0, vx1 - vx0, vh, 18.0, visor);
            p.poly(&[(-122.0, -46.0), (-104.0, -68.0), (104.0, -68.0), (122.0, -46.0)], blue); // brow plate
            p.rrect(-132.0, -42.0, 18.0, 80.0, 6.0, blue_dk); // ear panels
            p.rrect(114.0, -42.0, 18.0, 80.0, 6.0, blue_dk);
            p.rrect(-128.0, -96.0, 10.0, 10.0, 3.0, c(110, 150, 240));
            p.rrect(118.0, -96.0, 10.0, 10.0, 3.0, c(110, 150, 240));
            p.rrect(-128.0, -96.0, 10.0, 56.0, 3.0, blue); // antennae
            p.rrect(118.0, -96.0, 10.0, 56.0, 3.0, blue);
            p.rrect(-124.0, -66.0, 248.0, 112.0, 26.0, blue); // helmet shell behind everything
        }
        Character::AllMight => {
            let (gold, skin, sock) = (c(250, 200, 45), c(242, 198, 150), c(26, 24, 42));
            let wob = (a.now / 85.0).sin() * 4.0 * (a.talk * 0.7 + a.joy * 0.6).min(1.0);
            // Deep-set eyes: dark sockets hugging each eye
            {
                let mut px = Pen { s: layer, cx: 0.0, cy: 0.0, k: 1.0, mode: behind };
                for (ex, ew, eh) in [(g.lx, g.lw, g.lh), (g.rx, g.rw, g.rh)] {
                    let (w, h) = (ew + 22.0 * k, eh + 18.0 * k);
                    px.rrect(ex - w / 2.0, g.y - h / 2.0 - 4.0 * k, w, h, 26.0 * k, sock);
                }
            }
            let mut p = Pen { s: layer, cx, cy, k, mode: behind };
            p.poly(&[(-30.0, -56.0), (30.0, -56.0), (24.0, -38.0), (-24.0, -38.0)], sock); // brow shadow between
            // Hair: V spikes, spiky fringe, side bangs
            p.poly(&[(-4.0, -58.0), (-20.0, -62.0), (-46.0 + wob, -90.0), (-58.0 + wob, -102.0), (-36.0 + wob, -86.0), (-10.0, -68.0)], gold);
            p.poly(&[(4.0, -58.0), (20.0, -62.0), (46.0 - wob, -90.0), (58.0 - wob, -102.0), (36.0 - wob, -86.0), (10.0, -68.0)], gold);
            p.poly(
                &[(-118.0, -52.0), (-100.0, -42.0), (-80.0, -56.0), (-58.0, -46.0), (-36.0, -58.0), (-14.0, -48.0), (0.0, -58.0),
                  (14.0, -48.0), (36.0, -58.0), (58.0, -46.0), (80.0, -56.0), (100.0, -42.0), (118.0, -52.0), (104.0, -70.0), (-104.0, -70.0)],
                gold,
            );
            p.poly(&[(-108.0, -60.0), (-134.0, -12.0), (-120.0, 40.0), (-98.0, -6.0)], gold);
            p.poly(&[(108.0, -60.0), (134.0, -12.0), (120.0, 40.0), (98.0, -6.0)], gold);
            // Inverted-triangle face: wide brow, chin is a single point
            p.poly(&[(-114.0, -62.0), (114.0, -62.0), (108.0, 0.0), (60.0, 44.0), (0.0, 78.0), (-60.0, 44.0), (-108.0, 0.0)], skin);
        }
        Character::Modi => {
            // Swept-back hair cap, then sideburns flowing into a full beard; ears peek
            // out between them. The head lags the eyes (parallax), the chin drops as he talks.
            let (hx, jaw) = modi_head(a);
            let mut p = Pen { s: layer, cx: cx + hx * k, cy, k, mode: behind };
            let (cap, beard) = modi_hair(jaw);
            let (white, rim) = (c(244, 243, 240), c(140, 140, 138));
            p.blob(&[&cap], white);
            p.blob(&[&beard], white);
            let grow = |v: &[(f32, f32)]| -> Vec<(f32, f32)> { v.iter().map(|&(x, y)| (x * 1.03, y * 1.02 + 1.8)).collect() };
            p.blob(&[&grow(&cap)], rim);
            p.blob(&[&grow(&beard)], rim);
            for s in [-1.0f32, 1.0] {
                p.oval(s * 124.0, -19.0, 7.5, 12.0, c(196, 142, 104));
            }
        }
        Character::Cat => cat_back(layer, g, a),
        Character::Dog => dog_back(layer, g, a),
    }
}

/// Paints on the eyes only (SourceAtop): slit pupils / glints that blink and squint with them.
fn on_eyes(layer: &mut Pixmap, g: &EyeGeo, f: impl Fn(&mut Pen, f32, f32, f32)) {
    let mut px = Pen { s: layer, cx: 0.0, cy: 0.0, k: 1.0, mode: BlendMode::SourceAtop };
    for (ex, ew, eh) in [(g.lx, g.lw, g.lh), (g.rx, g.rw, g.rh)] {
        f(&mut px, ex, ew, eh);
    }
    let _ = g.y;
}

/// One ear flicks every ~6.5 s (alternating sides): (left, right) 0..1.
fn ear_flick(now: f32) -> (f32, f32) {
    let period = 6500.0;
    let t = (now % period) / 320.0;
    let v = if t < 1.0 { (t * std::f32::consts::PI).sin() } else { 0.0 };
    if ((now / period) as i64) % 2 == 0 { (v, 0.0) } else { (0.0, v) }
}

/// Rotate design points about a pivot (radians).
fn rotate(pts: &[(f32, f32)], pivot: (f32, f32), ang: f32) -> Vec<(f32, f32)> {
    let (sn, cs) = ang.sin_cos();
    pts.iter()
        .map(|&(x, y)| {
            let (dx, dy) = (x - pivot.0, y - pivot.1);
            (pivot.0 + dx * cs - dy * sn, pivot.1 + dx * sn + dy * cs)
        })
        .collect()
}

const CAT_FUR: (u8, u8, u8) = (238, 148, 58);

fn cat_back(layer: &mut Pixmap, g: &EyeGeo, a: &Anim) {
    let (cx, cy) = g.mid();
    let k = g.k;
    let fur = c(CAT_FUR.0, CAT_FUR.1, CAT_FUR.2);
    let (stripe, cream, pink) = (c(186, 94, 30), c(255, 238, 214), c(255, 158, 176));
    // Slit pupils: thin when calm, wide and round when happy / sparkly.
    // Happy eyes squint into arcs: the pupil shrinks away there, the glint stays.
    let dil = a.sparkles.min(1.0);
    let show = (1.0 - a.joy * 1.4).clamp(0.0, 1.0);
    on_eyes(layer, g, |px, ex, ew, eh| {
        let x = ex + a.look_x * ew * 0.1;
        if show > 0.05 {
            px.oval(x, g.y, ew * (0.09 + 0.2 * dil) * show, eh * (0.42 - 0.06 * dil) * show, c(24, 34, 18));
        }
        px.oval(x + ew * 0.16, g.y - eh * 0.2, ew * 0.08, ew * 0.08, c(255, 255, 255));
    });
    let mut p = Pen { s: layer, cx, cy, k, mode: BlendMode::DestinationOver };
    // Front to back. Blush when happy.
    if a.joy > 0.2 {
        for s in [-1.0f32, 1.0] {
            p.oval(s * 70.0, 36.0, 14.0, 7.0, ca(255, 120, 140, 0.5 * a.joy));
        }
    }
    // Muzzle puffs + chin
    p.oval(-16.0, 46.0, 24.0, 16.0, cream);
    p.oval(16.0, 46.0, 24.0, 16.0, cream);
    p.oval(0.0, 58.0, 15.0, 10.0, cream);
    // Tabby stripes: forehead and cheeks
    p.poly(&[(-5.0, -76.0), (5.0, -76.0), (2.0, -58.0), (-2.0, -58.0)], stripe);
    p.poly(&[(-26.0, -74.0), (-17.0, -75.0), (-18.0, -62.0), (-21.0, -62.0)], stripe);
    p.poly(&[(26.0, -74.0), (17.0, -75.0), (18.0, -62.0), (21.0, -62.0)], stripe);
    for s in [-1.0f32, 1.0] {
        p.poly(&[(s * 134.0, -6.0), (s * 108.0, 0.0), (s * 133.0, 4.0)], stripe);
        p.poly(&[(s * 136.0, 10.0), (s * 112.0, 16.0), (s * 135.0, 20.0)], stripe);
    }
    // Ears: perk up when happy, fold when sad, one flicks now and then.
    let (fl, fr) = ear_flick(a.now);
    let lift = a.joy * 5.0 - a.sad * 14.0;
    for (s, f) in [(-1.0f32, fl), (1.0, fr)] {
        let tip = (s * (102.0 + 12.0 * f + a.sad * 10.0), -98.0 + 10.0 * f - lift);
        p.poly(&[(s * 116.0, -42.0), (tip.0 - s * 3.0, tip.1 + 13.0), (s * 68.0, -63.0)], pink);
        p.poly(&[(s * 130.0, -30.0), tip, (s * 56.0, -66.0)], fur);
        // darker rim behind the ear
        p.poly(&[(s * 135.0, -27.0), (tip.0 + s * 2.5, tip.1 - 4.0), (s * 52.0, -68.0)], c(178, 96, 34));
    }
    // Head with cheek fluff
    let head = mirrored(&[
        (0.0, -76.0), (50.0, -73.0), (92.0, -60.0), (118.0, -36.0), (130.0, -4.0), (134.0, 18.0), (148.0, 28.0),
        (132.0, 36.0), (142.0, 50.0), (116.0, 58.0), (86.0, 78.0), (44.0, 90.0), (0.0, 94.0),
    ]);
    p.blob(&[&head], fur);
    p.blob(&[&grow(&head, 1.025, 1.5)], c(178, 96, 34)); // rim for depth
}

/// Slightly bigger copy of a design outline (for a darker rim drawn behind it).
fn grow(v: &[(f32, f32)], f: f32, dy: f32) -> Vec<(f32, f32)> {
    v.iter().map(|&(x, y)| (x * f, y * f + dy)).collect()
}

fn dog_back(layer: &mut Pixmap, g: &EyeGeo, a: &Anim) {
    let (cx, cy) = g.mid();
    let k = g.k;
    let (fur, ear, cream, patch) = (c(226, 172, 98), c(132, 80, 42), c(252, 242, 226), c(160, 100, 52));
    // Glints on the dark eyes: big one up-left, small one low-right.
    on_eyes(layer, g, |px, ex, ew, eh| {
        let x = ex + a.look_x * ew * 0.08;
        px.oval(x - ew * 0.16, g.y - eh * 0.2, ew * 0.15, ew * 0.15, c(255, 255, 255));
        px.oval(x + ew * 0.17, g.y + eh * 0.12, ew * 0.07, ew * 0.07, c(255, 255, 255));
    });
    let mut p = Pen { s: layer, cx, cy, k, mode: BlendMode::DestinationOver };
    if a.joy > 0.2 {
        for s in [-1.0f32, 1.0] {
            p.oval(s * 70.0, 38.0, 13.0, 7.0, ca(255, 120, 140, 0.45 * a.joy));
        }
    }
    p.oval(0.0, 52.0, 50.0, 33.0, cream); // muzzle
    p.oval(0.0, 60.0, 30.0, 26.0, cream); // chin
    p.poly(&[(-10.0, -84.0), (10.0, -84.0), (6.0, -34.0), (14.0, 22.0), (-14.0, 22.0), (-6.0, -34.0)], cream); // blaze
    {
        // brown patch round the right eye
        let mut px = Pen { s: layer, cx: 0.0, cy: 0.0, k: 1.0, mode: BlendMode::DestinationOver };
        px.oval(g.rx + 2.0 * k, g.y - 4.0 * k, g.rw / 2.0 + 15.0 * k, g.rh / 2.0 + 13.0 * k, patch);
    }
    let mut p = Pen { s: layer, cx, cy, k, mode: BlendMode::DestinationOver };
    // Floppy ears: swing while talking / happy, droop when sad.
    let swing = (a.now / 150.0).sin() * (0.12 * a.talk + 0.08 * a.joy) + 0.12 * a.sad;
    for s in [-1.0f32, 1.0] {
        let half = [(92.0, -72.0), (124.0, -74.0), (150.0, -42.0), (158.0, 2.0), (150.0, 46.0), (132.0, 62.0), (114.0, 50.0), (108.0, 10.0), (100.0, -36.0)];
        let pts: Vec<(f32, f32)> = half.iter().map(|&(x, y)| (s * x, y)).collect();
        let pts = rotate(&pts, (s * 106.0, -70.0), -s * swing);
        p.blob(&[&pts], ear);
        p.blob(&[&grow(&pts, 1.02, 1.5)], c(92, 52, 26)); // ear rim
    }
    let head = mirrored(&[(0.0, -84.0), (56.0, -80.0), (98.0, -62.0), (118.0, -26.0), (118.0, 20.0), (104.0, 58.0), (66.0, 84.0), (0.0, 94.0)]);
    p.blob(&[&head], fur);
    p.blob(&[&grow(&head, 1.025, 1.5)], c(176, 120, 60));
}

/// Vanilla eyes, pet touches only, in the eye colour `col`:
/// cat = slit pupils, little ears, nose, ω mouth, whiskers; dog = puppy pupils, floppy ear
/// outlines, nose, smile and a tongue that always sticks out (pants when happy / talking).
/// Kept within y <= 74 design units so the robot's 150 px canvas fits it too.
pub fn vanilla_pet(ch: Character, layer: &mut Pixmap, g: &EyeGeo, a: &Anim, col: Color) {
    let (cx, cy) = g.mid();
    let mut cola = col;
    cola.apply_opacity(0.85);
    // Ears are designed for eyes whose outer edge is at x = 105. When the features are drawn
    // smaller than the eyes (robot), push the ears out so they sit beside the eyes, not on them.
    let out = ((g.rx + g.rw / 2.0 - cx) / g.k).max((cx - (g.lx - g.lw / 2.0)) / g.k);
    let ear_dx = (out - 105.0).max(0.0);
    match ch {
        Character::Cat => {
            let show = (1.0 - a.joy * 1.4).clamp(0.0, 1.0);
            let dil = a.sparkles.min(1.0);
            if show > 0.05 {
                on_eyes(layer, g, |px, ex, ew, eh| {
                    let x = ex + a.look_x * ew * 0.1;
                    px.oval(x, g.y, ew * (0.1 + 0.18 * dil) * show, eh * 0.4 * show, c(0, 0, 0));
                });
            }
            let mut p = Pen { s: layer, cx, cy, k: g.k, mode: SS };
            // little pointed ears over the outer eye corners; one flicks now and then
            let (fl, fr) = ear_flick(a.now);
            for (s, f) in [(-1.0f32, fl), (1.0, fr)] {
                let tip = (s * (128.0 + ear_dx + 8.0 * f), -96.0 + 8.0 * f - a.joy * 3.0);
                let base = [(s * (142.0 + ear_dx), -40.0), tip, (s * (100.0 + ear_dx), -62.0)];
                p.poly(&base, ca(255, 150, 175, 0.35)); // faint pink inside
                p.line(base[0].0, base[0].1, tip.0, tip.1, 4.0, cola);
                p.line(tip.0, tip.1, base[2].0, base[2].1, 4.0, cola);
            }
            p.blob(&[&mirrored(&[(0.0, 48.0), (9.5, 48.5), (5.0, 55.5), (0.0, 58.5)])], c(255, 150, 175));
            if a.mouth > 0.08 {
                p.oval(0.0, 67.0 + a.mouth * 3.0, 5.5, 2.0 + a.mouth * 4.5, col);
            }
            for s in [-1.0f32, 1.0] {
                p.stroke(&[(0.0, 57.5), (s * 4.0, 64.0), (s * 10.0, 65.0), (s * 16.0, 60.0 - a.joy * 2.5)], 3.0, col);
            }
            let wig = (a.now / 90.0).sin() * 2.5 * a.talk + (a.now / 1300.0).sin();
            for s in [-1.0f32, 1.0] {
                for (i, dy) in [-5.0f32, 0.0, 5.0].iter().enumerate() {
                    let y0 = 59.0 + i as f32 * 3.5;
                    p.line(s * 34.0, y0, s * 122.0, y0 + dy * 1.4 - wig, 2.0, cola);
                }
            }
        }
        Character::Dog => {
            // big round puppy pupils with a glint (on the eyes only, so they blink with them)
            on_eyes(layer, g, |px, ex, ew, eh| {
                let x = ex + a.look_x * ew * 0.1;
                px.oval(x, g.y + eh * 0.04, ew * 0.3, ew * 0.3, c(0, 0, 0));
                px.oval(x - ew * 0.1, g.y - eh * 0.08, ew * 0.09, ew * 0.09, c(255, 255, 255));
            });
            let mut p = Pen { s: layer, cx, cy, k: g.k, mode: SS };
            let swing = (a.now / 150.0).sin() * (0.1 * a.talk + 0.06 * a.joy);
            for s in [-1.0f32, 1.0] {
                let half = [(110.0, -58.0), (128.0, -56.0), (142.0, -28.0), (144.0, 8.0), (134.0, 30.0), (122.0, 22.0), (116.0, -10.0), (110.0, -58.0)];
                let pts: Vec<(f32, f32)> = half.iter().map(|&(x, y)| (s * (x + ear_dx), y)).collect();
                p.stroke(&rotate(&pts, (s * (118.0 + ear_dx), -56.0), -s * swing), 4.0, cola);
            }
            p.blob(&[&mirrored(&[(0.0, 45.0), (13.0, 46.0), (8.5, 54.0), (0.0, 58.0)])], col);
            p.line(0.0, 57.0, 0.0, 62.0, 3.0, col);
            // Tongue always out; pants (bobs) faster when happy or talking.
            let pant = (a.joy + a.talk).min(1.0);
            let bob = (a.now / if pant > 0.3 { 120.0 } else { 600.0 }).sin().abs() * (1.5 + 3.5 * pant);
            let tl = 15.0 + bob + a.mouth * 3.0;
            p.blob(&[&mirrored(&[(0.0, 62.0), (9.5, 62.5), (10.5, 62.0 + tl * 0.7), (0.0, 62.0 + tl)])], c(255, 120, 140));
            p.line(0.0, 64.0, 0.0, 61.0 + tl * 0.75, 1.6, c(205, 80, 100));
            for s in [-1.0f32, 1.0] {
                p.stroke(&[(0.0, 62.0), (s * 9.0, 66.0), (s * 19.0, 65.0), (s * 27.0, 59.0 - a.joy * 2.0)], 3.0, col);
            }
        }
        _ => {}
    }
}

fn cat_front(layer: &mut Pixmap, g: &EyeGeo, a: &Anim) {
    let (cx, cy) = g.mid();
    let mut p = Pen { s: layer, cx, cy, k: g.k, mode: SS };
    let ink = c(96, 42, 30);
    let m = a.mouth;
    if m > 0.08 {
        p.blob(&[&mirrored(&[(0.0, 40.0), (9.0, 42.0), (7.0, 48.0 + m * 7.0), (0.0, 51.0 + m * 9.0)])], c(110, 30, 40));
        p.oval(0.0, 47.0 + m * 7.0, 5.0, 2.5 + m * 2.0, c(240, 120, 140));
    }
    // ω mouth under the nose (corners lift when happy)
    p.line(0.0, 31.0, 0.0, 38.0, 2.0, ink);
    for s in [-1.0f32, 1.0] {
        p.stroke(&[(0.0, 37.0), (s * 3.5, 43.0), (s * 9.0, 44.5), (s * 14.0, 40.0 - a.joy * 2.5)], 2.2, ink);
    }
    // nose
    p.blob(&[&mirrored(&[(0.0, 22.0), (11.5, 22.5), (6.5, 30.0), (0.0, 34.0)])], c(255, 140, 162));
    p.oval(-3.5, 25.0, 3.0, 1.5, ca(255, 255, 255, 0.7));
    // whiskers: twitch while talking, drift slowly otherwise
    let wig = (a.now / 90.0).sin() * 2.5 * a.talk + (a.now / 1300.0).sin();
    for s in [-1.0f32, 1.0] {
        for (i, dy) in [-9.0f32, 0.0, 9.0].iter().enumerate() {
            let y0 = 39.0 + i as f32 * 3.5;
            p.line(s * 24.0, y0, s * 106.0, y0 + dy * 1.5 - wig, 1.3, ca(255, 250, 240, 0.9));
        }
    }
}

fn dog_front(layer: &mut Pixmap, g: &EyeGeo, a: &Anim) {
    let (cx, cy) = g.mid();
    let mut p = Pen { s: layer, cx, cy, k: g.k, mode: SS };
    let ink = c(44, 28, 24);
    let m = a.mouth;
    // Mouth opens with the voice; happy = open grin, tongue out, panting.
    let open = (a.joy * 0.7).max(m);
    if open > 0.08 {
        let d = 8.0 + open * 12.0;
        p.blob(&[&mirrored(&[(0.0, 42.0), (14.0, 43.0), (21.0, 45.0), (12.0, 45.0 + d * 0.8), (0.0, 46.0 + d)])], c(96, 28, 34));
        let bob = if a.joy > 0.3 { (a.now / 130.0).sin().abs() * 4.0 * a.joy } else { 0.0 };
        let tl = 10.0 + open * 10.0 + bob;
        p.blob(&[&mirrored(&[(0.0, 47.0), (9.0, 48.0), (10.0, 47.0 + tl * 0.7), (0.0, 47.0 + tl)])], c(240, 110, 130));
        p.line(0.0, 50.0, 0.0, 45.0 + tl * 0.8, 1.3, c(200, 80, 100));
    }
    p.line(0.0, 35.0, 0.0, 43.0, 2.4, ink);
    for s in [-1.0f32, 1.0] {
        p.stroke(&[(0.0, 42.0), (s * 8.0, 46.0), (s * 17.0, 45.0), (s * 24.0, 40.0 - a.joy * 3.0)], 2.4, ink);
    }
    // Big shiny nose
    p.blob(&[&mirrored(&[(0.0, 20.0), (18.0, 21.0), (14.0, 32.0), (0.0, 37.0)])], c(34, 26, 26));
    p.oval(-6.0, 25.0, 5.5, 2.6, ca(255, 255, 255, 0.45));
}

/// In front of the eyes: faceplate / grin / glasses, moustache. Replaces the idle mouth.
pub fn themed_front(ch: Character, layer: &mut Pixmap, fx: &mut Pixmap, g: &EyeGeo, a: &Anim) {
    let (cx, cy) = g.mid();
    let k = g.k;
    match ch {
        Character::Cat => cat_front(layer, g, a),
        Character::Dog => dog_front(layer, g, a),
        Character::Prime => {
            let (silver, silver_dk) = (c(204, 210, 218), c(140, 148, 160));
            let mut p = Pen { s: layer, cx, cy, k, mode: SS };
            p.poly(&[(-74.0, 46.0), (74.0, 46.0), (60.0, 78.0), (-60.0, 78.0)], silver);
            p.poly(&[(-74.0, 46.0), (-60.0, 78.0), (-82.0, 60.0)], c(24, 46, 132));
            p.poly(&[(74.0, 46.0), (60.0, 78.0), (82.0, 60.0)], c(24, 46, 132));
            p.rrect(-36.0, 50.0, 72.0, 24.0, 6.0, silver_dk);
            for x in [-20.0, 0.0, 20.0] {
                p.line(x, 53.0, x, 71.0, 3.4, c(96, 104, 118));
                if a.talk > 0.05 {
                    p.line(x, 53.0, x, 71.0, 2.2, ca(90, 225, 255, (a.mouth * a.talk).max(0.3)));
                }
            }
            // visor scan: a sweep every 5 s (faster while talking)
            let period = if a.talk > 0.1 { 900.0 } else { 5000.0 };
            let t = (a.now % period) / 900.0;
            if t < 1.0 {
                let mut f = Pen { s: fx, cx, cy, k, mode: SS };
                let x = -110.0 + 220.0 * t;
                f.line(x, -40.0, x + 10.0, 40.0, 3.0, ca(170, 240, 255, 0.55 * (1.0 - (2.0 * t - 1.0).abs())));
            }
        }
        Character::AllMight => {
            let ink = c(30, 22, 20);
            let mut p = Pen { s: layer, cx, cy, k, mode: SS };
            // Cheek creases
            p.line(-50.0, 38.0, -42.0, 58.0, 2.4, c(198, 140, 96));
            p.line(50.0, 38.0, 42.0, 58.0, 2.4, c(198, 140, 96));
            // Crescent grin: corners up, curved bottom; jaw drops while talking
            let open = a.mouth * 8.0;
            let w = 36.0;
            let q = |x: f32| 1.0 - (x / w) * (x / w);
            let top = |x: f32| 46.0 + 3.0 * q(x);
            let bot = |x: f32| 47.0 + (13.0 + open) * q(x);
            let mut outline = curve(-w - 2.5, w + 2.5, 18, |x| top(x.clamp(-w, w)) - 2.5);
            outline.extend(curve(w + 2.5, -w - 2.5, 18, |x| bot(x.clamp(-w, w)) + 2.5));
            p.poly(&outline, ink);
            let mut teeth = curve(-w, w, 18, top);
            teeth.extend(curve(w, -w, 18, bot));
            p.poly(&teeth, c(250, 250, 250));
            if open > 1.0 {
                let mut gap = curve(-w + 6.0, w - 6.0, 14, |x| top(x) + 5.5 * q(x));
                gap.extend(curve(w - 6.0, -w + 6.0, 14, |x| top(x) + (5.5 + open) * q(x)));
                p.poly(&gap, c(90, 20, 30));
            } else {
                let mid = curve(-w + 2.0, w - 2.0, 14, |x| top(x) + 6.0 * q(x));
                for s in mid.windows(2) {
                    p.line(s[0].0, s[0].1, s[1].0, s[1].1, 1.3, ink);
                }
            }
            for i in 1..6 {
                let x = -w + i as f32 * 2.0 * w / 6.0;
                let m = top(x) + 6.0 * q(x);
                p.line(x, top(x) + 1.0, x, m - 0.5, 1.2, ink);
                p.line(x, m + open * q(x) + 0.5, x, bot(x) - 1.0, 1.2, ink);
            }
            // Tooth shine every ~4 s
            let t = (a.now % 4200.0) / 500.0;
            if t < 1.0 {
                let mut f = Pen { s: fx, cx, cy, k, mode: SS };
                let sz = 7.0 * (1.0 - (2.0 * t - 1.0).abs());
                f.line(22.0 - sz, 50.0, 22.0 + sz, 50.0, 2.0, ca(255, 255, 255, 0.95));
                f.line(22.0, 50.0 - sz, 22.0, 50.0 + sz, 2.0, ca(255, 255, 255, 0.95));
            }
        }
        Character::Modi => {
            let (hx, jaw) = modi_head(a);
            let hcx = cx + hx * k; // the head (hair, beard, mouth) lags the eyes a little
            let gold = c(255, 126, 20); // orange frames
            // Hair strands combed back + beard flow lines: direction and depth on the white
            {
                let mut h = Pen { s: layer, cx: hcx, cy, k, mode: SS };
                let strand = c(192, 192, 189);
                h.stroke(&[(-8.0, -80.0), (-50.0, -84.0), (-92.0, -72.0), (-117.0, -48.0)], 1.8, strand);
                h.stroke(&[(16.0, -81.0), (58.0, -86.0), (98.0, -73.0), (121.0, -48.0)], 1.8, strand);
                h.stroke(&[(-30.0, -89.0), (12.0, -91.0), (52.0, -89.0)], 1.4, strand);
                let b = c(204, 204, 201);
                for s in [-1.0f32, 1.0] {
                    h.stroke(&[(s * 121.0, 18.0), (s * 113.0, 44.0), (s * 93.0, 64.0)], 1.5, b);
                    h.stroke(&[(s * 76.0, 66.0), (s * 56.0, 78.0 + jaw * 0.4), (s * 34.0, 85.0 + jaw * 0.7)], 1.5, b);
                    h.stroke(&[(s * 20.0, 77.0 + jaw * 0.8), (s * 12.0, 88.0 + jaw)], 1.4, b);
                }
            }
            // Browline glasses hugging the real eyes: heavy orange top bar, fine lower rim, faint lens
            let by = g.y - g.lh.max(g.rh) * 0.14;
            for (ex, ew, eh) in [(g.lx, g.lw, g.lh), (g.rx, g.rw, g.rh)] {
                let (w, h) = (ew + 18.0 * k, eh * 0.8 + 12.0 * k);
                let (x0, y0) = (ex - w / 2.0, g.y - h / 2.0 + 4.0 * k);
                let r = 14.0 * k;
                rrect_stroke(layer, x0, y0, w, h, r, 2.0 * k, ca(255, 126, 20, 0.9));
                crate::face::line(layer, x0 + r * 0.45, y0 + 0.8 * k, x0 + w - r * 0.45, y0 + 0.8 * k, 3.6 * k, gold);
            }
            {
                let mut px = Pen { s: layer, cx: 0.0, cy: 0.0, k: 1.0, mode: SS };
                let (in_l, in_r) = (g.lx + g.lw / 2.0 + 9.0 * k, g.rx - g.rw / 2.0 - 9.0 * k);
                px.stroke(&[(in_l, by), ((in_l + in_r) / 2.0, by - 3.5 * k), (in_r, by)], 2.6 * k, gold);
                let (out_l, out_r) = (g.lx - g.lw / 2.0 - 9.0 * k, g.rx + g.rw / 2.0 + 9.0 * k);
                px.stroke(&[(out_l, by), (hcx - 120.0 * k, by + 4.0 * k)], 2.2 * k, gold);
                px.stroke(&[(out_r, by), (hcx + 120.0 * k, by + 4.0 * k)], 2.2 * k, gold);
            }
            // Soft glint sweeping the lenses every ~5 s
            let t = (a.now % 5200.0) / 800.0;
            if t < 1.0 {
                let fade = 1.0 - (2.0 * t - 1.0).abs();
                for (ex, ew) in [(g.lx, g.lw), (g.rx, g.rw)] {
                    let x = ex - ew / 2.0 + ew * t;
                    crate::face::line(fx, x, g.y - 18.0 * k, x + 9.0 * k, g.y + 8.0 * k, 5.0 * k, ca(255, 255, 255, 0.22 * fade));
                    crate::face::line(fx, x + 7.0 * k, g.y - 14.0 * k, x + 12.0 * k, g.y, 1.6 * k, ca(255, 255, 255, 0.5 * fade));
                }
            }
            let mut p = Pen { s: layer, cx: hcx, cy, k, mode: SS };
            // Mouth first, so the moustache overlaps it. Talking: it opens with the chin.
            let lips = c(170, 96, 86);
            let m = a.mouth;
            if m > 0.08 {
                let mouth = mirrored(&[(0.0, 60.0), (11.0, 61.0), (8.0, 63.0 + m * 7.0), (0.0, 64.5 + jaw)]);
                p.blob(&[&mouth], c(66, 22, 24));
                if m > 0.35 {
                    p.blob(&[&mirrored(&[(0.0, 60.5), (8.5, 61.2), (6.0, 63.2), (0.0, 63.4)])], c(236, 232, 226));
                }
                p.oval(0.0, 63.0 + jaw * 0.8, 5.0, 1.2 + m * 1.6, c(150, 64, 66));
            } else {
                let up = a.joy * 1.8;
                p.stroke(&[(-12.0, 60.5 - up), (0.0, 64.0 + a.joy * 1.2), (12.0, 60.5 - up)], 2.6, lips);
            }
            // Moustache: full in the middle, drooping tips that lift with a smile / speech
            let lift = a.joy * 4.0 + m * 1.5;
            let half = |gr: f32| -> Vec<(f32, f32)> {
                let pts = [(0.0, 47.5), (12.0, 45.5), (25.0, 48.5), (35.0, 55.0), (41.0, 65.0 - lift), (35.0, 63.0 - lift * 0.6),
                           (24.0, 59.0), (12.0, 57.5), (0.0, 58.5)];
                mirrored(&pts.iter().map(|&(x, y)| (x * gr, 54.0 + (y - 54.0) * gr)).collect::<Vec<_>>())
            };
            p.blob(&[&half(1.1)], c(160, 160, 157));
            p.blob(&[&half(1.0)], c(246, 246, 244));
            for s in [-1.0f32, 1.0] {
                p.stroke(&[(s * 6.0, 52.0), (s * 19.0, 52.5), (s * 31.0, 58.0 - lift * 0.4)], 1.1, c(206, 206, 203));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Prime's looks side by side: cargo test prime_looks -- --ignored -> .scratch/prime_looks.png
    #[test]
    #[ignore = "writes .scratch/prime_looks.png"]
    fn prime_looks() {
        let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.scratch");
        let mut sheet = Pixmap::new(1080, 260).unwrap();
        sheet.fill(Color::from_rgba8(0, 0, 0, 255));
        let base = Anim { now: 1234.0, open: 1.0, look_x: 0.0, look_y: 0.0, mouth: 0.0, talk: 0.0, joy: 0.0, sad: 0.0, sparkles: 0.0, angry: 0.0, sus: 0.0, hearing: 0.0 };
        let looks = [
            Anim { ..base },
            Anim { angry: 1.0, ..base },
            Anim { sus: 1.0, ..base },
            Anim { joy: 1.0, sparkles: 1.0, ..base },
            Anim { hearing: 1.0, ..base },
            Anim { talk: 1.0, mouth: 0.8, ..base },
        ];
        for (i, a) in looks.iter().enumerate() {
            let mut fx = Pixmap::new(1080, 260).unwrap();
            let cx = 90.0 + i as f32 * 180.0;
            let mut layer = Pixmap::new(1080, 260).unwrap();
            draw(Character::Prime, &mut layer, &mut fx, cx, 140.0, 1.3, a);
            sheet.draw_pixmap(0, 0, layer.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
            sheet.draw_pixmap(0, 0, fx.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
        }
        sheet.save_png(out.join("prime_looks.png")).unwrap();
    }

    /// Renders every character (idle + talking) to .scratch/char_*.png for a visual check.
    #[test]
    #[ignore = "writes .scratch/*.png for eyeballing: cargo test render_previews -- --ignored"]
    fn render_previews() {
        let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.scratch");
        let all = [
            ("allmight", Character::AllMight),
            ("prime", Character::Prime),
            ("modi", Character::Modi),
            ("cat", Character::Cat),
            ("dog", Character::Dog),
        ];
        for (name, ch) in all {
            for (tag, talk, joy) in [("idle", 0.0, 0.0), ("talk", 1.0, 1.0)] {
                if !ch.portrait() {
                    break;
                }
                let mut layer = Pixmap::new(360, 220).unwrap();
                layer.fill(Color::from_rgba8(0, 0, 0, 255));
                let mut fx = Pixmap::new(360, 220).unwrap();
                let a = Anim { now: 1234.0, open: 1.0, look_x: 0.0, look_y: 0.0, mouth: talk * 0.8, talk, joy, sad: 0.0, sparkles: joy, angry: 0.0, sus: 0.0, hearing: 0.0 };
                draw(ch, &mut layer, &mut fx, 180.0, 116.0, 1.4, &a);
                layer.draw_pixmap(0, 0, fx.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
                layer.save_png(out.join(format!("char_{name}_{tag}.png"))).unwrap();
            }
            // Themed: the real Face (original eyes) with this character's features.
            let mut face = crate::face::Face::new();
            face.set_themed(Some(ch));
            for t in 0..200 {
                face.update(t as f32 * 16.0 + 3000.0);
            }
            let mut layer = Pixmap::new(360, 240).unwrap(); // transparent, like the overlay's layer
            let mut fx = Pixmap::new(360, 240).unwrap();
            face.draw(&mut layer, &mut fx, 180.0, 126.0, 0.9);
            let mut bg = Pixmap::new(360, 240).unwrap();
            bg.fill(Color::from_rgba8(0, 0, 0, 255));
            for l in [&layer, &fx] {
                bg.draw_pixmap(0, 0, l.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
            }
            bg.save_png(out.join(format!("themed_{name}.png"))).unwrap();
            // Looking hard right while talking: features must stay on the eyes.
            face.set_gaze(Some((0.95, 0.3)));
            face.set_talking(true);
            for t in 200..320 {
                face.update(t as f32 * 16.0 + 3000.0);
            }
            let mut layer = Pixmap::new(360, 240).unwrap();
            let mut fx = Pixmap::new(360, 240).unwrap();
            face.draw(&mut layer, &mut fx, 180.0, 126.0, 0.9);
            let mut bg = Pixmap::new(360, 240).unwrap();
            bg.fill(Color::from_rgba8(0, 0, 0, 255));
            for l in [&layer, &fx] {
                bg.draw_pixmap(0, 0, l.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
            }
            bg.save_png(out.join(format!("themed_{name}_look.png"))).unwrap();
            // Happy (joy: blush, perked ears, tongue / wide pupils), not talking.
            face.set_gaze(None);
            face.set_talking(false);
            face.set_mood(crate::face::Mood::Happy);
            for t in 320..440 {
                face.update(t as f32 * 16.0 + 3000.0);
            }
            let mut layer = Pixmap::new(360, 240).unwrap();
            let mut fx = Pixmap::new(360, 240).unwrap();
            face.draw(&mut layer, &mut fx, 180.0, 126.0, 0.9);
            let mut bg = Pixmap::new(360, 240).unwrap();
            bg.fill(Color::from_rgba8(0, 0, 0, 255));
            for l in [&layer, &fx] {
                bg.draw_pixmap(0, 0, l.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
            }
            bg.save_png(out.join(format!("themed_{name}_happy.png"))).unwrap();
            // Vanilla eyes with the pet's touches (white, like the notch): idle + talking.
            if !ch.portrait() {
                for (tag, talk) in [("idle", false), ("talk", true)] {
                    let mut face = crate::face::Face::new();
                    face.set_mono(true);
                    face.set_pet(Some(ch));
                    face.set_talking(talk);
                    for t in 0..200 {
                        face.update(t as f32 * 16.0 + 3000.0);
                    }
                    let mut layer = Pixmap::new(360, 240).unwrap();
                    let mut fx = Pixmap::new(360, 240).unwrap();
                    face.draw(&mut layer, &mut fx, 180.0, 116.0, 0.9);
                    let mut bg = Pixmap::new(360, 240).unwrap();
                    bg.fill(Color::from_rgba8(0, 0, 0, 255));
                    for l in [&layer, &fx] {
                        bg.draw_pixmap(0, 0, l.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
                    }
                    bg.save_png(out.join(format!("vanilla_{name}_{tag}.png"))).unwrap();
                }
            }
        }
    }
}

#[cfg(test)]
mod robot_sim {
    use super::*;

    /// The robot's vanilla-pet layout: 320x150 canvas, eyes and features both at k 0.78.
    /// cargo test robot_pet_preview -- --ignored  ->  .scratch/robot_vanilla_*.png
    #[test]
    #[ignore = "writes .scratch/*.png"]
    fn robot_pet_preview() {
        let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.scratch");
        for (name, ch) in [("cat", Character::Cat), ("dog", Character::Dog)] {
            let mut layer = Pixmap::new(320, 150).unwrap();
            let k = 0.78;
            let (lx, rx, y, w, h) = (160.0 - 66.0 * k, 160.0 + 66.0 * k, 80.0, 78.0 * k, 92.0 * k);
            for x in [lx, rx] {
                crate::face::rrect(&mut layer, x - w / 2.0, y - h / 2.0, w, h, 24.0, Color::from_rgba8(255, 149, 90, 255), BlendMode::SourceOver);
            }
            let g = EyeGeo { lx, rx, y, lw: w, lh: h, rw: w, rh: h, k };
            let a = Anim { now: 1000.0, open: 1.0, look_x: 0.0, look_y: 0.0, mouth: 0.0, talk: 0.0, joy: 0.0, sad: 0.0, sparkles: 0.0, angry: 0.0, sus: 0.0, hearing: 0.0 };
            vanilla_pet(ch, &mut layer, &g, &a, Color::from_rgba8(255, 149, 90, 255));
            let mut bg = Pixmap::new(320, 150).unwrap();
            bg.fill(Color::from_rgba8(0, 0, 0, 255));
            bg.draw_pixmap(0, 0, layer.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
            bg.save_png(out.join(format!("robot_vanilla_{name}.png"))).unwrap();
        }
    }
}
