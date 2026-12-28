//! Architecture, built the way a mason and a carpenter would: courses of stones cut to
//! fit around openings, rafters, rows of tiles, planks, hinges and nails.

use crate::flora;
use crate::plan::{Boundary, Bridge, Fence, Kind, Lot, Plan};
use crate::terrain::Terrain;
use crate::util::*;
use crate::ways::Crossing;
use crate::world::{INDOOR_N, Lamp, Maps, Part, Place, SPIN, Slab, Solid, mat, shape};
use glam::{Mat3, Quat, Vec2, Vec3};
use std::collections::BTreeMap;
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, FRAC_PI_6, PI, TAU};

#[path = "things.rs"]
pub mod things;

#[derive(Default)]
pub struct Out {
    pub found: Vec<things::Found>,
    pub parts: Vec<Part>,
    pub lamps: Vec<Lamp>,
    pub slabs: Vec<Slab>,
    pub solids: Vec<Solid>,
    pub places: BTreeMap<&'static str, Place>,
    /// Village trees and hedge shrubs: position, species, scale.
    pub plants: Vec<(Vec2, usize, f32)>,
}

/// Local frame plus the output. x right, y up, z toward the front.
struct Kit<'a> {
    out: &'a mut Out,
    rng: Rng,
    o: Vec3,
    r: Quat,
}

fn v3(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}
/// Rotation whose y axis is `d`, for posts, legs and branches.
fn along(d: Vec3) -> Quat {
    Quat::from_rotation_arc(Vec3::Y, d.normalize())
}
/// Rotation from two axes: x and y given, z completes.
fn axes(x: Vec3, y: Vec3) -> Quat {
    let x = x.normalize();
    let y = (y - x * y.dot(x)).normalize();
    Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y)))
}

#[derive(Clone, Copy, PartialEq)]
enum Op {
    Door,
    OpenDoor,
    Gate,
    Window,
    Slit,
    Arch,
}
#[derive(Clone, Copy)]
struct Opening {
    u: f32,
    v: f32,
    w: f32,
    h: f32,
    kind: Op,
}

struct WallStyle {
    /// Fraction of the face where stones show; the rest is rendered.
    bare: f32,
    render: f32,
    stone: f32,
    size: f32,
    paint: f32,
    shutters: bool,
}

