//! Tree growth. Broadleaves compete for space (space colonisation), conifers grow whorl
//! by whorl. Branch radii follow the pipe model, so every fork carries what is above it.

use crate::shapes::{half2, oct, oct16};
use crate::util::*;
use glam::{Vec2, Vec3};
use rayon::prelude::*;

pub const SPECIES: usize = 9;
pub const VARIANTS: usize = 5;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct WoodVertex {
    pub p: [f32; 3],
    pub n: [i16; 2],
    /// Metres along the branch, turns around it, radius, flexibility.
    pub uv: [f32; 4],
    pub sp: [u16; 2],
}

#[derive(Clone, Default)]
pub struct Variant {
    pub species: u32,
    pub height: f32,
    pub radius: f32,
    pub base_vertex: i32,
    pub first_index: u32,
    /// (thinnest radius included, index count), coarse to fine.
    pub cuts: Vec<(f32, u32)>,
    pub first_leaf: u32,
    pub leaf_count: u32,
}

#[derive(Default)]
pub struct Library {
    pub verts: Vec<WoodVertex>,
    pub idx: Vec<u32>,
    pub leaves: Vec<[u32; 4]>,
    pub variants: Vec<Variant>,
}

struct Leaf {
    p: Vec3,
    axis: Vec3,
    n: Vec3,
    size: f32,
}

struct Grown {
    chains: Vec<Vec<(Vec3, f32)>>,
    leaves: Vec<Leaf>,
}

struct Habit {
    h: f32,
    crown_base: f32,
    crown_r: f32,
    /// Height of the widest point inside the crown, 0..1.
    belly: f32,
    points: usize,
    step: f32,
    leaf: f32,
    per_twig: usize,
    droop: f32,
    trunks: usize,
}

fn habit(sp: usize) -> Habit {
    let h = |h, crown_base, crown_r, belly, points, step, leaf, per_twig, droop, trunks| Habit {
        h,
        crown_base,
        crown_r,
        belly,
        points,
        step,
        leaf,
        per_twig,
        droop,
        trunks,
    };
    match sp {
        0 => h(21.0, 0.26, 5.6, 0.40, 2100, 0.34, 0.110, 14, 0.02, 1),
        1 => h(17.0, 0.24, 6.4, 0.50, 2000, 0.34, 0.130, 12, 0.0, 1),
        2 => h(15.5, 0.28, 2.9, 0.38, 1300, 0.29, 0.075, 14, 0.16, 1),
        3 => h(14.0, 0.18, 3.1, 0.42, 1300, 0.29, 0.095, 12, 0.0, 2),
        4 => h(9.5, 0.20, 4.2, 0.55, 1300, 0.27, 0.120, 16, 0.14, 1),
        5 => h(4.9, 0.30, 2.4, 0.45, 800, 0.17, 0.082, 11, 0.05, 1),
        _ => h(4.3, 0.04, 2.3, 0.55, 700, 0.17, 0.092, 9, 0.02, 6),
    }
}

fn any_perp(d: Vec3) -> Vec3 {
    d.cross(if d.y.abs() < 0.9 { Vec3::Y } else { Vec3::X }).normalize()
}
fn unit(rng: &mut Rng) -> Vec3 {
    loop {
        let v = Vec3::new(rng.signed(), rng.signed(), rng.signed());
        let l = v.length();
        if l > 0.05 && l < 1.0 {
            return v / l;
        }
    }
}

