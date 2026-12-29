//! Everything that covers the ground below the trees: ferns, herbs, dwarf shrubs, mosses,
//! lichens, fungi, and what falls from above. Each entry says where it lives, how it is
//! coloured and how it is built; the scatter pass and the shaders read the same table.

use crate::flora::*;
use crate::shapes::{Mesh, PlantVertex, Range};
use crate::util::*;
use glam::{Quat, Vec3};
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Class {
    Fern,
    Shrub,
    Herb,
    Grass,
    Moss,
    Lichen,
    Fungus,
    Debris,
}

/// Rings of the scatter pass: seen from far, from near, only at one's feet.
const TALL: u32 = 0;
const SMALL: u32 = 1;
const FEET: u32 = 2;

/// Cell, start and end of the near and far rings of each layer, metres.
pub const RINGS: [(u32, (f32, f32, f32), (f32, f32, f32)); 3] = [
    (TALL, (0.40, 0.0, 26.0), (0.72, 26.0, 90.0)),
    (SMALL, (0.135, 0.0, 10.0), (0.26, 10.0, 32.0)),
    (FEET, (0.155, 0.0, 9.0), (0.0, 0.0, 0.0)),
];

pub struct Herb {
    pub name: &'static str,
    pub class: Class,
    pub layer: u32,
    pub stages: usize,
    /// Smallest and largest scale of the template.
    pub size: [f32; 2],
    /// Share of open sky, and water in the soil, within which it lives.
    pub light: [f32; 2],
    pub moist: [f32; 2],
    /// -1 acid soil only, 1 limestone only.
    pub lime: f32,
    /// Size of its colonies in metres and share of the ground they cover.
    pub patch: f32,
    pub fill: f32,
    /// Share of the cells it takes inside a colony.
    pub rate: f32,
    /// Trees it depends on, one bit per species, 0 for none.
    pub host: u32,
    /// Where: 1 woods and waste land, 2 meadows, 4 kitchen gardens.
    pub ground: u32,
    /// Liking for path edges, for rock and rubble, and largest distance to water (0 = any).
    pub edge: f32,
    pub rock: f32,
    pub water: f32,
    /// Leaf, autumn leaf, flower or cap, second accent.
    pub cols: [[f32; 3]; 4],
    pub turned: f32,
    pub build: fn(&mut Bed, usize),
}

/// Organs, told apart by the shader.
const STEM: u32 = 0;
const LEAF: u32 = 1;
const PETAL: u32 = 2;
const BEAD: u32 = 3;
const CAP: u32 = 4;
const GILL: u32 = 5;
const STIPE: u32 = 6;
const MOSS: u32 = 7;
const CRUST: u32 = 8;
const DRY: u32 = 9;
const NUT: u32 = 10;
const SPINE: u32 = 11;
const FEATHER: u32 = 12;
const DUNG: u32 = 13;
const TWIG: u32 = 14;

#[derive(Clone, Copy)]
struct Lf {
    len: f32,
    /// Width over length.
    wid: f32,
    rows: u32,
    droop: f32,
    fold: f32,
    /// Outline in `leafshape.wgsl`; 0 leaves the blade whole, so beech is 27.
    out: u32,
    organ: u32,
}
const L0: Lf = Lf { len: 0.05, wid: 0.5, rows: 3, droop: 0.3, fold: 0.15, out: 9, organ: LEAF };

pub struct Bed {
    v: Vec<PlantVertex>,
    i: Vec<u32>,
    r: Dice,
    /// Share of the leaflets that wind and rain have taken.
    torn: f32,
}

/// Random numbers through a shared reference, so that they can be drawn in arguments.
struct Dice(std::cell::RefCell<Rng>);
impl Dice {
    fn f(&self) -> f32 {
        self.0.borrow_mut().f()
    }
    fn range(&self, a: f32, b: f32) -> f32 {
        self.0.borrow_mut().range(a, b)
    }
    fn signed(&self) -> f32 {
        self.0.borrow_mut().signed()
    }
    fn chance(&self, p: f32) -> bool {
        self.0.borrow_mut().chance(p)
    }
}

fn dir(a: f32, up: f32) -> Vec3 {
    Vec3::new(cos(a), up, sin(a)).normalize()
}
fn side_of(d: Vec3) -> Vec3 {
    d.cross(Vec3::Y).normalize_or(Vec3::X)
}

impl Bed {
    fn vert(&mut self, p: Vec3, n: Vec3, u: f32, v: f32, organ: u32, out: u32, w: f32) {
        let uv = [u, v, (organ + 16 * out) as f32, w];
        self.v.push(PlantVertex { p: p.to_array(), n: n.normalize_or(Vec3::Y).to_array(), uv });
    }
    fn wob(&self) -> Vec3 {
        Vec3::new(self.r.signed(), self.r.signed(), self.r.signed())
    }
    /// A leaf from `p` along `d`, its face toward `up`.
    fn leaf(&mut self, p: Vec3, d: Vec3, up: Vec3, l: Lf) {
        let d = d.normalize_or(Vec3::Y);
        let n = (up - d * up.dot(d)).normalize_or(side_of(d));
        let s = d.cross(n);
        let b = self.v.len() as u32;
        // No blade is flat: it turns on its rib and its rims rise and fall.
        let (twist, rim, phase) = if l.organ == LEAF { (0.55 * self.r.signed(), 0.22, 6.0 * self.r.f()) } else { (0.0, 0.0, 0.0) };
        for k in 0..=l.rows {
            let t = k as f32 / l.rows as f32;
            let c = p + d * l.len * t * (1.0 - 0.3 * l.droop * l.droop * t * t) - n * l.droop * l.len * t * t * 0.8;
            let (s, m) = (s * cos(twist * t) + n * sin(twist * t), n * cos(twist * t) - s * sin(twist * t));
            let nn = m + d * l.droop * 1.5 * t;
            for u in [-1.0f32, 0.0, 1.0] {
                let wave = rim * sin(9.0 * t + phase + 1.7 * u) * smooth(0.0, 0.3, t);
                let q = c + (s * u + m * u.abs() * (l.fold + wave)) * l.len * l.wid * 0.5;
                self.vert(q, nn - s * u * (l.fold + wave), u, t, l.organ, l.out, l.len);
            }
        }
        for k in 0..l.rows {
            for c in 0..2 {
                let q = b + k * 3 + c;
                self.i.extend([q, q + 1, q + 3, q + 1, q + 4, q + 3]);
            }
        }
    }
    fn tube(&mut self, p: &[(Vec3, f32)], seg: u32, organ: u32) {
        let b = self.v.len() as u32;
        let mut s = side_of(p[1].0 - p[0].0);
        let mut run = 0.0;
        for (k, (q, r)) in p.iter().enumerate() {
            let d = (p[(k + 1).min(p.len() - 1)].0 - p[k.saturating_sub(1)].0).normalize_or(Vec3::Y);
            s = (s - d * s.dot(d)).normalize_or(side_of(d));
            let t = d.cross(s);
            if k > 0 {
                run += q.distance(p[k - 1].0);
            }
            for j in 0..=seg {
                let a = j as f32 / seg as f32 * TAU;
                let n = s * cos(a) + t * sin(a);
                self.vert(*q + n * *r, n, j as f32 / seg as f32, run, organ, 0, *r);
            }
        }
        for k in 0..p.len() as u32 - 1 {
            for j in 0..seg {
                let q = b + k * (seg + 1) + j;
                self.i.extend([q, q + 1, q + seg + 1, q + 1, q + seg + 2, q + seg + 1]);
            }
        }
    }
    /// A solid of revolution: (radius, height, organ) from the bottom up, `flute` waves deep.
    #[allow(clippy::too_many_arguments)]
    fn lathe(&mut self, c: Vec3, axis: Vec3, prof: &[(f32, f32)], seg: u32, organ: u32, wave: (f32, f32), w: f32) {
        let q = Quat::from_rotation_arc(Vec3::Y, axis.normalize());
        let b = self.v.len() as u32;
        let ph = self.r.f() * TAU;
        let n = prof.len();
        for (k, (r, h)) in prof.iter().enumerate() {
            let (a, z) = (prof[k.saturating_sub(1)], prof[(k + 1).min(n - 1)]);
            let (dr, dh) = (z.0 - a.0, z.1 - a.1);
            for j in 0..=seg {
                let an = j as f32 / seg as f32 * TAU;
                let f = 1.0 + wave.1 * sin(an * wave.0 + ph) + 0.4 * wave.1 * sin(an * (wave.0 * 2.0 - 1.0) + ph * 2.0);
                let e = Vec3::new(cos(an), 0.0, sin(an));
                let nn = e * dh - Vec3::Y * dr;
                self.vert(c + q * (e * *r * f + Vec3::Y * *h), q * nn, j as f32 / seg as f32, k as f32 / (n - 1) as f32, organ, 0, w);
            }
        }
        for k in 0..n as u32 - 1 {
            for j in 0..seg {
                let q = b + k * (seg + 1) + j;
                self.i.extend([q, q + seg + 1, q + 1, q + 1, q + seg + 1, q + seg + 2]);
            }
        }
    }
    fn bead(&mut self, c: Vec3, axis: Vec3, r: f32, long: f32, organ: u32) {
        let k = 5;
        let p: Vec<(f32, f32)> = (0..=k)
            .map(|i| PI * i as f32 / k as f32)
            .map(|a| (r * sin(a).max(0.02), -r * long * cos(a)))
            .collect();
        self.lathe(c, axis, &p, 8, organ, (3.0, 0.03), r);
    }
    /// A bending stem; returns points and directions along it.
    fn stalk(&mut self, p: Vec3, d: Vec3, len: f32, r: f32, bend: f32, organ: u32) -> Vec<(Vec3, Vec3)> {
        let n = 6;
        let (mut q, mut d) = (p, d.normalize());
        let turn = self.wob() * bend * 0.35;
        let mut o = vec![(q, d)];
        for _ in 0..n {
            d = (d + turn / n as f32 * 2.0 - Vec3::Y * bend * 0.22 + self.wob() * 0.04).normalize();
            q += d * len / n as f32;
            o.push((q, d));
        }
        let pts: Vec<_> = o.iter().enumerate().map(|(k, x)| (x.0, r * (1.0 - 0.55 * k as f32 / n as f32))).collect();
        self.tube(&pts, 5, organ);
        o
    }
    /// Leaves along a stem; `per` at each node, turning by the golden angle or crosswise.
    #[allow(clippy::too_many_arguments)]
    fn leafy(&mut self, st: &[(Vec3, Vec3)], from: f32, nodes: usize, per: usize, up: f32, taper: f32, l: Lf) {
        let a0 = self.r.f() * TAU;
        for k in 0..nodes {
            let t = lerp(from, 1.0, (k as f32 + 0.5) / nodes as f32) * (st.len() - 1) as f32;
            let (i, f) = ((t as usize).min(st.len() - 2), t.fract());
            let p = st[i].0.lerp(st[i + 1].0, f);
            for j in 0..per {
                let a = a0 + k as f32 * if per == 1 { 2.4 } else { PI / per as f32 } + j as f32 / per as f32 * TAU;
                let d = dir(a, up + 0.25 * self.r.signed());
                let s = lerp(1.0, taper, k as f32 / nodes as f32) * self.r.range(0.8, 1.15);
                self.leaf(p, d, Vec3::Y + st[i].1 * 0.5, Lf { len: l.len * s, ..l });
            }
        }
    }
    fn rosette(&mut self, c: Vec3, n: usize, up: [f32; 2], l: Lf) {
        let a0 = self.r.f() * TAU;
        for k in 0..n {
            let a = a0 + k as f32 * 2.4 + 0.25 * self.r.signed();
            let u = lerp(up[0], up[1], k as f32 / n as f32) + 0.12 * self.r.signed();
            let s = self.r.range(0.7, 1.1);
            self.leaf(c + dir(a, 0.0) * 0.004, dir(a, u), Vec3::Y, Lf { len: l.len * s, ..l });
        }
    }
    /// Leaflets in pairs along a rachis and one at the end.
    #[allow(clippy::too_many_arguments)]
    fn pinnate(&mut self, p: Vec3, d: Vec3, len: f32, pairs: usize, bare: f32, droop: f32, shape: f32, l: Lf, organ: u32) {
        let d = d.normalize();
        let s = side_of(d);
        let up = s.cross(d);
        let (sway, hook) = (0.16 * self.r.signed(), 0.22 * self.r.range(-0.3, 1.0) * droop.min(1.0));
        // It sags, swings to one side, and its soft tip hooks down or sideways.
        let at = |t: f32| {
            let tip = smooth(0.55, 1.0, t) * t;
            p + d * len * (t * (1.0 - 0.35 * droop * droop * t * t) - 0.25 * hook * tip) - Vec3::Y * len * (droop * t * t + hook * tip) + s * len * sway * (sin(t * 2.6) + 0.8 * tip)
        };
        let pts: Vec<_> = (0..=6).map(|k| k as f32 / 6.0).map(|t| (at(t), len * 0.008 * (1.15 - t))).collect();
        self.tube(&pts, 4, organ);
        for k in 0..pairs {
            let t = lerp(bare, 0.97, k as f32 / pairs as f32);
            let q = (t - bare) / (1.0 - bare);
            // 0 keeps leaflets equal, 1 widens at the middle, 2 at the base.
            let size = if shape < 0.5 {
                1.0
            } else if shape < 1.5 {
                pow(sin(PI * (0.10 + 0.88 * q)), 0.8)
            } else {
                1.03 - q
            };
            let along = (at(t + 0.03) - at(t)).normalize();
            for z in [-1.0f32, 1.0] {
                if self.torn > 0.0 && self.r.f() < self.torn {
                    continue;
                }
                let e = (s * z + along * (0.35 + 0.25 * q) + self.wob() * (0.09 + 0.35 * self.torn)).normalize();
                self.leaf(at(t), e, up + self.wob() * (0.18 + self.torn), Lf { len: l.len * size.max(0.08) * self.r.range(0.88, 1.08), ..l });
            }
        }
        self.leaf(at(0.97), (at(1.0) - at(0.94)).normalize(), up, Lf { len: l.len * if shape < 0.5 { 1.0 } else { 0.25 }, ..l });
    }
    /// Leaflets spread from one point: clover, strawberry, bramble.
    fn fingers(&mut self, p: Vec3, d: Vec3, n: usize, spread: f32, l: Lf) {
        let d = d.normalize();
        let s = side_of(d);
        for k in 0..n {
            let a = (k as f32 / (n as f32 - 1.0).max(1.0) - 0.5) * spread;
            let e = (d * cos(a) + s * sin(a)).normalize();
            let big = 1.0 - 0.18 * a.abs();
            self.leaf(p, e, Vec3::Y + self.wob() * 0.2, Lf { len: l.len * big, ..l });
        }
    }
    fn flower(&mut self, c: Vec3, n: Vec3, petals: usize, r: f32, wid: f32, cup: f32, heart: f32) {
        let n = n.normalize();
        let s = side_of(n);
        let t = n.cross(s);
        for k in 0..petals {
            let a = k as f32 / petals as f32 * TAU + 0.1 * self.r.signed();
            let e = s * cos(a) + t * sin(a);
            self.leaf(c + e * heart * r * 0.7, e + n * cup, n, Lf { len: r, wid, rows: 3, droop: -0.25 * cup, fold: 0.1, out: 0, organ: PETAL });
        }
        if heart > 0.0 {
            self.bead(c + n * r * 0.04, n, heart * r, 0.55, BEAD);
        }
    }
    /// A grass-like tuft of narrow blades.
    fn tuft(&mut self, n: usize, h: f32, wid: f32, spread: f32, droop: f32, organ: u32) {
        for _ in 0..n {
            let a = self.r.f() * TAU;
            let q = dir(a, 0.0) * h * 0.10 * self.r.f();
            let len = h * self.r.range(0.55, 1.1);
            let up = 1.0 / (0.10 + spread * self.r.f());
            self.leaf(q, dir(a, up), -dir(a, -0.2), Lf { len, wid: wid / len, rows: 5, droop: -droop * self.r.range(0.4, 1.2), fold: 0.3, out: 20, organ });
        }
    }
    /// Cap radius, height of the stipe and its radius, profile, pattern of the skin.
    #[allow(clippy::too_many_arguments)]
    fn mushroom(&mut self, at: Vec3, lean: Vec3, cap: f32, tall: f32, foot: f32, shape: u32, skin: f32, ring: bool, wavy: f32) {
        let d = (Vec3::Y + lean).normalize();
        let top = at + d * tall;
        let bulb = if shape == 0 { 1.9 } else { 1.25 };
        let st: Vec<(f32, f32)> = (0..=5)
            .map(|k| k as f32 / 5.0)
            .map(|t| (foot * lerp(bulb, 0.85, pow(t, 0.7)), -0.12 * tall + 1.12 * tall * t))
            .collect();
        self.lathe(at, d, &st, 10, STIPE, (3.0, 0.03), skin);
        // Outline of the upper skin from the rim to the centre.
        let up: Vec<(f32, f32)> = (0..=7)
            .map(|k| k as f32 / 7.0)
            .map(|t| {
                let a = t * PI * 0.5;
                match shape {
                    0 | 1 => (cos(a), 0.62 * sin(a)),                           // bun, dome
                    2 => (cos(a), 0.34 * sin(a) + 0.07 * smooth(0.6, 1.0, t)),  // broad, with a boss
                    3 => (1.0 - t, 0.42 - 0.40 * pow(t, 0.6)),                  // funnel
                    _ => (pow(cos(a), 0.7), 1.25 * sin(a)),                     // bell
                }
            })
            .map(|(r, h)| (r.max(0.01) * cap, h * cap))
            .collect();
        self.lathe(top, d, &up, 18, CAP, (4.0, wavy), skin);
        let under: Vec<(f32, f32)> = match shape {
            0 => vec![(foot * 0.8, -0.02 * cap), (0.55 * cap, -0.16 * cap), (0.9 * cap, -0.12 * cap), (cap, 0.0)],
            3 => vec![(foot * 0.8, -0.55 * cap), (0.5 * cap, -0.05 * cap), (cap, 0.42 * cap)],
            _ => vec![(foot * 0.8, 0.10 * cap), (0.6 * cap, 0.02 * cap), (cap, 0.0)],
        };
        self.lathe(top, d, &under, 18, if shape == 0 { STIPE } else { GILL }, (4.0, wavy), skin);
        if ring {
            let k = at + d * tall * 0.72;
            self.lathe(k, d, &[(foot * 0.9, 0.0), (foot * 1.9, -0.25 * foot), (foot * 2.1, -0.9 * foot)], 12, STIPE, (5.0, 0.08), skin);
        }
    }
}