impl Kit<'_> {
    fn sub(&mut self, p: Vec3, yaw: f32) -> Kit<'_> {
        let seed = self.rng.u32() as u64;
        Kit { rng: Rng::new(seed, 7), o: self.o + self.r * p, r: self.r * Quat::from_rotation_y(yaw), out: self.out }
    }
    fn put(&mut self, sh: u32, m: u32, p: Vec3, q: Quat, h: Vec3) -> &mut Part {
        let seed = self.rng.u32();
        self.out.parts.push(Part::new(sh, m, self.o + self.r * p, self.r * q, h, seed));
        self.out.parts.last_mut().unwrap()
    }
    fn bx(&mut self, m: u32, p: Vec3, h: Vec3) -> &mut Part {
        let b = (h.min_element() * 0.25).min(0.012);
        let q = self.put(shape::BOX, m, p, Quat::IDENTITY, h);
        q.p0 = b;
        q
    }
    fn bxr(&mut self, m: u32, p: Vec3, q: Quat, h: Vec3) -> &mut Part {
        let b = (h.min_element() * 0.25).min(0.012);
        let q = self.put(shape::BOX, m, p, q, h);
        q.p0 = b;
        q
    }
    /// Square timber from a to b.
    fn beam(&mut self, m: u32, a: Vec3, b: Vec3, w: f32, h: f32) -> &mut Part {
        let d = b - a;
        let q =
            if d.y.abs() > 0.95 * d.length() { along(d) } else { axes(d.cross(Vec3::Y).normalize(), d.normalize()) };
        self.bxr(m, (a + b) * 0.5, q, v3(w * 0.5, d.length() * 0.5, h * 0.5))
    }
    fn rod(&mut self, m: u32, a: Vec3, b: Vec3, r: f32) -> &mut Part {
        let d = b - a;
        let q = self.put(shape::CYL, m, (a + b) * 0.5, along(d), v3(r, d.length() * 0.5, r));
        q.p0 = 1.0;
        q
    }
    fn pot(&mut self, m: u32, kind: f32, p: Vec3, r: f32, h: f32) -> &mut Part {
        let q = self.put(shape::LATHE, m, p + Vec3::Y * h * 0.5, Quat::IDENTITY, v3(r, h * 0.5, r));
        q.p0 = kind;
        q
    }
    fn lamp(&mut self, p: Vec3, radius: f32, col: Vec3, portal: bool, night_only: bool) {
        let pos = self.o + self.r * p;
        // Openings shine into the room, away from the face of the wall.
        let d = self.r * -Vec3::Z;
        let portal = if portal { 1.0 + d.z.atan2(d.x).rem_euclid(TAU) } else { 0.0 };
        self.out.lamps.push(Lamp { pos, radius, col, portal, night_only });
    }
    fn flat(&self, p: Vec3) -> Vec2 {
        let w = self.o + self.r * p;
        Vec2::new(w.x, w.z)
    }
    fn slab(&mut self, c: Vec3, hx: f32, hz: f32) {
        let r = self.r * Vec3::X;
        let centre = self.flat(c);
        self.out.slabs.push(Slab { centre, right: Vec2::new(r.x, r.z), half: Vec2::new(hx, hz), top: self.o.y + c.y });
    }
    fn solid(&mut self, a: Vec3, b: Vec3, half: f32, h: f32) {
        let (pa, pb) = (self.flat(a), self.flat(b));
        self.out.solids.push(Solid { a: pa, b: pb, half, y0: self.o.y + a.y, y1: self.o.y + a.y + h });
    }

    /// A wall along +x of its own frame, outer face at z = 0, seen from +z.
    /// `top(u)` gives the height of the wall, which makes gables and ruins.
    #[allow(clippy::too_many_arguments)]
    fn wall(
        &mut self,
        len: f32,
        base: f32,
        top: &dyn Fn(f32) -> f32,
        thick: f32,
        ops: &[Opening],
        st: &WallStyle,
        quoins: bool,
        flat_top: bool,
    ) {
        // Core: vertical strips between the edges of the openings.
        let mut cuts = vec![0.0, len];
        for o in ops {
            cuts.extend([o.u - o.w * 0.5, o.u + o.w * 0.5]);
        }
        cuts.sort_by(f32::total_cmp);
        let core_front = if st.bare > 0.99 { -0.014 } else { -0.008 };
        for c in cuts.windows(2) {
            let (a, b) = (c[0], c[1]);
            if b - a < 0.004 {
                continue;
            }
            let steps = if flat_top { 1 } else { ((b - a) / 0.16).ceil() as i32 };
            for k in 0..steps {
                let (x0, x1) = (a + (b - a) * k as f32 / steps as f32, a + (b - a) * (k + 1) as f32 / steps as f32);
                let mid = (x0 + x1) * 0.5;
                let mut spans = vec![(base, top(x0).min(top(x1)))];
                for o in ops.iter().filter(|o| mid > o.u - o.w * 0.5 && mid < o.u + o.w * 0.5) {
                    let (lo, hi) = (o.v, o.v + o.h);
                    spans = spans
                        .into_iter()
                        .flat_map(|(s, e)| [(s, e.min(lo)), (s.max(hi), e)])
                        .filter(|(s, e)| e - s > 0.01)
                        .collect();
                }
                for (s, e) in spans {
                    if e - s > 0.01 {
                        let d = thick + core_front;
                        let q = self.bx(
                            mat::RENDER,
                            v3(mid, (s + e) * 0.5, core_front - d * 0.5),
                            v3((x1 - x0) * 0.5, (e - s) * 0.5, d * 0.5),
                        );
                        q.p0 = 0.0;
                        *q = q.tint(st.render);
                    }
                }
            }
            let mid = (a + b) * 0.5;
            let door = ops.iter().any(|o| matches!(o.kind, Op::OpenDoor | Op::Arch) && (mid - o.u).abs() < o.w * 0.5);
            if !door && thick > 0.2 {
                self.solid(v3(a, base, -thick * 0.5), v3(b, base, -thick * 0.5), thick * 0.5, top(mid) - base);
            }
        }
        // Stones, course by course.
        let patch = self.rng.u32();
        let mut y = base;
        let mut course = 0;
        let highest = (0..=40).map(|k| top(len * k as f32 / 40.0)).fold(f32::MIN, f32::max);
        while y < highest {
            let big = if y < base + 0.75 { 1.25 } else { 1.0 };
            let ch = self.rng.range(0.075, 0.19) * st.size * big;
            let yc = y + ch * 0.5;
            // Free intervals of this course.
            let q0 = if quoins { if course % 2 == 0 { 0.46 } else { 0.28 } } else { 0.0 };
            let mut free = vec![(q0, len - q0)];
            for o in ops {
                if yc + ch * 0.3 > o.v && yc - ch * 0.3 < o.v + o.h {
                    let (a, b) = (o.u - o.w * 0.5 - 0.005, o.u + o.w * 0.5 + 0.005);
                    free = free
                        .into_iter()
                        .flat_map(|(s, e)| [(s, e.min(a)), (s.max(b), e)])
                        .filter(|(s, e)| e - s > 0.06)
                        .collect();
                }
            }
            if quoins && course % 2 < 2 {
                for x in [q0 * 0.5, len - q0 * 0.5] {
                    if top(x) > yc {
                        let d = if course % 2 == 0 { 0.13 } else { 0.22 };
                        let q = self.bx(
                            mat::STONE,
                            v3(x, yc, 0.016 - d),
                            v3(q0 * 0.5 - 0.006 + 0.012, ch * 0.5 - 0.006, d),
                        );
                        q.p0 = 0.016;
                        q.p1 = 0.005;
                        *q = q.tint(st.stone * 0.6);
                    }
                }
            }
            for (s, e) in free {
                let mut x = s;
                let near = ops.iter().any(|o| {
                    yc > o.v - 0.1
                        && yc < o.v + o.h + 0.1
                        && ((s - (o.u + o.w * 0.5)).abs() < 0.02 || (e - (o.u - o.w * 0.5)).abs() < 0.02)
                });
                while x < e - 0.03 {
                    let mut w = self.rng.range(0.14, 0.50) * st.size * big;
                    if e - (x + w) < 0.13 {
                        w = e - x;
                    }
                    let xc = x + w * 0.5;
                    let jamb = near && ((x - s) < 0.02 || (e - x - w) < 0.02);
                    x += w;
                    let room = top(xc - w * 0.4).min(top(xc + w * 0.4));
                    if room < yc {
                        continue;
                    }
                    let shown = fbm(patch, xc * 0.45, yc * 0.6, 3) * 0.5 + 0.5 < st.bare * 1.25 - 0.12 || jamb;
                    if !shown {
                        continue;
                    }
                    let hh = ch.min(room - y + 0.05);
                    // Rubble is never even: some places take two thin stones, some a pair.
                    let mut cells = vec![(x - w, y, w, hh)];
                    if !jamb && hh > 0.13 && self.rng.chance(0.34) {
                        let f = self.rng.range(0.34, 0.62);
                        cells = vec![(x - w, y, w, hh * f), (x - w, y + hh * f, w, hh * (1.0 - f))];
                        if w > 0.26 {
                            let k = self.rng.below(2);
                            let (cx, cy, cw, chh) = cells.remove(k);
                            let g = self.rng.range(0.35, 0.65);
                            cells.push((cx, cy, cw * g, chh));
                            cells.push((cx + cw * g, cy, cw * (1.0 - g), chh));
                        }
                    }
                    for (cx, cy, cw, chh) in cells {
                        let d = self.rng.range(0.07, 0.11);
                        let out = self.rng.range(0.0, 0.017);
                        let tilt = Quat::from_rotation_z(self.rng.signed() * 0.035)
                            * Quat::from_rotation_y(self.rng.signed() * 0.018);
                        let (jx, jy) = (self.rng.range(0.005, 0.014), self.rng.range(0.004, 0.012));
                        let bev = self.rng.range(0.008, 0.026).min(chh * 0.2);
                        let t = sat(st.stone + 0.45 * self.rng.signed());
                        let q = self.bxr(
                            mat::STONE,
                            v3(cx + cw * 0.5, cy + chh * 0.5, out - d),
                            tilt,
                            v3((cw * 0.5 - jx).max(0.02), (chh * 0.5 - jy).max(0.02), d),
                        );
                        q.p0 = bev;
                        q.p1 = 0.012;
                        *q = q.tint(t);
                    }
                }
            }
            y += ch;
            course += 1;
        }
        for o in ops {
            self.opening(o, thick, st);
        }
    }

    fn opening(&mut self, o: &Opening, thick: f32, st: &WallStyle) {
        let (l, r, b, t) = (o.u - o.w * 0.5, o.u + o.w * 0.5, o.v, o.v + o.h);
        let w = o.w;
        match o.kind {
            Op::Window | Op::Slit => {
                self.beam(mat::OLD_WOOD, v3(l - 0.20, t + 0.075, -0.09), v3(r + 0.20, t + 0.075, -0.09), 0.20, 0.15);
                let q = self.bx(mat::STONE, v3(o.u, b - 0.035, -0.06), v3(w * 0.5 + 0.09, 0.040, 0.12));
                q.p1 = 0.006;
                *q = q.tint(st.stone * 0.7);
                self.bx(mat::RENDER, v3(o.u, b - 0.02, -thick * 0.5 - 0.1), v3(w * 0.5, 0.02, thick * 0.5 - 0.1));
                if o.kind == Op::Window {
                    let z = -0.20;
                    let f = 0.045;
                    for (a, c) in [
                        (v3(l + f * 0.5, b, z), v3(l + f * 0.5, t, z)),
                        (v3(r - f * 0.5, b, z), v3(r - f * 0.5, t, z)),
                        (v3(o.u, b, z), v3(o.u, t, z)),
                    ] {
                        let q = self.beam(mat::PAINT, a, c, f, f);
                        *q = q.tint(st.paint);
                    }
                    let bars = if o.h > 0.95 { 3 } else { 2 };
                    for k in 0..=bars {
                        let y = lerp(b + f * 0.5, t - f * 0.5, k as f32 / bars as f32);
                        let fk = if k == 0 || k == bars { f } else { 0.024 };
                        let q = self.beam(mat::PAINT, v3(l, y, z), v3(r, y, z), fk, fk);
                        *q = q.tint(st.paint);
                    }
                    let lit = self.rng.f();
                    let q = self.bx(mat::GLASS, v3(o.u, o.v + o.h * 0.5, z), v3(w * 0.5, o.h * 0.5, 0.002));
                    q.p0 = 0.0;
                    *q = q.tint(if lit < 0.75 { 1.0 } else { 0.0 });
                    self.lamp(v3(o.u, (b + t) * 0.5, -thick + 0.02), 8.0, Vec3::splat(w * o.h * 5.0), true, false);
                }
                if o.kind == Op::Window && st.shutters {
                    for s in [-1.0f32, 1.0] {
                        let open =
                            if self.rng.chance(0.86) { self.rng.range(0.02, 0.14) } else { self.rng.range(0.5, 2.2) };
                        let hinge = v3(o.u + s * (w * 0.5 + 0.01), 0.0, 0.055);
                        // Leaf direction swings from flat on the wall toward closed.
                        let d = v3(s * cos(open), 0.0, sin(open));
                        let n = v3(-s * sin(open), 0.0, cos(open));
                        let pw = w * 0.5 / 3.0;
                        let rot = axes(d, Vec3::Y);
                        for k in 0..3 {
                            let c = hinge + d * (pw * (k as f32 + 0.5)) + Vec3::Y * (o.v + o.h * 0.5);
                            let q = self.bxr(mat::PAINT, c, rot, v3(pw * 0.5 - 0.0025, o.h * 0.5 + 0.01, 0.012));
                            *q = q.tint(st.paint);
                        }
                        for y in [b + o.h * 0.18, t - o.h * 0.18] {
                            let c = hinge + d * w * 0.25 + Vec3::Y * y + n * 0.024;
                            let q = self.bxr(mat::PAINT, c, rot, v3(w * 0.24, 0.045, 0.011));
                            *q = q.tint(st.paint);
                            self.bxr(
                                mat::IRON,
                                hinge + d * w * 0.17 + Vec3::Y * y + n * 0.038,
                                rot,
                                v3(w * 0.17, 0.014, 0.003),
                            );
                            for k in 0..3 {
                                self.put(
                                    shape::LATHE,
                                    mat::IRON,
                                    hinge + d * (0.05 + 0.055 * k as f32) + Vec3::Y * y + n * 0.042,
                                    rot,
                                    Vec3::splat(0.006),
                                )
                                .p0 = 5.0;
                            }
                        }
                    }
                    if self.rng.chance(0.45) {
                        // Window box with something growing in it.
                        self.bx(mat::OLD_WOOD, v3(o.u, b + 0.07, 0.10), v3(w * 0.42, 0.07, 0.075));
                        self.bx(mat::EARTH, v3(o.u, b + 0.135, 0.10), v3(w * 0.40, 0.012, 0.06));
                        for k in 0..9 {
                            let x = o.u + (k as f32 / 8.0 - 0.5) * w * 0.75;
                            let z = 0.10 + 0.03 * self.rng.signed();
                            self.flower(v3(x, b + 0.14, z));
                        }
                    }
                }
            }
            Op::Door | Op::OpenDoor => {
                self.beam(mat::OLD_WOOD, v3(l - 0.24, t + 0.10, -0.10), v3(r + 0.24, t + 0.10, -0.10), 0.24, 0.20);
                self.beam(mat::OLD_WOOD, v3(l - 0.20, t + 0.09, -0.34), v3(r + 0.20, t + 0.09, -0.34), 0.22, 0.18);
                let q = self.bx(mat::STONE, v3(o.u, b - 0.06, -0.12), v3(w * 0.5 + 0.14, 0.075, 0.30));
                q.p0 = 0.02;
                q.p1 = 0.007;
                *q = q.tint(0.7);
                for x in [l + 0.035, r - 0.035] {
                    self.beam(mat::OLD_WOOD, v3(x, b, -0.24), v3(x, t, -0.24), 0.07, 0.09);
                }
                let open = if o.kind == Op::OpenDoor { 1.75 } else { 0.0 };
                let hinge = v3(l + 0.07, 0.0, -0.27);
                self.leaf(hinge, open, w - 0.14, b + 0.012, o.h - 0.03, st.paint, true);
                if o.kind == Op::OpenDoor {
                    self.lamp(v3(o.u, b + 1.2, -thick + 0.02), 9.0, Vec3::splat(w * o.h * 4.0), true, false);
                }
            }
            Op::Gate => {
                self.beam(mat::OLD_WOOD, v3(l - 0.3, t + 0.14, -0.12), v3(r + 0.3, t + 0.14, -0.12), 0.28, 0.28);
                for (s, x) in [(1.0f32, l + 0.02), (-1.0, r - 0.02)] {
                    let mut k = self.sub(v3(x, 0.0, -0.20), if s > 0.0 { 0.0 } else { PI });
                    let open = if k.rng.chance(0.4) { 0.5 } else { 0.0 };
                    k.leaf(Vec3::ZERO, open * s.max(0.0), w * 0.5 - 0.03, b + 0.03, o.h - 0.05, 9.0, false);
                }
            }
            Op::Arch => {
                // Voussoirs over the head of the opening.
                let rad = w * 0.5;
                let n = 11;
                for k in 0..n {
                    let a = PI * (k as f32 + 0.5) / n as f32;
                    let d = v3(cos(a), sin(a), 0.0);
                    let c = v3(o.u, t - rad, -0.15) + d * (rad + 0.02);
                    let q = self.bxr(mat::STONE, c, axes(d.cross(Vec3::Z), d), v3(rad * 0.142 * 1.02, 0.16, 0.18));
                    q.p0 = 0.014;
                    q.p1 = 0.006;
                    *q = q.tint(st.stone);
                }
                self.lamp(v3(o.u, b + 1.2, -thick + 0.02), 11.0, Vec3::splat(w * o.h * 3.5), true, false);
            }
        }
    }

    /// Plank door on strap hinges. The hinge line is at `p`; the leaf extends along +x.
    #[allow(clippy::too_many_arguments)]
    fn leaf(&mut self, p: Vec3, open: f32, w: f32, b: f32, h: f32, paint: f32, handle: bool) {
        let q = Quat::from_rotation_y(open);
        let n = ((w / 0.15).round() as i32).max(3);
        let pw = w / n as f32;
        let m = if paint > 1.0 { mat::OLD_WOOD } else { mat::PAINT };
        for k in 0..n {
            let c = p + q * v3(pw * (k as f32 + 0.5), b + h * 0.5, 0.0);
            let dy = self.rng.range(-0.006, 0.006);
            let r = self.bxr(m, c + Vec3::Y * dy, q, v3(pw * 0.5 - 0.0022, h * 0.5, 0.019));
            r.p0 = 0.004;
            *r = r.tint(paint);
        }
        for y in [b + 0.28, b + h - 0.30] {
            let r = self.bxr(m, p + q * v3(w * 0.5, y, -0.032), q, v3(w * 0.48, 0.055, 0.014));
            *r = r.tint(paint);
            self.bxr(mat::IRON, p + q * v3(w * 0.40, y, 0.0215), q, v3(w * 0.38, 0.020, 0.003));
            self.put(shape::CYL, mat::IRON, p + q * v3(0.0, y, 0.022), q, v3(0.012, 0.045, 0.012)).p0 = 1.0;
            for k in 0..6 {
                let x = 0.06 + (w * 0.72) * k as f32 / 5.0;
                let r = self.put(shape::LATHE, mat::IRON, p + q * v3(x, y, 0.0255), q, v3(0.0075, 0.0075, 0.005));
                r.p0 = 5.0;
            }
        }
        if handle {
            let c = p + q * v3(w - 0.09, b + 1.02, 0.0);
            self.bxr(mat::IRON, c + q * v3(0.0, 0.0, 0.021), q, v3(0.028, 0.065, 0.0025));
            self.put(
                shape::RING,
                mat::IRON,
                c + q * v3(0.0, -0.030, 0.034),
                q * Quat::from_rotation_x(1.45),
                v3(0.034, 0.0045, 0.0045),
            );
            self.bxr(mat::IRON, c + q * v3(0.0, -0.052, 0.024), q, v3(0.006, 0.010, 0.0012));
        }
    }

    fn flower(&mut self, p: Vec3) {
        let h = self.rng.range(0.07, 0.17);
        let lean = v3(self.rng.signed(), 0.0, self.rng.signed()) * 0.05;
        self.rod(mat::STRAW, p, p + lean + Vec3::Y * h, 0.0022).shape_mat = shape::CYL | mat::FOOD << 8 | 100 << 16;
        let t = [0.0, 0.9, 0.7][self.rng.below(3)];
        for k in 0..5 {
            let a = k as f32 * 1.257;
            let d = v3(cos(a), 0.45, sin(a));
            let r = self.put(
                shape::LATHE,
                mat::FOOD,
                p + lean + Vec3::Y * h + d * 0.012,
                along(d),
                v3(0.010, 0.0035, 0.010),
            );
            r.p0 = 5.0;
            *r = r.tint(t);
        }
        for k in 0..3 {
            let a = k as f32 * 2.1 + h * 30.0;
            let d = v3(cos(a), 0.5, sin(a));
            let r =
                self.put(shape::LATHE, mat::FOOD, p + Vec3::Y * h * 0.4 + d * 0.022, along(d), v3(0.011, 0.024, 0.003));
            r.p0 = 5.0;
            *r = r.tint(0.35);
        }
    }

    /// Two slopes along x. `half` is (half length, half span) of the walls below.
    fn roof(&mut self, half: Vec2, eave: f32, pitch: f32, slate: bool, over: f32) {
        let (sp, cp) = (sin(pitch), cos(pitch));
        let rise = half.y * sp / cp;
        let ridge = eave + rise + 0.10;
        let len = half.x + 0.28;
        self.beam(mat::OLD_WOOD, v3(-len, ridge - 0.18, 0.0), v3(len, ridge - 0.18, 0.0), 0.18, 0.22);
        let run = half.y + over;
        let sl = run / cp;
        for s in [-1.0f32, 1.0] {
            let down = v3(0.0, -sp, s * cp);
            let n = v3(0.0, cp, s * sp);
            let top = v3(0.0, ridge, 0.0);
            // Purlin at mid slope and wall plate.
            for f in [0.5f32, half.y / cp / sl] {
                let c = top + down * sl * f - n * 0.19;
                self.beam(mat::OLD_WOOD, c - Vec3::X * len, c + Vec3::X * len, 0.16, 0.16);
            }
            let nr = (2.0 * len / 0.62) as i32;
            for k in 0..=nr {
                let x = -len + 0.06 + (2.0 * len - 0.12) * k as f32 / nr as f32;
                let q = axes(Vec3::X, n);
                self.bxr(
                    mat::OLD_WOOD,
                    v3(x, 0.0, 0.0) + top + down * sl * 0.5 - n * 0.065,
                    q,
                    v3(0.045, 0.06, sl * 0.5),
                );
            }
            // Boards under the covering, laid along the ridge.
            let nb = (sl / 0.19).ceil() as i32;
            for k in 0..nb {
                let c = top + down * sl * (k as f32 + 0.5) / nb as f32 + n * 0.008;
                self.bxr(mat::OLD_WOOD, c, axes(Vec3::X, n), v3(len, 0.010, sl * 0.5 / nb as f32 - 0.002));
            }
            // x axis along the ridge so that z runs down the slope.
            let q = axes(n.cross(down), n);
            if slate {
                let (ex, hw) = (0.17, 0.135);
                let rows = (sl / ex).ceil() as i32;
                for r in 0..rows {
                    let d = sl + 0.05 - 0.21 - r as f32 * ex;
                    let mut x = -len - 0.03 + if r % 2 == 0 { 0.0 } else { -hw };
                    while x < len + 0.03 {
                        let w = hw * self.rng.range(0.75, 1.25);
                        let xc = (x + w).min(len + 0.03 - w * 0.3);
                        x += 2.0 * w + 0.004;
                        if self.rng.chance(0.004) {
                            continue;
                        }
                        let slip = if self.rng.chance(0.03) {
                            self.rng.range(0.01, 0.05)
                        } else {
                            self.rng.range(-0.008, 0.008)
                        };
                        let th = self.rng.range(0.006, 0.012);
                        let c = top + v3(xc, 0.0, 0.0) + down * (d.max(0.12) + slip) + n * (0.045 + th * 0.5);
                        let rot = q * Quat::from_rotation_x(0.050) * Quat::from_rotation_y(self.rng.signed() * 0.03);
                        let p = self.bxr(mat::SLATE, c, rot, v3(w, th, 0.205));
                        p.p0 = 0.004;
                        p.p1 = 0.005;
                    }
                }
            } else {
                let (ex, pitchx) = (0.31, 0.205);
                let rows = (sl / ex).ceil() as i32;
                let cols = (2.0 * len / pitchx).round() as i32;
                for r in 0..rows {
                    let d = sl + 0.05 - 0.205 - r as f32 * ex;
                    for c in 0..=cols {
                        let x = -len + 2.0 * len * c as f32 / cols as f32;
                        for cover in [false, true] {
                            let xx = if cover { x + pitchx * 0.5 } else { x };
                            if (cover && c == cols) || self.rng.chance(0.002) {
                                continue;
                            }
                            let j = self.rng.signed() * 0.008;
                            let lift = if cover { 0.062 } else { 0.090 };
                            let p0 = top + v3(xx, 0.0, 0.0) + down * (d.max(0.16) + j) + n * lift;
                            let rot =
                                q * Quat::from_rotation_x(0.035) * Quat::from_rotation_y(self.rng.signed() * 0.022);
                            let p = self.put(shape::TILE, mat::TERRACOTTA, p0, rot, v3(0.092, 0.060, 0.205));
                            p.p0 = if cover { 0.0 } else { -1.0 };
                        }
                    }
                }
            }
        }
        // Ridge tiles bedded in mortar.
        self.bx(mat::RENDER, v3(0.0, ridge + 0.055, 0.0), v3(len, 0.035, 0.07));
        let n = (2.0 * len / 0.34) as i32;
        for k in 0..n {
            let x = -len + (k as f32 + 0.5) * 2.0 * len / n as f32;
            let q = Quat::from_rotation_y(FRAC_PI_2) * Quat::from_rotation_x(0.02);
            let p = self.put(
                shape::TILE,
                if slate { mat::SLATE } else { mat::TERRACOTTA },
                v3(x, ridge + 0.055, 0.0),
                q,
                v3(0.125, 0.085, 0.205),
            );
            p.p0 = 0.0;
        }
        // Barge boards.
        for x in [-len - 0.012, len + 0.012] {
            for s in [-1.0f32, 1.0] {
                let a = v3(x, ridge - 0.02, 0.0);
                self.beam(mat::OLD_WOOD, a, a + v3(0.0, -sp * sl, s * cp * sl), 0.028, 0.17);
            }
        }
    }

    fn stack(&mut self, c: Vec3, half: Vec2, h: f32, tint: f32) {
        // Chimneys and pillars: a core and four faces of stones.
        self.bx(mat::RENDER, c + Vec3::Y * h * 0.5, v3(half.x - 0.05, h * 0.5, half.y - 0.05));
        let mut y = 0.0;
        while y < h - 0.05 {
            let ch = self.rng.range(0.11, 0.19).min(h - y);
            for s in 0..4 {
                let (l, d) = if s % 2 == 0 { (half.x, half.y) } else { (half.y, half.x) };
                let q = Quat::from_rotation_y(s as f32 * FRAC_PI_2);
                let mut x = -l;
                while x < l - 0.02 {
                    let mut w = self.rng.range(0.16, 0.34);
                    if l - x - w < 0.1 {
                        w = l - x;
                    }
                    let p = self.bxr(
                        mat::STONE,
                        c + q * v3(x + w * 0.5, 0.0, d - 0.05) + Vec3::Y * (y + ch * 0.5),
                        q,
                        v3(w * 0.5 - 0.005, ch * 0.5 - 0.005, 0.06),
                    );
                    p.p0 = 0.014;
                    p.p1 = 0.010;
                    *p = p.tint(tint);
                    x += w;
                }
            }
            y += ch;
        }
    }

    fn floor_boards(&mut self, hx: f32, hz: f32, y: f32, hole: Option<(Vec2, Vec2)>) {
        let n = (2.0 * hz / 0.19) as i32;
        for k in 0..n {
            let z = -hz + (k as f32 + 0.5) * 2.0 * hz / n as f32;
            let mut x = -hx;
            while x < hx - 0.02 {
                let mut l = self.rng.range(1.4, 3.2);
                if hx - x - l < 0.5 {
                    l = hx - x;
                }
                let (mut a, mut b) = (x, x + l);
                x += l;
                if let Some((lo, hi)) = hole
                    && z > lo.y
                    && z < hi.y
                {
                    if a >= lo.x {
                        continue;
                    }
                    b = b.min(lo.x);
                    a = a.min(b);
                    if b - a < 0.05 {
                        continue;
                    }
                }
                let dy = self.rng.range(-0.0015, 0.0015);
                let p = self.bx(
                    mat::WOOD,
                    v3((a + b) * 0.5, y - 0.014 + dy, z),
                    v3((b - a) * 0.5 - 0.0015, 0.014, hz / n as f32 - 0.0015),
                );
                p.p0 = 0.003;
                *p = p.tint(0.35);
                for e in [a + 0.05, b - 0.05] {
                    for s in [-0.05f32, 0.05] {
                        self.put(
                            shape::LATHE,
                            mat::IRON,
                            v3(e, y + dy + 0.0002, z + s),
                            Quat::IDENTITY,
                            v3(0.0035, 0.0012, 0.0035),
                        )
                        .p0 = 5.0;
                    }
                }
            }
        }
    }

    // Furniture. Each piece stands on y = 0 of a sub-frame.

    fn table(&mut self, l: f32, w: f32) {
        for k in 0..4 {
            let z = (k as f32 - 1.5) * w / 4.0;
            let p = self.bx(mat::WOOD, v3(0.0, 0.735, z), v3(l * 0.5, 0.018, w / 8.0 - 0.0015));
            *p = p.tint(0.5);
        }
        for x in [-1.0f32, 1.0] {
            for z in [-1.0f32, 1.0] {
                self.bx(mat::WOOD, v3(x * (l * 0.5 - 0.09), 0.36, z * (w * 0.5 - 0.09)), v3(0.034, 0.36, 0.034));
            }
            self.bx(mat::WOOD, v3(x * (l * 0.5 - 0.09), 0.665, 0.0), v3(0.014, 0.05, w * 0.5 - 0.12));
        }
        for z in [-1.0f32, 1.0] {
            self.bx(mat::WOOD, v3(0.0, 0.665, z * (w * 0.5 - 0.09)), v3(l * 0.5 - 0.12, 0.05, 0.014));
        }
        // Laid for a meal.
        let y = 0.753;
        let p = self.pot(mat::CERAMIC, 1.0, v3(0.12, y, 0.03), 0.075, 0.21);
        *p = p.tint(0.1);
        let p = self.pot(mat::CERAMIC, 2.0, v3(-0.28, y, 0.05), 0.13, 0.075);
        p.p1 = 0.7;
        *p = p.tint(0.6);
        for k in 0..6 {
            let a = k as f32 * 1.1;
            let r = if k == 5 { 0.0 } else { 0.055 };
            let t = self.rng.f() * 0.45;
            let p = self.pot(
                mat::FOOD,
                5.0,
                v3(-0.28 + cos(a) * r, y + if k == 5 { 0.075 } else { 0.035 }, 0.05 + sin(a) * r),
                0.033,
                0.062,
            );
            *p = p.tint(t);
        }
        for s in [-1.0f32, 1.0] {
            let x = s * l * 0.27;
            let zz = s * w * 0.27;
            let p = self.pot(mat::CERAMIC, 2.0, v3(x, y, zz), 0.105, 0.022);
            p.p1 = 0.5;
            *p = p.tint(0.7);
            self.rod(mat::WOOD, v3(x + 0.14, y + 0.006, zz - 0.09), v3(x + 0.15, y + 0.006, zz + 0.07), 0.005);
            self.pot(mat::WOOD, 2.0, v3(x + 0.147, y, zz + 0.075), 0.021, 0.012);
            let p = self.pot(mat::CERAMIC, 4.0, v3(x - 0.15, y, zz - 0.02), 0.036, 0.085);
            p.p1 = 0.7;
        }
        let p = self.put(
            shape::LATHE,
            mat::FOOD,
            v3(0.42, y + 0.05, -0.07),
            Quat::from_rotation_y(0.5),
            v3(0.15, 0.055, 0.09),
        );
        p.p0 = 5.0;
        *p = p.tint(0.7);
        self.candle(v3(-0.02, y, -0.12));
    }

    fn candle(&mut self, p: Vec3) {
        self.pot(mat::COPPER, 2.0, p, 0.055, 0.018).p1 = 0.6;
        let q = self.pot(mat::LAMP, 7.0, p + Vec3::Y * 0.010, 0.012, 0.12);
        *q = q.tint(0.03);
        self.rod(mat::IRON, p + Vec3::Y * 0.128, p + Vec3::Y * 0.139, 0.0012);
        let q = self.pot(mat::LAMP, 5.0, p + Vec3::Y * 0.134, 0.006, 0.032);
        *q = q.tint(1.0);
        self.lamp(p + Vec3::Y * 0.17, 5.0, v3(2.1, 1.05, 0.36) * 0.7, false, false);
    }

    fn chair(&mut self) {
        for x in [-0.19f32, 0.19] {
            self.beam(mat::WOOD, v3(x, 0.0, 0.18), v3(x, 0.44, 0.17), 0.032, 0.032);
            self.beam(mat::WOOD, v3(x, 0.0, -0.20), v3(x * 0.96, 0.92, -0.25), 0.032, 0.032);
            self.beam(mat::WOOD, v3(x, 0.20, 0.17), v3(x, 0.20, -0.20), 0.02, 0.02);
        }
        for (y, z) in [(0.62f32, -0.224f32), (0.74, -0.234), (0.86, -0.244)] {
            self.bx(mat::WOOD, v3(0.0, y, z), v3(0.18, 0.030, 0.008));
        }
        self.bx(mat::WOOD, v3(0.0, 0.17, 0.18), v3(0.18, 0.012, 0.010));
        // Rush seat, woven.
        for k in 0..13 {
            let z = -0.18 + 0.028 * k as f32;
            self.rod(mat::STRAW, v3(-0.205, 0.452, z), v3(0.205, 0.452, z), 0.0135);
        }
    }

    fn stool(&mut self) {
        self.put(shape::CYL, mat::WOOD, v3(0.0, 0.42, 0.0), Quat::IDENTITY, v3(0.16, 0.018, 0.16)).p0 = 1.0;
        for k in 0..3 {
            let a = k as f32 * 2.094;
            self.rod(mat::WOOD, v3(cos(a) * 0.17, 0.0, sin(a) * 0.17), v3(cos(a) * 0.09, 0.41, sin(a) * 0.09), 0.016);
        }
    }

    fn bed(&mut self, tint: f32) {
        for x in [-0.55f32, 0.55] {
            for (z, h) in [(-0.98f32, 0.95f32), (0.98, 0.62)] {
                self.bx(mat::WOOD, v3(x, h * 0.5, z), v3(0.036, h * 0.5, 0.036));
                self.pot(mat::WOOD, 5.0, v3(x, h - 0.01, z), 0.042, 0.08);
            }
            self.bx(mat::WOOD, v3(x, 0.34, 0.0), v3(0.016, 0.085, 0.95));
        }
        for k in 0..4 {
            self.bx(mat::WOOD, v3(0.0, 0.46 + 0.12 * k as f32, -0.98), v3(0.53, 0.052, 0.011));
        }
        self.bx(mat::WOOD, v3(0.0, 0.44, 0.98), v3(0.53, 0.10, 0.011));
        let p = self.bx(mat::CLOTH, v3(0.0, 0.47, 0.0), v3(0.52, 0.085, 0.95));
        p.p0 = 0.06;
        *p = p.tint(0.35);
        let p = self.bx(mat::CLOTH, v3(0.0, 0.535, 0.20), v3(0.555, 0.055, 0.74));
        p.p0 = 0.05;
        p.p1 = 0.030;
        *p = p.tint(tint);
        let p = self.bxr(mat::CLOTH, v3(0.0, 0.60, -0.76), Quat::from_rotation_x(-0.22), v3(0.33, 0.065, 0.17));
        p.p0 = 0.06;
        p.p1 = 0.020;
        *p = p.tint(0.35);
    }

    fn shelf(&mut self, w: f32, h: f32) {
        for x in [-w * 0.5, w * 0.5] {
            self.bx(mat::WOOD, v3(x, h * 0.5, 0.0), v3(0.013, h * 0.5, 0.15));
        }
        let n = (h / 0.36) as i32;
        for k in 0..=n {
            let y = 0.08 + (h - 0.1) * k as f32 / n as f32;
            self.bx(mat::WOOD, v3(0.0, y, 0.0), v3(w * 0.5, 0.011, 0.15));
            if k == n {
                break;
            }
            let mut x = -w * 0.5 + 0.05;
            let books = self.rng.chance(0.3);
            while x < w * 0.5 - 0.09 {
                if books && self.rng.chance(0.93) {
                    let (t, bh) = (self.rng.range(0.012, 0.030), self.rng.range(0.10, 0.135));
                    let lean = if self.rng.chance(0.1) { 0.15 } else { 0.0 };
                    self.bxr(
                        mat::BOOK,
                        v3(x + t, y + 0.011 + bh, 0.03),
                        Quat::from_rotation_z(lean) * Quat::from_rotation_y(-FRAC_PI_2),
                        v3(0.085, bh, t * 0.96),
                    );
                    x += 2.0 * t + 0.001;
                } else {
                    let r = self.rng.range(0.035, 0.075);
                    let hh = self.rng.range(0.10, 0.25);
                    let kind = [0.0f32, 1.0, 1.0, 2.0, 3.0, 4.0][self.rng.below(6)];
                    let t = self.rng.f();
                    let z = self.rng.signed() * 0.03;
                    let m = if self.rng.chance(0.12) { mat::COPPER } else { mat::CERAMIC };
                    let p = self.pot(m, kind, v3(x + r, y + 0.011, z), r, if kind == 2.0 { r * 0.9 } else { hh });
                    p.p1 = if kind == 3.0 { 0.0 } else { 0.35 };
                    *p = p.tint(t);
                    x += 2.0 * r + 0.02;
                }
            }
        }
        for k in 0..4 {
            self.bx(mat::WOOD, v3((k as f32 - 1.5) * w / 4.0, h * 0.5, -0.145), v3(w / 8.0 - 0.001, h * 0.5, 0.007));
        }
    }

    fn chest(&mut self) {
        self.bx(mat::WOOD, v3(0.0, 0.24, 0.0), v3(0.46, 0.20, 0.23));
        self.bx(mat::WOOD, v3(0.0, 0.47, 0.0), v3(0.48, 0.028, 0.25));
        for x in [-0.30f32, 0.30] {
            self.bx(mat::IRON, v3(x, 0.25, 0.0), v3(0.020, 0.205, 0.234));
            self.bx(mat::IRON, v3(x, 0.47, 0.0), v3(0.020, 0.031, 0.254));
        }
        self.bx(mat::IRON, v3(0.0, 0.40, 0.234), v3(0.045, 0.055, 0.004));
        self.bx(mat::WOOD, v3(-0.36, 0.02, 0.0), v3(0.05, 0.02, 0.22));
        self.bx(mat::WOOD, v3(0.36, 0.02, 0.0), v3(0.05, 0.02, 0.22));
    }

    /// Open hearth against a wall behind (-z).
    fn hearth(&mut self, up: f32) {
        for x in [-0.72f32, 0.72] {
            self.stack(v3(x, 0.0, 0.26), Vec2::new(0.15, 0.30), 1.25, 0.4);
        }
        let p = self.bx(mat::STONE, v3(0.0, 0.045, 0.40), v3(0.95, 0.055, 0.50));
        p.p1 = 0.008;
        self.beam(mat::WOOD, v3(-0.98, 1.36, 0.36), v3(0.98, 1.36, 0.36), 0.44, 0.17);
        for k in 0..8 {
            let t = k as f32 / 8.0;
            let y = 1.45 + (up - 1.45) * t;
            let p = self.bx(
                mat::RENDER,
                v3(0.0, y + (up - 1.45) / 16.0, 0.24 - 0.05 * t),
                v3(0.82 - 0.36 * t, (up - 1.45) / 16.0, 0.27 - 0.08 * t),
            );
            p.p0 = 0.0;
            *p = p.tint(0.75);
        }
        self.bx(mat::IRON, v3(0.0, 0.62, 0.015), v3(0.40, 0.34, 0.012));
        for k in 0..5 {
            let y = 0.15 + 0.07 * (k / 3) as f32;
            let z = 0.18 + 0.10 * (k % 3) as f32;
            let yaw = self.rng.signed() * 0.25;
            let p = self.put(
                shape::CYL,
                mat::BARK,
                v3(0.02 * k as f32, y, z),
                Quat::from_rotation_y(yaw) * Quat::from_rotation_z(FRAC_PI_2),
                v3(0.042, 0.30, 0.042),
            );
            p.p0 = 0.9;
            p.p1 = 0.02;
        }
        for _ in 0..34 {
            let q = v3(self.rng.signed() * 0.30, 0.112, 0.25 + self.rng.signed() * 0.15);
            let s = self.rng.range(0.012, 0.032);
            let glow = self.rng.f() * 0.5;
            let p = self.put(shape::ROCK, mat::FIRE, q, Quat::IDENTITY, Vec3::splat(s));
            p.p0 = 0.8;
            *p = p.tint(glow);
        }
        for k in 0..7 {
            let h = self.rng.range(0.14, 0.36);
            let q = v3((k as f32 - 3.0) * 0.065, 0.17, 0.25 + self.rng.signed() * 0.06);
            let p = self.pot(mat::FIRE, 6.0, q, 0.042, h);
            *p = p.tint(1.0);
        }
        // Crane and pot.
        self.rod(mat::IRON, v3(-0.52, 0.10, 0.10), v3(-0.52, 1.10, 0.10), 0.011);
        self.rod(mat::IRON, v3(-0.52, 1.06, 0.10), v3(0.05, 1.06, 0.26), 0.009);
        self.rod(mat::IRON, v3(0.05, 1.06, 0.26), v3(0.05, 0.78, 0.26), 0.004);
        self.pot(mat::IRON, 1.0, v3(0.05, 0.50, 0.26), 0.13, 0.22).p1 = 0.5;
        self.put(
            shape::RING,
            mat::IRON,
            v3(0.05, 0.70, 0.26),
            Quat::from_rotation_x(FRAC_PI_2),
            v3(0.115, 0.004, 0.004),
        );
        self.lamp(v3(0.0, 0.62, 0.75), 7.5, v3(6.5, 2.5, 0.70), false, false);
        for k in 0..3 {
            let x = -0.7 + 0.7 * k as f32;
            let t = self.rng.f();
            let p = self.pot(mat::CERAMIC, [1.0f32, 3.0, 4.0][k], v3(x, 1.445, 0.36), 0.05, 0.16);
            *p = p.tint(t);
        }
    }

    fn barrel(&mut self) {
        let (r, h) = (0.30, 0.82);
        for k in 0..18 {
            let a = k as f32 / 18.0 * TAU;
            // Staves: two straight pieces suggest the belly.
            for s in [0.0f32, 1.0] {
                let rr = |t: f32| r * (0.80 + 0.20 * sin(PI * t));
                let (t0, t1) = (0.5 * s, 0.5 * s + 0.5);
                let d = v3(cos(a), 0.0, sin(a));
                let (p, q) = (d * rr(t0) + Vec3::Y * h * t0, d * rr(t1) + Vec3::Y * h * t1);
                let y = (q - p).normalize();
                self.bxr(
                    mat::OLD_WOOD,
                    (p + q) * 0.5,
                    axes(y.cross(d), y),
                    v3(0.0505, (q - p).length() * 0.5 + 0.004, 0.012),
                );
            }
        }
        for t in [0.06f32, 0.26, 0.74, 0.94] {
            let rr = r * (0.80 + 0.20 * sin(PI * t)) + 0.013;
            self.put(shape::RING, mat::IRON, v3(0.0, h * t, 0.0), Quat::IDENTITY, v3(rr, 0.022, 0.0035));
        }
        self.put(shape::CYL, mat::OLD_WOOD, v3(0.0, h - 0.05, 0.0), Quat::IDENTITY, v3(r * 0.80, 0.012, r * 0.80)).p0 =
            1.0;
    }

    fn bucket(&mut self) {
        self.pot(mat::OLD_WOOD, 4.0, Vec3::ZERO, 0.15, 0.28).p1 = 0.8;
        for y in [0.06f32, 0.22] {
            self.put(shape::RING, mat::IRON, v3(0.0, y, 0.0), Quat::IDENTITY, v3(0.118 + 0.12 * y, 0.010, 0.0025));
        }
        self.put(shape::RING, mat::IRON, v3(0.0, 0.27, 0.0), Quat::from_rotation_x(1.2), v3(0.148, 0.003, 0.003));
    }

    fn woodpile(&mut self, l: f32, h: f32) {
        let mut y = 0.07;
        let mut row = 0;
        while y < h {
            let mut x = -l * 0.5 + if row % 2 == 0 { 0.0 } else { 0.07 };
            while x < l * 0.5 {
                let r = self.rng.range(0.050, 0.082);
                let z = self.rng.signed() * 0.03;
                let q = Quat::from_rotation_x(FRAC_PI_2) * Quat::from_rotation_y(self.rng.f() * TAU);
                if self.rng.chance(0.45) {
                    // Split logs show their pale heart.
                    let p = self.bxr(mat::OLD_WOOD, v3(x + r, y, z), q, v3(r * 0.86, 0.23, r * 0.62));
                    p.p0 = 0.012;
                    p.p1 = 0.008;
                } else {
                    let p = self.put(shape::CYL, mat::BARK, v3(x + r, y, z), q, v3(r, 0.23, r));
                    p.p0 = 0.95;
                    for s in [-1.0f32, 1.0] {
                        self.put(
                            shape::CYL,
                            mat::WOOD,
                            v3(x + r, y, z + s * 0.2305),
                            q,
                            v3(r * 0.90, 0.0015, r * 0.90),
                        )
                        .p0 = 1.0;
                    }
                }
                x += 2.0 * r + 0.004;
            }
            y += 0.122;
            row += 1;
        }
        for x in [-l * 0.5 - 0.06, l * 0.5 + 0.10] {
            self.beam(mat::OLD_WOOD, v3(x, -0.2, 0.0), v3(x, h + 0.15, 0.0), 0.07, 0.07);
        }
    }

    fn bench(&mut self, l: f32) {
        let p = self.bx(mat::OLD_WOOD, v3(0.0, 0.44, 0.0), v3(l * 0.5, 0.030, 0.17));
        p.p0 = 0.012;
        p.p1 = 0.006;
        for x in [-l * 0.36, l * 0.36] {
            let p = self.bx(mat::STONE, v3(x, 0.19, 0.0), v3(0.09, 0.225, 0.14));
            p.p0 = 0.02;
            p.p1 = 0.014;
        }
    }

    fn wheel(&mut self, r: f32, w: f32) {
        // Lies in the xy plane.
        let q = Quat::from_rotation_x(FRAC_PI_2);
        self.put(shape::RING, mat::OLD_WOOD, Vec3::ZERO, q, v3(r - 0.035, w, 0.035));
        self.put(shape::RING, mat::IRON, Vec3::ZERO, q, v3(r + 0.003, w * 0.95, 0.004));
        self.put(shape::CYL, mat::OLD_WOOD, Vec3::ZERO, q, v3(0.095, w * 2.4, 0.095)).p0 = 0.85;
        for k in 0..12 {
            let a = k as f32 * FRAC_PI_6;
            let d = v3(cos(a), sin(a), 0.0);
            self.rod(mat::OLD_WOOD, d * 0.08, d * (r - 0.04), 0.019);
        }
    }

    fn cart(&mut self) {
        for z in [-0.72f32, 0.72] {
            let mut k = self.sub(v3(0.0, 0.62, z), 0.0);
            k.wheel(0.62, 0.032);
        }
        self.rod(mat::OLD_WOOD, v3(0.0, 0.62, -0.72), v3(0.0, 0.62, 0.72), 0.045);
        for k in 0..7 {
            self.bx(mat::OLD_WOOD, v3(0.0, 0.78, -0.51 + 0.17 * k as f32), v3(1.15, 0.016, 0.082));
        }
        for z in [-0.56f32, 0.56] {
            for y in [0.92f32, 1.12] {
                self.bx(mat::OLD_WOOD, v3(0.0, y, z), v3(1.15, 0.07, 0.012));
            }
            for x in [-1.05f32, 0.0, 1.05] {
                self.bx(mat::OLD_WOOD, v3(x, 0.97, z * 1.04), v3(0.03, 0.24, 0.022));
            }
            self.beam(mat::OLD_WOOD, v3(-1.1, 0.72, z * 0.8), v3(-2.9, 0.28, z * 0.62), 0.07, 0.07);
        }
        for _ in 0..90 {
            let p = v3(self.rng.signed() * 1.0, 0.82 + self.rng.f() * 0.42, self.rng.signed() * 0.48);
            let d = v3(self.rng.signed(), self.rng.signed() * 0.4, self.rng.signed());
            self.straw(p, d);
        }
        self.put(shape::ROCK, mat::STRAW, v3(0.1, 0.98, 0.0), Quat::IDENTITY, v3(1.0, 0.30, 0.50)).p0 = 0.6;
    }
    fn straw(&mut self, p: Vec3, d: Vec3) {
        let l = self.rng.range(0.10, 0.26);
        self.put(shape::CYL, mat::STRAW, p, along(d + Vec3::splat(0.001)), v3(0.0022, l, 0.0022)).p0 = 0.8;
    }

    fn tools(&mut self) {
        // Leaning on the wall behind (-z).
        let lean = |x: f32, h: f32| (v3(x, 0.0, 0.32), v3(x + 0.05, h, 0.03));
        let (a, b) = lean(0.0, 1.45);
        self.rod(mat::WOOD, a + Vec3::Y * 0.28, b, 0.015);
        self.bxr(mat::IRON, a + v3(0.0, 0.16, -0.03), Quat::from_rotation_x(-0.2), v3(0.10, 0.15, 0.004));
        let (a, b) = lean(0.30, 1.6);
        self.rod(mat::WOOD, a, b, 0.014);
        self.bx(mat::WOOD, b + v3(0.0, 0.0, 0.03), v3(0.22, 0.018, 0.018));
        for k in 0..9 {
            self.rod(
                mat::WOOD,
                b + v3(-0.20 + 0.05 * k as f32, 0.0, 0.04),
                b + v3(-0.20 + 0.05 * k as f32, 0.01, 0.12),
                0.005,
            );
        }
        let (a, b) = lean(0.62, 1.35);
        self.rod(mat::WOOD, a + Vec3::Y * 0.32, b, 0.012);
        for k in 0..46 {
            let t = k as f32 * 2.4;
            let d = v3(cos(t), 0.0, sin(t)) * 0.055 * (k as f32 / 46.0).sqrt();
            self.rod(mat::STRAW, a + v3(0.0, 0.36, -0.06) + d * 0.35, a + d * 1.2, 0.0022);
        }
    }

    fn sack(&mut self) {
        let p = self.pot(mat::CLOTH, 0.0, Vec3::ZERO, 0.24, 0.56);
        *p = p.tint(0.35);
        let p = self.pot(mat::CLOTH, 5.0, v3(0.0, 0.50, 0.0), 0.09, 0.16);
        *p = p.tint(0.35);
        self.put(shape::RING, mat::STRAW, v3(0.0, 0.555, 0.0), Quat::IDENTITY, v3(0.078, 0.009, 0.009));
    }

    fn lantern(&mut self, p: Vec3) {
        // On an iron bracket; the wall is behind (-z).
        self.rod(mat::IRON, p + v3(0.0, 0.32, -0.30), p + v3(0.0, 0.32, 0.02), 0.010);
        self.rod(mat::IRON, p + v3(0.0, 0.10, -0.30), p + v3(0.0, 0.31, -0.06), 0.007);
        for (x, z) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            self.rod(mat::IRON, p + v3(x * 0.06, 0.0, z * 0.06), p + v3(x * 0.06, 0.20, z * 0.06), 0.004);
        }
        self.bx(mat::IRON, p, v3(0.075, 0.008, 0.075));
        self.pot(mat::IRON, 6.0, p + Vec3::Y * 0.20, 0.10, 0.10);
        let q = self.pot(mat::LAMP, 5.0, p + Vec3::Y * 0.02, 0.020, 0.085);
        *q = q.tint(1.0);
        self.lamp(p + v3(0.0, 0.06, 0.12), 10.0, v3(5.0, 2.6, 0.95), false, true);
    }

    fn stairs(&mut self, a: Vec3, dir: Vec3, rise: f32, run: f32, w: f32) {
        let n = (rise / 0.21).round() as i32;
        let side = dir.cross(Vec3::Y);
        let q = axes(side, Vec3::Y);
        for k in 0..n {
            let c = a + dir * run * (k as f32 + 0.5) / n as f32 + Vec3::Y * rise * (k + 1) as f32 / n as f32;
            self.bxr(mat::WOOD, c - Vec3::Y * 0.018, q, v3(w * 0.5, 0.018, run / n as f32 * 0.5 + 0.02));
            let half =
                if dir.x.abs() > 0.5 { (run / n as f32 * 0.5, w * 0.5) } else { (w * 0.5, run / n as f32 * 0.5) };
            self.slab(c, half.0, half.1);
        }
        for s in [-1.0f32, 1.0] {
            let o = a + side * s * w * 0.5;
            self.beam(mat::WOOD, o - Vec3::Y * 0.02, o + dir * run + Vec3::Y * (rise - 0.04), 0.035, 0.20);
        }
    }
}

