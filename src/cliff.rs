//! Limestone cliffs, bed by bed. A height field can only drape a face; here every bed follows
//! its own contour line, breaks at vertical joints, and stands out or sits back by its hardness.

use crate::util::*;
use crate::terrain::{HALF, SIZE, Terrain};
use crate::world::{Part, RUBBLE, mat, shape};
use glam::{Quat, Vec2, Vec3};
use std::collections::BTreeMap;
use std::f32::consts::TAU;

const M: usize = SIZE as usize;

/// The beds dip a little, all together.
fn dip(p: Vec2) -> f32 {
    0.022 * p.x - 0.013 * p.y
}

pub fn beds(seed: u64, t: &Terrain, out: &mut Vec<Part>) {
    let s = mix64(seed ^ 0xbed5) as u32;
    let at = |i: usize| Vec2::new((i % M) as f32, (i / M) as f32) - HALF + 0.5;
    // Height above the datum of the beds, smoothed enough for clean contours.
    let h: Vec<f32> = (0..M * M)
        .map(|i| {
            let p = at(i);
            let e = 0.8;
            let around = t.height(p + Vec2::X * e) + t.height(p - Vec2::X * e) + t.height(p + Vec2::Y * e) + t.height(p - Vec2::Y * e);
            0.4 * t.height(p) + 0.15 * around + dip(p)
        })
        .collect();
    let bare = |i: usize| {
        let p = at(i);
        let k = t.h.index(p);
        let steep = Vec2::new(h[i + 1] - h[i], h[i + M] - h[i]).length();
        t.lime.d[k] > 0.5 && t.rock.d[k] > 0.32 && steep > 0.75 && t.water_dist.d[k] > 1.5
    };
    let cells: Vec<usize> = (0..M * M).filter(|i| i % M > 1 && i % M < M - 2 && i / M > 1 && i / M < M - 2 && bare(*i)).collect();
    if cells.is_empty() {
        return;
    }
    let corners = |i: usize| [i, i + 1, i + M + 1, i + M];
    let low = cells.iter().map(|i| h[*i]).fold(f32::MAX, f32::min) - 2.0;
    let high = cells.iter().map(|i| h[*i]).fold(f32::MIN, f32::max) + 2.0;
    let mut rng = Rng::new(seed, 0xbed5);
    // Thick hard beds between packets of thin ones.
    let mut stack = vec![];
    let mut y = low;
    while y < high {
        let massive = 0.5 + 0.5 * noise(s ^ 3, y / 2.6, 0.5);
        let th = (0.18 + 1.75 * pow(sat(massive), 1.7)) * rng.range(0.75, 1.3);
        stack.push((y + 0.5 * th, th));
        y += th;
    }
    // Contours of the middle of every bed, as segments between grid edges.
    let mut lines: Vec<Vec<[u32; 2]>> = vec![vec![]; stack.len()];
    for &i in &cells {
        let c = corners(i);
        let v = c.map(|k| h[k]);
        let (lo, hi) = (v.iter().copied().fold(f32::MAX, f32::min), v.iter().copied().fold(f32::MIN, f32::max));
        let from = stack.partition_point(|b| b.0 < lo);
        for (b, &(level, _)) in stack.iter().enumerate().skip(from).take_while(|x| x.1.0 < hi) {
            // An edge is named by its first corner and its direction.
            let names = [2 * i, 2 * (i + 1) + 1, 2 * (i + M), 2 * i + 1];
            let cut: Vec<u32> = (0..4).filter(|&k| (v[k] < level) != (v[(k + 1) % 4] < level)).map(|k| names[k] as u32).collect();
            for two in cut.chunks_exact(2) {
                lines[b].push([two[0], two[1]]);
            }
        }
    }
    let place = |e: u32, level: f32| {
        let i = e as usize / 2;
        let j = if e % 2 == 0 { i + 1 } else { i + M };
        at(i).lerp(at(j), ((level - h[i]) / (h[j] - h[i])).clamp(0.0, 1.0))
    };
    for (b, segs) in lines.iter().enumerate() {
        let (level, th) = stack[b];
        let mut touch: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
        for (k, s) in segs.iter().enumerate() {
            touch.entry(s[0]).or_default().push(k);
            touch.entry(s[1]).or_default().push(k);
        }
        let mut used = vec![false; segs.len()];
        // Open lines from their ends first, closed ones after.
        let ends: Vec<u32> = touch.iter().filter(|x| x.1.len() == 1).chain(touch.iter().filter(|x| x.1.len() > 1)).map(|x| *x.0).collect();
        let hard = smooth(0.25, 1.0, th);
        for start in ends {
            let mut line = vec![place(start, level)];
            let mut e = start;
            while let Some(&k) = touch[&e].iter().find(|k| !used[**k]) {
                used[k] = true;
                e = if segs[k][0] == e { segs[k][1] } else { segs[k][0] };
                line.push(place(e, level));
            }
            if line.len() > 1 {
                course(s, t, &line, level, th, hard, &mut rng, out);
            }
        }
    }
}