// ---- Builders. Sizes are real, in metres, for a scale of one. ----

fn bracken(b: &mut Bed, stage: usize) {
    // Two still standing, then more and more bent, broken and flattened by the rain.
    let h = [1.05, 0.70, 0.95, 0.85, 1.10, 0.80][stage];
    let (rise, sag) = [(0.45, 0.42), (0.70, 0.30), (0.45, 0.42), (0.10, 0.75), (-0.25, 0.50), (0.25, 0.95)][stage];
    let dead = stage >= 2;
    let d = dir(b.r.f() * TAU, 0.0);
    let b_lean = dir(b.r.f() * TAU, 0.0) * [0.02, 0.02, 0.12, 0.22, 0.30, 0.18][stage];
    let st: Vec<(Vec3, f32)> = (0..=6)
        .map(|k| k as f32 / 6.0)
        .map(|t| (Vec3::Y * h * [0.55, 0.62, 0.50, 0.42, 0.30, 0.34][stage] * t + (d * 0.10 + b_lean) * t * t, 0.0045 * (1.2 - 0.5 * t)))
        .collect();
    b.tube(&st, 5, if dead { DRY } else { STEM });
    let top = st[6].0;
    let ax = (d + Vec3::Y * rise).normalize();
    let s = side_of(ax);
    let len = h * [0.85, 0.80, 0.70, 0.75, 0.60, 0.85][stage];
    let at = |t: f32| {
        let q = top + ax * len * t - Vec3::Y * sag * len * t * t + s * 0.10 * len * sin(t * 3.0 + stage as f32);
        Vec3::new(q.x, q.y.max(0.03 + 0.03 * t), q.z)
    };
    let pts: Vec<_> = (0..=6).map(|k| k as f32 / 6.0).map(|t| (at(t), 0.0034 * (1.1 - t))).collect();
    b.tube(&pts, 4, STEM);
    // Cut three times: pinnae, pinnules, and the lobes that the outline draws on them.
    let n = 12;
    b.torn = if dead { 0.16 } else { 0.0 };
    for k in 0..n {
        let t = 0.02 + 0.95 * k as f32 / n as f32;
        for z in [-1.0f32, 1.0] {
            // Dead fronds lose a pinna here and there, and the others hang at all angles.
            if dead && b.r.f() < 0.22 {
                continue;
            }
            // Some pinnae have snapped halfway.
            let snapped = dead && b.r.chance(0.25);
            let whole = len * 0.56 * pow(1.0 - t, 0.85) + 0.025;
            let l = whole * if dead { b.r.range(0.6, 1.05) } else { b.r.range(0.88, 1.05) };
            let e = s * z + ax * (0.32 + 0.4 * t) + b.wob() * if dead { 0.45 } else { 0.14 } - Vec3::Y * if dead { 0.30 } else { 0.05 };
            let pairs = ((l / 0.0165) as usize).clamp(4, 18);
            let leaf = Lf { len: (0.018 + 0.155 * l).min(0.062), wid: 0.27, rows: if l > 0.12 { 2 } else { 1 }, droop: if dead { 0.6 } else { 0.24 }, fold: if dead { 0.45 } else { 0.12 }, out: 21, organ: if snapped { DRY } else { LEAF } };
            let droop = if dead { b.r.range(0.45, 1.2) } else { b.r.range(0.18, 0.42) };
            b.pinnate(at(t), e, l * if snapped { 0.55 } else { 1.0 }, if snapped { pairs / 2 } else { pairs }, 0.06, droop, if snapped { 0.0 } else { 2.0 }, leaf, STEM);
        }
    }
    b.torn = 0.0;
}
fn shuttle(b: &mut Bed, fronds: usize, len: f32, pairs: usize, pinna: f32, wid: f32, out: u32, up: f32) {
    let big = pinna > 0.05;
    for k in 0..fronds {
        let a = k as f32 / fronds as f32 * TAU + 0.35 * b.r.signed();
        // Last year's fronds lie brown around the foot, half stripped.
        let old = big && k % 4 == 3;
        let u = if old { -0.02 } else { up * b.r.range(0.45, 1.3) };
        let l = len * b.r.range(0.7, 1.08);
        b.torn = if old { 0.35 } else { 0.015 };
        let leaf = Lf { len: pinna * l / len, wid, rows: if big { 4 } else { 3 }, droop: if old { 0.6 } else if big { 0.30 } else { 0.14 }, fold: if old { 0.4 } else { 0.08 }, out, organ: if old { DRY } else { LEAF } };
        b.pinnate(dir(a, 0.0) * 0.015 + Vec3::Y * if old { 0.03 } else { 0.0 }, dir(a, u), l, pairs, 0.10, if old { 0.05 } else { b.r.range(0.40, 0.72) }, 1.0, leaf, if old { DRY } else { STEM });
    }
    b.torn = 0.0;
}
fn male_fern(b: &mut Bed, s: usize) {
    shuttle(b, [7, 5][s], [0.72, 0.42][s], 21, 0.115 * [1.0, 0.6][s], 0.22, 21, 1.1);
}
fn shield_fern(b: &mut Bed, s: usize) {
    shuttle(b, [8, 5][s], [0.55, 0.32][s], 26, 0.085 * [1.0, 0.6][s], 0.24, 21, 0.7);
}
fn hard_fern(b: &mut Bed, _: usize) {
    shuttle(b, 9, 0.32, 24, 0.030, 0.22, 4, 0.45);
}
fn polypody(b: &mut Bed, _: usize) {
    shuttle(b, 6, 0.22, 13, 0.042, 0.24, 4, 0.6);
}
fn rustyback(b: &mut Bed, _: usize) {
    shuttle(b, 9, 0.10, 8, 0.010, 0.85, 9, 0.35);
}
fn spleenwort(b: &mut Bed, _: usize) {
    shuttle(b, 14, 0.14, 17, 0.0065, 0.80, 9, 0.7);
}
fn hart_tongue(b: &mut Bed, s: usize) {
    for k in 0..[8, 5][s] {
        let a = k as f32 * 2.4;
        let len = [0.40, 0.22][s] * b.r.range(0.7, 1.1);
        let u = b.r.range(0.7, 1.8);
        b.leaf(Vec3::ZERO, dir(a, u), Vec3::Y, Lf { len, wid: 0.15, rows: 7, droop: 0.45, fold: 0.18, out: 20, organ: LEAF });
    }
}
fn bramble(b: &mut Bed, s: usize) {
    for k in 0..[4, 3, 2][s] {
        let a = k as f32 * 2.1 + b.r.f();
        let len = [1.5, 1.0, 0.45][s] * b.r.range(0.7, 1.2);
        // Canes arch over and root at the tip.
        let up = [1.3, 0.75, 1.2][s];
        let n = 9;
        let pts: Vec<(Vec3, f32)> = (0..=n)
            .map(|i| i as f32 / n as f32)
            .map(|t| (dir(a, 0.0) * len * 0.62 * t + Vec3::Y * (len * 0.55 * up * t * (1.0 - t * 0.93) + 0.01) + b.wob() * 0.018, 0.0045 * (1.15 - 0.7 * t)))
            .collect();
        b.tube(&pts, 5, STEM);
        for i in 1..=n * 2 {
            let t = i as f32 * 0.5;
            let j = (t as usize).min(n - 1);
            let q = pts[j].0.lerp(pts[j + 1].0, t - j as f32);
            let e = dir(a + (i as f32 * 2.4), 0.55);
            let stalk = 0.045;
            b.tube(&[(q, 0.0012), (q + e * stalk, 0.0009)], 3, STEM);
            let leaf = Lf { len: 0.062 * b.r.range(0.65, 1.15), wid: 0.68, rows: 2, droop: 0.25, fold: 0.2, out: 8, organ: LEAF };
            let fan = if s == 2 { 3 } else { 5 };
            b.fingers(q + e * stalk, e - Vec3::Y * 0.45, fan, 3.4, leaf);
            if s == 0 && i % 5 == 0 {
                for _ in 0..5 {
                    let o = b.wob() * 0.018;
                    b.bead(q + e * 0.03 + Vec3::Y * 0.03 + o, Vec3::Y, 0.0065, 1.1, BEAD);
                }
            }
        }
    }
}
fn heather(b: &mut Bed, s: usize) {
    for k in 0..[16, 9][s] {
        let a = k as f32 * 2.4;
        let l = [0.36, 0.20][s] * b.r.range(0.6, 1.1);
        let u = b.r.range(0.9, 3.0);
        let st = b.stalk(Vec3::ZERO, dir(a, u), l, 0.0016, 0.25, TWIG);
        b.leafy(&st, 0.25, 14, 3, 0.9, 0.7, Lf { len: 0.012, wid: 0.35, rows: 1, ..L0 });
        for i in 0..9 {
            let q = st[4].0.lerp(st[6].0, i as f32 / 9.0) + b.wob() * 0.004;
            b.bead(q, dir(i as f32 * 2.4, 0.3), 0.0022, 1.3, if i % 3 == 0 { DRY } else { BEAD });
        }
    }
}
fn broom(b: &mut Bed, s: usize) {
    let h = [1.5, 0.9][s];
    for k in 0..[26, 14][s] {
        let a = k as f32 * 2.4;
        let l = h * b.r.range(0.55, 1.05);
        let u = b.r.range(1.4, 5.0);
        let st = b.stalk(dir(a, 0.0) * 0.03, dir(a, u), l, 0.0045, 0.2, STEM);
        for i in 0..7 {
            let q = st[1 + i % 5].0;
            let e = (st[3].1 + dir(a + i as f32 * 1.9, 0.6) * 0.45).normalize();
            let t = b.stalk(q, e, l * 0.38, 0.0018, 0.12, STEM);
            b.leafy(&t, 0.2, 7, 1, 1.0, 0.6, Lf { len: 0.010, wid: 0.45, rows: 1, ..L0 });
        }
    }
}
fn bilberry(b: &mut Bed, _: usize) {
    for k in 0..12 {
        let a = k as f32 * 2.4;
        let u = b.r.range(1.0, 3.0);
        let st = b.stalk(dir(a, 0.0) * 0.05, dir(a, u), 0.24, 0.0018, 0.3, STEM);
        b.leafy(&st, 0.25, 11, 1, 0.5, 0.8, Lf { len: 0.021, wid: 0.62, rows: 2, ..L0 });
    }
}
fn butcher(b: &mut Bed, _: usize) {
    for k in 0..9 {
        let a = k as f32 * 2.4;
        let u = b.r.range(1.6, 4.0);
        let st = b.stalk(dir(a, 0.0) * 0.03, dir(a, u), 0.55, 0.0026, 0.15, STEM);
        b.leafy(&st, 0.3, 17, 1, 0.7, 0.7, Lf { len: 0.028, wid: 0.5, rows: 2, droop: 0.05, ..L0 });
        if k % 4 == 0 {
            b.bead(st[4].0 + Vec3::Y * 0.004, Vec3::Y, 0.0055, 1.0, BEAD);
        }
    }
}
fn wild_rose(b: &mut Bed, _: usize) {
    for k in 0..5 {
        let a = k as f32 * 2.4;
        let u = b.r.range(1.2, 3.2);
        let st = b.stalk(Vec3::ZERO, dir(a, u), 1.35, 0.006, 0.75, STEM);
        for i in 0..11 {
            let q = st[1 + i % 6].0;
            let e = dir(a + i as f32 * 2.4, 0.3);
            b.pinnate(q, e, 0.085, 3, 0.25, 0.25, 0.0, Lf { len: 0.026, wid: 0.62, rows: 2, out: 8, ..L0 }, STEM);
            if i % 4 == 0 {
                let c = b.stalk(q, dir(a + i as f32, 0.8), 0.035, 0.001, 0.4, STEM);
                b.bead(c[6].0, Vec3::Y, 0.0065, 1.45, BEAD);
            }
        }
    }
}
fn ivy_mat(b: &mut Bed, _: usize) {
    // Runners creep over the ground, part now and then, and lay leaf over leaf.
    let mut runs: Vec<(Vec3, f32, usize, f32)> = (0..4).map(|k| (dir(k as f32 * 1.57, 0.0) * 0.02 + Vec3::Y * 0.005, k as f32 * 1.57 + 0.6 * b.r.signed(), 15, 1.0)).collect();
    while let Some((mut q, mut an, n, thick)) = runs.pop() {
        let mut line = vec![(q, 0.0022 * thick)];
        let old = b.r.range(0.7, 1.25);
        for k in 0..n {
            an += 0.42 * b.r.signed();
            q += dir(an, 0.0) * b.r.range(0.018, 0.040);
            q.y = 0.004 + 0.006 * b.r.f();
            let young = k as f32 / n as f32;
            line.push((q, 0.0022 * thick * (1.0 - 0.6 * young)));
            if n > 9 && b.r.chance(0.16) && runs.len() < 4 {
                runs.push((q, an + if b.r.chance(0.5) { 0.9 } else { -0.9 }, 7, 0.75));
            }
            if b.r.chance(0.12) {
                continue;
            }
            let e = dir(an + if k % 2 == 0 { 1.2 } else { -1.2 } + 0.5 * b.r.signed(), b.r.range(0.4, 1.9));
            // Large old leaves near the root, small ones at the growing end.
            let len = 0.056 * old * (1.15 - 0.70 * young) * b.r.range(0.60, 1.30);
            let foot = q + e * len * b.r.range(0.35, 1.0);
            b.tube(&[(q, 0.0009), (foot, 0.0007)], 3, STEM);
            let f = b.wob() * 0.45;
            let out = [16, 16, 28, 28, 29, 30][(b.r.f() * 5.99) as usize];
            let wid = [1.0, 1.12, 0.72, 0.80][[16, 28, 29, 30].iter().position(|o| *o == out).unwrap_or(0)] * b.r.range(0.9, 1.1);
            b.leaf(foot, e * Vec3::new(1.0, 0.0, 1.0) + dir(an, 0.0) * 0.5 + Vec3::Y * 0.12 * b.r.signed(), Vec3::Y + f, Lf { len, wid, rows: 3, droop: 0.20 + 0.25 * b.r.signed(), fold: 0.10 + 0.10 * b.r.signed(), out, organ: LEAF });
        }
        b.tube(&line, 4, TWIG);
    }
}
fn honeysuckle(b: &mut Bed, _: usize) {
    for k in 0..4 {
        let a = k as f32 * 1.7;
        let u = b.r.range(0.4, 1.6);
        let st = b.stalk(Vec3::ZERO, dir(a, u), 0.8, 0.0022, 0.5, TWIG);
        b.leafy(&st, 0.1, 9, 2, 0.3, 0.7, Lf { len: 0.055, wid: 0.52, rows: 2, ..L0 });
    }
}
fn nettle(b: &mut Bed, s: usize) {
    for k in 0..4 {
        let a = k as f32 * 2.4;
        let h = [0.85, 0.4][s] * b.r.range(0.7, 1.1);
        let st = b.stalk(dir(a, 0.0) * 0.05, dir(a, 5.0), h, 0.0028, 0.06, STEM);
        b.leafy(&st, 0.15, 9, 2, 0.15, 0.45, Lf { len: 0.082, wid: 0.52, rows: 3, droop: 0.4, out: 8, ..L0 });
    }
}
fn seed_stalk(b: &mut Bed, s: usize) {
    // Foxglove: a rosette, and last summer's dry spike.
    b.rosette(Vec3::ZERO, 8, [0.25, 0.9], Lf { len: 0.19, wid: 0.34, rows: 4, droop: 0.35, out: 9, ..L0 });
    if s == 0 {
        let st = b.stalk(Vec3::ZERO, Vec3::Y, 1.0, 0.0038, 0.1, DRY);
        for i in 0..26 {
            let t = 2.0 + 4.0 * i as f32 / 26.0;
            let j = (t as usize).min(5);
            let q = st[j].0.lerp(st[j + 1].0, t.fract());
            b.bead(q + dir(i as f32 * 0.7, 0.5) * 0.010, dir(i as f32 * 0.7, 0.9), 0.0048, 1.5, DRY);
        }
    }
}
fn wood_sage(b: &mut Bed, _: usize) {
    for k in 0..4 {
        let st = b.stalk(dir(k as f32 * 2.4, 0.0) * 0.02, dir(k as f32 * 2.4, 3.5), 0.34, 0.0017, 0.15, STEM);
        b.leafy(&st, 0.1, 6, 2, 0.35, 0.5, Lf { len: 0.042, wid: 0.58, rows: 2, out: 8, ..L0 });
        for i in 0..8 {
            b.bead(st[5].0.lerp(st[6].0, i as f32 / 8.0) + b.wob() * 0.004, Vec3::Y, 0.0022, 1.3, DRY);
        }
    }
}
fn umbel(b: &mut Bed, s: usize) {
    let h = [1.15, 0.65][s];
    let st = b.stalk(Vec3::ZERO, Vec3::Y, h, 0.0055, 0.10, if s == 0 { DRY } else { STEM });
    for k in 0..5 {
        let q = st[k].0;
        let e = dir(k as f32 * 2.4, 0.8);
        b.pinnate(q, e, 0.26 * (1.1 - 0.15 * k as f32), 4, 0.3, 0.35, 0.0, Lf { len: 0.075, wid: 0.5, rows: 2, out: 8, ..L0 }, STEM);
    }
    let c = st[6].0;
    for k in 0..15 {
        let e = dir(k as f32 * 2.4, 1.1 + 0.8 * b.r.f());
        let q = c + e * h * 0.085;
        b.tube(&[(c, 0.0010), (q, 0.0007)], 3, DRY);
        for j in 0..6 {
            b.bead(q + dir(j as f32, 0.4) * 0.009, Vec3::Y, 0.0024, 1.2, if s == 0 { DRY } else { BEAD });
        }
    }
}
fn agrimony(b: &mut Bed, _: usize) {
    for k in 0..4 {
        let st = b.stalk(dir(k as f32 * 2.4, 0.0) * 0.06, dir(k as f32 * 2.4, 6.0), 0.95, 0.0035, 0.08, STEM);
        b.leafy(&st, 0.1, 8, 4, 0.2, 0.55, Lf { len: 0.10, wid: 0.24, rows: 3, out: 8, ..L0 });
        for _ in 0..22 {
            let o = b.wob() * Vec3::new(0.05, 0.018, 0.05);
            b.tube(&[(st[6].0, 0.0007), (st[6].0 + Vec3::Y * 0.035 + o, 0.0006)], 3, DRY);
            b.bead(st[6].0 + Vec3::Y * 0.04 + o, Vec3::Y, 0.0045, 1.1, PETAL);
        }
    }
}
fn loosestrife(b: &mut Bed, _: usize) {
    for k in 0..4 {
        let st = b.stalk(dir(k as f32 * 2.4, 0.0) * 0.04, dir(k as f32 * 2.4, 6.0), 0.9, 0.0028, 0.08, STEM);
        b.leafy(&st, 0.05, 13, 2, 0.4, 0.4, Lf { len: 0.062, wid: 0.22, rows: 2, ..L0 });
        for i in 0..24 {
            b.bead(st[5].0.lerp(st[6].0, i as f32 / 24.0) + dir(i as f32 * 2.4, 0.0) * 0.006, dir(i as f32 * 2.4, 0.5), 0.0032, 1.4, if i > 17 { PETAL } else { DRY });
        }
    }
}
fn water_mint(b: &mut Bed, _: usize) {
    for k in 0..5 {
        let st = b.stalk(dir(k as f32 * 2.4, 0.0) * 0.03, dir(k as f32 * 2.4, 2.5), 0.30, 0.0018, 0.2, STEM);
        b.leafy(&st, 0.1, 6, 2, 0.35, 0.6, Lf { len: 0.034, wid: 0.62, rows: 2, out: 8, ..L0 });
        b.bead(st[6].0, Vec3::Y, 0.0085, 0.9, PETAL);
    }
}
fn rush(b: &mut Bed, _: usize) {
    for k in 0..42 {
        let a = k as f32 * 2.4;
        let u = b.r.range(2.0, 9.0);
        let l = 0.75 * b.r.range(0.5, 1.1);
        let st = b.stalk(dir(a, 0.0) * 0.05 * b.r.f(), dir(a, u), l, 0.0015, 0.12, if k % 7 == 0 { DRY } else { STEM });
        if k % 3 == 0 {
            b.bead(st[5].0, st[5].1, 0.0045, 1.4, DRY);
        }
    }
}
fn sedge(b: &mut Bed, s: usize) {
    b.tuft([46, 26][s], [0.85, 0.45][s], 0.010, 1.6, 0.75, LEAF);
    for k in 0..4 {
        let st = b.stalk(Vec3::ZERO, dir(k as f32 * 1.7, 2.4), [1.0, 0.5][s], 0.0018, 0.55, STEM);
        b.bead(st[6].0 - Vec3::Y * 0.03, st[6].1, 0.0036, 8.0, DRY);
    }
}
fn moor_grass(b: &mut Bed, _: usize) {
    b.tuft(80, 0.62, 0.0055, 0.9, 0.45, LEAF);
    b.tuft(26, 0.50, 0.0050, 1.6, 0.8, DRY);
    for k in 0..12 {
        let st = b.stalk(Vec3::ZERO, dir(k as f32 * 2.4, 3.5), 0.95, 0.0009, 0.2, DRY);
        b.bead(st[5].0, st[5].1, 0.0028, 14.0, DRY);
    }
}
fn hair_grass(b: &mut Bed, _: usize) {
    b.tuft(70, 0.17, 0.0016, 1.1, 0.5, LEAF);
    for k in 0..6 {
        let st = b.stalk(Vec3::ZERO, dir(k as f32 * 2.4, 3.0), 0.45, 0.0006, 0.2, DRY);
        for i in 0..14 {
            b.bead(st[5].0.lerp(st[6].0, i as f32 / 14.0) + b.wob() * 0.018, Vec3::Y, 0.0013, 1.7, DRY);
        }
    }
}
fn false_brome(b: &mut Bed, _: usize) {
    b.tuft(30, 0.42, 0.0095, 1.4, 0.85, LEAF);
    b.tuft(9, 0.38, 0.0085, 1.8, 1.0, DRY);
}
fn fescue(b: &mut Bed, _: usize) {
    b.tuft(75, 0.13, 0.0012, 1.3, 0.25, LEAF);
    b.tuft(35, 0.11, 0.0012, 1.7, 0.4, DRY);
}
fn cocksfoot(b: &mut Bed, _: usize) {
    b.tuft(34, 0.34, 0.0062, 1.3, 0.7, LEAF);
    b.tuft(12, 0.28, 0.0055, 1.8, 0.9, DRY);
    for k in 0..3 {
        let st = b.stalk(Vec3::ZERO, dir(k as f32 * 2.4, 4.0), 0.75, 0.0012, 0.12, DRY);
        for i in 0..4 {
            b.bead(st[6].0 - Vec3::Y * 0.018 * i as f32 + b.wob() * 0.008, Vec3::Y, 0.0075, 1.3, DRY);
        }
    }
}
fn wood_rush(b: &mut Bed, s: usize) {
    // From a few blades to an old, sprawling clump with a dead heart.
    let (n, h, up, bend) = [(9, 0.13, 1.2, 0.6), (18, 0.18, 1.0, 0.9), (30, 0.21, 0.7, 1.1), (22, 0.16, 0.45, 1.3)][s];
    b.tuft(n, h, 0.0065, up, bend, LEAF);
    if s > 1 {
        b.tuft(12, h * 0.7, 0.0045, 0.35, 1.4, DRY);
    }
}
fn arum(b: &mut Bed, _: usize) {
    // In October only the spike of berries is left.
    let st = b.stalk(Vec3::ZERO, Vec3::Y, 0.17, 0.0042, 0.08, STEM);
    for i in 0..34 {
        let q = st[4].0.lerp(st[6].0, i as f32 / 34.0);
        b.bead(q + dir(i as f32 * 2.4, 0.0) * 0.0085, dir(i as f32 * 2.4, 0.1), 0.0044, 1.1, BEAD);
    }
}
fn strawberry(b: &mut Bed, _: usize) {
    for k in 0..7 {
        let a = k as f32 * 2.4;
        let u = b.r.range(0.6, 1.8);
        let st = b.stalk(Vec3::ZERO, dir(a, u), 0.095, 0.0008, 0.3, STEM);
        b.fingers(st[6].0, dir(a, 0.25), 3, 2.3, Lf { len: 0.042, wid: 0.72, rows: 2, droop: 0.15, fold: 0.22, out: 8, organ: LEAF });
    }
}
fn long_leaf(b: &mut Bed, n: usize, stalk: f32, l: Lf) {
    for k in 0..n {
        let a = k as f32 * 2.4;
        let u = b.r.range(0.4, 1.6);
        let st = b.stalk(Vec3::ZERO, dir(a, u), stalk * b.r.range(0.6, 1.2), 0.0009, 0.35, STEM);
        b.leaf(st[6].0, dir(a, 0.1), Vec3::Y, Lf { len: l.len * b.r.range(0.7, 1.15), ..l });
    }
}
fn violet(b: &mut Bed, _: usize) {
    long_leaf(b, 8, 0.055, Lf { len: 0.030, wid: 0.95, rows: 2, out: 19, ..L0 });
}
fn sorrel(b: &mut Bed, _: usize) {
    for k in 0..9 {
        let a = k as f32 * 2.4;
        let q = dir(a, 0.0) * 0.035 * b.r.f();
        let st = b.stalk(q, dir(a, 2.5), 0.055 * b.r.range(0.6, 1.2), 0.0006, 0.2, STEM);
        b.fingers(st[6].0, dir(a, -0.15), 3, 4.2, Lf { len: 0.017, wid: 1.15, rows: 2, droop: 0.35, fold: 0.25, out: 18, organ: LEAF });
    }
}
fn clover(b: &mut Bed, _: usize) {
    for k in 0..12 {
        let a = k as f32 * 2.4;
        let q = dir(a, 0.0) * 0.06 * b.r.f();
        let st = b.stalk(q, dir(a, 2.0), 0.065 * b.r.range(0.5, 1.2), 0.0007, 0.2, STEM);
        b.fingers(st[6].0, dir(a, 0.1), 3, 4.2, Lf { len: 0.015, wid: 0.85, rows: 1, droop: 0.1, fold: 0.1, out: 9, organ: LEAF });
    }
    let st = b.stalk(Vec3::ZERO, Vec3::Y, 0.10, 0.0008, 0.2, STEM);
    for i in 0..24 {
        b.bead(st[6].0 + dir(i as f32 * 2.4, 1.0 - i as f32 * 0.07) * 0.007, dir(i as f32 * 2.4, 0.6), 0.0014, 2.6, PETAL);
    }
}
fn herb_robert(b: &mut Bed, _: usize) {
    for k in 0..6 {
        let a = k as f32 * 2.4;
        let u = b.r.range(0.5, 1.8);
        let st = b.stalk(Vec3::ZERO, dir(a, u), 0.14, 0.0011, 0.25, STEM);
        for z in 0..5 {
            b.leaf(st[6].0, dir(a + (z as f32 - 2.0) * 0.75, 0.1), Vec3::Y, Lf { len: 0.030, wid: 0.75, rows: 2, out: 23, ..L0 });
        }
    }
    let st = b.stalk(Vec3::ZERO, Vec3::Y, 0.19, 0.0009, 0.3, STEM);
    b.flower(st[6].0, Vec3::Y + st[6].1, 5, 0.0085, 0.62, 0.25, 0.12);
}
fn spurge(b: &mut Bed, _: usize) {
    for k in 0..5 {
        let a = k as f32 * 2.4;
        let st = b.stalk(dir(a, 0.0) * 0.02, dir(a, 3.0), 0.36, 0.0026, 0.2, STEM);
        b.leafy(&st, 0.35, 20, 1, 0.2, 0.8, Lf { len: 0.052, wid: 0.27, rows: 2, ..L0 });
    }
}
fn ground_ivy(b: &mut Bed, _: usize) {
    for k in 0..5 {
        let a = k as f32 * 1.3;
        let st = b.stalk(Vec3::Y * 0.006, dir(a, 0.1), 0.17, 0.0010, 0.0, STEM);
        b.leafy(&st, 0.1, 6, 2, 0.9, 0.6, Lf { len: 0.020, wid: 1.15, rows: 2, out: 24, ..L0 });
    }
}
fn primrose(b: &mut Bed, _: usize) {
    b.rosette(Vec3::ZERO, 9, [0.20, 1.1], Lf { len: 0.105, wid: 0.36, rows: 4, droop: 0.4, fold: 0.2, out: 8, organ: LEAF });
}
fn plantain(b: &mut Bed, s: usize) {
    let l = Lf { len: 0.075, wid: [0.62, 0.20][s], rows: 3, droop: 0.2, ..L0 };
    b.rosette(Vec3::ZERO, 8, [0.12, 0.8], Lf { len: l.len * [1.0, 1.8][s], ..l });
    for k in 0..3 {
        let st = b.stalk(Vec3::ZERO, dir(k as f32 * 2.4, 3.5), 0.16, 0.0010, 0.15, STEM);
        b.bead(st[6].0, st[6].1, 0.0030, [9.0, 3.5][s], DRY);
    }
}
fn dandelion(b: &mut Bed, s: usize) {
    b.rosette(Vec3::ZERO, 11, [0.10, 0.9], Lf { len: 0.13, wid: 0.27, rows: 4, droop: 0.25, out: 22, ..L0 });
    if s == 0 {
        let st = b.stalk(Vec3::ZERO, dir(1.0, 6.0), 0.11, 0.0015, 0.12, STEM);
        for k in 0..3 {
            b.flower(st[6].0 + Vec3::Y * 0.002 * k as f32, Vec3::Y, 15, 0.017 - 0.004 * k as f32, 0.26, 0.15 + 0.3 * k as f32, 0.0);
        }
    }
}
fn yarrow(b: &mut Bed, _: usize) {
    for k in 0..7 {
        let a = k as f32 * 2.4;
        let u = b.r.range(0.4, 1.4);
        b.leaf(Vec3::ZERO, dir(a, u), Vec3::Y, Lf { len: 0.12, wid: 0.20, rows: 4, droop: 0.3, out: 23, ..L0 });
    }
    let st = b.stalk(Vec3::ZERO, Vec3::Y, 0.36, 0.0017, 0.12, STEM);
    for k in 0..16 {
        let q = st[6].0 + dir(k as f32 * 2.4, 1.0) * 0.030 * (0.4 + 0.6 * b.r.f()) - Vec3::Y * 0.008;
        b.tube(&[(st[5].0, 0.0007), (q, 0.0005)], 3, STEM);
        b.flower(q, Vec3::Y, 5, 0.0036, 0.95, 0.1, 0.55);
    }
}
fn daisy(b: &mut Bed, _: usize) {
    b.rosette(Vec3::ZERO, 9, [0.08, 0.6], Lf { len: 0.032, wid: 0.42, rows: 2, ..L0 });
    let st = b.stalk(Vec3::ZERO, Vec3::Y, 0.075, 0.0008, 0.15, STEM);
    b.flower(st[6].0, st[6].1, 26, 0.0075, 0.22, 0.12, 0.62);
}
fn hawkbit(b: &mut Bed, _: usize) {
    b.rosette(Vec3::ZERO, 8, [0.06, 0.5], Lf { len: 0.075, wid: 0.18, rows: 3, out: 22, ..L0 });
    for k in 0..2 {
        let st = b.stalk(Vec3::ZERO, dir(k as f32 * 2.0, 3.5), 0.24, 0.0009, 0.15, STEM);
        for j in 0..2 {
            b.flower(st[6].0 + Vec3::Y * 0.002 * j as f32, st[6].1, 14, 0.0125 - 0.004 * j as f32, 0.28, 0.12 + 0.3 * j as f32, 0.0);
        }
    }
}
fn scabious(b: &mut Bed, _: usize) {
    b.rosette(Vec3::ZERO, 6, [0.15, 0.7], Lf { len: 0.12, wid: 0.24, rows: 3, ..L0 });
    for k in 0..3 {
        let st = b.stalk(Vec3::ZERO, dir(k as f32 * 2.4, 4.0), 0.48, 0.0013, 0.15, STEM);
        b.bead(st[6].0, st[6].1, 0.0095, 0.85, PETAL);
    }
}
fn knapweed(b: &mut Bed, s: usize) {
    for k in 0..4 {
        let st = b.stalk(Vec3::ZERO, dir(k as f32 * 2.4, 2.8), 0.42, 0.0016, 0.15, if s == 1 { DRY } else { STEM });
        b.leafy(&st, 0.1, 7, 1, 0.5, 0.4, Lf { len: 0.070, wid: 0.18, rows: 2, ..L0 });
        b.bead(st[6].0, st[6].1, 0.0075, 1.0, DRY);
        if s == 0 {
            b.flower(st[6].0 + st[6].1 * 0.006, st[6].1, 20, 0.014, 0.13, 0.9, 0.0);
        }
    }
}
fn wild_carrot(b: &mut Bed, _: usize) {
    for k in 0..5 {
        b.leaf(Vec3::ZERO, dir(k as f32 * 2.4, 0.9), Vec3::Y, Lf { len: 0.16, wid: 0.42, rows: 4, droop: 0.3, out: 23, ..L0 });
    }
    let st = b.stalk(Vec3::ZERO, Vec3::Y, 0.55, 0.0020, 0.12, DRY);
    // The head folds into a bird's nest once in seed.
    for k in 0..22 {
        let e = dir(k as f32 * 2.4, 1.0);
        let q = st[6].0 + e * 0.022;
        b.tube(&[(st[6].0, 0.0007), (q, 0.0006), (q + Vec3::Y * 0.018 - e * Vec3::new(1.0, 0.0, 1.0) * 0.011, 0.0008)], 3, DRY);
    }
}
fn colchicum(b: &mut Bed, s: usize) {
    for k in 0..[1, 3][s] {
        let q = dir(k as f32 * 2.4, 0.0) * 0.03 * k as f32;
        let st = b.stalk(q, dir(k as f32, 6.0), 0.062, 0.0019, 0.1, PETAL);
        b.flower(st[6].0, st[6].1, 6, 0.036, 0.30, [0.95, 1.35, 0.7][(k + s) % 3], 0.0);
        for j in 0..3 {
            let e = dir(j as f32 * 2.1, 4.0);
            b.tube(&[(st[6].0, 0.0006), (st[6].0 + e * 0.028, 0.0007)], 3, BEAD);
        }
    }
}
fn thyme(b: &mut Bed, _: usize) {
    for k in 0..20 {
        let a = k as f32 * 2.4;
        let u = b.r.range(0.1, 1.2);
        let st = b.stalk(dir(a, 0.0) * 0.05 * b.r.f(), dir(a, u), 0.08, 0.0007, 0.1, TWIG);
        b.leafy(&st, 0.1, 9, 2, 0.6, 0.8, Lf { len: 0.0065, wid: 0.45, rows: 1, ..L0 });
    }
}
fn stonecrop(b: &mut Bed, _: usize) {
    for k in 0..26 {
        let q = dir(k as f32 * 2.4, 0.0) * 0.05 * b.r.f().sqrt();
        for j in 0..9 {
            let t = j as f32 / 9.0;
            b.bead(q + Vec3::Y * 0.022 * t + dir(j as f32 * 2.4, 0.0) * 0.004, dir(j as f32 * 2.4, 0.6), 0.0016, 2.3, BEAD);
        }
    }
}
fn hellebore(b: &mut Bed, _: usize) {
    let st = b.stalk(Vec3::ZERO, Vec3::Y, 0.30, 0.0050, 0.15, STEM);
    for k in 0..11 {
        let a = k as f32 * 2.4;
        let q = st[2 + k % 5].0;
        let e = dir(a, 0.4);
        b.tube(&[(q, 0.0014), (q + e * 0.06, 0.0011)], 4, STEM);
        for j in 0..7 {
            b.leaf(q + e * 0.06, dir(a + (j as f32 - 3.0) * 0.42, -0.1), Vec3::Y, Lf { len: 0.095, wid: 0.13, rows: 3, droop: 0.45, out: 8, ..L0 });
        }
    }
}
fn eryngium(b: &mut Bed, _: usize) {
    for k in 0..6 {
        b.leaf(Vec3::ZERO, dir(k as f32 * 2.4, 0.7), Vec3::Y, Lf { len: 0.13, wid: 0.7, rows: 3, droop: 0.2, fold: 0.3, out: 26, organ: LEAF });
    }
    let st = b.stalk(Vec3::ZERO, Vec3::Y, 0.30, 0.0034, 0.08, DRY);
    for k in 0..13 {
        let a = k as f32 * 2.4;
        let q = st[3 + k % 4].0 + dir(a, 0.6) * 0.07;
        b.tube(&[(st[2 + k % 4].0, 0.0016), (q, 0.0011)], 4, DRY);
        b.bead(q, Vec3::Y, 0.0065, 1.2, DRY);
        for j in 0..6 {
            b.leaf(q, dir(j as f32 * 1.05, 0.25), Vec3::Y, Lf { len: 0.028, wid: 0.10, rows: 1, droop: 0.0, fold: 0.2, out: 4, organ: DRY });
        }
    }
}
fn carline(b: &mut Bed, _: usize) {
    b.rosette(Vec3::ZERO, 10, [0.05, 0.4], Lf { len: 0.085, wid: 0.32, rows: 3, out: 26, ..L0 });
    let st = b.stalk(Vec3::ZERO, Vec3::Y, 0.14, 0.0022, 0.1, DRY);
    b.flower(st[6].0, Vec3::Y, 24, 0.017, 0.12, 0.25, 0.55);
}
fn tormentil(b: &mut Bed, _: usize) {
    for k in 0..7 {
        let a = k as f32 * 2.4;
        let st = b.stalk(Vec3::ZERO, dir(a, 0.7), 0.13, 0.0008, 0.2, STEM);
        for j in 1..4 {
            b.fingers(st[j * 2].0, dir(a + j as f32, 0.4), 3, 2.4, Lf { len: 0.016, wid: 0.45, rows: 1, out: 8, ..L0 });
        }
        if k % 3 == 0 {
            b.flower(st[6].0, Vec3::Y, 4, 0.0048, 0.95, 0.1, 0.25);
        }
    }
}
fn goldenrod(b: &mut Bed, _: usize) {
    for k in 0..2 {
        let st = b.stalk(dir(k as f32 * 3.0, 0.0) * 0.03, Vec3::Y, 0.55, 0.0020, 0.12, STEM);
        b.leafy(&st, 0.05, 11, 1, 0.5, 0.4, Lf { len: 0.075, wid: 0.26, rows: 2, ..L0 });
        for i in 0..18 {
            let q = st[4].0.lerp(st[6].0, i as f32 / 18.0) + dir(i as f32 * 2.4, 0.4) * 0.014;
            b.flower(q, dir(i as f32 * 2.4, 0.8), 6, 0.0045, 0.35, 0.4, 0.4);
        }
    }
}
fn ling_moss_cushion(b: &mut Bed, n: usize, r: f32, h: f32, leaf: f32, up: f32) {
    // Shoots standing on a dome; each is a little star-shaped column.
    // Several low humps grown into each other, with a frayed rim.
    let humps: Vec<(Vec3, f32, f32)> = (0..5)
        .map(|k| {
            let a = k as f32 * 2.4 + b.r.f();
            (dir(a, 0.0) * r * [0.0, 0.55, 0.65, 0.75, 0.85][k], r * b.r.range(0.45, 0.80), h * b.r.range(0.45, 0.85))
        })
        .collect();
    let top = |c: Vec3| {
        humps.iter().map(|(o, r, h)| h * (1.0 - (c - *o).length_squared() / (r * r)).max(0.0).sqrt()).fold(0.0, f32::max)
    };
    // Drawn at random: turned by the golden angle they line up in a lattice.
    let n = n * 5;
    for _ in 0..n {
        let q = b.r.f().sqrt() * 1.5;
        let c = dir(b.r.f() * TAU, 0.0) * r * q;
        let leaf = leaf * b.r.range(0.55, 1.25);
        let y = top(c);
        if y <= 0.0 && b.r.f() > 0.25 {
            continue;
        }
        let d = (Vec3::Y * up + c / r + b.wob() * 0.45).normalize();
        let a0 = b.r.f() * TAU;
        for j in 0..4 {
            let t = j as f32 / 4.0;
            let e = d.cross(dir(a0 + j as f32 * 2.4, 0.3)).normalize_or(Vec3::X);
            b.leaf(c + Vec3::Y * y + d * leaf * 1.6 * t, e * (1.0 - 0.5 * t) + d * (0.5 + t), d, Lf { len: leaf, wid: 0.26, rows: 1, droop: 0.2, fold: 0.3, out: 4, organ: MOSS });
        }
    }
    for (o, r, h) in humps {
        let dome: Vec<(f32, f32)> = (0..=5).map(|k| k as f32 / 5.0 * PI * 0.5).map(|a| (r * cos(a).max(0.01), h * sin(a) - 0.004)).collect();
        b.lathe(o, Vec3::Y, &dome, 14, MOSS, (3.0, 0.20), 0.0);
    }
}
fn haircap(b: &mut Bed, _: usize) {
    ling_moss_cushion(b, 90, 0.065, 0.030, 0.0072, 1.8);
}
fn white_moss(b: &mut Bed, _: usize) {
    ling_moss_cushion(b, 110, 0.055, 0.042, 0.0055, 0.9);
}
fn fork_moss(b: &mut Bed, _: usize) {
    ling_moss_cushion(b, 90, 0.050, 0.020, 0.0068, 1.2);
}
fn bog_moss(b: &mut Bed, _: usize) {
    ling_moss_cushion(b, 90, 0.090, 0.045, 0.0070, 1.0);
}
fn feather_moss(b: &mut Bed, _: usize) {
    for k in 0..26 {
        let a = k as f32 * 2.4;
        let q = dir(a, 0.0) * 0.07 * b.r.f().sqrt() + Vec3::Y * 0.006 * b.r.f();
        let e = dir(b.r.f() * TAU, 0.22);
        b.pinnate(q, e, 0.055, 9, 0.1, 0.25, 1.0, Lf { len: 0.015, wid: 0.16, rows: 1, droop: 0.1, fold: 0.1, out: 23, organ: MOSS }, MOSS);
    }
}
fn cup_lichen(b: &mut Bed, _: usize) {
    for k in 0..16 {
        let q = dir(k as f32 * 2.4, 0.0) * 0.035 * b.r.f().sqrt();
        let h = b.r.range(0.008, 0.022);
        b.lathe(q, Vec3::Y, &[(0.0011, 0.0), (0.0011, h * 0.6), (0.0034, h), (0.0024, h * 0.86), (0.0004, h * 0.72)], 8, CRUST, (3.0, 0.08), 0.0);
    }
}
fn reindeer_lichen(b: &mut Bed, _: usize) {
    for k in 0..34 {
        let a = k as f32 * 2.4;
        let mut tips = vec![(dir(a, 0.0) * 0.04 * b.r.f().sqrt(), dir(a, 2.0), 0.020f32)];
        for _ in 0..3 {
            let mut next = vec![];
            for (p, d, l) in tips {
                let e = p + d * l;
                b.tube(&[(p, 0.0009), (e, 0.0007)], 3, CRUST);
                for _ in 0..2 {
                    let w = b.wob();
                    next.push((e, (d + w * 0.8).normalize(), l * 0.62));
                }
            }
            tips = next;
        }
    }
}
fn cep(b: &mut Bed, s: usize) {
    let (c, h, f) = [(0.062, 0.085, 0.019), (0.028, 0.045, 0.020)][s];
    let l = b.wob() * 0.12;
    b.mushroom(Vec3::ZERO, l, c, h, f, 0, 0.0, false, 0.03);
}
fn bay_bolete(b: &mut Bed, _: usize) {
    for k in 0..2 {
        let l = b.wob() * 0.2;
        b.mushroom(dir(k as f32 * 3.0, 0.0) * 0.06 * k as f32, l, 0.036, 0.06, 0.0085, 1, 0.0, false, 0.03);
    }
}
fn chanterelle(b: &mut Bed, _: usize) {
    for k in 0..6 {
        let l = b.wob() * 0.25;
        let s = b.r.range(0.45, 1.1);
        b.mushroom(dir(k as f32 * 2.4, 0.0) * 0.045 * k as f32 * 0.6, l, 0.028 * s, 0.040 * s, 0.0055 * s, 3, 0.0, false, 0.14);
    }
}
fn horn_of_plenty(b: &mut Bed, _: usize) {
    for k in 0..9 {
        let l = b.wob() * 0.3;
        let s = b.r.range(0.6, 1.1);
        b.mushroom(dir(k as f32 * 2.4, 0.0) * 0.018 * k as f32 * 0.7, l, 0.024 * s, 0.058 * s, 0.0055 * s, 3, 0.0, false, 0.18);
    }
}
fn fly_agaric(b: &mut Bed, s: usize) {
    let l = b.wob() * 0.1;
    if s == 0 {
        b.mushroom(Vec3::ZERO, l, 0.062, 0.125, 0.0085, 2, 1.0, true, 0.02);
    } else {
        b.mushroom(Vec3::ZERO, l, 0.030, 0.050, 0.0095, 1, 1.0, false, 0.01);
    }
}
fn blusher(b: &mut Bed, _: usize) {
    let l = b.wob() * 0.1;
    b.mushroom(Vec3::ZERO, l, 0.045, 0.085, 0.008, 1, 1.0, true, 0.02);
}
fn parasol(b: &mut Bed, s: usize) {
    let l = b.wob() * 0.08;
    if s == 0 {
        b.mushroom(Vec3::ZERO, l, 0.105, 0.24, 0.0075, 2, 2.0, true, 0.02);
    } else {
        b.mushroom(Vec3::ZERO, l, 0.026, 0.17, 0.0070, 4, 2.0, false, 0.01);
    }
}
fn russula(b: &mut Bed, _: usize) {
    let l = b.wob() * 0.12;
    b.mushroom(Vec3::ZERO, l, 0.040, 0.048, 0.0085, 2, 0.0, false, 0.04);
}
fn troop(b: &mut Bed, n: usize, cap: f32, tall: f32, spread: f32, shape: u32, skin: f32) {
    for k in 0..n {
        let a = k as f32 * 2.4;
        let q = dir(a, 0.0) * spread * ((k as f32 + 0.3) / n as f32).sqrt();
        let s = b.r.range(0.55, 1.1);
        let l = dir(a, 0.0) * 0.35 * (k as f32 / n as f32) + b.wob() * 0.12;
        b.mushroom(q, l, cap * s, tall * s, cap * 0.13, shape, skin, false, 0.04);
    }
}
fn honey_fungus(b: &mut Bed, _: usize) {
    troop(b, 16, 0.030, 0.085, 0.045, 1, 2.0);
}
fn sulphur_tuft(b: &mut Bed, _: usize) {
    troop(b, 20, 0.018, 0.060, 0.032, 1, 0.0);
}
fn deceiver(b: &mut Bed, _: usize) {
    troop(b, 5, 0.017, 0.055, 0.09, 2, 0.0);
}
fn milkcap(b: &mut Bed, _: usize) {
    troop(b, 3, 0.034, 0.042, 0.12, 3, 3.0);
}
fn mycena(b: &mut Bed, _: usize) {
    troop(b, 9, 0.0075, 0.050, 0.07, 4, 0.0);
}
fn puffball(b: &mut Bed, _: usize) {
    for k in 0..4 {
        let q = dir(k as f32 * 2.4, 0.0) * 0.035 * k as f32 * 0.7;
        let s = b.r.range(0.7, 1.1);
        b.lathe(q, Vec3::Y, &[(0.009 * s, -0.004), (0.011 * s, 0.012 * s), (0.019 * s, 0.026 * s), (0.020 * s, 0.038 * s), (0.013 * s, 0.049 * s), (0.001, 0.053 * s)], 14, CAP, (3.0, 0.03), 1.0);
    }
}
fn coral_fungus(b: &mut Bed, _: usize) {
    let mut tips = vec![(Vec3::ZERO, Vec3::Y, 0.018f32, 0.0075f32)];
    for _ in 0..5 {
        let mut next = vec![];
        for (p, d, l, r) in tips {
            let e = p + d * l;
            b.tube(&[(p, r), (e, r * 0.72)], 5, CAP);
            for _ in 0..2 {
                let w = b.wob();
                next.push((e, (d + w * 0.55 + Vec3::Y * 0.25).normalize(), l * 0.86, r * 0.66));
            }
        }
        tips = next;
    }
}
fn ink_cap(b: &mut Bed, _: usize) {
    for k in 0..4 {
        let l = b.wob() * 0.1;
        let s = b.r.range(0.6, 1.1);
        b.mushroom(dir(k as f32 * 2.4, 0.0) * 0.04 * k as f32, l, 0.021 * s, 0.070 * s, 0.0065 * s, 4, 2.0, false, 0.02);
    }
}
fn field_mushroom(b: &mut Bed, _: usize) {
    troop(b, 3, 0.034, 0.040, 0.16, 1, 0.0);
}
fn wood_blewit(b: &mut Bed, _: usize) {
    troop(b, 3, 0.044, 0.050, 0.17, 2, 0.0);
}
fn shelf_on_twig(b: &mut Bed, _: usize) {
    // A dead branch end with turkey tails.
    let d = dir(b.r.f() * TAU, 0.02);
    b.tube(&[(-d * 0.22 + Vec3::Y * 0.012, 0.017), (Vec3::Y * 0.018, 0.020), (d * 0.22 + Vec3::Y * 0.012, 0.015)], 9, TWIG);
    let s = side_of(d);
    // Small brackets in crowded tiers on one flank, half sunk in the wood, a few strays elsewhere.
    for k in 0..19 {
        let e = s * if k % 6 == 5 { -1.0 } else { 1.0 };
        let c = d * (0.05 * b.r.signed() + if k % 2 == 0 { 0.08 } else { -0.09 }) + Vec3::Y * b.r.range(0.006, 0.030) + e * 0.014;
        let r = 0.007 + 0.015 * b.r.f() * b.r.f() + 0.003;
        b.lathe(c + e * r * 0.25, Vec3::Y + e * b.r.range(0.2, 0.7) + d * 0.4 * b.r.signed(), &[(0.002, -0.002), (r, 0.0), (r * 0.5, 0.0022), (0.001, 0.003)], 14, CAP, (5.0, 0.07), 3.0);
    }
}
fn bur(b: &mut Bed, s: usize) {
    // Closed, or split in valves showing the nuts.
    let r = 0.024;
    let open = s == 1;
    let c = Vec3::Y * r * 0.85;
    let n = 520;
    for k in 0..n {
        let y = 1.0 - 2.0 * (k as f32 + 0.5) / n as f32;
        let q = (1.0 - y * y).max(0.0).sqrt();
        let e = Vec3::new(cos(k as f32 * 2.4) * q, y, sin(k as f32 * 2.4) * q);
        if open && e.y > 0.35 {
            continue;
        }
        let w = b.wob() * 0.4;
        let len = b.r.range(0.008, 0.017);
        b.leaf(c + e * r * 0.95, e + w * 1.6, w + Vec3::X, Lf { len, wid: 0.060, rows: 1, droop: 0.0, fold: 0.5, out: 4, organ: SPINE });
    }
    let hull: Vec<(f32, f32)> =
        (0..=8).map(|k| PI * k as f32 / 8.0 * if open { 0.64 } else { 1.0 }).map(|a| (r * sin(a).max(0.02), -r * cos(a))).collect();
    b.lathe(c, Vec3::Y, &hull, 14, SPINE, (2.0, 0.04), 1.0);
    if open {
        for k in 0..3 {
            b.bead(c + dir(k as f32 * 2.1, 0.0) * 0.0095 + Vec3::Y * 0.004, dir(k as f32 * 2.1, 1.6), 0.0105, 1.15, NUT);
        }
    }
}
fn chestnuts(b: &mut Bed, _: usize) {
    for k in 0..2 {
        let q = dir(k as f32 * 2.4, 0.0) * 0.03 * k as f32 + Vec3::Y * 0.008;
        let e = b.wob() + Vec3::Y * 0.3;
        b.lathe(q, e, &[(0.001, -0.009), (0.009, -0.008), (0.0128, 0.0), (0.010, 0.008), (0.004, 0.014), (0.0006, 0.018)], 14, NUT, (2.0, 0.09), 0.0);
    }
}
fn acorns(b: &mut Bed, _: usize) {
    for k in 0..3 {
        let q = dir(k as f32 * 2.4, 0.0) * 0.035 * k as f32 + Vec3::Y * 0.0065;
        let e = dir(b.r.f() * TAU, 0.15);
        if k < 2 {
            b.lathe(q, e, &[(0.006, -0.010), (0.0072, -0.004), (0.0070, 0.006), (0.004, 0.012), (0.0004, 0.0155)], 12, NUT, (2.0, 0.01), 1.0);
        }
        if k != 1 {
            b.lathe(q - e * 0.010, e, &[(0.001, -0.005), (0.0062, -0.003), (0.0086, 0.003), (0.0080, 0.005), (0.005, 0.0)], 12, TWIG, (6.0, 0.03), 0.0);
        }
    }
}
fn beech_mast(b: &mut Bed, _: usize) {
    for k in 0..2 {
        let q = dir(k as f32 * 2.4, 0.0) * 0.03 * k as f32 + Vec3::Y * 0.004;
        for j in 0..4 {
            b.leaf(q, dir(j as f32 * PI * 0.5 + k as f32, 0.7), Vec3::Y, Lf { len: 0.020, wid: 0.62, rows: 3, droop: -0.35, fold: 0.35, out: 9, organ: TWIG });
        }
    }
}
fn hazel_nut(b: &mut Bed, _: usize) {
    b.lathe(Vec3::Y * 0.007, dir(b.r.f() * TAU, 0.5), &[(0.004, -0.008), (0.0078, -0.004), (0.0085, 0.002), (0.005, 0.008), (0.0005, 0.010)], 12, NUT, (2.0, 0.04), 2.0);
}
fn cone(b: &mut Bed, s: usize) {
    let (l, r) = [(0.048, 0.013), (0.075, 0.014)][s];
    let d = dir(b.r.f() * TAU, 0.06);
    let sd = side_of(d);
    let t = d.cross(sd);
    let c = Vec3::Y * r * 1.1 - d * l * 0.5;
    for k in 0..46 {
        let q = k as f32 / 46.0;
        let e = sd * cos(k as f32 * 2.4) + t * sin(k as f32 * 2.4);
        let rr = r * pow(sin(PI * (0.12 + 0.82 * q)), 0.7);
        b.leaf(c + d * l * q + e * rr * 0.35, e * 0.8 + d * 0.75, d, Lf { len: rr * 1.15, wid: 0.95, rows: 1, droop: -0.2, fold: 0.1, out: 9, organ: TWIG });
    }
}
fn twig(b: &mut Bed, s: usize) {
    let l = [0.26, 0.42, 0.15][s];
    let d = dir(b.r.f() * TAU, 0.03);
    let r = [0.0028, 0.0046, 0.0018][s];
    let st = b.stalk(-d * l * 0.5 + Vec3::Y * (r + 0.004), d, l, r, 0.0, TWIG);
    for k in 0..[4, 5, 2][s] {
        let q = st[1 + k % 5];
        let e = (q.1 + side_of(q.1) * if k % 2 == 0 { 0.8 } else { -0.8 } + Vec3::Y * 0.12 * b.r.f()).normalize();
        let ll = l * b.r.range(0.15, 0.4);
        b.tube(&[(q.0, r * 0.6), (q.0 + e * ll * 0.5, r * 0.45), (q.0 + e * ll + b.wob() * 0.01, r * 0.25)], 4, TWIG);
    }
}
fn bark_flake(b: &mut Bed, s: usize) {
    let a = b.r.f() * TAU;
    if s == 1 {
        // Birch bark curls into a quill.
        b.lathe(Vec3::Y * 0.012, dir(a, 0.02), &[(0.011, -0.05), (0.012, 0.0), (0.010, 0.05)], 12, CRUST, (3.0, 0.15), 1.0);
    } else {
        b.leaf(Vec3::Y * 0.006, dir(a, 0.05), Vec3::Y, Lf { len: 0.10, wid: 0.42, rows: 3, droop: 0.15, fold: 0.2, out: 5, organ: TWIG });
    }
}
fn feather(b: &mut Bed, _: usize) {
    b.leaf(Vec3::Y * 0.004, dir(b.r.f() * TAU, 0.06), Vec3::Y, Lf { len: 0.095, wid: 0.22, rows: 5, droop: 0.12, fold: 0.12, out: 4, organ: FEATHER });
}
fn pellets(b: &mut Bed, s: usize) {
    for k in 0..[24, 4][s] {
        let q = dir(k as f32 * 2.4, 0.0) * [0.05, 0.035][s] * b.r.f().sqrt();
        let e = dir(b.r.f() * TAU, 0.2);
        let r = [0.0042, 0.011][s];
        b.bead(q + Vec3::Y * r, e, r, [1.4, 2.2][s], DUNG);
    }
}
fn snail(b: &mut Bed, _: usize) {
    let mut a = 0.0f32;
    let mut pts = vec![];
    for k in 0..26 {
        let t = 1.0 - k as f32 / 26.0;
        let r = 0.012 * t * t;
        pts.push((Vec3::new(cos(a) * r, 0.007 + 0.009 * (1.0 - t), sin(a) * r), 0.0062 * t + 0.0004));
        a += 0.55;
    }
    b.tube(&pts, 9, NUT);
}
fn slug(b: &mut Bed, _: usize) {
    let d = dir(b.r.f() * TAU, 0.0);
    let s = side_of(d);
    let p: Vec<_> = (0..=9)
        .map(|k| k as f32 / 9.0)
        .map(|t| (d * 0.085 * (t - 0.5) + s * 0.006 * sin(t * 4.0) + Vec3::Y * 0.006, 0.0085 * pow(sin(PI * (0.06 + 0.9 * t)), 0.6)))
        .collect();
    b.tube(&p, 10, CAP);
    for z in [-1.0f32, 1.0] {
        let h = p[9].0;
        b.tube(&[(h, 0.0012), (h + d * 0.008 + s * z * 0.004 + Vec3::Y * 0.009, 0.0007)], 4, STEM);
    }
}
fn salamander(b: &mut Bed, _: usize) {
    let d = dir(b.r.f() * TAU, 0.0);
    let s = side_of(d);
    let p: Vec<_> = (0..=14)
        .map(|k| k as f32 / 14.0)
        .map(|t| {
            let r = if t < 0.45 { 0.0018 + 0.012 * t / 0.45 * 0.6 } else { 0.0105 * (1.0 - 0.35 * smooth(0.75, 0.86, t) + 0.25 * smooth(0.86, 0.94, t)) * (1.0 - 0.8 * smooth(0.95, 1.0, t)) };
            (d * 0.19 * (t - 0.5) + s * 0.018 * sin(t * 7.0) + Vec3::Y * (r + 0.004), r)
        })
        .collect();
    b.tube(&p, 12, CAP);
    for (k, z) in [(7usize, -1.0f32), (7, 1.0), (11, -1.0), (11, 1.0)] {
        let q = p[k].0;
        let e = s * z + d * if k > 9 { 0.5 } else { -0.4 };
        b.tube(&[(q, 0.0042), (q + e * 0.018, 0.0032), (q + e * 0.028 - Vec3::Y * 0.010, 0.0024)], 6, CAP);
    }
}
fn seedling(b: &mut Bed, leaf: Lf, h: f32, n: usize) {
    let st = b.stalk(Vec3::ZERO, Vec3::Y, h, 0.0016, 0.12, TWIG);
    b.leafy(&st, 0.35, n, 1, 0.35, 0.9, leaf);
}
fn oak_seedling(b: &mut Bed, _: usize) {
    seedling(b, Lf { len: 0.085, wid: 0.62, out: 1, rows: 3, ..L0 }, 0.17, 6);
}
fn chestnut_seedling(b: &mut Bed, _: usize) {
    seedling(b, Lf { len: 0.15, wid: 0.36, out: 10, rows: 4, droop: 0.4, ..L0 }, 0.26, 7);
}
fn beech_seedling(b: &mut Bed, _: usize) {
    seedling(b, Lf { len: 0.065, wid: 0.62, out: 27, rows: 3, ..L0 }, 0.20, 7);
}
fn holly_seedling(b: &mut Bed, _: usize) {
    seedling(b, Lf { len: 0.048, wid: 0.58, out: 11, rows: 3, fold: 0.3, ..L0 }, 0.20, 10);
}
fn cabbage(b: &mut Bed, _: usize) {
    b.rosette(Vec3::Y * 0.03, 15, [0.35, 3.0], Lf { len: 0.20, wid: 0.95, rows: 5, droop: -0.35, fold: 0.15, out: 24, organ: LEAF });
}
fn leek(b: &mut Bed, _: usize) {
    b.tube(&[(Vec3::ZERO, 0.014), (Vec3::Y * 0.13, 0.013)], 8, STEM);
    for k in 0..8 {
        let a = if k % 2 == 0 { 0.0 } else { PI } + 0.2 * b.r.signed();
        b.leaf(Vec3::Y * (0.10 + 0.012 * k as f32), dir(a, 1.6), Vec3::Y, Lf { len: 0.34, wid: 0.12, rows: 5, droop: 0.55, fold: 0.5, out: 20, organ: LEAF });
    }
}