fn windows(rng: &mut Rng, len: f32, v: f32, skip: Option<(f32, f32)>, density: f32) -> Vec<Opening> {
    let n = ((len - 1.6) / 2.3).floor().max(1.0) as i32;
    (0..n)
        .filter_map(|k| {
            let u = len * (k as f32 + 0.5) / n as f32 + rng.signed() * 0.18;
            let w = rng.range(0.68, 0.92);
            if skip.is_some_and(|(d, dw)| (u - d).abs() < (dw + w) * 0.5 + 0.55)
                || !rng.chance(density)
                || u < 1.0
                || u > len - 1.0
            {
                return None;
            }
            Some(Opening { u, v, w, h: w * rng.range(1.2, 1.42), kind: Op::Window })
        })
        .collect()
}

/// `roof` gives the height of the covering above a point of the lot frame.
fn mark_indoor(maps: &mut Maps, l: &Lot, inset: f32, roof: &dyn Fn(Vec2) -> f32) {
    let r = l.half.length() + 1.0;
    let uv =
        |x: f32| ((x + crate::terrain::HALF) / crate::terrain::STEP + 0.5) / crate::terrain::N as f32 * INDOOR_N as f32;
    let (x0, x1) = (uv(l.centre.x - r) as i32, uv(l.centre.x + r) as i32);
    let (y0, y1) = (uv(l.centre.y - r) as i32, uv(l.centre.y + r) as i32);
    for y in y0..=y1 {
        for x in x0..=x1 {
            if x < 0 || y < 0 || x >= INDOOR_N as i32 || y >= INDOOR_N as i32 {
                continue;
            }
            let i = y as usize * INDOOR_N + x as usize;
            let v = l.to_local(Maps::indoor_pos(i));
            let q = v.abs() - l.half;
            if q.max_element() < -inset {
                maps.indoor[i] = [1.0, roof(v)];
            } else if q.max_element() < 1.1 && maps.indoor[i][0] < 0.5 {
                maps.indoor[i][1] = maps.indoor[i][1].max(roof(v));
            }
        }
    }
}