/// One bed along one contour, cut into blocks by its joints.
#[allow(clippy::too_many_arguments)]
fn course(s: u32, t: &Terrain, line: &[Vec2], level: f32, th: f32, hard: f32, rng: &mut Rng, out: &mut Vec<Part>) {
    let mut run = vec![0.0f32];
    for w in line.windows(2) {
        run.push(run[run.len() - 1] + w[0].distance(w[1]));
    }
    let total = run[run.len() - 1];
    let on = |d: f32| {
        let k = run.partition_point(|r| *r < d).clamp(1, line.len() - 1);
        line[k - 1].lerp(line[k], ((d - run[k - 1]) / (run[k] - run[k - 1]).max(1e-4)).clamp(0.0, 1.0))
    };
    let mut d = -rng.range(0.0, 0.5);
    while d < total {
        let long = (th * rng.range(1.0, 5.5)).clamp(0.5, 5.0);
        // Most joints are closed: neighbours run into one another, few stand apart.
        let lap = if rng.chance(0.22) { -0.03 } else { 0.10 + 0.12 * long };
        let (a, b) = (on((d - lap).max(0.0)), on((d + long + lap).min(total)));
        d += long;
        let mid = (a + b) * 0.5;
        let along = (b - a).normalize_or(Vec2::X);
        let g = t.h.gradient(mid);
        let mut face = Vec2::new(-along.y, along.x);
        if face.dot(g) > 0.0 {
            face = -face;
        }
        // Buttresses and recesses run through many beds; each block adds its own step.
        let wave = noise(s ^ 5, mid.x / 3.3, mid.y / 3.3);
        if rng.chance(0.05 + 0.10 * (1.0 - hard)) {
            continue;
        }
        // From the true surface at the foot of the block, or the slope would swallow it.
        let foot = level - 0.5 * th;
        let bare = (0..28).map(|k| -0.6 + 0.15 * k as f32).find(|x| {
            [a, mid, b].iter().all(|q| t.height(*q + face * *x) + dip(*q) < foot + 0.1)
        });
        let Some(bare) = bare else { continue };
        let ahead = bare + lerp(-0.10, 0.34, hard) + 0.34 * wave + 0.20 * rng.signed();
        // Some beds part in two or three thinner ones for the length of a block.
        let parts = if th > 0.4 && rng.chance(0.45) { 2 + rng.below(2) } else { 1 };
        let mut low = level - 0.5 * th;
        // The last bed under the turf ends with it instead of standing out of the plateau.
        let turf = [a, mid, b].iter().map(|q| *q + face * (ahead - 2.4)).map(|q| t.height(q) + dip(q)).fold(f32::MAX, f32::min);
        let top = (level + 0.5 * th).min(turf + 0.10);
        for k in 0..parts {
            let high = if k + 1 == parts { top } else { low + (top - low) * rng.range(0.25, 0.65) };
            if high - low < 0.07 {
                break;
            }
            let half = Vec3::new(0.5 * a.distance(b), 0.5 * (high - low) * rng.range(1.02, 1.16), rng.range(0.7, 1.1) + 0.3 * th);
            let c = mid + face * (ahead - half.z + if parts > 1 { 0.16 * rng.signed() } else { 0.0 });
            let at = Vec3::new(c.x, 0.5 * (low + high) - dip(mid), c.y);
            let yaw = Quat::from_rotation_y(face.x.atan2(face.y) + 0.16 * rng.signed());
            let tilt = Quat::from_rotation_x(0.07 * rng.signed()) * Quat::from_rotation_z(0.022 + 0.03 * rng.signed());
            let mut p = Part::new(shape::BOX, mat::CLIFF, at, yaw * tilt, half, rng.u32()).tint(rng.f()).p(0.05 + 0.10 * rng.f(), (0.05 + 0.13 * (high - low)).min(0.19));
            p.shape_mat |= RUBBLE;
            out.push(p);
            low = high;
        }
        // What broke off lies at the foot, bigger pieces rolled farther.
        if rng.chance(0.30) {
            let size = 0.07 + 0.42 * rng.f() * rng.f();
            let mut q = mid + face * ahead;
            for _ in 0..14 {
                let g = t.h.gradient(q);
                if g.length() < 0.62 {
                    break;
                }
                q -= g.normalize_or(Vec2::X) * 0.9;
            }
            q += face * rng.f() * (0.6 + 6.0 * size) + along * rng.signed();
            if q.abs().max_element() < HALF - 2.0 && t.h.gradient(q).length() < 0.8 {
                let half = Vec3::new(1.0, rng.range(0.45, 0.8), rng.range(0.6, 0.95)) * size;
                let turn = Quat::from_rotation_y(rng.f() * TAU) * Quat::from_rotation_x(0.5 * rng.signed());
                let mut p = Part::new(shape::BOX, mat::CLIFF, Vec3::new(q.x, t.height(q) + half.y * 0.45, q.y), turn, half, rng.u32()).tint(rng.f()).p(0.02, 0.12 * size);
                p.shape_mat |= RUBBLE;
                out.push(p);
            }
        }
    }
}