const NOTHING: Herb = Herb {
    name: "",
    class: Class::Herb,
    layer: SMALL,
    stages: 1,
    size: [0.75, 1.25],
    light: [0.0, 1.0],
    moist: [0.0, 1.0],
    lime: 0.0,
    patch: 3.0,
    fill: 0.35,
    rate: 0.10,
    host: 0,
    ground: 1,
    edge: 0.0,
    rock: 0.0,
    water: 0.0,
    cols: [[0.055, 0.095, 0.022], [0.30, 0.22, 0.05], [0.7, 0.7, 0.65], [0.25, 0.19, 0.11]],
    turned: 0.15,
    build: violet,
};

const fn h(name: &'static str, class: Class, build: fn(&mut Bed, usize)) -> Herb {
    Herb { name, class, build, ..NOTHING }
}
const fn on(a: &[usize]) -> u32 {
    let (mut k, mut m) = (0, 0u32);
    while k < a.len() {
        m |= 1 << a[k];
        k += 1;
    }
    m
}
const OAKS: u32 = on(&[OAK, DOWNY_OAK]);
const NOBLE: u32 = on(&[CHESTNUT, OAK, BEECH]);

use Class::*;
#[rustfmt::skip]
pub const HERBS: &[Herb] = &[
    // Ferns.
    Herb { layer: TALL, stages: 6, light: [0.12, 1.0], moist: [0.15, 0.80], lime: -0.9, patch: 16.0, fill: 0.42, rate: 0.42, cols: [[0.070, 0.100, 0.024], [0.235, 0.128, 0.055], [0.3, 0.2, 0.05], [0.28, 0.17, 0.06]], turned: 0.55, ..h("Bracken", Fern, bracken) },
    Herb { layer: TALL, stages: 2, light: [0.0, 0.55], moist: [0.42, 1.0], patch: 5.0, fill: 0.30, rate: 0.09, cols: [[0.040, 0.082, 0.018], [0.22, 0.16, 0.04], [0.3, 0.2, 0.05], [0.19, 0.13, 0.05]], turned: 0.12, ..h("Male fern", Fern, male_fern) },
    Herb { layer: TALL, stages: 2, light: [0.0, 0.5], moist: [0.45, 1.0], lime: 0.2, patch: 6.0, fill: 0.20, rate: 0.07, cols: [[0.034, 0.075, 0.020], [0.18, 0.14, 0.04], [0.3, 0.2, 0.05], [0.17, 0.11, 0.05]], turned: 0.05, rock: 0.3, ..h("Soft shield fern", Fern, shield_fern) },
    Herb { stages: 2, light: [0.0, 0.5], moist: [0.55, 1.0], patch: 2.5, fill: 0.25, rate: 0.14, rock: 0.7, water: 9.0, cols: [[0.036, 0.070, 0.022], [0.16, 0.13, 0.04], [0.3, 0.2, 0.05], [0.12, 0.09, 0.04]], turned: 0.03, ..h("Hart's-tongue", Fern, hart_tongue) },
    Herb { light: [0.0, 0.7], moist: [0.3, 1.0], patch: 2.0, fill: 0.22, rate: 0.16, rock: 0.9, cols: [[0.050, 0.092, 0.022], [0.20, 0.16, 0.04], [0.3, 0.2, 0.05], [0.14, 0.10, 0.04]], turned: 0.06, ..h("Polypody", Fern, polypody) },
    Herb { light: [0.0, 0.6], moist: [0.45, 1.0], lime: -0.9, patch: 4.0, fill: 0.16, rate: 0.09, cols: [[0.032, 0.062, 0.018], [0.18, 0.12, 0.04], [0.3, 0.2, 0.05], [0.10, 0.06, 0.04]], turned: 0.04, ..h("Hard fern", Fern, hard_fern) },
    Herb { light: [0.3, 1.0], moist: [0.0, 0.5], lime: 0.8, patch: 1.2, fill: 0.22, rate: 0.14, rock: 1.0, cols: [[0.046, 0.074, 0.026], [0.20, 0.13, 0.06], [0.3, 0.2, 0.05], [0.16, 0.10, 0.06]], turned: 0.10, ..h("Rustyback", Fern, rustyback) },
    Herb { light: [0.0, 0.8], moist: [0.2, 0.9], lime: 0.2, patch: 1.2, fill: 0.20, rate: 0.13, rock: 1.0, cols: [[0.040, 0.078, 0.022], [0.16, 0.12, 0.04], [0.3, 0.2, 0.05], [0.055, 0.03, 0.022]], turned: 0.05, ..h("Maidenhair spleenwort", Fern, spleenwort) },
    // Dwarf shrubs and climbers.
    Herb { layer: TALL, stages: 3, light: [0.22, 1.0], moist: [0.2, 0.85], patch: 9.0, fill: 0.34, rate: 0.30, edge: 0.5, cols: [[0.044, 0.080, 0.022], [0.165, 0.060, 0.032], [0.03, 0.012, 0.03], [0.17, 0.09, 0.06]], turned: 0.22, ..h("Bramble", Shrub, bramble) },
    Herb { layer: TALL, stages: 2, light: [0.60, 1.0], moist: [0.0, 0.5], lime: -1.0, patch: 11.0, fill: 0.26, rate: 0.45, cols: [[0.052, 0.066, 0.034], [0.15, 0.10, 0.05], [0.4, 0.2, 0.4], [0.33, 0.17, 0.24]], turned: 0.12, ..h("Heather", Shrub, heather) },
    Herb { layer: TALL, stages: 2, light: [0.55, 1.0], moist: [0.1, 0.6], lime: -1.0, patch: 14.0, fill: 0.24, rate: 0.15, cols: [[0.052, 0.088, 0.026], [0.12, 0.10, 0.04], [0.1, 0.08, 0.05], [0.06, 0.05, 0.04]], turned: 0.05, ..h("Broom", Shrub, broom) },
    Herb { layer: TALL, light: [0.10, 0.75], moist: [0.3, 0.8], lime: -1.0, patch: 10.0, fill: 0.16, rate: 0.40, cols: [[0.060, 0.090, 0.020], [0.20, 0.075, 0.034], [0.1, 0.1, 0.2], [0.05, 0.06, 0.12]], turned: 0.45, ..h("Bilberry", Shrub, bilberry) },
    Herb { layer: TALL, light: [0.0, 0.65], moist: [0.1, 0.6], lime: 0.1, patch: 7.0, fill: 0.14, rate: 0.08, cols: [[0.026, 0.055, 0.016], [0.10, 0.09, 0.03], [0.5, 0.03, 0.02], [0.50, 0.030, 0.018]], turned: 0.02, ..h("Butcher's broom", Shrub, butcher) },
    Herb { layer: TALL, light: [0.5, 1.0], moist: [0.1, 0.6], lime: 0.2, patch: 18.0, fill: 0.20, rate: 0.035, edge: 0.4, cols: [[0.055, 0.085, 0.026], [0.32, 0.22, 0.05], [0.5, 0.1, 0.02], [0.52, 0.065, 0.020]], turned: 0.35, ..h("Dog rose", Shrub, wild_rose) },
    Herb { light: [0.0, 0.6], moist: [0.25, 0.9], patch: 6.0, fill: 0.28, rate: 0.30, rock: 0.3, cols: [[0.024, 0.052, 0.016], [0.10, 0.06, 0.03], [0.1, 0.1, 0.1], [0.12, 0.09, 0.06]], turned: 0.03, ..h("Ivy", Shrub, ivy_mat) },
    Herb { layer: TALL, light: [0.1, 0.8], moist: [0.3, 0.8], lime: -0.2, patch: 7.0, fill: 0.14, rate: 0.09, cols: [[0.055, 0.088, 0.034], [0.26, 0.20, 0.05], [0.5, 0.1, 0.05], [0.17, 0.105, 0.06]], turned: 0.18, ..h("Honeysuckle", Shrub, honeysuckle) },
    // Tall herbs.
    Herb { layer: TALL, stages: 2, light: [0.3, 1.0], moist: [0.45, 1.0], patch: 6.0, fill: 0.12, rate: 0.35, edge: 0.6, cols: [[0.034, 0.072, 0.020], [0.20, 0.17, 0.04], [0.2, 0.2, 0.1], [0.2, 0.17, 0.1]], turned: 0.12, ..h("Nettle", Herb, nettle) },
    Herb { layer: TALL, stages: 2, light: [0.35, 1.0], moist: [0.2, 0.7], lime: -1.0, patch: 6.0, fill: 0.18, rate: 0.05, edge: 0.4, cols: [[0.070, 0.100, 0.040], [0.20, 0.16, 0.06], [0.5, 0.2, 0.4], [0.20, 0.13, 0.07]], turned: 0.10, ..h("Foxglove", Herb, seed_stalk) },
    Herb { light: [0.15, 0.85], moist: [0.1, 0.6], lime: -0.6, patch: 4.0, fill: 0.24, rate: 0.10, edge: 0.3, cols: [[0.062, 0.090, 0.036], [0.24, 0.17, 0.06], [0.6, 0.6, 0.4], [0.26, 0.20, 0.10]], turned: 0.20, ..h("Wood sage", Herb, wood_sage) },
    Herb { layer: TALL, stages: 2, light: [0.3, 1.0], moist: [0.6, 1.0], patch: 6.0, fill: 0.30, rate: 0.06, water: 9.0, ground: 3, cols: [[0.050, 0.086, 0.024], [0.26, 0.20, 0.06], [0.6, 0.6, 0.5], [0.45, 0.42, 0.30]], turned: 0.35, ..h("Angelica", Herb, umbel) },
    Herb { layer: TALL, light: [0.3, 1.0], moist: [0.6, 1.0], patch: 5.0, fill: 0.30, rate: 0.09, water: 8.0, cols: [[0.050, 0.080, 0.026], [0.24, 0.17, 0.05], [0.42, 0.24, 0.24], [0.3, 0.2, 0.15]], turned: 0.35, ..h("Hemp agrimony", Herb, agrimony) },
    Herb { layer: TALL, light: [0.5, 1.0], moist: [0.65, 1.0], patch: 4.0, fill: 0.24, rate: 0.10, water: 5.0, ground: 3, cols: [[0.050, 0.080, 0.028], [0.36, 0.10, 0.05], [0.42, 0.07, 0.30], [0.2, 0.1, 0.08]], turned: 0.40, ..h("Purple loosestrife", Herb, loosestrife) },
    Herb { light: [0.4, 1.0], moist: [0.7, 1.0], patch: 2.5, fill: 0.30, rate: 0.20, water: 4.0, ground: 3, cols: [[0.046, 0.080, 0.030], [0.16, 0.10, 0.06], [0.40, 0.28, 0.46], [0.2, 0.1, 0.1]], turned: 0.12, ..h("Water mint", Herb, water_mint) },
    // Grasses, sedges, rushes.
    Herb { layer: TALL, light: [0.4, 1.0], moist: [0.68, 1.0], lime: -0.3, patch: 7.0, fill: 0.36, rate: 0.12, ground: 3, cols: [[0.052, 0.092, 0.030], [0.22, 0.17, 0.07], [0.2, 0.15, 0.1], [0.20, 0.14, 0.07]], turned: 0.10, ..h("Soft rush", Grass, rush) },
    Herb { layer: TALL, stages: 2, light: [0.05, 0.8], moist: [0.72, 1.0], patch: 5.0, fill: 0.34, rate: 0.09, water: 10.0, cols: [[0.046, 0.080, 0.024], [0.24, 0.18, 0.06], [0.2, 0.15, 0.1], [0.20, 0.14, 0.07]], turned: 0.10, ..h("Pendulous sedge", Grass, sedge) },
    Herb { layer: TALL, light: [0.35, 1.0], moist: [0.45, 0.95], lime: -1.0, patch: 10.0, fill: 0.22, rate: 0.26, cols: [[0.105, 0.115, 0.030], [0.38, 0.26, 0.085], [0.2, 0.15, 0.1], [0.36, 0.25, 0.11]], turned: 0.55, ..h("Purple moor grass", Grass, moor_grass) },
    Herb { light: [0.12, 0.9], moist: [0.1, 0.65], lime: -0.9, patch: 6.0, fill: 0.34, rate: 0.22, cols: [[0.066, 0.098, 0.026], [0.28, 0.21, 0.08], [0.2, 0.15, 0.1], [0.33, 0.24, 0.13]], turned: 0.18, ..h("Wavy hair grass", Grass, hair_grass) },
    Herb { layer: TALL, light: [0.05, 0.7], moist: [0.2, 0.8], lime: 0.3, patch: 6.0, fill: 0.26, rate: 0.12, cols: [[0.080, 0.118, 0.026], [0.30, 0.24, 0.08], [0.2, 0.15, 0.1], [0.30, 0.23, 0.11]], turned: 0.15, ..h("False brome", Grass, false_brome) },
    Herb { light: [0.6, 1.0], moist: [0.0, 0.4], lime: 0.4, patch: 5.0, fill: 0.62, rate: 0.45, ground: 3, cols: [[0.080, 0.096, 0.042], [0.32, 0.25, 0.11], [0.2, 0.15, 0.1], [0.32, 0.25, 0.13]], turned: 0.30, ..h("Sheep's fescue", Grass, fescue) },
    Herb { layer: TALL, light: [0.6, 1.0], moist: [0.25, 0.8], patch: 8.0, fill: 0.26, rate: 0.08, ground: 3, edge: 0.4, cols: [[0.062, 0.100, 0.026], [0.30, 0.24, 0.09], [0.2, 0.15, 0.1], [0.33, 0.25, 0.13]], turned: 0.20, ..h("Cock's-foot", Grass, cocksfoot) },
    Herb { stages: 4, light: [0.0, 0.6], moist: [0.3, 0.9], lime: -0.4, patch: 4.0, fill: 0.34, rate: 0.085, cols: [[0.050, 0.086, 0.022], [0.24, 0.18, 0.06], [0.2, 0.15, 0.1], [0.24, 0.17, 0.09]], turned: 0.08, ..h("Wood-rush", Grass, wood_rush) },
    // Woodland herbs.
    Herb { light: [0.0, 0.6], moist: [0.45, 1.0], patch: 6.0, fill: 0.12, rate: 0.025, cols: [[0.055, 0.090, 0.025], [0.2, 0.2, 0.05], [0.38, 0.09, 0.02], [0.40, 0.060, 0.012]], ..h("Lords-and-ladies", Herb, arum) },
    Herb { light: [0.15, 0.9], moist: [0.2, 0.8], patch: 3.0, fill: 0.22, rate: 0.24, edge: 0.5, cols: [[0.052, 0.094, 0.022], [0.34, 0.075, 0.035], [0.7, 0.7, 0.65], [0.5, 0.05, 0.03]], turned: 0.22, ..h("Wild strawberry", Herb, strawberry) },
    Herb { light: [0.0, 0.7], moist: [0.25, 0.85], patch: 2.5, fill: 0.24, rate: 0.18, cols: [[0.046, 0.088, 0.022], [0.28, 0.22, 0.05], [0.3, 0.2, 0.5], [0.2, 0.15, 0.1]], turned: 0.15, ..h("Dog violet", Herb, violet) },
    Herb { light: [0.0, 0.4], moist: [0.5, 1.0], lime: -0.8, patch: 2.0, fill: 0.28, rate: 0.40, cols: [[0.075, 0.135, 0.026], [0.26, 0.23, 0.05], [0.7, 0.7, 0.65], [0.2, 0.15, 0.1]], turned: 0.05, ..h("Wood sorrel", Herb, sorrel) },
    Herb { light: [0.1, 0.8], moist: [0.35, 0.95], patch: 3.0, fill: 0.18, rate: 0.16, edge: 0.4, rock: 0.4, cols: [[0.060, 0.096, 0.024], [0.38, 0.055, 0.030], [0.55, 0.17, 0.38], [0.26, 0.05, 0.03]], turned: 0.25, ..h("Herb Robert", Herb, herb_robert) },
    Herb { layer: TALL, light: [0.05, 0.6], moist: [0.2, 0.7], lime: 0.1, patch: 5.0, fill: 0.16, rate: 0.08, cols: [[0.048, 0.080, 0.028], [0.30, 0.10, 0.04], [0.5, 0.5, 0.1], [0.26, 0.09, 0.05]], turned: 0.10, ..h("Wood spurge", Herb, spurge) },
    Herb { light: [0.05, 0.8], moist: [0.4, 1.0], patch: 2.5, fill: 0.20, rate: 0.26, edge: 0.4, cols: [[0.046, 0.082, 0.026], [0.20, 0.11, 0.06], [0.3, 0.2, 0.5], [0.2, 0.1, 0.1]], turned: 0.10, ..h("Ground ivy", Herb, ground_ivy) },
    Herb { light: [0.1, 0.8], moist: [0.4, 0.95], patch: 4.0, fill: 0.16, rate: 0.08, cols: [[0.066, 0.110, 0.028], [0.28, 0.24, 0.06], [0.7, 0.65, 0.3], [0.2, 0.15, 0.1]], turned: 0.08, ..h("Primrose", Herb, primrose) },
    Herb { layer: TALL, light: [0.2, 0.9], moist: [0.15, 0.6], lime: -0.6, patch: 5.0, fill: 0.14, rate: 0.045, edge: 0.4, cols: [[0.056, 0.086, 0.026], [0.26, 0.20, 0.05], [0.66, 0.46, 0.03], [0.55, 0.35, 0.03]], turned: 0.12, ..h("Goldenrod", Herb, goldenrod) },
    // Meadows, paths, dry grassland.
    Herb { stages: 2, light: [0.5, 1.0], moist: [0.2, 0.9], patch: 3.0, fill: 0.35, rate: 0.16, ground: 3, edge: 0.9, cols: [[0.056, 0.092, 0.026], [0.26, 0.20, 0.06], [0.3, 0.2, 0.1], [0.20, 0.13, 0.07]], turned: 0.12, ..h("Plantain", Herb, plantain) },
    Herb { stages: 2, light: [0.5, 1.0], moist: [0.2, 0.9], patch: 5.0, fill: 0.34, rate: 0.10, ground: 2, edge: 0.4, cols: [[0.056, 0.096, 0.022], [0.26, 0.16, 0.05], [0.80, 0.55, 0.02], [0.6, 0.4, 0.05]], turned: 0.08, ..h("Dandelion", Herb, dandelion) },
    Herb { light: [0.55, 1.0], moist: [0.2, 0.85], patch: 3.0, fill: 0.36, rate: 0.30, ground: 2, cols: [[0.050, 0.098, 0.024], [0.2, 0.16, 0.05], [0.66, 0.62, 0.56], [0.4, 0.25, 0.2]], turned: 0.05, ..h("White clover", Herb, clover) },
    Herb { light: [0.6, 1.0], moist: [0.1, 0.7], patch: 5.0, fill: 0.24, rate: 0.10, ground: 2, edge: 0.3, cols: [[0.055, 0.082, 0.032], [0.24, 0.17, 0.07], [0.68, 0.66, 0.60], [0.55, 0.50, 0.36]], turned: 0.15, ..h("Yarrow", Herb, yarrow) },
    Herb { light: [0.6, 1.0], moist: [0.2, 0.8], patch: 4.0, fill: 0.22, rate: 0.14, ground: 2, cols: [[0.056, 0.096, 0.024], [0.2, 0.18, 0.05], [0.78, 0.76, 0.72], [0.72, 0.48, 0.02]], turned: 0.05, ..h("Daisy", Herb, daisy) },
    Herb { light: [0.6, 1.0], moist: [0.1, 0.8], patch: 6.0, fill: 0.28, rate: 0.09, ground: 2, cols: [[0.052, 0.088, 0.024], [0.26, 0.15, 0.05], [0.80, 0.54, 0.02], [0.6, 0.4, 0.03]], turned: 0.10, ..h("Autumn hawkbit", Herb, hawkbit) },
    Herb { layer: TALL, light: [0.5, 1.0], moist: [0.4, 0.95], lime: -0.3, patch: 7.0, fill: 0.20, rate: 0.045, ground: 3, cols: [[0.050, 0.082, 0.028], [0.24, 0.18, 0.05], [0.21, 0.17, 0.44], [0.2, 0.15, 0.3]], turned: 0.12, ..h("Devil's-bit scabious", Herb, scabious) },
    Herb { layer: TALL, stages: 2, light: [0.6, 1.0], moist: [0.1, 0.7], patch: 7.0, fill: 0.26, rate: 0.05, ground: 3, cols: [[0.052, 0.080, 0.028], [0.26, 0.19, 0.07], [0.42, 0.13, 0.36], [0.17, 0.11, 0.06]], turned: 0.30, ..h("Knapweed", Herb, knapweed) },
    Herb { layer: TALL, light: [0.65, 1.0], moist: [0.0, 0.6], lime: 0.2, patch: 8.0, fill: 0.26, rate: 0.045, ground: 3, edge: 0.3, cols: [[0.056, 0.084, 0.030], [0.28, 0.21, 0.08], [0.6, 0.6, 0.5], [0.30, 0.22, 0.12]], turned: 0.40, ..h("Wild carrot", Herb, wild_carrot) },
    Herb { stages: 2, light: [0.5, 1.0], moist: [0.42, 0.95], patch: 13.0, fill: 0.16, rate: 0.10, ground: 2, cols: [[0.05, 0.09, 0.03], [0.2, 0.2, 0.05], [0.50, 0.31, 0.50], [0.70, 0.40, 0.03]], ..h("Meadow saffron", Herb, colchicum) },
    Herb { light: [0.7, 1.0], moist: [0.0, 0.35], lime: 0.6, patch: 3.0, fill: 0.26, rate: 0.22, ground: 3, rock: 0.4, cols: [[0.052, 0.070, 0.034], [0.18, 0.12, 0.07], [0.4, 0.2, 0.4], [0.2, 0.12, 0.1]], turned: 0.10, ..h("Wild thyme", Herb, thyme) },
    Herb { light: [0.6, 1.0], moist: [0.0, 0.35], lime: 0.4, patch: 1.5, fill: 0.22, rate: 0.24, rock: 1.0, cols: [[0.08, 0.10, 0.04], [0.35, 0.10, 0.05], [0.6, 0.6, 0.5], [0.24, 0.12, 0.07]], turned: 0.3, ..h("White stonecrop", Herb, stonecrop) },
    Herb { layer: TALL, light: [0.2, 0.9], moist: [0.0, 0.45], lime: 1.0, patch: 9.0, fill: 0.20, rate: 0.05, cols: [[0.030, 0.056, 0.024], [0.12, 0.10, 0.04], [0.3, 0.4, 0.1], [0.10, 0.13, 0.05]], turned: 0.04, ..h("Stinking hellebore", Herb, hellebore) },
    Herb { layer: TALL, light: [0.75, 1.0], moist: [0.0, 0.35], lime: 0.7, patch: 9.0, fill: 0.30, rate: 0.05, ground: 3, cols: [[0.130, 0.140, 0.085], [0.36, 0.29, 0.16], [0.4, 0.4, 0.3], [0.36, 0.30, 0.18]], turned: 0.70, ..h("Field eryngo", Herb, eryngium) },
    Herb { light: [0.75, 1.0], moist: [0.0, 0.35], lime: 0.7, patch: 8.0, fill: 0.24, rate: 0.035, ground: 3, cols: [[0.080, 0.090, 0.050], [0.32, 0.25, 0.13], [0.60, 0.50, 0.28], [0.32, 0.20, 0.09]], turned: 0.50, ..h("Carline thistle", Herb, carline) },
    Herb { light: [0.4, 1.0], moist: [0.25, 0.85], lime: -0.9, patch: 3.0, fill: 0.24, rate: 0.15, ground: 3, cols: [[0.052, 0.088, 0.024], [0.32, 0.12, 0.04], [0.75, 0.55, 0.02], [0.6, 0.4, 0.03]], turned: 0.25, ..h("Tormentil", Herb, tormentil) },
    // Seedlings of the trees overhead.
    Herb { light: [0.05, 0.8], patch: 3.0, fill: 0.16, rate: 0.06, host: OAKS, cols: [[0.058, 0.092, 0.020], [0.30, 0.17, 0.045], [0.2, 0.2, 0.1], [0.15, 0.10, 0.07]], turned: 0.30, ..h("Oak seedling", Herb, oak_seedling) },
    Herb { light: [0.05, 0.8], patch: 3.5, fill: 0.14, rate: 0.05, host: on(&[CHESTNUT]), cols: [[0.072, 0.108, 0.020], [0.30, 0.20, 0.045], [0.2, 0.2, 0.1], [0.15, 0.10, 0.07]], turned: 0.34, ..h("Chestnut seedling", Herb, chestnut_seedling) },
    Herb { light: [0.0, 0.6], patch: 2.6, fill: 0.17, rate: 0.08, host: on(&[BEECH]), cols: [[0.054, 0.094, 0.018], [0.44, 0.24, 0.04], [0.2, 0.2, 0.1], [0.15, 0.10, 0.07]], turned: 0.28, ..h("Beech seedling", Herb, beech_seedling) },
    Herb { light: [0.0, 0.6], moist: [0.3, 0.8], lime: -0.3, patch: 8.0, fill: 0.26, rate: 0.045, cols: [[0.020, 0.048, 0.015], [0.08, 0.07, 0.03], [0.2, 0.2, 0.1], [0.05, 0.08, 0.03]], turned: 0.02, ..h("Holly seedling", Herb, holly_seedling) },
    // Kitchen gardens.
    Herb { layer: TALL, patch: 14.0, fill: 0.5, rate: 0.55, ground: 4, size: [0.8, 1.1], cols: [[0.080, 0.135, 0.070], [0.30, 0.26, 0.08], [0.2, 0.2, 0.1], [0.1, 0.1, 0.1]], turned: 0.05, ..h("Cabbage", Herb, cabbage) },
    Herb { layer: TALL, patch: 14.0, fill: 0.5, rate: 0.55, ground: 4, size: [0.8, 1.1], cols: [[0.070, 0.115, 0.066], [0.30, 0.26, 0.08], [0.2, 0.2, 0.1], [0.5, 0.5, 0.4]], turned: 0.05, ..h("Leek", Herb, leek) },
    // Mosses and lichens of the ground.
    Herb { light: [0.0, 0.85], moist: [0.4, 1.0], lime: -0.8, patch: 2.0, fill: 0.24, rate: 0.40, cols: [[0.034, 0.060, 0.014], [0.10, 0.09, 0.03], [0.2, 0.1, 0.05], [0.2, 0.1, 0.05]], ..h("Haircap moss", Moss, haircap) },
    Herb { light: [0.0, 0.6], moist: [0.3, 0.9], lime: -1.0, patch: 2.5, fill: 0.16, rate: 0.22, cols: [[0.115, 0.150, 0.075], [0.2, 0.2, 0.12], [0.2, 0.1, 0.05], [0.2, 0.1, 0.05]], ..h("White moss", Moss, white_moss) },
    Herb { light: [0.0, 0.7], moist: [0.3, 1.0], patch: 1.6, fill: 0.20, rate: 0.32, cols: [[0.070, 0.100, 0.016], [0.14, 0.12, 0.03], [0.2, 0.1, 0.05], [0.2, 0.1, 0.05]], ..h("Fork moss", Moss, fork_moss) },
    Herb { light: [0.0, 0.9], moist: [0.86, 1.0], lime: -1.0, patch: 2.5, fill: 0.36, rate: 0.55, cols: [[0.130, 0.160, 0.040], [0.26, 0.10, 0.05], [0.2, 0.1, 0.05], [0.2, 0.1, 0.05]], turned: 0.2, ..h("Bog moss", Moss, bog_moss) },
    Herb { light: [0.0, 0.8], moist: [0.35, 1.0], patch: 2.5, fill: 0.34, rate: 0.48, rock: 0.3, cols: [[0.078, 0.105, 0.018], [0.16, 0.14, 0.03], [0.2, 0.1, 0.05], [0.2, 0.1, 0.05]], ..h("Tamarisk moss", Moss, feather_moss) },
    Herb { layer: FEET, light: [0.4, 1.0], moist: [0.0, 0.6], lime: -0.7, patch: 2.0, fill: 0.18, rate: 0.18, cols: [[0.30, 0.34, 0.26], [0.2, 0.2, 0.1], [0.2, 0.1, 0.05], [0.3, 0.33, 0.27]], ..h("Pixie-cup lichen", Lichen, cup_lichen) },
    Herb { light: [0.7, 1.0], moist: [0.0, 0.4], lime: -0.9, patch: 3.0, fill: 0.16, rate: 0.20, cols: [[0.40, 0.42, 0.34], [0.2, 0.2, 0.1], [0.2, 0.1, 0.05], [0.42, 0.44, 0.37]], ..h("Reindeer lichen", Lichen, reindeer_lichen) },
    // Fungi: few places, a handful at a time.
    Herb { stages: 2, light: [0.05, 0.75], moist: [0.25, 0.8], lime: -0.6, patch: 5.0, fill: 0.045, rate: 0.030, host: NOBLE, cols: [[0.1; 3], [0.1; 3], [0.235, 0.105, 0.042], [0.60, 0.50, 0.33]], ..h("Cep", Fungus, cep) },
    Herb { light: [0.0, 0.7], moist: [0.3, 0.9], lime: -0.7, patch: 6.0, fill: 0.05, rate: 0.035, host: on(&[CHESTNUT, PINE, DOUGLAS, BEECH]), cols: [[0.1; 3], [0.1; 3], [0.150, 0.062, 0.028], [0.44, 0.27, 0.12]], ..h("Bay bolete", Fungus, bay_bolete) },
    Herb { light: [0.0, 0.7], moist: [0.4, 0.95], lime: -0.6, patch: 3.5, fill: 0.040, rate: 0.10, host: NOBLE, cols: [[0.1; 3], [0.1; 3], [0.74, 0.42, 0.030], [0.70, 0.42, 0.06]], ..h("Chanterelle", Fungus, chanterelle) },
    Herb { light: [0.0, 0.5], moist: [0.5, 1.0], patch: 3.0, fill: 0.030, rate: 0.14, host: on(&[BEECH, OAK, HAZEL]), cols: [[0.1; 3], [0.1; 3], [0.075, 0.062, 0.055], [0.16, 0.145, 0.13]], ..h("Horn of plenty", Fungus, horn_of_plenty) },
    Herb { stages: 2, light: [0.05, 0.9], moist: [0.3, 0.9], lime: -0.7, patch: 6.0, fill: 0.060, rate: 0.035, host: on(&[BIRCH, PINE]), cols: [[0.1; 3], [0.1; 3], [0.44, 0.055, 0.020], [0.70, 0.67, 0.58]], ..h("Fly agaric", Fungus, fly_agaric) },
    Herb { light: [0.0, 0.8], moist: [0.2, 0.9], patch: 6.0, fill: 0.05, rate: 0.025, host: on(&[OAK, BEECH, CHESTNUT, DOWNY_OAK]), cols: [[0.1; 3], [0.1; 3], [0.33, 0.19, 0.12], [0.60, 0.50, 0.42]], ..h("Blusher", Fungus, blusher) },
    Herb { stages: 2, light: [0.45, 1.0], moist: [0.15, 0.75], patch: 7.0, fill: 0.045, rate: 0.030, ground: 3, cols: [[0.1; 3], [0.1; 3], [0.50, 0.38, 0.25], [0.56, 0.46, 0.33]], ..h("Parasol", Fungus, parasol) },
    Herb { light: [0.0, 0.7], moist: [0.2, 0.9], patch: 5.0, fill: 0.07, rate: 0.040, host: NOBLE | OAKS, cols: [[0.1; 3], [0.1; 3], [0.42, 0.050, 0.035], [0.78, 0.76, 0.68]], ..h("Bloody russula", Fungus, russula) },
    Herb { light: [0.0, 0.7], moist: [0.2, 0.9], patch: 5.0, fill: 0.05, rate: 0.035, host: NOBLE | OAKS, cols: [[0.1; 3], [0.1; 3], [0.23, 0.27, 0.17], [0.78, 0.76, 0.68]], ..h("Charcoal burner", Fungus, russula) },
    Herb { light: [0.0, 0.8], moist: [0.3, 1.0], patch: 5.0, fill: 0.04, rate: 0.035, cols: [[0.1; 3], [0.1; 3], [0.42, 0.25, 0.095], [0.52, 0.38, 0.20]], ..h("Honey fungus", Fungus, honey_fungus) },
    Herb { light: [0.0, 0.7], moist: [0.4, 1.0], patch: 4.0, fill: 0.045, rate: 0.045, cols: [[0.1; 3], [0.1; 3], [0.58, 0.40, 0.045], [0.45, 0.42, 0.13]], ..h("Sulphur tuft", Fungus, sulphur_tuft) },
    Herb { light: [0.0, 0.6], moist: [0.45, 1.0], patch: 3.0, fill: 0.05, rate: 0.10, host: on(&[BEECH, OAK, CHESTNUT]), cols: [[0.1; 3], [0.1; 3], [0.21, 0.10, 0.25], [0.26, 0.14, 0.30]], ..h("Amethyst deceiver", Fungus, deceiver) },
    Herb { light: [0.1, 0.9], moist: [0.2, 0.8], patch: 6.0, fill: 0.06, rate: 0.045, host: on(&[PINE, HAZEL, BIRCH]), cols: [[0.1; 3], [0.1; 3], [0.52, 0.23, 0.07], [0.55, 0.28, 0.10]], ..h("Saffron milkcap", Fungus, milkcap) },
    Herb { layer: FEET, light: [0.0, 0.6], moist: [0.4, 1.0], patch: 2.0, fill: 0.06, rate: 0.08, cols: [[0.1; 3], [0.1; 3], [0.32, 0.27, 0.22], [0.40, 0.35, 0.30]], ..h("Bonnet mushroom", Fungus, mycena) },
    Herb { light: [0.1, 0.9], moist: [0.1, 0.8], patch: 4.0, fill: 0.05, rate: 0.05, cols: [[0.1; 3], [0.1; 3], [0.58, 0.53, 0.43], [0.5, 0.45, 0.36]], ..h("Common puffball", Fungus, puffball) },
    Herb { light: [0.0, 0.5], moist: [0.4, 1.0], patch: 5.0, fill: 0.030, rate: 0.030, host: on(&[BEECH, OAK]), cols: [[0.1; 3], [0.1; 3], [0.62, 0.46, 0.20], [0.6, 0.45, 0.25]], ..h("Golden coral", Fungus, coral_fungus) },
    Herb { light: [0.5, 1.0], moist: [0.3, 0.9], patch: 5.0, fill: 0.04, rate: 0.06, ground: 3, edge: 0.7, cols: [[0.1; 3], [0.1; 3], [0.66, 0.62, 0.54], [0.60, 0.56, 0.50]], ..h("Shaggy ink cap", Fungus, ink_cap) },
    Herb { light: [0.7, 1.0], moist: [0.2, 0.8], patch: 6.0, fill: 0.05, rate: 0.045, ground: 2, cols: [[0.1; 3], [0.1; 3], [0.70, 0.67, 0.60], [0.36, 0.20, 0.17]], ..h("Field mushroom", Fungus, field_mushroom) },
    Herb { light: [0.0, 0.7], moist: [0.3, 0.9], patch: 5.0, fill: 0.04, rate: 0.045, cols: [[0.1; 3], [0.1; 3], [0.29, 0.19, 0.25], [0.36, 0.26, 0.38]], ..h("Wood blewit", Fungus, wood_blewit) },
    Herb { light: [0.0, 0.7], moist: [0.2, 1.0], patch: 4.0, fill: 0.14, rate: 0.040, cols: [[0.1; 3], [0.1; 3], [0.28, 0.22, 0.17], [0.13, 0.10, 0.08]], ..h("Turkey tail", Fungus, shelf_on_twig) },
    // What falls, and what passes.
    Herb { layer: FEET, stages: 2, patch: 1.5, fill: 0.62, rate: 0.17, host: on(&[CHESTNUT]), light: [0.0, 0.85], cols: [[0.33, 0.29, 0.10], [0.25, 0.16, 0.07], [0.16, 0.055, 0.020], [0.29, 0.21, 0.09]], turned: 0.6, ..h("Chestnut bur", Debris, bur) },
    Herb { layer: FEET, patch: 1.5, fill: 0.45, rate: 0.10, host: on(&[CHESTNUT]), light: [0.0, 0.85], cols: [[0.15, 0.05, 0.02], [0.1; 3], [0.150, 0.050, 0.018], [0.42, 0.33, 0.22]], ..h("Chestnut", Debris, chestnuts) },
    Herb { layer: FEET, patch: 1.5, fill: 0.55, rate: 0.12, host: OAKS, light: [0.0, 0.9], cols: [[0.2, 0.15, 0.05], [0.1; 3], [0.24, 0.17, 0.055], [0.22, 0.17, 0.11]], ..h("Acorn", Debris, acorns) },
    Herb { layer: FEET, patch: 1.5, fill: 0.55, rate: 0.16, host: on(&[BEECH]), light: [0.0, 0.8], cols: [[0.2, 0.15, 0.05], [0.1; 3], [0.2, 0.1, 0.05], [0.20, 0.12, 0.065]], ..h("Beech mast", Debris, beech_mast) },
    Herb { layer: FEET, patch: 1.5, fill: 0.50, rate: 0.08, host: on(&[HAZEL]), cols: [[0.2, 0.15, 0.05], [0.1; 3], [0.30, 0.18, 0.08], [0.20, 0.12, 0.065]], ..h("Hazelnut", Debris, hazel_nut) },
    Herb { layer: FEET, stages: 2, patch: 1.3, fill: 0.20, rate: 0.10, host: on(&[PINE, DOUGLAS]), cols: [[0.2, 0.15, 0.05], [0.1; 3], [0.2, 0.1, 0.05], [0.22, 0.14, 0.085]], ..h("Cone", Debris, cone) },
    Herb { stages: 3, light: [0.0, 0.7], patch: 2.0, fill: 0.85, rate: 0.46, cols: [[0.1; 3], [0.1; 3], [0.1; 3], [0.150, 0.120, 0.090]], ..h("Twig", Debris, twig) },
    Herb { layer: FEET, light: [0.0, 0.7], patch: 2.0, fill: 0.40, rate: 0.10, cols: [[0.1; 3], [0.1; 3], [0.1; 3], [0.160, 0.115, 0.080]], ..h("Bark flake", Debris, bark_flake) },
    Herb { layer: FEET, light: [0.0, 0.95], patch: 9.0, fill: 0.12, rate: 0.006, ground: 3, cols: [[0.1; 3], [0.1; 3], [0.30, 0.28, 0.26], [0.08, 0.10, 0.20]], ..h("Feather", Debris, feather) },
    Herb { layer: FEET, light: [0.0, 0.95], patch: 8.0, fill: 0.10, rate: 0.012, edge: 0.3, cols: [[0.1; 3], [0.1; 3], [0.1; 3], [0.045, 0.032, 0.022]], ..h("Deer droppings", Debris, pellets) },
    Herb { layer: FEET, light: [0.0, 1.0], moist: [0.2, 1.0], patch: 4.0, fill: 0.20, rate: 0.012, lime: 0.4, ground: 3, cols: [[0.1; 3], [0.1; 3], [0.36, 0.25, 0.14], [0.2, 0.12, 0.07]], ..h("Snail shell", Debris, snail) },
    Herb { layer: FEET, light: [0.0, 0.7], moist: [0.4, 1.0], patch: 6.0, fill: 0.16, rate: 0.008, cols: [[0.1; 3], [0.1; 3], [0.36, 0.085, 0.025], [0.30, 0.07, 0.02]], ..h("Red slug", Debris, slug) },
    Herb { layer: FEET, light: [0.0, 0.5], moist: [0.6, 1.0], patch: 9.0, fill: 0.07, rate: 0.004, cols: [[0.1; 3], [0.1; 3], [0.016, 0.015, 0.014], [0.62, 0.42, 0.015]], size: [0.85, 1.1], ..h("Fire salamander", Debris, salamander) },
];