fn house(k: &mut Kit, l: &Lot, plan: &Plan, maps: &mut Maps) {
    let (hx, hz) = (l.half.x, l.half.y);
    let t = 0.48;
    let barn = l.kind == Kind::Barn;
    let style = k.rng.f();
    let st = WallStyle {
        bare: if l.kind != Kind::House || style < 0.5 {
            1.0
        } else if style < 0.8 {
            0.42
        } else {
            0.16
        },
        render: k.rng.f(),
        stone: k.rng.f(),
        size: k.rng.range(0.88, 1.18),
        paint: k.rng.f(),
        shutters: !barn,
    };
    let slate = if k.rng.chance(0.12) { !plan.slate } else { plan.slate };
    let pitch = if slate { k.rng.range(0.70, 0.86) } else { k.rng.range(0.40, 0.50) };
    let sh = 2.45;
    let wall = sh * l.storeys as f32 + if barn { 1.2 } else { 0.55 };
    // A ridge along the street, except on deep narrow houses.
    let turned = hz > hx * 1.08;
    let (rl, rs) = if turned { (hz, hx) } else { (hx, hz) };
    let gable = |u: f32| wall + (rs - (u - rs).abs()) * sin(pitch) / cos(pitch);
    let flat = |_: f32| wall;
    let base = if l.kind == Kind::Mill { -3.0 } else { -0.9 };
    let door_u = if barn { hx } else { 2.0 * hx * k.rng.range(0.34, 0.66) };
    for side in 0..4 {
        let len = if side % 2 == 0 { 2.0 * hx } else { 2.0 * hz };
        let is_gable = (side % 2 == 1) != turned;
        let mut ops = vec![];
        if side == 0 {
            if barn {
                ops.push(Opening { u: door_u, v: 0.0, w: 2.5, h: 2.5, kind: Op::Gate });
            } else {
                ops.push(Opening {
                    u: door_u,
                    v: 0.0,
                    w: 0.98,
                    h: 2.02,
                    kind: if l.open { Op::OpenDoor } else { Op::Door },
                });
            }
        }
        for s in 0..l.storeys {
            let dens = [0.95, 0.35, 0.55, 0.35][side as usize] * if barn { 0.2 } else { 1.0 };
            let skip = (side == 0 && s == 0).then_some((door_u, if barn { 2.5 } else { 1.0 }));
            ops.extend(windows(&mut k.rng, len, s as f32 * sh + 0.95, skip, dens));
        }
        if is_gable && (gable(rs) - wall) > 1.3 {
            ops.push(Opening { u: len * 0.5, v: wall + 0.25, w: 0.42, h: 0.55, kind: Op::Slit });
        }
        let yaw = side as f32 * FRAC_PI_2;
        let corner = [v3(-hx, 0.0, hz), v3(hx, 0.0, hz), v3(hx, 0.0, -hz), v3(-hx, 0.0, -hz)][side as usize];
        let mut w = k.sub(corner, yaw);
        let top: &dyn Fn(f32) -> f32 = if is_gable { &gable } else { &flat };
        w.wall(len, base, top, t, &ops, &st, true, !is_gable);
    }
    {
        let mut r = k.sub(Vec3::ZERO, if turned { FRAC_PI_2 } else { 0.0 });
        r.roof(Vec2::new(rl, rs), wall - 0.02, pitch, slate, 0.42);
    }
    let ridge = wall + rs * sin(pitch) / cos(pitch);
    let tan = sin(pitch) / cos(pitch);
    mark_indoor(maps, l, 0.25, &|v| l.floor + ridge + 0.04 - tan * if turned { v.x.abs() } else { v.y.abs() });
    if !barn {
        // Chimney over the hearth, on the left gable or wall.
        let c = if turned { v3(-hx + 0.75, 0.0, -hz + 0.62) } else { v3(-hx + 0.62, 0.0, 0.0) };
        let dist = if turned { hx - 0.75 } else { 0.0 };
        let y = ridge - dist * sin(pitch) / cos(pitch) - 0.35;
        k.stack(c + Vec3::Y * y, Vec2::new(0.30, 0.36), 1.25, st.stone);
        let p = k.bx(mat::STONE, c + Vec3::Y * (y + 1.28), v3(0.38, 0.035, 0.44));
        p.p1 = 0.008;
        for s in [-0.14f32, 0.14] {
            k.pot(mat::TERRACOTTA, 7.0, c + v3(0.0, y + 1.31, s), 0.085, 0.24).p1 = 0.5;
        }
    }
    let (ix, iz) = (hx - t, hz - t);
    if l.open {
        interior(k, l, ix, iz, sh, wall);
    } else {
        k.bx(mat::EARTH, v3(0.0, -0.03, 0.0), v3(ix, 0.03, iz));
    }
    k.slab(Vec3::ZERO, hx, hz);
    dress(k, l, hx, hz, door_u - hx, barn);
}