fn broadleaf(sp: usize, rng: &mut Rng) -> Grown {
    let hb = habit(sp);
    let h = hb.h * rng.range(0.82, 1.12);
    let r = hb.crown_r * rng.range(0.85, 1.15);
    let base = hb.crown_base * h;
    // Lobes make the outline of the crown uneven, as neighbours and storms would.
    let lobes: Vec<(Vec3, f32)> = (0..7).map(|_| (unit(rng), rng.range(-0.30, 0.22))).collect();
    let mut attract = vec![];
    while attract.len() < hb.points {
        let t = rng.f();
        let p2 = Vec2::new(rng.signed(), rng.signed());
        let prof = if t < hb.belly {
            (sat(t / hb.belly) * 0.93 + 0.07).powf(0.5)
        } else {
            (1.0 - ((t - hb.belly) / (1.0 - hb.belly)).powi(2)).max(0.0).sqrt()
        };
        let d = Vec3::new(p2.x, (t - 0.5) * 1.6, p2.y).normalize_or_zero();
        let lob: f32 = 1.0 + lobes.iter().map(|(l, a)| a * d.dot(*l).max(0.0).powi(3)).sum::<f32>();
        let rad = prof * lob;
        let q = p2.length();
        // Light keeps the shell denser than the core.
        if q > rad || rng.f() > 0.35 + 0.65 * (q / rad.max(0.01)).powi(2).max(t * t) {
            continue;
        }
        attract.push(Vec3::new(p2.x * r, base + t * (h - base), p2.y * r));
    }
    let mut node: Vec<Vec3> = vec![];
    let mut parent: Vec<usize> = vec![];
    let step = hb.step;
    for _ in 0..hb.trunks {
        let mut p = if hb.trunks == 1 { Vec3::ZERO } else { Vec3::new(rng.signed(), 0.0, rng.signed()) * 0.22 };
        let mut d =
            if hb.trunks == 1 { Vec3::Y } else { (Vec3::Y + 0.35 * unit(rng) * Vec3::new(1.0, 0.0, 1.0)).normalize() };
        let mut par = usize::MAX;
        let top = if hb.trunks == 1 { base + 0.22 * (h - base) } else { h * rng.range(0.4, 0.7) };
        while p.y < top {
            node.push(p);
            parent.push(par);
            par = node.len() - 1;
            d = (d + 0.07 * unit(rng) + 0.05 * Vec3::Y).normalize();
            p += d * step;
        }
    }
    let (reach, kill) = (step * 11.0, step * 2.0);
    let mut near: Vec<(f32, usize)> = attract
        .iter()
        .map(|a| {
            node.iter()
                .enumerate()
                .map(|(i, n)| (n.distance_squared(*a), i))
                .min_by(|x, y| x.0.total_cmp(&y.0))
                .unwrap()
        })
        .collect();
    let mut alive = vec![true; attract.len()];
    for _ in 0..130 {
        let mut pull: std::collections::BTreeMap<usize, Vec3> = Default::default();
        for (k, a) in attract.iter().enumerate() {
            if alive[k] && near[k].0 < reach * reach {
                *pull.entry(near[k].1).or_insert(Vec3::ZERO) += (*a - node[near[k].1]).normalize_or_zero();
            }
        }
        if pull.is_empty() {
            break;
        }
        let first = node.len();
        for (i, d) in pull {
            let along = if parent[i] == usize::MAX { Vec3::Y } else { (node[i] - node[parent[i]]).normalize() };
            let d = (d.normalize_or_zero() + 0.45 * along + 0.16 * unit(rng) + Vec3::Y * (0.10 - hb.droop)).normalize();
            let q = node[i] + d * step;
            // Two attractors in balance would grow the same twig again and again.
            if node[first..].iter().any(|n| n.distance_squared(q) < step * step * 0.09) {
                continue;
            }
            node.push(q);
            parent.push(i);
        }
        if node.len() == first {
            break;
        }
        for (k, a) in attract.iter().enumerate() {
            if !alive[k] {
                continue;
            }
            for (i, n) in node.iter().enumerate().skip(first) {
                let d = n.distance_squared(*a);
                if d < near[k].0 {
                    near[k] = (d, i);
                }
            }
            alive[k] = near[k].0 > kill * kill;
        }
    }
    finish(node, parent, rng, hb.leaf, hb.per_twig, h, hb.droop)
}