/// Draw buckets: one per stage of each entry, in order.
pub fn buckets() -> usize {
    HERBS.iter().map(|h| h.stages).sum()
}

pub fn templates() -> (Mesh<PlantVertex>, Vec<Range>) {
    use rayon::prelude::*;
    let jobs: Vec<(usize, usize)> = HERBS.iter().enumerate().flat_map(|(k, h)| (0..h.stages).map(move |s| (k, s))).collect();
    let made: Vec<Bed> = jobs
        .par_iter()
        .map(|&(k, s)| {
            let mut b = Bed { v: vec![], i: vec![], r: Dice(Rng::new(0x9e2b, (k * 8 + s) as u64).into()), torn: 0.0 };
            (HERBS[k].build)(&mut b, s);
            b
        })
        .collect();
    let mut m = Mesh { v: vec![], i: vec![] };
    let mut r = vec![];
    for b in made {
        r.push((m.i.len() as u32, b.i.len() as u32, m.v.len() as i32));
        m.v.extend(b.v);
        m.i.extend(b.i);
    }
    (m, r)
}

/// Level the colony noise passes over a given share of the ground.
fn threshold(fill: f32) -> f32 {
    // Rational fit of the normal quantile, times the spread of the noise.
    let p = (1.0 - fill).clamp(0.02, 0.98);
    let (s, q) = if p > 0.5 { (1.0, 1.0 - p) } else { (-1.0, p) };
    let t = (-2.0 * ln(q)).sqrt();
    0.36 * s * (t - (2.30753 + 0.27061 * t) / (1.0 + 0.99229 * t + 0.04481 * t * t))
}