fn interior(k: &mut Kit, l: &Lot, ix: f32, iz: f32, sh: f32, wall: f32) {
    k.floor_boards(ix, iz, 0.0, None);
    let two = l.storeys > 1;
    let hole = (Vec2::new(ix - 2.35, -iz - 0.1), Vec2::new(ix + 0.1, -iz + 0.88));
    if two {
        k.floor_boards(ix, iz, sh, Some(hole));
        let z = iz - 0.45;
        let hz = (2.0 * iz - 0.9) * 0.5;
        k.slab(v3(0.0, sh, iz - hz), ix, hz);
        k.slab(v3(-1.2, sh, -z), ix - 1.2, 0.45);
        k.stairs(v3(ix - 0.12, 0.0, -iz + 0.44), -Vec3::X, sh, 2.25, 0.74);
        // Balustrade around the stairwell.
        for j in 0..9 {
            let x = ix - 2.3 + 0.27 * j as f32;
            k.rod(mat::WOOD, v3(x, sh, -iz + 0.92), v3(x, sh + 0.86, -iz + 0.92), 0.013);
        }
        k.beam(mat::WOOD, v3(ix - 2.35, sh + 0.88, -iz + 0.92), v3(ix, sh + 0.88, -iz + 0.92), 0.055, 0.045);
    }
    let n = (2.0 * ix / 0.75) as i32;
    for f in 0..if two { 2 } else { 1 } {
        let y = if two && f == 0 { sh - 0.03 } else { wall - 0.05 };
        for j in 0..=n {
            let x = -ix + 0.1 + (2.0 * ix - 0.2) * j as f32 / n as f32;
            let short = two && f == 0 && x > ix - 2.4;
            k.beam(
                mat::OLD_WOOD,
                v3(x, y - 0.085, if short { -iz + 0.90 } else { -iz }),
                v3(x, y - 0.085, iz),
                0.11,
                0.15,
            );
        }
    }
    {
        let mut h = k.sub(v3(-ix, 0.0, 0.0), FRAC_PI_2);
        h.hearth(wall - 0.1);
    }
    let kind = k.rng.below(3);
    {
        let mut s = k.sub(v3(0.35, 0.0, 0.25 * iz), k_yaw(kind));
        s.table(1.7, 0.82);
        for (x, z, r) in [(-0.45f32, 0.62f32, 3.05f32), (0.42, 0.60, 3.25), (-0.40, -0.63, 0.1), (0.48, -0.60, -0.15)] {
            let mut c = s.sub(v3(x, 0.0, z), r);
            c.chair();
        }
    }
    {
        let w = 1.25f32.min(2.0 * iz - 1.0);
        let mut s = k.sub(v3(ix - 0.17, 0.0, 0.55), -FRAC_PI_2);
        s.shelf(w, 1.85);
    }
    {
        let mut s = k.sub(v3(-ix + 0.50, 0.0, iz - 0.62), 0.4);
        s.stool();
    }
    {
        let mut s = k.sub(v3(-ix * 0.45, 0.0, -iz + 0.27), 0.0);
        s.chest();
        s.pot(mat::COPPER, 2.0, v3(-0.2, 0.498, 0.02), 0.13, 0.09).p1 = 0.7;
    }
    if two {
        let mut u = k.sub(v3(0.0, sh, 0.0), 0.0);
        let tint = u.rng.f();
        {
            let mut b = u.sub(v3(-ix + 1.55, 0.0, iz - 1.08), 0.0);
            b.bed(tint);
        }
        {
            let mut b = u.sub(v3(ix - 0.30, 0.0, 0.6), -FRAC_PI_2);
            b.chest();
        }
        {
            let mut b = u.sub(v3(-ix + 0.75, 0.0, iz - 0.4), 0.0);
            b.stool();
            b.candle(v3(0.0, 0.438, 0.0));
        }
        rug(&mut u, v3(0.6, 0.0, 0.1), 0.95, 0.62);
    } else {
        let mut b = k.sub(v3(ix - 0.65, 0.0, -iz + 1.1), 0.0);
        let tint = b.rng.f();
        b.bed(tint);
    }
    rug(k, v3(-ix + 1.65, 0.0, 0.0), 0.55, 0.8);
    // Garlic, onions and herbs hang from the beams.
    for j in 0..5 {
        let x = -ix + 0.8 + 0.5 * j as f32;
        let y = if two { sh - 0.20 } else { wall - 0.22 };
        k.rod(mat::STRAW, v3(x, y, iz - 0.5), v3(x, y - 0.30, iz - 0.5), 0.003);
        for m in 0..7 {
            let a = m as f32 * 2.2;
            let p = k.pot(
                mat::FOOD,
                5.0,
                v3(x + 0.028 * cos(a), y - 0.12 - 0.035 * m as f32, iz - 0.5 + 0.028 * sin(a)),
                0.024,
                0.046,
            );
            *p = p.tint(if j % 2 == 0 { 0.68 } else { 0.9 });
        }
    }
}
fn k_yaw(kind: usize) -> f32 {
    [0.06, -0.10, 0.02][kind]
}
fn rug(k: &mut Kit, p: Vec3, hx: f32, hz: f32) {
    let t = k.rng.f();
    let q = k.bx(mat::CLOTH, p + Vec3::Y * 0.006, v3(hx, 0.006, hz));
    q.p0 = 0.004;
    *q = q.tint(t);
    for s in [-1.0f32, 1.0] {
        for j in 0..(hz * 50.0) as i32 {
            let z = p.z - hz + 0.02 * j as f32 * 2.0;
            if z > p.z + hz {
                break;
            }
            let e = k.rng.signed() * 0.01;
            k.rod(mat::STRAW, v3(p.x + s * hx, p.y + 0.004, z), v3(p.x + s * (hx + 0.05), p.y + 0.003, z + e), 0.0018);
        }
    }
}

/// Signs of life around the walls.
fn dress(k: &mut Kit, l: &Lot, hx: f32, hz: f32, door: f32, barn: bool) {
    let y = -0.16;
    if barn {
        let mut s = k.sub(v3(-hx + 0.9, y, hz + 0.10), 0.0);
        s.tools();
        if l.seed % 2 == 0 {
            let mut c = k.sub(v3(hx * 0.45, y, hz + 1.5), 0.25);
            c.cart();
        }
        let mut b = k.sub(v3(hx + 0.65, y, 0.2), 0.9);
        for j in 0..4 {
            let q = v3(0.0, 0.24 + 0.46 * (j / 3) as f32, -0.62 + 0.6 * (j % 3) as f32);
            let p = b.bx(mat::STRAW, q, v3(0.42, 0.22, 0.28));
            p.p0 = 0.05;
            p.p1 = 0.04;
        }
        for _ in 0..70 {
            let (x, z) = (b.rng.signed() * 0.9, b.rng.signed() * 1.1);
            let d = v3(b.rng.signed(), 0.05, b.rng.signed());
            b.straw(v3(x, 0.012, z), d);
        }
        return;
    }
    if l.open && !k.out.places.contains_key("macro") {
        let w = |p: Vec3| k.o + k.r * p;
        let place = Place { pos: w(v3(door - 0.70, 1.16, hz + 0.27)), look: w(v3(door - 0.47, 1.02, hz - 0.08)) };
        k.out.places.insert("macro", place);
    }
    let s = if door > 0.0 { -1.0 } else { 1.0 };
    let spot = v3(door + s * 1.55, y, hz + 0.32);
    match l.seed % 5 {
        0 => k.sub(spot, 0.0).bench(1.3),
        1 => {
            k.sub(spot, 0.3).barrel();
            k.sub(spot + v3(s * 0.55, 0.0, 0.12), 0.7).bucket();
        }
        2 => k.sub(spot - Vec3::Z * 0.22, 0.0).tools(),
        3 => {
            for j in 0..3 {
                let r = 0.12 + 0.03 * j as f32;
                let c = spot + v3(s * 0.38 * j as f32, 0.0, 0.0);
                k.pot(mat::TERRACOTTA, 4.0, c, r, r * 1.7).p1 = 0.12;
                for _ in 0..8 {
                    let d = v3(k.rng.signed() * r * 0.6, r * 1.5, k.rng.signed() * r * 0.6);
                    k.flower(c + d);
                }
            }
        }
        _ => {
            k.sub(spot, 0.0).bench(1.1);
            k.pot(mat::CERAMIC, 1.0, spot + v3(0.3, 0.47, 0.0), 0.06, 0.17);
        }
    }
    if l.seed % 3 != 1 {
        let len = (2.0 * hz - 1.2).min(3.2);
        let mut w = k.sub(v3(hx + 0.32, y, 0.0), FRAC_PI_2);
        w.woodpile(len, 1.05);
    }
    if l.seed % 2 == 0 {
        k.lantern(v3(door + s * 0.95, 1.95, hz + 0.34));
    }
}

