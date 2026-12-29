//! Dry-stone walls laid the way a waller lays them: each stone goes into the lowest gap that is
//! left, so courses form, drift and get lost. Big blocks at the foot, wedges in the small gaps,
//! rubble in the heart, slabs on edge along the top, and a heap where a stretch has come down.

use crate::terrain::Terrain;
use crate::util::*;
use crate::world::{Part, RUBBLE, mat, shape};
use glam::{Quat, Vec2, Vec3, vec3 as v3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Width of the cells of the skyline.
const CELL: f32 = 0.025;

pub struct Wall<'a> {
    pub a: Vec2,
    pub b: Vec2,
    pub h: f32,
    pub thick: f32,
    /// How much of the height still stands, 0 to 1, at a distance along the wall.
    pub keep: &'a dyn Fn(f32) -> f32,
}

/// Split plates of schist or rough lumps of limestone, as half sizes (length, height).
fn stone(rng: &mut Rng, lime: bool, y: f32) -> (f32, f32) {
    let r = rng.f();
    let foot = y < 0.16 && rng.chance(0.65);
    if lime {
        let h = if foot { rng.range(0.11, 0.24) } else { 0.04 + 0.11 * r.powf(1.8) };
        (h * rng.range(1.15, 2.5), h)
    } else if foot {
        (rng.range(0.26, 0.62), rng.range(0.08, 0.20))
    } else if rng.chance(0.14) {
        (rng.range(0.14, 0.36), rng.range(0.09, 0.17))
    } else {
        (0.12 + 0.42 * rng.f().powf(1.4), 0.026 + 0.062 * r.powf(1.5))
    }
}