/// Radii, smoothing, chains, twigs and leaves from a bare node graph.
fn finish(
    mut node: Vec<Vec3>,
    parent: Vec<usize>,
    rng: &mut Rng,
    leaf: f32,
    per_twig: usize,
    h: f32,
    droop: f32,
) -> Grown {
    let n = node.len();
    let mut area = vec![0.0f32; n];
    let mut kids: Vec<Vec<usize>> = vec![vec![]; n];
    for i in (0..n).rev() {
        if kids[i].is_empty() {
            area[i] = pow(0.0065, 2.35);
        }
        if parent[i] != usize::MAX {
            area[parent[i]] += area[i];
            kids[parent[i]].push(i);
        }
    }
    let radius: Vec<f32> = area.iter().map(|a| pow(*a, 1.0 / 2.35) * lerp(0.9, 1.25, sat(h / 20.0))).collect();
    for _ in 0..2 {
        let c = node.clone();
        for i in 0..n {
            if parent[i] != usize::MAX && !kids[i].is_empty() {
                let k = *kids[i].iter().max_by(|a, b| radius[**a].total_cmp(&radius[**b]).then(b.cmp(a))).unwrap();
                node[i] = c[i] * 0.5 + (c[parent[i]] + c[k]) * 0.25;
            }
        }
    }
    let mut chains = vec![];
    let mut leaves = vec![];
    let mut starts: Vec<usize> = (0..n).filter(|&i| parent[i] == usize::MAX).collect();
    while let Some(s) = starts.pop() {
        let mut c = vec![];
        if parent[s] != usize::MAX {
            c.push((node[parent[s]], radius[s].min(radius[parent[s]] * 0.8)));
        }
        let mut i = s;
        loop {
            // Root flare.
            let flare = if radius[s] > 0.06 { 1.0 + 0.75 * exp(-node[i].y / 0.32) } else { 1.0 };
            c.push((node[i], radius[i] * flare));
            let Some(&k) = kids[i].iter().max_by(|a, b| radius[**a].total_cmp(&radius[**b]).then(b.cmp(a))) else {
                break;
            };
            starts.extend(kids[i].iter().filter(|&&x| x != k));
            i = k;
        }
        if c.len() > 1 {
            chains.push(c);
        }
    }
    // Leafy twigs on everything thin enough.
    let centre = node.iter().sum::<Vec3>() / n as f32;
    for i in 0..n {
        if parent[i] == usize::MAX || radius[i] > 0.024 || node[i].y < h * 0.06 {
            continue;
        }
        let along = (node[i] - node[parent[i]]).normalize_or_zero();
        let count = if kids[i].is_empty() { 4 } else { 2 };
        for _ in 0..count {
            let out = (node[i] - centre).normalize_or_zero();
            let mut d = (along * 0.8 + 0.9 * unit(rng) + 0.5 * out + Vec3::Y * (0.12 - 1.6 * droop)).normalize();
            let len = leaf * rng.range(3.2, 6.0);
            let mut p = node[parent[i]].lerp(node[i], rng.f());
            let mut c = vec![(p, 0.0034)];
            let m = 4;
            for j in 1..=m {
                d = (d + 0.16 * unit(rng) - Vec3::Y * droop * 0.9).normalize();
                p += d * len / m as f32;
                c.push((p, 0.0034 - 0.0022 * j as f32 / m as f32));
            }
            for j in 0..per_twig {
                let t = (j as f32 + 0.6) / per_twig as f32 * m as f32;
                let (a, f) = ((t as usize).min(m - 1), t.fract());
                let q = c[a].0.lerp(c[a + 1].0, f);
                let side = any_perp(d);
                let up = (Vec3::Y * 1.15 + 0.55 * unit(rng) + 0.35 * out).normalize();
                let s = if j % 2 == 0 { 1.0 } else { -1.0 };
                let ax = (d * 0.75 + side * s * 0.9 - Vec3::Y * (0.12 + droop * 2.0) + 0.35 * unit(rng)).normalize();
                let nn = (up - ax * up.dot(ax)).normalize_or_zero();
                leaves.push(Leaf { p: q, axis: ax, n: nn, size: leaf * rng.range(0.70, 1.18) });
            }
            chains.push(c);
        }
    }
    Grown { chains, leaves }
}