fn church(k: &mut Kit, l: &Lot, plan: &Plan, maps: &mut Maps) {
    let (hx, hz) = (l.half.x, l.half.y);
    let tower = 4.0;
    let st = WallStyle { bare: 1.0, render: 0.7, stone: 0.2, size: 1.15, paint: 0.9, shutters: false };
    let wall = 5.2;
    let pitch: f32 = if plan.slate { 0.86 } else { 0.62 };
    // Nave: from the front to the tower.
    let nz = (2.0 * hz - tower) * 0.5;
    let zc = hz - nz;
    let gable = |u: f32| wall + (hx - (u - hx).abs()) * sin(pitch) / cos(pitch);
    let flat = |_: f32| wall;
    let bays = 3;
    for side in 0..4 {
        let len = if side % 2 == 0 { 2.0 * hx } else { 2.0 * nz };
        let mut ops = vec![];
        if side == 0 {
            ops.push(Opening { u: hx, v: 0.0, w: 1.7, h: 2.9, kind: Op::Arch });
            ops.push(Opening { u: hx, v: 4.1, w: 0.9, h: 1.3, kind: Op::Window });
        } else if side % 2 == 1 {
            for b in 0..bays {
                ops.push(Opening {
                    u: len * (b as f32 + 0.5) / bays as f32,
                    v: 2.1,
                    w: 0.75,
                    h: 1.9,
                    kind: Op::Window,
                });
            }
        }
        let c =
            [v3(-hx, 0.0, zc + nz), v3(hx, 0.0, zc + nz), v3(hx, 0.0, zc - nz), v3(-hx, 0.0, zc - nz)][side as usize];
        let mut w = k.sub(c, side as f32 * FRAC_PI_2);
        let top: &dyn Fn(f32) -> f32 = if side % 2 == 0 { &gable } else { &flat };
        w.wall(len, -0.9, top, 0.62, &ops, &st, true, side % 2 == 1);
    }
    k.sub(v3(0.0, 0.0, zc), FRAC_PI_2).roof(Vec2::new(nz, hx), wall, pitch, plan.slate, 0.35);
    // Buttresses.
    for s in [-1.0f32, 1.0] {
        for b in 0..=bays {
            let z = zc - nz + 0.4 + (2.0 * nz - 0.8) * b as f32 / bays as f32;
            k.stack(v3(s * (hx + 0.24), -0.6, z), Vec2::new(0.32, 0.28), 4.0, 0.2);
            let q =
                k.bxr(mat::STONE, v3(s * (hx + 0.22), 3.52, z), Quat::from_rotation_z(-s * 0.6), v3(0.42, 0.05, 0.32));
            q.p1 = 0.006;
        }
    }
    let th = 13.5;
    let (tx, tz) = (2.1, tower * 0.5);
    let tc = v3(0.0, 0.0, -hz + tz);
    let ttop = |_: f32| th;
    for side in 0..4 {
        let (a, b) = if side % 2 == 0 { (tx, tz) } else { (tz, tx) };
        let c = tc + Quat::from_rotation_y(side as f32 * FRAC_PI_2) * v3(-a, 0.0, b);
        let ops = [
            Opening { u: a, v: th - 2.7, w: 0.95, h: 1.7, kind: Op::Slit },
            Opening { u: a, v: 6.6, w: 0.3, h: 0.9, kind: Op::Slit },
        ];
        k.sub(c, side as f32 * FRAC_PI_2).wall(2.0 * a, -0.9, &ttop, 0.6, &ops, &st, true, true);
    }
    // Pyramid spire in slate.
    let (rise, half) = (4.6f32, 2.35f32);
    for side in 0..4 {
        let q = Quat::from_rotation_y(side as f32 * FRAC_PI_2);
        let sl = (rise * rise + half * half).sqrt();
        let down = v3(0.0, -rise / sl, half / sl);
        let n = v3(0.0, half / sl, rise / sl);
        let apex = tc + Vec3::Y * (th + rise);
        let rows = (sl / 0.17) as i32;
        for r in 0..rows {
            let d = sl - 0.19 - r as f32 * 0.17;
            let w = half * (d + 0.10) / sl;
            let c = (w / 0.13).ceil().max(1.0) as i32;
            for j in 0..c {
                let x = -w + 2.0 * w * (j as f32 + 0.5) / c as f32;
                let rot = q * axes(n.cross(down), n) * Quat::from_rotation_x(0.045);
                let p = k.bxr(
                    mat::SLATE,
                    apex + q * (v3(x, 0.0, 0.0) + down * d + n * 0.03),
                    rot,
                    v3(w / c as f32 - 0.002, 0.007, 0.20),
                );
                p.p1 = 0.004;
            }
        }
        // Faces under the slates.
        for r in 0..12 {
            let d = sl * (r as f32 + 0.5) / 12.0;
            k.bxr(mat::OLD_WOOD, apex + q * (down * d), q * axes(n.cross(down), n), v3(half * d / sl, 0.01, sl / 24.0));
        }
    }
    let apex = tc + Vec3::Y * (th + rise);
    k.rod(mat::IRON, apex - Vec3::Y * 0.2, apex + Vec3::Y * 1.5, 0.022);
    k.bx(mat::IRON, apex + Vec3::Y * 1.15, v3(0.28, 0.020, 0.020));
    k.pot(mat::COPPER, 5.0, apex - Vec3::Y * 0.02, 0.11, 0.22);
    let bell = tc + Vec3::Y * (th - 1.95);
    k.beam(mat::OLD_WOOD, bell + v3(-1.6, 0.85, 0.0), bell + v3(1.6, 0.85, 0.0), 0.2, 0.2);
    let p = k.put(shape::LATHE, mat::COPPER, bell + Vec3::Y * 0.35, Quat::from_rotation_x(PI), v3(0.42, 0.40, 0.42));
    p.p0 = 2.0;
    p.p1 = 0.6;
    // Inside: flags, pews, altar.
    let (ix, iz) = (hx - 0.62, nz - 0.62);
    let mut z = zc - iz;
    let mut row = 0;
    while z < zc + iz - 0.1 {
        let mut x = -ix + if row % 2 == 0 { 0.0 } else { -0.3 };
        while x < ix {
            let w = k.rng.range(0.5, 0.75);
            let (a, b) = (x.max(-ix), (x + w).min(ix));
            x += w;
            if b - a > 0.05 {
                let p = k.bx(mat::STONE, v3((a + b) * 0.5, -0.03, z + 0.24), v3((b - a) * 0.5 - 0.004, 0.03, 0.236));
                p.p1 = 0.003;
            }
        }
        z += 0.48;
        row += 1;
    }
    for r in 0..5 {
        let z = zc - iz + 2.9 + 0.95 * r as f32;
        for s in [-1.0f32, 1.0] {
            let mut b = k.sub(v3(s * (ix * 0.52), 0.0, z), 0.0);
            let l = ix * 0.72;
            b.bx(mat::WOOD, v3(0.0, 0.44, 0.0), v3(l * 0.5, 0.018, 0.17));
            b.bxr(mat::WOOD, v3(0.0, 0.70, -0.02 + 0.20), Quat::from_rotation_x(0.12), v3(l * 0.5, 0.17, 0.014));
            for x in [-l * 0.5, l * 0.5] {
                b.bx(mat::WOOD, v3(x, 0.44, 0.04), v3(0.022, 0.44, 0.20));
            }
        }
    }
    let az = zc - iz + 1.0;
    let p = k.bx(mat::STONE, v3(0.0, 0.10, az), v3(1.9, 0.10, 0.95));
    p.p1 = 0.005;
    let p = k.bx(mat::STONE, v3(0.0, 0.64, az - 0.1), v3(0.95, 0.44, 0.36));
    p.p1 = 0.006;
    let p = k.bx(mat::STONE, v3(0.0, 1.11, az - 0.1), v3(1.10, 0.045, 0.45));
    p.p1 = 0.004;
    let q = k.bx(mat::CLOTH, v3(0.0, 1.162, az - 0.1), v3(0.6, 0.006, 0.455));
    *q = q.tint(0.35);
    for x in [-0.8f32, 0.8] {
        k.candle(v3(x, 1.156, az - 0.1));
    }
    k.bx(mat::WOOD, v3(0.0, 1.75, az - 0.35), v3(0.035, 0.55, 0.025));
    k.bx(mat::WOOD, v3(0.0, 1.98, az - 0.35), v3(0.26, 0.035, 0.024));
    for b in 0..4 {
        let z = zc - iz + 1.0 + (2.0 * iz - 2.0) * b as f32 / 3.0;
        k.beam(mat::OLD_WOOD, v3(-ix, wall - 0.12, z), v3(ix, wall - 0.12, z), 0.20, 0.24);
        k.beam(mat::OLD_WOOD, v3(0.0, wall, z), v3(0.0, wall + hx * sin(pitch) / cos(pitch) - 0.2, z), 0.16, 0.16);
        for s in [-1.0f32, 1.0] {
            k.beam(mat::OLD_WOOD, v3(s * ix * 0.55, wall, z), v3(0.0, wall + 1.3, z), 0.12, 0.12);
        }
    }
    k.slab(v3(0.0, 0.0, zc), hx, nz);
    let mut nave = *l;
    nave.half.y = nz;
    nave.centre = l.to_world(Vec2::new(0.0, -zc));
    mark_indoor(maps, &nave, 0.31, &|v| l.floor + wall + 0.06 + (hx - v.x.abs()) * sin(pitch) / cos(pitch));
    let w = |p: Vec3| k.o + k.r * p;
    let place = Place { pos: w(v3(1.1, 1.6, zc + iz - 0.6)), look: w(v3(-0.4, 1.2, az)) };
    k.out.places.insert("church", place);
}

fn mill(k: &mut Kit, l: &Lot, plan: &Plan, maps: &mut Maps) {
    house(k, &Lot { kind: Kind::Mill, open: false, ..*l }, plan, maps);
    let (hx, hz) = (l.half.x, l.half.y);
    let (ix, iz) = (hx - 0.48, hz - 0.48);
    let Some((_, _, level)) = plan.mill_axis else { return };
    // The wheel turns in the river, behind the house, on an axle through the wall.
    let y = level - k.o.y + 1.45;
    let c = v3(0.3, y, -hz - 1.15);
    let first = k.out.parts.len();
    let r = 1.95;
    for s in [-0.42f32, 0.42] {
        for a in 0..20 {
            let t = (a as f32 + 0.5) / 20.0 * TAU;
            let d = v3(cos(t), sin(t), 0.0);
            let tan = v3(-sin(t), cos(t), 0.0);
            k.bxr(mat::OLD_WOOD, c + d * (r - 0.12) + Vec3::Z * s, axes(tan, d), v3(r * 0.158, 0.10, 0.028));
        }
        for a in 0..8 {
            let t = a as f32 * FRAC_PI_4;
            let d = v3(cos(t), sin(t), 0.0);
            k.beam(mat::OLD_WOOD, c + Vec3::Z * s + d * 0.1, c + Vec3::Z * s + d * (r - 0.2), 0.09, 0.07);
        }
    }
    for a in 0..20 {
        let t = a as f32 / 20.0 * TAU;
        let d = v3(cos(t), sin(t), 0.0);
        let q = k.bxr(mat::OLD_WOOD, c + d * (r - 0.06), axes(d, Vec3::Z), v3(0.24, 0.42, 0.017));
        q.p1 = 0.004;
        k.bxr(mat::IRON, c + d * (r - 0.22) + Vec3::Z * 0.455, axes(d, Vec3::Z), v3(0.05, 0.004, 0.02));
    }
    k.put(shape::CYL, mat::OLD_WOOD, c + Vec3::Z * 0.4, Quat::from_rotation_x(FRAC_PI_2), v3(0.17, 1.6, 0.17)).p0 = 1.0;
    for z in [-0.55f32, 0.55] {
        k.put(shape::RING, mat::IRON, c + Vec3::Z * z, Quat::from_rotation_x(FRAC_PI_2), v3(0.175, 0.03, 0.008));
    }
    for p in &mut k.out.parts[first..] {
        p.shape_mat |= SPIN;
    }
    k.beam(mat::OLD_WOOD, c + v3(0.0, -2.4, -0.85), c + v3(0.0, -0.17, -0.85), 0.26, 0.26);
    let w = |k: &Kit, p: Vec3| k.o + k.r * p;
    let axis = k.r * Vec3::Z;
    let cw = w(k, c);
    k.out.places.insert("mill axis", Place { pos: cw, look: axis });
    let view = Place { pos: w(k, v3(-7.5, 1.9, -hz - 5.2)), look: w(k, v3(0.8, 1.6, -hz)) };
    k.out.places.insert("mill", view);
    // Inside: stones, hopper, gearing, sacks.
    k.floor_boards(ix, iz, 0.0, None);
    let m = v3(0.3, 0.0, -0.35);
    k.bx(mat::OLD_WOOD, m + Vec3::Y * 0.38, v3(0.85, 0.06, 0.85));
    for (x, z) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        k.bx(mat::OLD_WOOD, m + v3(x * 0.74, 0.17, z * 0.74), v3(0.08, 0.17, 0.08));
    }
    for (y, t) in [(0.53f32, 0.085f32), (0.72, 0.10)] {
        let p = k.put(shape::CYL, mat::STONE, m + Vec3::Y * y, Quat::IDENTITY, v3(0.68, t, 0.68));
        p.p0 = 1.0;
    }
    k.put(shape::RING, mat::IRON, m + Vec3::Y * 0.72, Quat::IDENTITY, v3(0.685, 0.035, 0.006));
    for s in 0..4 {
        let q = Quat::from_rotation_y(s as f32 * FRAC_PI_2);
        k.bxr(
            mat::WOOD,
            m + Vec3::Y * 1.22 + q * v3(0.0, 0.0, 0.24),
            q * Quat::from_rotation_x(0.55),
            v3(0.30, 0.25, 0.010),
        );
        k.beam(mat::WOOD, m + q * v3(0.42, 0.44, 0.42), m + q * v3(0.42, 1.30, 0.42), 0.05, 0.05);
    }
    for j in 0..7 {
        let a = j as f32 * 0.9;
        let mut s = k.sub(v3(-ix + 0.45 + 0.42 * (j % 4) as f32, 0.0, iz - 0.35 - 0.45 * (j / 4) as f32), a);
        s.sack();
    }
    let q = k.pot(mat::FOOD, 6.0, v3(ix - 0.8, 0.0, iz - 0.8), 0.42, 0.28);
    *q = q.tint(0.6);
    k.sub(v3(ix - 0.3, 0.0, -0.4), -1.57).tools();
}