pub fn dry_wall(parts: &mut Vec<Part>, t: &Terrain, w: &Wall, rng: &mut Rng) {
    let d = w.b - w.a;
    let len = d.length();
    if len < 0.2 {
        return;
    }
    let u = d / len;
    let n = u.perp();
    let mid = (w.a + w.b) * 0.5;
    let lime = t.lime.sample(mid) > 0.45;
    let m = if lime { mat::LIMESTONE } else { mat::SCHIST };
    let face = Quat::from_rotation_y((-u.y).atan2(u.x));
    // Everything that varies slowly follows the place, so that two stretches meet without a step.
    let slow = |s: u32, p: Vec2, l: f32| noise(s, p.x / l, p.y / l);
    let ground = |x: f32| {
        let g = |x: f32| t.height(w.a + u * x);
        (g(x - 0.7) + g(x - 0.25) + g(x + 0.25) + g(x + 0.7)) * 0.25
    };
    let top = |x: f32| {
        let p = w.a + u * x;
        w.h * sat((w.keep)(x)) + 0.05 * slow(811, p, 0.35) + 0.03 * slow(812, p, 1.7)
    };
    let cells = (len / CELL).ceil() as usize;
    let least = if lime { 0.065 } else { 0.08 };
    let step = if lime { 0.024 } else { 0.013 };
    for side in [-1.0f32, 1.0] {
        let turn = if side > 0.0 { Quat::IDENTITY } else { Quat::from_rotation_y(PI) };
        let mut sky = vec![-0.14f32; cells];
        for s in sky.iter_mut() {
            *s += 0.03 * rng.f();
        }
        for _ in 0..cells * 400 {
            let (i, y) = sky.iter().copied().enumerate().fold((0, f32::MAX), |m, (i, y)| if y < m.1 { (i, y) } else { m });
            if y == f32::MAX {
                break;
            }
            let x = (i as f32 + 0.5) * CELL;
            if y >= top(x) - 0.012 {
                sky[i] = f32::MAX;
                continue;
            }
            let (mut l, mut r) = (i, i + 1);
            while l > 0 && sky[l - 1] <= y + step {
                l -= 1;
            }
            while r < cells && sky[r] <= y + step {
                r += 1;
            }
            let gap = (r - l) as f32 * CELL;
            let (mut sw, mut sh) = stone(rng, lime, y);
            if gap < least {
                // Too narrow for a stone: a wedge, or a dark hole.
                let up = [l.checked_sub(1).map(|k| sky[k]), sky.get(r).copied()].into_iter().flatten().fold(f32::MAX, f32::min);
                let up = if up == f32::MAX { y + 0.05 } else { up };
                sh = (up - y).clamp(0.012, 0.16);
                let hole = gap < 0.04 || rng.chance(0.35);
                sky[l..r].fill(y + sh);
                if hole {
                    continue;
                }
                sw = gap;
            } else {
                if gap - sw < least {
                    sw = if gap < sw * 1.35 { gap } else { gap * rng.range(0.4, 0.6) };
                }
                let k = ((sw / CELL).round() as usize).clamp(1, r - l);
                sw = k as f32 * CELL;
                if rng.chance(0.5) { r = l + k } else { l = r - k }
                let base = sky[l..r].iter().copied().fold(f32::MIN, f32::max);
                sky[l..r].fill(base + sh);
            }
            let y0 = sky[l] - sh;
            let x = (l + r) as f32 * 0.5 * CELL;
            let p = w.a + u * x;
            let up = (y0 + sh * 0.5).max(0.0) / w.h;
            // Leans in as it rises, swells where the heart pushes.
            let belly = (0.10 * smooth(0.05, 0.5, slow(813, p + n * side * 9.0, 1.9)) + 0.02 * slow(814, p, 0.8)) * sin(PI * up.min(1.0));
            let out = w.thick * (0.5 - 0.10 * up) + belly + 0.011 * rng.signed();
            let hz = rng.range(0.09, 0.15).max(sh * 0.45);
            let sag = 0.05 * slow(815, p, 1.3) * up;
            let slope = (ground(x + 0.5) - ground(x - 0.5)).atan();
            let c = p + n * side * (out - hz);
            let q = face * Quat::from_rotation_z(slope + rng.signed() * (0.02 + 0.07 * sh / (sw + sh))) * Quat::from_rotation_x(rng.signed() * 0.05);
            let q = q * Quat::from_rotation_y(rng.signed() * if lime { 0.06 } else { 0.09 }) * turn;
            // Corners are knocked off later, so whole stones have to press on one another.
            let joint = if lime { -rng.range(0.004, 0.012) } else { rng.range(-0.003, 0.003) };
            let half = v3(sw * 0.5 - joint, (sh * 0.5 - joint * 0.4).max(0.006), hz);
            lay(parts, m, rng, v3(c.x, ground(x) + y0 + sh * 0.5 + sag, c.y), q, half, if lime { 0.34 } else { 0.26 });
        }
    }
    // Heads: long stones laid across close both ends.
    for (x, s) in [(0.09, -1.0f32), (len - 0.09, 1.0)] {
        let p = w.a + u * x;
        let mut y = -0.12;
        while y < top(x) - 0.03 {
            let sh = stone(rng, lime, y).1.max(0.04);
            let cut = rng.range(-0.12, 0.12);
            for (from, to) in [(-0.5, cut), (cut, 0.5)] {
                let batter = w.thick * (1.0 - 0.20 * y.max(0.0) / w.h);
                let c = p + n * batter * (from + to) * 0.5 + u * s * 0.02 * rng.signed();
                let q = face * Quat::from_rotation_y(FRAC_PI_2 * s + 0.06 * rng.signed()) * Quat::from_rotation_z(0.03 * rng.signed());
                lay(parts, m, rng, v3(c.x, ground(x) + y + sh * 0.5, c.y), q, v3((to - from) * batter * 0.5, sh * 0.5, 0.11), 0.3);
            }
            y += sh;
        }
    }
    // Heart of small rubble, dark behind the joints, bare where the top is gone.
    let mut x = 0.13;
    while x < len - 0.14 {
        let e = 0.36f32.min(len - 0.13 - x);
        let c = x + e * 0.5;
        let y = [x + 0.03, c, x + e].map(top).into_iter().fold(f32::MAX, f32::min) - 0.09;
        let p = w.a + u * c;
        if y > 0.0 {
            let slope = (ground(c + 0.5) - ground(c - 0.5)).atan();
            let half = v3(e * 0.5 + 0.01, (y + 0.3) * 0.5, w.thick * 0.5 - 0.105);
            core(parts, v3(p.x, ground(c) + (y - 0.3) * 0.5, p.y), face * Quat::from_rotation_z(slope), half);
        }
        x += e;
    }
    let any = |rng: &mut Rng, a: f32| Quat::from_euler(glam::EulerRot::XYZ, rng.signed() * a, rng.f() * TAU, rng.signed() * a);
    let mut x = 0.03;
    while x < len {
        let p = w.a + u * x;
        let whole = top(x) > w.h * 0.90 && slow(816, p, 6.0) > -0.25;
        if whole && !rng.chance(0.05) {
            // Coping: slabs on edge that lean on one another, or flat ones that bridge the wall.
            let flat = slow(817, p, 9.0) > 0.18;
            let e = if flat { rng.range(0.22, 0.50) } else if lime { rng.range(0.07, 0.16) } else { rng.range(0.03, 0.085) };
            let p = w.a + u * (x + e * 0.5) + n * 0.03 * rng.signed();
            let slope = (ground(x + 0.5) - ground(x - 0.5)).atan();
            let (lean, half) = if flat {
                (0.05 * rng.signed(), v3(e * 0.5, rng.range(0.022, 0.05), w.thick * rng.range(0.40, 0.55)))
            } else {
                (0.20 + 0.16 * slow(818, p, 2.5) + 0.07 * rng.signed(), v3(e * 0.5, rng.range(0.07, 0.15), w.thick * rng.range(0.30, 0.46)))
            };
            let q = face * Quat::from_rotation_z(slope + lean) * Quat::from_rotation_y(0.10 * rng.signed()) * Quat::from_rotation_x(0.06 * rng.signed());
            lay(parts, m, rng, v3(p.x, ground(x) + top(x) + half.y * 0.85, p.y), q, half, 0.3);
            x += e + 0.006;
        } else {
            // Loose stones of the heart.
            for _ in 0..2 {
                let (sw, sh) = stone(rng, lime, 1.0);
                let half = v3((sw * 0.32).min(0.11), (sh * 0.5).min(0.05), rng.range(0.04, 0.10));
                let c = p + n * rng.signed() * w.thick * 0.28 + u * rng.signed() * 0.06;
                let q = any(rng, 0.35);
                let y = ground(x) + top(x) - 0.05 + 0.05 * rng.f();
                lay(parts, m, rng, v3(c.x, y, c.y), q, half, 0.32);
            }
            x += 0.13;
        }
        // What has come down lies in a heap at the foot, thinner away from it.
        let lost = w.h - top(x);
        if lost > 0.18 {
            for _ in 0..(lost * 5.0 * rng.range(0.4, 1.4)) as usize {
                let side = if rng.chance(0.5) { 1.0 } else { -1.0 };
                let r = rng.f();
                let away = 0.95 * r * r;
                let c = w.a + u * (x + rng.signed() * 0.35) + n * side * (w.thick * 0.5 - 0.05 + away);
                let y = if rng.chance(0.2) { 0.0 } else { 1.0 };
                let (sw, sh) = stone(rng, lime, y);
                let half = v3(sw * 0.45, sh * 0.5, rng.range(0.07, 0.14));
                let heap = 0.42 * lost * (1.0 - away).powi(2) * rng.f();
                let q = any(rng, 0.25 + 0.5 * heap);
                let y = t.height(c) + heap + half.y * rng.range(-0.3, 0.8);
                lay(parts, m, rng, v3(c.x, y, c.y), q, half, 0.3);
            }
        }
    }
}

fn lay(parts: &mut Vec<Part>, m: u32, rng: &mut Rng, c: Vec3, q: Quat, half: Vec3, rough: f32) {
    let k = half.min_element();
    let round = (k * rng.range(0.25, 0.6)).min(0.035);
    let mut p = Part::new(shape::BOX, m, c, q, half, rng.u32()).p(round, (k * rough).min(0.045)).tint(rng.f());
    p.shape_mat |= RUBBLE;
    parts.push(p);
}
fn core(parts: &mut Vec<Part>, c: Vec3, q: Quat, half: Vec3) {
    parts.push(Part::new(shape::BOX, mat::EARTH, c, q, half, 7));
}