/// Room to keep for a bucket: colonies may well fill the whole view.
pub fn expected(bucket: usize) -> f32 {
    let mut k = bucket;
    let h = HERBS
        .iter()
        .find(|h| {
            let here = k < h.stages;
            if !here {
                k -= h.stages;
            }
            here
        })
        .expect("bucket");
    let (_, a, b) = RINGS[h.layer as usize];
    let cells = |r: (f32, f32, f32)| if r.0 > 0.0 { PI * (r.2 * r.2 - r.1 * r.1) / (r.0 * r.0) } else { 0.0 };
    (cells(a) + cells(b)) * h.rate * (h.fill * 1.6 + 0.1).min(1.0) * 0.5
}

/// One row of the table as the scatter shader reads it.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct GpuHerb {
    light: [f32; 2],
    moist: [f32; 2],
    size: [f32; 2],
    lime: f32,
    patch: f32,
    fill: f32,
    rate: f32,
    edge: f32,
    rock: f32,
    water: f32,
    host: u32,
    ground: u32,
    /// first bucket | stages << 16
    bucket: u32,
}

/// Table and, for each ring, 512 draws among its entries, weighted by their rates.
pub fn table(first: usize) -> (Vec<GpuHerb>, Vec<u32>) {
    let mut at = first;
    let rows = HERBS
        .iter()
        .map(|h| {
            let b = at | h.stages << 16;
            at += h.stages;
            GpuHerb {
                light: h.light,
                moist: h.moist,
                size: h.size,
                lime: h.lime,
                patch: h.patch,
                fill: threshold(h.fill),
                rate: 0.0,
                edge: h.edge,
                rock: h.rock,
                water: h.water,
                host: h.host,
                ground: h.ground,
                bucket: b as u32,
            }
        })
        .collect::<Vec<_>>();
    let mut rows = rows;
    let mut pick = vec![];
    for layer in 0..3 {
        // Every entry gets at least one slot; what rounding takes, the acceptance gives back.
        let mine: Vec<usize> = (0..HERBS.len()).filter(|&k| HERBS[k].layer == layer).collect();
        let sum: f32 = mine.iter().map(|&k| HERBS[k].rate).sum();
        let mut slots: Vec<usize> = mine.iter().map(|&k| ((HERBS[k].rate / sum * 512.0) as usize).max(4)).collect();
        while slots.iter().sum::<usize>() != 512 {
            let over = slots.iter().sum::<usize>() > 512;
            let big = (0..slots.len()).max_by_key(|&k| slots[k]).unwrap();
            slots[big] = if over { slots[big] - 1 } else { slots[big] + 1 };
        }
        for (k, n) in mine.iter().zip(&slots) {
            rows[*k].rate = HERBS[*k].rate / (*n as f32 / 512.0);
            pick.extend(std::iter::repeat_n(*k as u32, *n));
        }
    }
    (rows, pick)
}

/// Colours as WGSL constants.
pub fn wgsl() -> String {
    let n = HERBS.len();
    let v: Vec<String> = HERBS
        .iter()
        .flat_map(|h| h.cols.iter().map(|c| format!("vec4f({:?}, {:?}, {:?}, {:?})", c[0], c[1], c[2], h.turned)))
        .collect();
    format!("const HERB_COL = array<vec4f, {}>({});\n", n * 4, v.join(", "))
}