fn ruin(out: &mut Out, t: &Terrain, plan: &Plan, seed: u64) {
    let c = plan.ruin;
    let y = t.height(c);
    let face = (plan.centre - c).normalize_or(Vec2::X);
    let mut k =
        Kit { out, rng: Rng::new(seed, 900), o: v3(c.x, y, c.y), r: Quat::from_rotation_y((face.x).atan2(face.y)) };
    let st = WallStyle { bare: 1.0, render: 0.25, stone: 0.65, size: 1.25, paint: 0.0, shutters: false };
    let (hx, hz) = (4.4, 4.0);
    let s = k.rng.u32();
    for side in 0..4 {
        let len = if side % 2 == 0 { 2.0 * hx } else { 2.0 * hz };
        let peak = [2.6, 7.2, 5.6, 1.5][side as usize];
        let off = side as f32 * 31.0;
        // Walls survive at one corner and crumble away from it.
        let top = move |u: f32| {
            let g = match side {
                1 => u / len,
                2 => 1.0 - u / len,
                0 => 0.3 + 0.7 * u / len,
                _ => 0.8 - 0.5 * u / len,
            };
            let h = 0.35 + peak * smooth(0.0, 1.0, g) + 1.5 * fbm(s, u * 0.8 + off, 1.0, 3);
            (h.max(0.2) / 0.2).floor() * 0.2
        };
        let mut ops = vec![];
        if side == 1 {
            ops.push(Opening { u: len * 0.66, v: 2.6, w: 0.7, h: 1.4, kind: Op::Slit });
        }
        if side == 2 {
            ops.push(Opening { u: len * 0.30, v: 0.0, w: 1.4, h: 2.5, kind: Op::Arch });
        }
        let corner = [v3(-hx, 0.0, hz), v3(hx, 0.0, hz), v3(hx, 0.0, -hz), v3(-hx, 0.0, -hz)][side as usize];
        k.sub(corner, side as f32 * FRAC_PI_2).wall(len, -1.6, &top, 0.95, &ops, &st, false, false);
        // The inner face shows its courses too.
        let inner =
            [v3(hx, 0.0, hz - 0.95), v3(hx - 0.95, 0.0, -hz), v3(-hx, 0.0, -hz + 0.95), v3(-hx + 0.95, 0.0, hz)]
                [side as usize];
        let back = move |u: f32| top(len - u) - 0.1;
        let ops: Vec<Opening> =
            ops.iter().map(|o| Opening { u: len - o.u, ..*o }).filter(|o| o.kind == Op::Arch).collect();
        k.sub(inner, side as f32 * FRAC_PI_2 + PI).wall(len, -1.6, &back, 0.12, &ops, &st, false, false);
    }
    // Fallen stones, thickest under the broken parts.
    for _ in 0..620 {
        let a = k.rng.f() * TAU;
        let d = hx * (0.55 + 0.95 * k.rng.f().powf(0.7));
        let p = v3(cos(a) * d, 0.0, sin(a) * d);
        let w = k.flat(p);
        let y = t.height(w) - k.o.y;
        let s = k.rng.range(0.06, 0.22);
        let q = Quat::from_euler(glam::EulerRot::XYZ, k.rng.signed() * 0.5, k.rng.f() * TAU, k.rng.signed() * 0.5);
        let hh = v3(s * 1.3, s * 0.75, s);
        let p = k.bxr(mat::STONE, v3(p.x, y + s * 0.3, p.z), q, hh);
        p.p0 = s * 0.25;
        p.p1 = 0.022;
        *p = p.tint(0.7);
    }
    for j in 0..3 {
        let z = -1.5 + 1.4 * j as f32;
        k.beam(mat::OLD_WOOD, v3(-1.2, 0.05, z), v3(2.9, 0.25 + 0.9 * j as f32, z + 0.8), 0.2, 0.2);
    }
    let place = Place { pos: k.o + k.r * v3(-8.5, 2.2, 9.5), look: k.o + k.r * v3(0.5, 1.6, -0.5) };
    k.out.places.insert("ruin", place);
}

/// Stones laid in the water by hand: slabs from bank to bank, a row to step on, or the
/// rough paving of a ford.
fn stepping(out: &mut Out, t: &Terrain, b: &Bridge, seed: u64) {
    let mut rng = Rng::new(seed, 701);
    let d = b.b - b.a;
    let len = d.length();
    let u = d.normalize_or(Vec2::X);
    let yaw = (-u.y).atan2(u.x);
    let mut stone = |p: Vec2, half: Vec3, y: f32, round: f32| {
        let q = Quat::from_rotation_y(yaw + rng.signed() * 0.35)
            * Quat::from_rotation_x(rng.signed() * 0.05)
            * Quat::from_rotation_z(rng.signed() * 0.05);
        out.parts.push(Part::new(shape::ROCK, mat::ROCK, Vec3::new(p.x, y, p.y), q, half, rng.u32()).p(round, 0.3));
        rng.f()
    };
    match b.kind {
        Crossing::Clapper => {
            // Two rows of long slabs on low piers.
            let n = (len / 1.5).ceil().max(1.0) as i32;
            for j in 0..n {
                let c = b.a + u * (j as f32 + 0.5) * len / n as f32;
                for z in [-0.48f32, 0.48] {
                    let p = c + u.perp() * z * b.half;
                    stone(p, Vec3::new(len / n as f32 * 0.56, 0.11, b.half * 0.47), b.deck - 0.07, 0.35);
                }
                let foot = c + u * len / n as f32 * 0.5;
                if j + 1 < n {
                    let lo = t.height(foot).min(b.water) - 0.2;
                    stone(foot, Vec3::new(0.32, (b.deck - 0.2 - lo) * 0.5 + 0.05, b.half * 0.9), (b.deck - 0.2 + lo) * 0.5, 0.6);
                }
            }
            out.slabs.push(Slab { centre: (b.a + b.b) * 0.5, right: u, half: Vec2::new(len * 0.5 + 0.3, b.half), top: b.deck + 0.04 });
        }
        Crossing::Stones => {
            // One stride apart, never quite in line.
            let n = (len / 0.68).ceil() as i32;
            for j in 0..n {
                let wob = 0.16 * hash2f(seed as u32, j, 3) - 0.08;
                let c = b.a + u * (j as f32 + 0.5) * len / n as f32 + u.perp() * wob;
                let bed = t.height(c).min(b.water);
                let r = stone(c, Vec3::new(0.27, (b.deck - bed) * 0.5 + 0.12, 0.23), (b.deck + bed) * 0.5 - 0.06, 0.7);
                let top = b.deck + 0.05 + 0.02 * r;
                out.slabs.push(Slab { centre: c, right: u, half: Vec2::new(0.24, 0.2), top });
            }
        }
        _ => {
            let n = (len * 9.0) as i32;
            for j in 0..n {
                let c = b.a
                    + u * hash2f(seed as u32, j, 1) * len
                    + u.perp() * (hash2f(seed as u32, j, 2) * 2.0 - 1.0) * (b.half + 0.5);
                let r = 0.08 + 0.16 * hash2f(seed as u32, j, 4).powi(2);
                stone(c, Vec3::new(r, r * 0.45, r * 0.8), t.height(c) + r * 0.08, 0.6);
            }
        }
    }
}

fn bridge(out: &mut Out, t: &Terrain, b: &Bridge, seed: u64, main: bool) {
    if matches!(b.kind, Crossing::Stones | Crossing::Ford | Crossing::Clapper) {
        return stepping(out, t, b, seed);
    }
    let d = b.b - b.a;
    let len = d.length() + 2.4;
    let u = d.normalize();
    let mid = (b.a + b.b) * 0.5;
    let yaw = (-u.y).atan2(u.x);
    let mut k = Kit { out, rng: Rng::new(seed, 700), o: v3(mid.x, b.deck, mid.y), r: Quat::from_rotation_y(yaw) };
    let (hl, hw) = (len * 0.5, b.half);
    k.slab(v3(0.0, 0.03, 0.0), hl + 0.4, hw);
    if b.kind == Crossing::Planks {
        for z in [-hw * 0.6, hw * 0.6] {
            let p =
                k.put(shape::CYL, mat::BARK, v3(0.0, -0.14, z), Quat::from_rotation_z(FRAC_PI_2), v3(0.13, hl, 0.13));
            p.p0 = 0.85;
        }
        let n = (len / 0.19) as i32;
        for j in 0..n {
            let x = -hl + (j as f32 + 0.5) * len / n as f32;
            let q = Quat::from_rotation_y(k.rng.signed() * 0.03);
            let e = k.rng.signed() * 0.05;
            let p = k.bxr(mat::OLD_WOOD, v3(x, 0.0, e), q, v3(0.088, 0.024, hw));
            p.p1 = 0.004;
            for z in [-hw * 0.6, hw * 0.6] {
                k.put(shape::LATHE, mat::IRON, v3(x, 0.025, z), Quat::IDENTITY, Vec3::splat(0.008)).p0 = 5.0;
            }
        }
        // A handrail of split poles once there is water enough to fall into.
        if len > 6.0 {
            let posts = (len / 1.9).ceil() as i32;
            for s in [-1.0f32, 1.0] {
                let z = s * (hw + 0.05);
                for j in 0..=posts {
                    let x = -hl + len * j as f32 / posts as f32;
                    let (lx, lz) = (k.rng.signed() * 0.03, k.rng.signed() * 0.03);
                    let q = Quat::from_rotation_z(lx) * Quat::from_rotation_x(lz);
                    k.put(shape::CYL, mat::BARK, v3(x, 0.42, z), q, v3(0.045, 0.60, 0.045)).p0 = 0.9;
                }
                for y in [0.55f32, 0.98] {
                    let tilt = k.rng.signed() * 0.006;
                    let q = Quat::from_rotation_z(FRAC_PI_2 + tilt);
                    k.put(shape::CYL, mat::BARK, v3(0.0, y, z - s * 0.06), q, v3(0.036, hl + 0.1, 0.036)).p0 = 0.8;
                }
                k.solid(v3(-hl, 0.0, z), v3(hl, 0.0, z), 0.06, 1.0);
            }
        }
        return;
    }
    // One to three arches; the crown stays under the deck, the springing near the water.
    let n = (len / 11.0).ceil().max(1.0) as i32;
    let span = len / n as f32;
    let water = b.water - b.deck;
    let spring = (water + 0.15).min(-1.2);
    let pier = 0.55;
    let rad = span * 0.5 - pier;
    let rise = (-0.42 - spring).max(0.6);
    let curve = |x: f32| {
        let i = ((x + hl) / span).floor().clamp(0.0, n as f32 - 1.0);
        let c = -hl + (i + 0.5) * span;
        let q = (x - c) / rad;
        if q.abs() >= 1.0 { f32::MIN } else { spring + rise * (1.0 - q * q).sqrt() }
    };
    let foot = t.height(mid).min(b.water - 0.8) - b.deck - 0.8;
    let steps = (len / 0.22) as i32;
    for j in 0..steps {
        let x = -hl + (j as f32 + 0.5) * len / steps as f32;
        let lo = curve(x).max(foot);
        let p = k.bx(
            mat::RENDER,
            v3(x, (lo - 0.04) * 0.5, 0.0),
            v3(len / steps as f32 * 0.5, (-0.04 - lo) * 0.5, hw - 0.04),
        );
        p.p0 = 0.0;
        *p = p.tint(0.15);
    }
    for s in [-1.0f32, 1.0] {
        let z = s * hw;
        let face = if s > 0.0 { Quat::IDENTITY } else { Quat::from_rotation_y(PI) };
        let mut y = foot;
        while y < 0.62 {
            let ch = k.rng.range(0.15, 0.27);
            let yc = y + ch * 0.5;
            let mut x = -hl;
            while x < hl {
                let w = k.rng.range(0.22, 0.52);
                let xc = x + w * 0.5;
                x += w;
                if yc < curve(xc - w * 0.4).max(curve(xc + w * 0.4)) + 0.22 {
                    continue;
                }
                let th = if yc > 0.02 { 0.15 } else { 0.10 };
                let (o, tl) = (k.rng.range(-0.01, 0.02), k.rng.signed() * 0.02);
                let p = k.bxr(
                    mat::STONE,
                    v3(xc, yc, z - s * (th - o)),
                    face * Quat::from_rotation_z(tl),
                    v3(w * 0.5 - 0.007, ch * 0.5 - 0.007, th),
                );
                p.p0 = 0.024;
                p.p1 = 0.016;
                *p = p.tint(0.45);
            }
            y += ch;
        }
        for j in 0..(len / 0.7) as i32 {
            let x = -hl + 0.35 + 0.7 * j as f32;
            let q = k.bx(mat::STONE, v3(x, 0.70, z - s * 0.15), v3(0.345, 0.065, 0.20));
            q.p0 = 0.02;
            q.p1 = 0.010;
        }
        k.solid(v3(-hl, 0.0, z - s * 0.15), v3(hl, 0.0, z - s * 0.15), 0.16, 0.8);
        // Voussoirs.
        for i in 0..n {
            let c = -hl + (i as f32 + 0.5) * span;
            let nv = ((rad + rise) * 1.6 / 0.20) as i32;
            for j in 0..nv {
                let a = PI * (j as f32 + 0.5) / nv as f32;
                let p = v3(c + rad * cos(a), spring + rise * sin(a), 0.0);
                let nn = v3(cos(a) / rad, sin(a) / rise, 0.0).normalize();
                let q = k.bxr(
                    mat::STONE,
                    p + nn * 0.15 + v3(0.0, 0.0, z - s * 0.10),
                    axes(nn.cross(Vec3::Z), nn),
                    v3(0.095, 0.16, 0.125),
                );
                q.p0 = 0.014;
                q.p1 = 0.007;
                *q = q.tint(0.3);
            }
        }
    }
    // Barrel lining and paving.
    for i in 0..n {
        let c = -hl + (i as f32 + 0.5) * span;
        for j in 0..22 {
            let a = PI * (j as f32 + 0.5) / 22.0;
            let nn = v3(cos(a) / rad, sin(a) / rise, 0.0).normalize();
            let mut z = -hw + 0.2;
            while z < hw - 0.2 {
                let w = k.rng.range(0.2, 0.4);
                let q = k.bxr(
                    mat::STONE,
                    v3(c + rad * cos(a), spring + rise * sin(a), z + w * 0.5) + nn * 0.06,
                    axes(nn.cross(Vec3::Z), nn),
                    v3((rad + rise) * 0.075, 0.08, w * 0.5 - 0.005),
                );
                q.p0 = 0.014;
                q.p1 = 0.012;
                z += w;
            }
        }
    }
    let mut x = -hl - 0.3;
    while x < hl + 0.3 {
        let w = k.rng.range(0.15, 0.24);
        let mut z = -hw + 0.30;
        while z < hw - 0.32 {
            let l = k.rng.range(0.14, 0.30);
            let y = k.rng.range(-0.008, 0.008);
            let q =
                k.bx(mat::STONE, v3(x + w * 0.5, y - 0.04, z + l * 0.5), v3(w * 0.5 - 0.008, 0.07, l * 0.5 - 0.008));
            q.p0 = 0.026;
            q.p1 = 0.010;
            *q = q.tint(0.5);
            z += l;
        }
        x += w;
    }
    if main {
        let up = v3(u.x, 0.0, u.y);
        let n = v3(-u.y, 0.0, u.x);
        let p = v3(mid.x, 0.0, mid.y) + n * 15.0 + up * 5.0;
        let y = t.height(Vec2::new(p.x, p.z)).max(b.water) + 1.7;
        k.out.places.insert("bridge", Place { pos: v3(p.x, y, p.z), look: v3(mid.x, b.deck - 0.5, mid.y) });
    }
}