fn conifer(sp: usize, rng: &mut Rng) -> Grown {
    let pine = sp == 7;
    let h = if pine { rng.range(14.0, 20.0) } else { rng.range(17.0, 27.0) };
    let reach = if pine { rng.range(2.8, 3.8) } else { rng.range(2.9, 3.9) };
    let r0 = h * if pine { 0.0125 } else { 0.0115 };
    let mut chains = vec![];
    let mut leaves = vec![];
    let bend = [rng.signed() * 0.10, rng.signed() * 0.10];
    let at = |y: f32| {
        let t = y / h;
        Vec3::new(
            bend[0] * h * 0.25 * t * t + if pine { 0.18 * sin(y * 0.7 + bend[0] * 40.0) } else { 0.0 },
            y,
            bend[1] * h * 0.25 * t * t,
        )
    };
    let trunk_r = |y: f32| r0 * pow(1.0 - y / h * 0.985, 0.85) * (1.0 + 0.75 * exp(-y / 0.35));
    chains.push(
        (0..=44)
            .map(|k| {
                let y = h * pow(k as f32 / 44.0, 1.25);
                (at(y), trunk_r(y))
            })
            .collect::<Vec<_>>(),
    );
    let crown = if pine { h * rng.range(0.42, 0.58) } else { h * rng.range(0.06, 0.16) };
    let mut y = crown;
    let mut turn = rng.f() * 6.0;
    while y < h - 0.25 {
        let t = (y - crown) / (h - crown);
        let prof = if pine {
            (1.0 - t * t).max(0.0).sqrt() * smooth(-0.35, 0.3, t)
        } else {
            pow(1.0 - t, 0.82) * smooth(-0.30, 0.10, t)
        };
        let n = if pine { 4 } else { 6 };
        turn += 0.7;
        for k in 0..n {
            if rng.chance(if pine { 0.18 } else { 0.07 }) {
                continue;
            }
            let a = turn + (k as f32 + rng.signed() * 0.25) / n as f32 * std::f32::consts::TAU;
            let len = (reach * prof * rng.range(0.72, 1.12)).max(0.22);
            let mut d =
                Vec3::new(cos(a), if pine { 0.35 + 0.5 * t } else { lerp(-0.05, 0.85, t * t) }, sin(a)).normalize();
            let p0 = at(y + rng.signed() * 0.12);
            let br = (0.0075 * len + 0.004).min(trunk_r(y) * 0.6);
            let m = ((len / 0.24) as usize).clamp(3, 16);
            let mut c = vec![(p0, br)];
            let mut p = p0;
            for j in 1..=m {
                let s = j as f32 / m as f32;
                // Spruce limbs sag, then lift at the tip.
                let pitch = if pine { 0.05 } else { lerp(-0.13, 0.17, s) * (1.0 - t) };
                d = (d + Vec3::Y * pitch + unit(rng) * if pine { 0.16 } else { 0.05 }).normalize();
                p += d * len / m as f32;
                c.push((p, lerp(br, 0.003, s)));
                let side = d.cross(Vec3::Y).normalize_or_zero();
                let sprig = if pine { 0.21 } else { 0.19 };
                if s > if pine { 0.42 } else { 0.10 } || len < 0.8 {
                    // Side shoots, each clothed in sprigs.
                    for w in [-1.0f32, 1.0] {
                        let sl = (len * 0.42 * (1.12 - s)).clamp(0.16, 0.95) * rng.range(0.7, 1.15);
                        let sd = (d * 0.75 + side * w - Vec3::Y * if pine { -0.25 } else { 0.24 * (1.0 - t) }
                            + 0.2 * unit(rng))
                        .normalize();
                        let cnt = ((sl / 0.095) as usize).max(2);
                        if sl > 0.3 {
                            chains.push(vec![(p, 0.0042), (p + sd * sl * 0.5, 0.003), (p + sd * sl, 0.0014)]);
                        }
                        for q in 0..cnt {
                            let f = q as f32 / cnt as f32;
                            let z = if q % 2 == 0 { 0.55 } else { -0.55 };
                            let ax = (sd + sd.cross(Vec3::Y).normalize_or_zero() * z + 0.22 * unit(rng)
                                - Vec3::Y * if pine { -0.3 } else { 0.12 })
                            .normalize();
                            let up = (Vec3::Y + 0.45 * unit(rng)).normalize();
                            leaves.push(Leaf {
                                p: p + sd * sl * f,
                                axis: ax,
                                n: (up - ax * up.dot(ax)).normalize_or_zero(),
                                size: sprig * rng.range(0.75, 1.15),
                            });
                        }
                    }
                }
                let up = (Vec3::Y + 0.4 * unit(rng)).normalize();
                if s > 0.3 {
                    leaves.push(Leaf { p, axis: d, n: (up - d * up.dot(d)).normalize_or_zero(), size: sprig * 1.1 });
                }
            }
            chains.push(c);
        }
        y += if pine { 0.62 } else { lerp(0.44, 0.30, t) } * rng.range(0.8, 1.2);
    }
    // Dead snags under the living crown.
    let snags = if pine { 9 } else { 7 };
    for _ in 0..snags {
        let y = rng.range(crown * 0.25, crown.max(1.2));
        let a = rng.f() * std::f32::consts::TAU;
        let d = Vec3::new(cos(a), -0.12, sin(a));
        let l = rng.range(0.25, 1.1);
        chains.push(vec![
            (at(y), 0.012),
            (at(y) + d * l * 0.5 + unit(rng) * 0.05, 0.008),
            (at(y) + d * l + unit(rng) * 0.12, 0.003),
        ]);
    }
    Grown { chains, leaves }
}

fn mesh(g: Grown, sp: usize, rng: &mut Rng) -> (Variant, Vec<WoodVertex>, Vec<u32>, Vec<[u32; 4]>) {
    let mut chains = g.chains;
    chains.sort_by(|a, b| b[0].1.max(b[1].1).total_cmp(&a[0].1.max(a[1].1)));
    let (mut v, mut idx, mut cuts) = (vec![], vec![], vec![]);
    let (mut top, mut wide) = (0.0f32, 0.0f32);
    let mut thr = [0.10f32, 0.05, 0.025, 0.012, 0.006, 0.0].into_iter().peekable();
    for c in &chains {
        let r = c[0].1.max(c[1].1);
        while thr.peek().is_some_and(|t| r < *t) {
            cuts.push((thr.next().unwrap(), idx.len() as u32));
        }
        let seg = if r > 0.12 {
            16
        } else if r > 0.05 {
            10
        } else if r > 0.018 {
            7
        } else if r > 0.006 {
            5
        } else {
            3
        };
        let b0 = v.len() as u32;
        let mut side = any_perp((c[1].0 - c[0].0).normalize_or_zero());
        let mut along = 0.0;
        for (k, (p, rad)) in c.iter().enumerate() {
            let a = c[k.saturating_sub(1)].0;
            let b = c[(k + 1).min(c.len() - 1)].0;
            let d = (b - a).normalize_or_zero();
            side = (side - d * side.dot(d)).normalize_or_zero();
            let bi = d.cross(side);
            if k > 0 {
                along += p.distance(c[k - 1].0);
            }
            top = top.max(p.y);
            wide = wide.max(Vec2::new(p.x, p.z).length());
            for s in 0..=seg {
                let t = s as f32 / seg as f32;
                let an = t * std::f32::consts::TAU;
                let dir = side * cos(an) + bi * sin(an);
                // Old trunks are fluted, more so at the foot.
                let flute =
                    if r > 0.08 { 1.0 + (0.05 + 0.16 * exp(-p.y / 0.5)) * sin(an * 5.0 + p.y * 0.4) } else { 1.0 };
                let o = oct(dir);
                let flex = sat(1.0 - rad / 0.03);
                v.push(WoodVertex {
                    p: (*p + dir * *rad * flute).to_array(),
                    n: [(o.x * 32767.0) as i16, (o.y * 32767.0) as i16],
                    uv: [along, t, *rad, flex],
                    sp: [sp as u16, 0],
                });
            }
        }
        let w = seg as u32 + 1;
        for k in 0..c.len() as u32 - 1 {
            for s in 0..seg as u32 {
                let q = b0 + k * w + s;
                idx.extend([q, q + 1, q + w, q + 1, q + w + 1, q + w]);
            }
        }
    }
    for t in thr {
        cuts.push((t, idx.len() as u32));
    }
    let mut lv = g.leaves;
    // Fisher-Yates: any prefix must be an even thinning of the crown.
    for i in (1..lv.len()).rev() {
        lv.swap(i, rng.below(i + 1));
    }
    lv.truncate(64_000);
    let leaves: Vec<[u32; 4]> =
        lv.iter().map(|l| [half2(l.p.x, l.p.y), half2(l.p.z, l.size), oct16(l.axis), oct16(l.n)]).collect();
    let var = Variant {
        species: sp as u32,
        height: top,
        radius: wide,
        cuts,
        leaf_count: leaves.len() as u32,
        ..Default::default()
    };
    (var, v, idx, leaves)
}

/// The same library serves every seed: species do not change, forests do.
pub fn grow_library() -> Library {
    let grown: Vec<_> = (0..SPECIES * VARIANTS)
        .into_par_iter()
        .map(|k| {
            let sp = k / VARIANTS;
            let mut rng = Rng::new(0x7ee5, k as u64);
            let g = if sp == 6 || sp == 7 { conifer(sp, &mut rng) } else { broadleaf(sp, &mut rng) };
            mesh(g, sp, &mut rng)
        })
        .collect();
    let mut lib = Library::default();
    for (mut var, v, i, l) in grown {
        var.base_vertex = lib.verts.len() as i32;
        var.first_index = lib.idx.len() as u32;
        var.first_leaf = lib.leaves.len() as u32;
        lib.verts.extend(v);
        lib.idx.extend(i);
        lib.leaves.extend(l);
        lib.variants.push(var);
    }
    lib
}