fn boundary(out: &mut Out, t: &Terrain, b: &Boundary, seed: u64) {
    let mut rng = Rng::new(seed, 811);
    let d = b.b - b.a;
    let len = d.length();
    let u = d / len;
    let n = u.perp();
    let q = Quat::from_rotation_y((-u.y).atan2(u.x));
    let ground = |p: Vec2| t.height(p);
    // Courses run with the slope, not stone by stone with every bump of the ground.
    let bed = |p: Vec2| {
        let (a, b) = (ground(p - u * 0.7), ground(p + u * 0.7));
        ((a + b) * 0.5, Quat::from_rotation_z(((b - a) / 1.4).atan()))
    };
    match b.kind {
        Fence::DryWall => {
            let h = 0.95;
            let gap = noise(5, b.a.x * 0.1, b.a.y * 0.1);
            // Frost, roots and cattle open breaches, and nobody has mended them all.
            let breach = |p: Vec2| smooth(0.20, 0.46, noise(78, p.x / 8.0, p.y / 8.0) + 0.2 * noise(79, p.x / 1.7, p.y / 1.7));
            let mut y = -0.12;
            while y < h {
                let ch = rng.range(0.08, 0.17);
                let batter = 0.27 - 0.09 * (y / h);
                for s in [-1.0f32, 1.0] {
                    let mut x = rng.range(-0.1, 0.0);
                    while x < len {
                        let w = rng.range(0.10, 0.23) + if rng.chance(0.2) { 0.12 * rng.f() } else { 0.0 };
                        let p = b.a + u * (x + w * 0.5) + n * s * (batter - 0.09);
                        x += w;
                        // Here and there the top has come down.
                        let worn = h * (0.92 + 0.25 * noise(77, p.x * 0.4, p.y * 0.4)) - 0.35 * smooth(0.25, 0.6, gap) - 0.72 * breach(p);
                        if y > worn {
                            if y < worn + 0.4 && breach(p) > 0.15 && rng.chance(0.45) {
                                let o = p + n * s * rng.range(0.12, 0.95);
                                let tumble = Quat::from_euler(glam::EulerRot::XYZ, rng.range(-0.5, 0.5), rng.f() * TAU, rng.range(-0.5, 0.5));
                                let half = v3(w * 0.5, ch * 0.5, 0.11);
                                out.parts.push(Part::new(shape::BOX, mat::STONE, v3(o.x, ground(o) + 0.03, o.y), tumble, half, rng.u32()).p(0.03, 0.024).tint(rng.f()));
                            }
                            continue;
                        }
                        let (g, tilt) = bed(p);
                        let r = q
                            * tilt
                            * Quat::from_rotation_y(if s > 0.0 { 0.0 } else { PI })
                            * Quat::from_rotation_z(rng.signed() * 0.07)
                            * Quat::from_rotation_y(rng.signed() * 0.12);
                        let mut part = Part::new(
                            shape::BOX,
                            mat::STONE,
                            v3(p.x, g + y + ch * 0.5 + 0.012 * rng.signed(), p.y),
                            r,
                            v3(w * 0.5 - 0.002, ch * rng.range(0.44, 0.58), rng.range(0.09, 0.15)),
                            rng.u32(),
                        )
                        .p(rng.range(0.018, 0.042), 0.024);
                        part = part.tint(rng.f());
                        out.parts.push(part);
                    }
                }
                y += ch;
            }
            if gap < 0.3 {
                // Coping stones on edge.
                let mut x = 0.0;
                while x < len {
                    let w = rng.range(0.06, 0.13);
                    let p = b.a + u * (x + w * 0.5);
                    x += w;
                    if breach(p) > 0.02 || rng.chance(0.06) {
                        continue;
                    }
                    let (g, tilt) = bed(p);
                    let r = q * tilt * Quat::from_rotation_z(rng.range(-0.05, 0.22));
                    out.parts.push(
                        Part::new(
                            shape::BOX,
                            mat::STONE,
                            v3(p.x, g + h + 0.06, p.y),
                            r,
                            v3(w * 0.5 - 0.003, rng.range(0.10, 0.15), rng.range(0.15, 0.21)),
                            rng.u32(),
                        )
                        .p(0.02, 0.02)
                        .tint(rng.f()),
                    );
                }
            }
            out.solids.push(Solid { a: b.a, b: b.b, half: 0.25, y0: ground(b.a) - 1.0, y1: ground(b.b) + 1.0 });
        }
        Fence::Wire | Fence::Gate => things::field_fence(out, t, b, seed),
        Fence::Rails => {
            let posts = (len / 2.0).round().max(1.0) as i32;
            for k in 0..posts {
                let p = b.a + d * k as f32 / posts as f32;
                let y = ground(p);
                let tilt = Quat::from_rotation_x(rng.signed() * 0.09) * Quat::from_rotation_z(rng.signed() * 0.09);
                let (tall, thick) = (rng.range(0.62, 0.78), rng.range(0.045, 0.068));
                out.parts.push(
                    Part::new(shape::CYL, mat::BARK, v3(p.x, y + tall - 0.30, p.y), tilt, v3(thick, tall, thick * 0.9), rng.u32())
                        .p(0.85, 0.012),
                );
                let q2 = b.a + d * (k + 1) as f32 / posts as f32;
                for h in [0.42f32, 0.82] {
                    // A rail has slipped here and there.
                    let slip = if rng.chance(0.10) { -rng.range(0.15, h - 0.08) } else { 0.0 };
                    let (a3, b3) = (
                        v3(p.x, y + h + rng.signed() * 0.03, p.y),
                        v3(q2.x, ground(q2) + h + slip + rng.signed() * 0.05, q2.y),
                    );
                    let o = v3(n.x, 0.0, n.y) * 0.06;
                    out.parts.push(
                        Part::new(
                            shape::CYL,
                            mat::OLD_WOOD,
                            (a3 + b3) * 0.5 + o,
                            along(b3 - a3),
                            v3(rng.range(0.028, 0.042), (b3 - a3).length() * 0.5 + rng.range(0.06, 0.18), rng.range(0.024, 0.034)),
                            rng.u32(),
                        )
                        .p(0.8, 0.02),
                    );
                    out.parts.push(
                        Part::new(
                            shape::LATHE,
                            mat::IRON,
                            a3 + o * 1.75,
                            Quat::IDENTITY,
                            Vec3::splat(0.007),
                            rng.u32(),
                        )
                        .p(5.0, 0.0),
                    );
                }
            }
            out.solids.push(Solid { a: b.a, b: b.b, half: 0.06, y0: ground(b.a) - 1.0, y1: ground(b.b) + 1.0 });
        }
        Fence::Hedge => {
            let c = (len / 1.25).ceil() as i32;
            for k in 0..c {
                let p = b.a + d * (k as f32 + 0.5) / c as f32 + n * rng.signed() * 0.25;
                let s = match rng.below(20) {
                    0 => (flora::OAK, 0.55),
                    1 => (flora::MAPLE, 0.6),
                    2..=6 => (flora::HAZEL, rng.range(0.40, 0.65)),
                    7..=12 => (flora::HAWTHORN, rng.range(0.40, 0.65)),
                    13 => (flora::ELDER, rng.range(0.4, 0.6)),
                    _ => (flora::BLACKTHORN, rng.range(0.7, 1.0)),
                };
                out.plants.push((p, s.0, s.1));
            }
        }
    }
}

fn square(k: &mut Kit, t: &Terrain) {
    // The square is not quite level: what stands around the basin follows the ground.
    let (o, r) = (k.o, k.r);
    let down = |p: Vec3| {
        let q = o + r * p;
        v3(p.x, t.height(Vec2::new(q.x, q.z)) - o.y, p.z)
    };
    // Fountain: an octagonal basin fed by a pillar.
    let r = 1.5;
    for s in 0..8 {
        let a = s as f32 * FRAC_PI_4;
        let d = v3(cos(a), 0.0, sin(a));
        let q = axes(d.cross(Vec3::Y), Vec3::Y);
        let p = k.bxr(mat::STONE, d * r + Vec3::Y * 0.22, q, v3(r * 0.42, 0.40, 0.10));
        p.p0 = 0.018;
        p.p1 = 0.007;
        *p = p.tint(0.35);
        let p = k.bxr(mat::STONE, d * r + Vec3::Y * 0.655, q, v3(r * 0.45, 0.045, 0.16));
        p.p0 = 0.016;
        p.p1 = 0.005;
        *p = p.tint(0.35);
    }
    let q = k.put(shape::CYL, mat::EARTH, v3(0.0, 0.50, 0.0), Quat::IDENTITY, v3(r, 0.004, r));
    q.p0 = 1.0;
    q.shape_mat = shape::CYL | mat::WATER << 8;
    k.stack(v3(0.0, -0.2, 0.0), Vec2::splat(0.24), 1.75, 0.3);
    let p = k.bx(mat::STONE, v3(0.0, 1.60, 0.0), v3(0.32, 0.06, 0.32));
    p.p1 = 0.005;
    k.pot(mat::STONE, 5.0, v3(0.0, 1.65, 0.0), 0.20, 0.38);
    for s in 0..4 {
        let a = s as f32 * FRAC_PI_2;
        let d = v3(cos(a), 0.0, sin(a));
        k.rod(mat::COPPER, d * 0.22 + Vec3::Y * 1.12, d * 0.52 + Vec3::Y * 1.08, 0.017);
        for j in 0..6 {
            let (t0, t1) = (j as f32 / 6.0 * 0.35, (j + 1) as f32 / 6.0 * 0.35);
            let at = |t: f32| d * (0.52 + 0.9 * t) + Vec3::Y * (1.08 - 4.9 * t * t);
            let p = k.rod(mat::EARTH, at(t0), at(t1), 0.010);
            p.shape_mat = shape::CYL | mat::WATER << 8;
        }
    }
    for s in 0..3 {
        let a = 0.6 + s as f32 * 2.1;
        let mut b = k.sub(down(v3(cos(a) * 6.8, 0.0, sin(a) * 6.8)), FRAC_PI_2 - a + PI);
        b.bench(1.7);
    }
    k.sub(down(v3(1.95, 0.0, 0.6)), 0.3).bucket();
}

pub fn build(seed: u64, plan: &Plan, t: &Terrain, maps: &mut Maps) -> Out {
    let mut out =
        Out { parts: vec![], lamps: vec![], slabs: vec![], solids: vec![], places: BTreeMap::new(), plants: vec![], found: vec![] };
    for l in &plan.lots {
        let yaw = l.front.x.atan2(l.front.y);
        let mut k = Kit {
            rng: Rng::new(seed ^ l.seed, 500),
            o: v3(l.centre.x, l.floor, l.centre.y),
            r: Quat::from_rotation_y(yaw),
            out: &mut out,
        };
        match l.kind {
            Kind::Church => church(&mut k, l, plan, maps),
            Kind::Mill => mill(&mut k, l, plan, maps),
            _ => house(&mut k, l, plan, maps),
        }
    }
    ruin(&mut out, t, plan, seed);
    let mut longest: Vec<usize> = (0..plan.bridges.len()).collect();
    longest.sort_by(|a, b| {
        let f =
            |i: &usize| if plan.bridges[*i].kind != Crossing::Arch { 0.0 } else { 1000.0 - (plan.bridges[*i].a.distance(plan.centre)) };
        f(b).total_cmp(&f(a))
    });
    for (i, b) in plan.bridges.iter().enumerate() {
        bridge(&mut out, t, b, seed ^ (i as u64 * 31), longest.first() == Some(&i));
    }
    for (i, b) in plan.bounds.iter().enumerate() {
        boundary(&mut out, t, b, seed ^ (i as u64 * 977 + 13));
    }
    out.found = things::furnish(seed, plan, t, maps, &mut out);
    let y = t.height(plan.centre);
    square(&mut Kit {
        rng: Rng::new(seed, 600),
        o: v3(plan.centre.x, y, plan.centre.y),
        r: Quat::from_rotation_y(0.4),
        out: &mut out,
    }, t);
    out.plants.push((plan.centre + Vec2::new(4.9, -4.4), flora::WALNUT, 0.72));
    // Cameras in the village.
    let at = |p: Vec2, h: f32| v3(p.x, t.height(p) + h, p.y);
    if let Some(p) = plan.paths.first().filter(|p| p.pts.len() > 60) {
        let k = p.pts.len() - 1;
        let i = (0..k).rev().find(|i| p.pts[*i].distance(plan.centre) > 34.0).unwrap_or(0);
        out.places.insert("street", Place { pos: at(p.pts[i], 1.65), look: at(plan.centre, 2.6) });
        let away = (p.pts[i] - plan.centre).normalize();
        let q = plan.centre + (away + away.perp() * 0.55) * 105.0;
        out.places.insert("village", Place { pos: at(q, 34.0), look: at(plan.centre, 2.0) });
    }
    if let Some(l) = plan
        .lots
        .iter()
        .find(|l| l.open && l.kind == Kind::House && l.storeys == 2)
        .or(plan.lots.iter().find(|l| l.open && l.kind == Kind::House))
    {
        let w = |x: f32, y: f32, z: f32| {
            let q = l.to_world(Vec2::new(x, -z));
            v3(q.x, l.floor + y, q.y)
        };
        let (ix, iz) = (l.half.x - 0.6, l.half.y - 0.6);
        out.places.insert("interior", Place { pos: w(ix - 0.35, 1.62, iz - 0.25), look: w(-ix, 0.85, -0.5) });
        out.places.insert("facade", Place { pos: w(1.6, 1.6, l.half.y + 3.4), look: w(-0.3, 1.5, l.half.y) });
        out.places.insert(
            "roof",
            Place {
                pos: w(1.0, 2.45 * l.storeys as f32 + 3.0, l.half.y + 3.0),
                look: w(-0.6, 2.45 * l.storeys as f32 + 1.2, 0.8),
            },
        );
    }
    let eyes: Vec<Vec2> = out.places.values().map(|p| Vec2::new(p.pos.x, p.pos.z)).collect();
    out.plants.retain(|(p, ..)| maps.path.sample(*p) > 0.9 && eyes.iter().all(|e| e.distance(*p) > 5.0));
    out
}
