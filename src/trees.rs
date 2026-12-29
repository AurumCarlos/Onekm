//! Tree growth. A tree is described by a `Spec`: species, form, size, crown among its
//! neighbours. Broadleaves fill that crown by competing for space (space colonisation),
//! conifers grow whorl by whorl. Radii follow the pipe model, tuned to the trunk asked for.
//!
//! The same function grows the shared library, seen from afar, and one unique tree for each
//! individual close to the eye.

use crate::flora::{self, Kind, WOODS};
use crate::shapes::{half2, oct, oct16};
use crate::util::*;
use glam::{Vec2, Vec3};
use rayon::prelude::*;
use std::f32::consts::TAU;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[repr(u8)]
pub enum Form {
    /// Grown among neighbours: tall bole, narrow crown.
    Forest,
    /// Grown in the open: short bole, wide crown.
    Open,
    /// Several stems from one stool, cut long ago.
    Coppice,
    /// Very old: huge short bole, hollow, dead limbs.
    Veteran,
    Sapling,
    /// Dead, standing, losing its limbs.
    Snag,
    /// Blown over, with its root plate.
    Fallen,
    Stump,
    /// Bush branching from the ground.
    Bush,
}

#[derive(Clone, Copy, Debug)]
pub struct Spec {
    pub species: usize,
    pub form: Form,
    pub height: f32,
    pub radius: f32,
    /// Trunk radius at breast height.
    pub bole: f32,
    /// Height of the lowest living branch.
    pub base: f32,
    /// Crown reach by octant, relative to `radius`.
    pub sides: [f32; 8],
    /// Finer bark, roots and branch ends.
    pub fine: bool,
    pub seed: u64,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct WoodVertex {
    pub p: [f32; 3],
    pub n: [i16; 2],
    /// Metres along the branch, turns around it plus 2 x tissue, radius, flexibility.
    pub uv: [f32; 4],
    pub sp: [u16; 2],
}

/// Tissue of a chain, told apart by the shader.
#[derive(Clone, Copy, PartialEq)]
enum Tissue {
    Bark = 0,
    /// Broken or sawn wood.
    Wood = 1,
    /// Soil held by a root plate.
    Soil = 2,
}

#[derive(Clone, Default)]
pub struct Variant {
    pub species: u32,
    pub form: u8,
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
    /// Shoots: base, length, direction, facing. Each carries `SHOOT` leaves drawn by the shader.
    pub leaves: Vec<[u32; 4]>,
    pub variants: Vec<Variant>,
    /// First variant of each species.
    pub first: Vec<usize>,
    /// First variant that is an animal.
    pub beasts: usize,
}

/// Leaves per shoot, as in `trees.wgsl`.
pub const SHOOT: f32 = 8.0;

/// What one tree gives to the GPU.
pub struct Mesh {
    pub var: Variant,
    pub verts: Vec<WoodVertex>,
    pub idx: Vec<u32>,
    pub leaves: Vec<[u32; 4]>,
}

struct Shoot {
    p: Vec3,
    axis: Vec3,
    n: Vec3,
    size: f32,
}
struct Chain {
    pts: Vec<(Vec3, f32)>,
    tissue: Tissue,
    /// Closed by a cap of bare wood.
    cap: bool,
    /// Radius of the limb it springs from: wood swells there.
    collar: f32,
}
#[derive(Default)]
struct Grown {
    chains: Vec<Chain>,
    leaves: Vec<Shoot>,
    /// For each stem, the directions of its main roots and their strength.
    spurs: Vec<(Vec3, Vec<(f32, f32)>)>,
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
fn flat(a: f32) -> Vec3 {
    Vec3::new(cos(a), 0.0, sin(a))
}

/// Attractors binned so that a new node only talks to its surroundings.
struct Cloud {
    cell: f32,
    lo: Vec3,
    n: [usize; 3],
    bins: Vec<Vec<u32>>,
}
impl Cloud {
    fn new(p: &[Vec3], cell: f32) -> Cloud {
        let (mut lo, mut hi) = (Vec3::splat(1e9), Vec3::splat(-1e9));
        for q in p {
            lo = lo.min(*q);
            hi = hi.max(*q);
        }
        let d = ((hi - lo) / cell).max(Vec3::ZERO);
        let n = [d.x as usize + 1, d.y as usize + 1, d.z as usize + 1];
        let mut c = Cloud { cell, lo, n, bins: vec![vec![]; n[0] * n[1] * n[2]] };
        for (k, q) in p.iter().enumerate() {
            let i = c.at(*q);
            let id = (i[2] as usize * n[1] + i[1] as usize) * n[0] + i[0] as usize;
            c.bins[id].push(k as u32);
        }
        c
    }
    fn at(&self, q: Vec3) -> [i32; 3] {
        let d = ((q - self.lo) / self.cell).floor();
        [d.x as i32, d.y as i32, d.z as i32]
    }
    fn each(&self, q: Vec3, mut f: impl FnMut(usize)) {
        let c = self.at(q);
        for z in (c[2] - 1).max(0)..=(c[2] + 1).min(self.n[2] as i32 - 1) {
            for y in (c[1] - 1).max(0)..=(c[1] + 1).min(self.n[1] as i32 - 1) {
                for x in (c[0] - 1).max(0)..=(c[0] + 1).min(self.n[0] as i32 - 1) {
                    for k in &self.bins[(z as usize * self.n[1] + y as usize) * self.n[0] + x as usize] {
                        f(*k as usize);
                    }
                }
            }
        }
    }
}

/// Reach of the crown toward `a`, smooth between octants.
fn side(s: &Spec, a: f32) -> f32 {
    let t = (a / TAU).rem_euclid(1.0) * 8.0;
    let (i, f) = (t as usize % 8, t.fract());
    lerp(s.sides[i], s.sides[(i + 1) % 8], f * f * (3.0 - 2.0 * f))
}

/// 1 for a small tree held back under the canopy, 0 for one that has reached the light.
fn waiting(s: &Spec) -> f32 {
    match s.form {
        Form::Forest => 1.0 - smooth(0.30, 0.68, s.height / WOODS[s.species].height),
        Form::Sapling => 0.7,
        _ => 0.0,
    }
}

struct Nodes {
    p: Vec<Vec3>,
    parent: Vec<usize>,
}

fn broadleaf(s: &Spec, rng: &mut Rng) -> Grown {
    let w = &WOODS[s.species];
    let (h, r) = (s.height, s.radius);
    // Trees waiting in the shade keep low, sparse, flat branches.
    let wait = waiting(s);
    let base = s.base.min(h * 0.85) * lerp(1.0, 0.45, wait);
    let dead = matches!(s.form, Form::Snag | Form::Fallen);
    let step = (0.10 + 0.0115 * h).min(0.36) * if s.form == Form::Bush { 0.85 } else { 1.0 };
    // A sapling is as ragged as a bush: a few shoots ahead of the others, never a ball.
    let low = matches!(s.form, Form::Bush | Form::Sapling);
    // Storms, shade and old wounds make the outline uneven.
    let lobes: Vec<(Vec3, f32)> = (0..9).map(|_| (unit(rng), rng.range(-0.42, 0.24) * if low { 1.7 } else { 1.0 })).collect();
    // Foliage gathers in clouds with gaps between them, never in an even shell.
    let puff = (0.24 * r + 0.25, rng.u32(), if low { 0.16 } else { 0.04 });
    let volume = 2.0 * r * r * (h - base);
    let full = (volume / (step * step * step * 9.0)).clamp(120.0, if s.fine { 4800.0 } else { 2600.0 });
    let want = (full * if dead { 0.22 } else { 1.0 }) as usize;
    let mut attract = vec![];
    let belly = if s.form == Form::Open { 0.42 } else if low { (w.belly * rng.range(0.5, 1.7)).clamp(0.15, 0.85) } else { w.belly };
    // A bush leans to the light and has lost a side to browsing or to a fallen limb.
    let (tip, bite) = if low { (flat(rng.f() * TAU) * rng.range(0.0, 0.55), (flat(rng.f() * TAU) + Vec3::Y * rng.range(-0.3, 0.9)).normalize()) } else { (Vec3::ZERO, Vec3::Y) };
    let mut tries = 0;
    while attract.len() < want && tries < want * 60 {
        tries += 1;
        let t = rng.f();
        let p2 = Vec2::new(rng.signed(), rng.signed()) * 1.25;
        let prof = if t < belly {
            (sat(t / belly) * 0.90 + 0.10).powf(0.6)
        } else {
            (1.0 - ((t - belly) / (1.0 - belly)).powi(2)).max(0.0).sqrt()
        };
        let d = Vec3::new(p2.x, (t - 0.5) * 1.6, p2.y).normalize_or_zero();
        let lob: f32 = 1.0 + lobes.iter().map(|(l, a)| a * d.dot(*l).max(0.0).powi(4)).sum::<f32>();
        // Shrubs have no outline to speak of: shoots run out wherever there was light.
        let wild = if low { 0.85 } else { lerp(0.22, 0.95, wait) };
        let edge = 1.0 + wild * noise(puff.1 ^ 9, d.x * 1.9 + d.y * 1.3, d.z * 1.9 - d.y * 1.1);
        let gnawed = if low { 1.0 - 0.55 * smooth(0.45, 0.85, d.dot(bite)) } else { 1.0 };
        let rad = prof * lob * edge * gnawed * side(s, atan2(p2.y, p2.x));
        let q = (p2 - Vec2::new(tip.x, tip.z) * t * t).length();
        // Light keeps the shell denser than the core.
        if q > rad || rng.f() > 0.22 + 0.78 * (q / rad.max(0.01)).powi(2).max(t * t) {
            continue;
        }
        let q = Vec3::new(p2.x * r, base + t * (h - base), p2.y * r);
        let c = puff.0;
        let k = noise(puff.1, (q.x + 0.8 * q.y) / c, (q.z - 0.7 * q.y) / c) + noise(puff.1 ^ 5, (q.x - 0.9 * q.y) / c, (q.z + 0.5 * q.x) / c);
        if k < puff.2 - 0.12 {
            continue;
        }
        attract.push(q);
    }
    let mut g = Nodes { p: vec![], parent: vec![] };
    // Stems. Their wandering is slow bends, never a zigzag.
    let stems = match s.form {
        Form::Coppice => 4 + rng.below(6),
        Form::Bush if w.apical < 0.1 => 5 + rng.below(6),
        Form::Bush => 1 + rng.below(3),
        _ => 1,
    };
    let stool = if s.form == Form::Coppice { 0.26 + 0.075 * stems as f32 + 0.8 * s.bole } else { 0.03 * h };
    let turn = rng.f() * TAU;
    for k in 0..stems {
        let out = flat(turn + (k as f32 + 0.35 * rng.signed()) / stems as f32 * TAU);
        let tilt = if stems == 1 { 0.0 } else { rng.range(0.16, 0.55) };
        let mut p = if stems == 1 { Vec3::ZERO } else { out * stool * rng.range(0.5, 1.0) };
        let lead = if s.form == Form::Veteran { 0.05 } else { w.apical };
        let top = match s.form {
            Form::Bush => h * rng.range(0.35, 0.75),
            Form::Coppice => lerp(base, h, 0.55 * lead + 0.10) * rng.range(0.70, 1.08),
            _ => lerp(base * 1.05, h * 0.97, if s.form == Form::Open { lead * (0.35 + 0.65 * ((s.seed >> 5) % 101) as f32 / 100.0) } else { lead }),
        };
        let mut d = (Vec3::Y + out * tilt).normalize();
        let (f1, f2) = (rng.range(0.5, 1.1), rng.range(1.3, 2.6));
        let ph = [rng.f() * TAU, rng.f() * TAU, rng.f() * TAU, rng.f() * TAU];
        let bend = w.wiggle * if dead { 0.45 } else if s.form == Form::Sapling { 0.7 } else { 1.0 };
        let mut par = usize::MAX;
        while p.y < top {
            g.p.push(p);
            g.parent.push(par);
            par = g.p.len() - 1;
            let y = p.y;
            let sway = Vec3::new(sin(y * f1 + ph[0]) + 0.5 * sin(y * f2 + ph[1]), 0.0, sin(y * f1 * 0.9 + ph[2]) + 0.5 * sin(y * f2 + ph[3]));
            // Stems lean out of the stool, then seek the light above.
            let want = (Vec3::Y + sway * bend * 0.55 + out * tilt * exp(-y / (0.3 * h))).normalize();
            d = d.lerp(want, 0.35).normalize();
            p += d * step;
        }
    }
    let reach = step * 9.0;
    let kill = step * 1.9;
    let cloud = Cloud::new(&attract, reach);
    let mut near = vec![(f32::MAX, 0usize); attract.len()];
    let mut alive = vec![true; attract.len()];
    // Attractors out of reach of any stem still pull its nearest node.
    let mut far = true;
    let update = |near: &mut [(f32, usize)], alive: &mut [bool], p: Vec3, i: usize| {
        cloud.each(p, |k| {
            if alive[k] {
                let d = p.distance_squared(attract[k]);
                if d < near[k].0 {
                    near[k] = (d, i);
                    alive[k] = d > kill * kill;
                }
            }
        });
    };
    for i in 0..g.p.len() {
        update(&mut near, &mut alive, g.p[i], i);
    }
    let rise = lerp(0.10, 0.02, wait) - w.droop;
    for _ in 0..150 {
        let mut pull: std::collections::BTreeMap<usize, Vec3> = Default::default();
        for (k, a) in attract.iter().enumerate() {
            if alive[k] && near[k].0 < reach * reach {
                *pull.entry(near[k].1).or_insert(Vec3::ZERO) += (*a - g.p[near[k].1]).normalize_or_zero();
            }
        }
        if pull.is_empty() {
            if !far || attract.is_empty() {
                break;
            }
            far = false;
            let c = attract.iter().sum::<Vec3>() / attract.len() as f32;
            let i = (0..g.p.len()).min_by(|a, b| g.p[*a].distance(c).total_cmp(&g.p[*b].distance(c))).unwrap_or(0);
            pull.insert(i, (c - g.p.get(i).copied().unwrap_or(Vec3::ZERO)).normalize_or(Vec3::Y));
        }
        let first = g.p.len();
        for (i, d) in pull {
            let along = if g.parent[i] == usize::MAX { Vec3::Y } else { (g.p[i] - g.p[g.parent[i]]).normalize_or_zero() };
            let d = (d.normalize_or_zero() + 0.50 * along + (0.10 + 0.6 * w.wiggle) * unit(rng) + Vec3::Y * rise)
                .normalize_or(Vec3::Y);
            let q = g.p[i] + d * step;
            // Two attractors in balance would grow the same twig again and again.
            if g.p[first..].iter().any(|n| n.distance_squared(q) < step * step * 0.09) {
                continue;
            }
            g.p.push(q);
            g.parent.push(i);
        }
        if g.p.len() == first {
            break;
        }
        for i in first..g.p.len() {
            update(&mut near, &mut alive, g.p[i], i);
        }
    }
    let mut out = finish(g, s, rng);
    if s.form == Form::Coppice {
        // The stool: a low knot of old cuts, wider than any stem it carries.
        for k in 0..3 + stems / 2 {
            let c = flat(turn + 2.4 * k as f32) * stool * 0.55 * (k > 0) as u8 as f32;
            let (r, y) = (stool * rng.range(0.34, 0.55), rng.range(0.10, 0.30));
            let l = flat(rng.f() * TAU) * 0.05;
            out.chains.push(Chain { pts: vec![(c - Vec3::Y * 0.1, r * 1.15), (c + Vec3::Y * y * 0.5 + l * 0.5, r), (c + Vec3::Y * y + l, r * 0.74), (c + Vec3::Y * y * 1.2 + l, r * 0.36), (c + Vec3::Y * y * 1.27 + l, 0.01)], tissue: Tissue::Bark, cap: false, collar: 0.0 });
        }
    }
    if dead && !out.chains.is_empty() {
        // What is left of the limbs: stubs of every length, thicker toward the top, broken off short.
        let trunk = out.chains[0].pts.clone();
        for _ in 0..(4.0 + 1.1 * h) as usize {
            let k = (pow(rng.f(), 0.6) * (trunk.len() - 1) as f32) as usize;
            let (p, tr) = trunk[k];
            if p.y < 0.12 * h {
                continue;
            }
            let d = (flat(rng.f() * TAU) + Vec3::Y * rng.range(-0.05, 0.75)).normalize();
            let l = tr + 0.05 + 1.5 * rng.f().powi(3) * s.radius.min(1.6);
            let br = tr * rng.range(0.14, 0.42);
            out.chains.push(Chain {
                pts: vec![
                    (p, br * 1.25),
                    (p + d * l * 0.5 + unit(rng) * 0.05 * l, br),
                    (p + d * l + unit(rng) * 0.14 * l, br * rng.range(0.45, 0.8)),
                ],
                tissue: Tissue::Bark,
                cap: true,
                collar: tr,
            });
        }
    }
    if !dead && s.form != Form::Bush && s.form != Form::Sapling {
        // Limbs killed by the shade below the living crown.
        let trunk: Vec<(Vec3, f32)> = out.chains[0].pts.clone();
        for _ in 0..(base * 0.8) as usize {
            let y = rng.range(0.35, 1.0) * base;
            let Some((p, tr)) = trunk.iter().find(|q| q.0.y > y).copied() else { continue };
            let d = (flat(rng.f() * TAU) + Vec3::Y * rng.range(-0.1, 0.5)).normalize();
            let l = rng.range(0.12, 1.3);
            let br = (0.02 * l + 0.006).min(tr * 0.5);
            out.chains.push(Chain {
                pts: vec![
                    (p, br * 1.2),
                    (p + d * (tr + l * 0.45) + unit(rng) * 0.05 * l, br),
                    (p + d * (tr + l) + unit(rng) * 0.16 * l - Vec3::Y * 0.08 * l, br * 0.45),
                ],
                tissue: Tissue::Bark,
                cap: true,
                collar: 0.0,
            });
        }
    }
    out
}

/// Radii, smoothing, chains and leafy shoots from a bare node graph.
fn finish(mut g: Nodes, s: &Spec, rng: &mut Rng) -> Grown {
    let w = &WOODS[s.species];
    let n = g.p.len();
    let dead = matches!(s.form, Form::Snag | Form::Fallen);
    let mut tips = vec![0.0f32; n];
    let mut kids: Vec<Vec<usize>> = vec![vec![]; n];
    for i in (0..n).rev() {
        if kids[i].is_empty() {
            tips[i] = 1.0;
        }
        let p = g.parent[i];
        if p != usize::MAX {
            tips[p] += tips[i];
            kids[p].push(i);
        }
    }
    // Exponent of the pipe model that gives the trunk its real girth.
    let tip = 0.0042f32;
    let most = (0..n).filter(|&i| g.parent[i] == usize::MAX).map(|i| tips[i]).fold(1.0, f32::max);
    let e = (ln(s.bole.max(tip * 1.5) / tip) / ln(most.max(3.0))).clamp(0.25, 0.95);
    let radius: Vec<f32> = tips.iter().map(|a| tip * pow(*a, e)).collect();
    let main = |i: usize, kids: &[Vec<usize>]| -> Option<usize> {
        kids[i].iter().copied().max_by(|a, b| radius[*a].total_cmp(&radius[*b]).then(b.cmp(a)))
    };
    for _ in 0..2 {
        let c = g.p.clone();
        for i in 0..n {
            if g.parent[i] != usize::MAX
                && let Some(k) = main(i, &kids)
            {
                g.p[i] = c[i] * 0.5 + (c[g.parent[i]] + c[k]) * 0.25;
            }
        }
    }
    let node = &g.p;
    // Dead crowns lose their fine wood first; a storm takes the top.
    let snap = if dead { s.height * rng.range(0.45, 0.95) } else { f32::MAX };
    let keep = if dead { 0.016 } else { 0.0 };
    let mut out = Grown::default();
    let mut starts: Vec<usize> = (0..n).rev().filter(|&i| g.parent[i] == usize::MAX).collect();
    let mut trunk = true;
    while let Some(k0) = starts.pop() {
        let mut c = vec![];
        let from = g.parent[k0];
        if from != usize::MAX {
            c.push((node[from], radius[k0].min(radius[from] * 0.8)));
        }
        let mut i = k0;
        let mut broken = false;
        loop {
            if radius[i] < keep || node[i].y > snap || (dead && trunk && radius[i] < 0.42 * s.bole) || (dead && !trunk && c.len() > 2 && rng.chance(0.10)) {
                broken = true;
                break;
            }
            c.push((node[i], radius[i]));
            let Some(k) = main(i, &kids) else { break };
            starts.extend(kids[i].iter().filter(|&&x| x != k));
            i = k;
        }
        if c.len() > 1 {
            // The first chain is a stem: it carries the flare of the foot.
            out.chains.push(Chain { pts: c, tissue: Tissue::Bark, cap: broken, collar: if from != usize::MAX { radius[from] } else { 0.0 } });
        }
        trunk = false;
    }
    if dead || s.form == Form::Stump {
        return out;
    }
    // Shoots on everything thin enough, as many as the leaf area asks for.
    let ends: Vec<usize> = (0..n)
        .filter(|&i| g.parent[i] != usize::MAX && radius[i] < 0.019 && node[i].y > 0.05 * s.height)
        .collect();
    if ends.is_empty() {
        return out;
    }
    let one = w.leaf * w.leaf * w.aspect * 0.68;
    let crown = 0.8 * std::f32::consts::PI * s.radius * s.radius;
    let cap = if s.fine { 28_000.0 } else { 11_000.0 };
    let area = 0.80 * w.lai * crown * match s.form {
        Form::Veteran => 0.75,
        Form::Open => 1.4,
        _ => 1.0,
    } * lerp(1.0, 0.36, waiting(s));
    let shoots = (area / (one * SHOOT)).clamp(40.0, cap);
    let each = shoots / ends.len() as f32;
    // A shoot is as long as its leaves need, and never a bare stick.
    let long = w.shoot();
    // When there are fewer shoots than leaves should fill, each one is a little larger.
    let grow = pow(area / (one * SHOOT) / shoots, 0.5).clamp(1.0, 1.25);
    let centre = Vec3::new(0.0, s.base + 0.45 * (s.height - s.base), 0.0);
    for &i in &ends {
        let from = g.parent[i];
        let along = (node[i] - node[from]).normalize_or_zero();
        let m = each * if kids[i].is_empty() { 1.6 } else { 0.8 };
        let m = m as usize + rng.chance(m.fract()) as usize;
        for _ in 0..m {
            let away = (node[i] - centre).normalize_or_zero();
            let d = (along * 0.8 + 0.85 * unit(rng) + 0.45 * away + Vec3::Y * (0.18 - 1.8 * w.droop)).normalize_or(along);
            // Side twigs carry the leaves away from the limb: a crown is a cloud, not a bottle brush.
            let foot = node[from].lerp(node[i], rng.f()) + unit(rng) * 0.02;
            // A juniper is dense to its last hand's width: its shoots sit on the twigs themselves.
            let far = rng.f() * (0.10 + 0.045 * s.height).min(0.75) * if w.kind == Kind::Conifer { 0.4 } else { 1.0 };
            let p = foot + (d + 0.5 * unit(rng) + Vec3::Y * 0.1) * far;
            if s.fine && far > 0.12 {
                let mid = foot.lerp(p, 0.5) + unit(rng) * 0.1 * far;
                out.chains.push(Chain { pts: vec![(foot, 0.0028), (mid, 0.0022), (p, 0.0016)], tissue: Tissue::Bark, cap: false, collar: 0.0 });
            }
            let up = (Vec3::Y * 1.2 + 0.45 * unit(rng) + 0.4 * away).normalize();
            let nn = (up - d * up.dot(d)).normalize_or(any_perp(d));
            out.leaves.push(Shoot { p, axis: d, n: nn, size: long * grow * rng.range(0.75, 1.25) });
        }
    }
    out
}

fn conifer(s: &Spec, rng: &mut Rng) -> Grown {
    let w = &WOODS[s.species];
    let pine = s.species == flora::PINE;
    let h = s.height;
    let dead = matches!(s.form, Form::Snag | Form::Fallen);
    let snap = if dead { h * rng.range(0.5, 0.95) } else { h };
    let mut out = Grown::default();
    let bend = [rng.signed(), rng.signed(), rng.f() * TAU];
    let at = |y: f32| {
        let t = y / h;
        let wob = w.wiggle * h * 0.05;
        Vec3::new(bend[0] * wob * t * t * 3.0 + wob * 0.5 * sin(y * 0.6 + bend[2]), y, bend[1] * wob * t * t * 3.0)
            - Vec3::X * wob * 0.5 * sin(bend[2])
    };
    let trunk_r = |y: f32| s.bole * 1.06 * pow((1.0 - y / h).max(0.0), 0.80) + 0.004;
    let rows = 40;
    out.chains.push(Chain {
        pts: (0..=rows).map(|k| snap * pow(k as f32 / rows as f32, 1.2)).map(|y| (at(y), trunk_r(y))).collect(),
        tissue: Tissue::Bark,
        cap: dead,
        collar: 0.0,
    });
    let crown = s.base;
    let mut y = crown * 0.55;
    let mut turn = rng.f() * 6.0;
    // One whorl a year, closer together where the tree grows slowly.
    let gap = (h * 0.034).clamp(0.14, if pine { 0.62 } else { 0.52 });
    while y < snap - 0.12 {
        let t = (y - crown) / (h - crown);
        let alive = t > 0.0 && !dead;
        let prof = if t < 0.0 {
            0.45
        } else if pine {
            (1.0 - t * t).max(0.0).sqrt() * smooth(-0.35, 0.3, t)
        } else {
            pow(1.0 - t, 0.80) * smooth(-0.30, 0.10, t)
        };
        turn += 0.7;
        let count = if pine { 4 } else { 6 };
        for k in 0..count {
            if rng.chance(if alive { 0.10 + 0.12 * pine as u8 as f32 } else { 0.55 }) {
                continue;
            }
            let a = turn + (k as f32 + rng.signed() * 0.3) / count as f32 * TAU;
            let len = (s.radius * side(s, a) * prof * rng.range(0.62, 1.12)).max(0.16) * if alive { 1.0 } else { rng.range(0.2, 0.7) };
            let mut d = (flat(a) + Vec3::Y * if pine { 0.35 + 0.5 * t } else { lerp(-0.05, 0.85, t * t) }).normalize();
            let p0 = at(y + rng.signed() * 0.3 * gap);
            let br = (0.0085 * len + 0.0035).min(trunk_r(y) * 0.6);
            let m = ((len / 0.22) as usize).clamp(2, 16);
            let mut c = vec![(p0, br)];
            let mut p = p0;
            for j in 1..=m {
                let q = j as f32 / m as f32;
                // Limbs sag under their own weight, then lift at the tip.
                let pitch = if pine { 0.05 } else { lerp(-0.13, 0.17, q) * (1.0 - t).min(1.0) };
                d = (d + Vec3::Y * pitch + unit(rng) * if pine { 0.17 } else { 0.06 }).normalize();
                p += d * len / m as f32;
                c.push((p, lerp(br, 0.0028, q)));
                if !alive || (q < if pine { 0.40 } else { 0.12 } && len > 0.8) {
                    continue;
                }
                let sd0 = d.cross(Vec3::Y).normalize_or(Vec3::X);
                for z in [-1.0f32, 1.0] {
                    let sl = (len * 0.42 * (1.12 - q)).clamp(0.10, 0.95) * rng.range(0.7, 1.15);
                    let sd = (d * 0.75 + sd0 * z - Vec3::Y * if pine { -0.25 } else { 0.24 * (1.0 - t) } + 0.22 * unit(rng))
                        .normalize();
                    if sl > 0.25 {
                        out.chains.push(Chain {
                            pts: vec![(p, 0.0042), (p + sd * sl * 0.5, 0.003), (p + sd * sl, 0.0016)],
                            tissue: Tissue::Bark,
                            cap: false,
                            collar: 0.0,
                        });
                    }
                    let shoot = if pine { 0.15 } else { 0.14 };
                    let cnt = ((sl / (shoot * 0.62)) as usize).max(1);
                    for q in 0..cnt {
                        let f = q as f32 / cnt as f32;
                        let side = sd.cross(Vec3::Y).normalize_or_zero();
                        let tuft: &[f32] = if pine { &[0.0] } else { &[-0.75, 0.75] };
                        for z in tuft {
                            let ax = (sd + side * *z + 0.28 * unit(rng) + Vec3::Y * if pine { 0.35 } else { -0.08 }).normalize();
                            let up = (Vec3::Y + 0.45 * unit(rng)).normalize();
                            out.leaves.push(Shoot {
                                p: p + sd * sl * f,
                                axis: ax,
                                n: (up - ax * up.dot(ax)).normalize_or(any_perp(ax)),
                                size: shoot * rng.range(0.8, 1.2),
                            });
                        }
                    }
                }
                let up = (Vec3::Y + 0.4 * unit(rng)).normalize();
                out.leaves.push(Shoot { p, axis: d, n: (up - d * up.dot(d)).normalize_or(any_perp(d)), size: 0.16 });
            }
            out.chains.push(Chain { pts: c, tissue: Tissue::Bark, cap: !alive, collar: 0.0 });
        }
        y += gap * rng.range(0.75, 1.25) * if pine { 1.0 } else { lerp(1.0, 0.65, t.max(0.0)) };
    }
    out
}

/// Main roots run along the surface before they dive. The shader lays them on the slope.
fn roots(g: &mut Grown, s: &Spec, rng: &mut Rng) {
    if s.bole < 0.05 || s.form == Form::Bush {
        return;
    }
    let feet: Vec<(Vec3, f32)> = g
        .chains
        .iter()
        .filter(|c| c.pts[0].0.y < 0.02 && c.pts[0].1 > 0.045)
        .map(|c| c.pts[0])
        .collect();
    for (foot, r) in feet {
        // Stems of a stool share its roots: each sends one or two outward.
        let shared = s.form == Form::Coppice;
        let n = if shared { 1 + rng.below(2) } else { 4 + rng.below(4) };
        let turn = if shared { atan2(foot.z, foot.x) } else { rng.f() * TAU };
        let mut spurs = vec![];
        for k in 0..n {
            let a = turn + if shared { 0.7 * rng.signed() } else { (k as f32 + 0.6 * rng.signed()) / n as f32 * TAU };
            let strong = rng.range(0.35, 1.0);
            // The trunk swells toward each root, and the root leaves it at ground level.
            spurs.push((a, strong));
            let len = r * rng.range(3.5, 8.0) * (0.5 + 0.5 * strong) + 0.25;
            let big = r * (0.16 + 0.22 * strong);
            let mut dir = flat(a);
            let mut p = foot + dir * r * 0.75;
            let m = 13;
            let mut c = vec![(p + Vec3::Y * r * 0.25, big)];
            let bump = (rng.range(3.0, 7.0), rng.f() * TAU);
            for j in 1..=m {
                let t = j as f32 / m as f32;
                dir = (dir + flat(rng.f() * TAU) * 0.26).normalize();
                p += dir * len / m as f32;
                let rad = big * pow(1.0 - t, 1.1) + 0.004;
                // Two thirds buried from the start; it dives, and sometimes shows its back again.
                let show = 0.22 - 0.95 * smooth(0.22, 0.95, t) + 0.34 * sin(t * bump.0 + bump.1);
                p.y = r * 0.35 * exp(-t * len / (0.35 * r)) + rad * (show.min(0.45) - 0.35) - 0.02 * t;
                c.push((p, rad));
            }
            g.chains.push(Chain { pts: c, tissue: Tissue::Bark, cap: false, collar: 0.0 });
        }
        g.spurs.push((foot, spurs));
    }
}

/// One trunk in seven or so carries ivy.
pub fn ivied(s: &Spec) -> bool {
    let bears = !matches!(s.form, Form::Sapling | Form::Fallen | Form::Stump | Form::Bush);
    s.fine && bears && s.bole > 0.11 && s.species != flora::PINE && (s.seed >> 4) % 7 == 0
}

/// Ivy: a few stems that part and climb one side of the trunk, thinner and thinner on top.
fn ivy(g: &mut Grown, s: &Spec, rng: &mut Rng) {
    let Some(stem) = g.chains.iter().find(|c| c.pts[0].0.y < 0.02 && c.pts[0].1 > 0.07 && c.pts.len() > 5) else { return };
    let line = stem.pts.clone();
    let top = (s.height * rng.range(0.15, 0.62)).max(1.4);
    let at = |y: f32| {
        let k = line.windows(2).position(|w| w[1].0.y >= y).unwrap_or(line.len() - 2);
        let (a, b) = (line[k], line[k + 1]);
        let t = sat((y - a.0.y) / (b.0.y - a.0.y).max(1e-3));
        (a.0.lerp(b.0, t), lerp(a.1, b.1, t))
    };
    let turn = rng.f() * TAU;
    let half = rng.range(0.9, 3.1);
    let seed = rng.u32();
    for k in 0..2 + rng.below(4) {
        let mut a = turn + half * 0.6 * rng.signed();
        let high = top * rng.range(0.5, 1.0);
        let r0 = rng.range(0.008, 0.024);
        let n = (high / 0.16) as usize;
        let pts = (0..=n)
            .map(|j| {
                let y = -0.05 + high * j as f32 / n as f32;
                a += 0.22 * noise(seed ^ k as u32, y * 1.7, 3.0);
                let (c, r) = at(y.max(0.0));
                let foot = 0.45 * exp(-y.max(0.0) / (0.05 + 0.42 * s.bole)) * r;
                (c + flat(a) * (r * 1.03 + foot + r0 * 0.5) + Vec3::Y * (y - c.y), r0 * (1.0 - 0.75 * j as f32 / n as f32))
            })
            .collect();
        g.chains.push(Chain { pts, tissue: Tissue::Bark, cap: false, collar: 0.0 });
    }
    let area = top * TAU * s.bole * (half / (0.5 * TAU));
    for _ in 0..(area * 150.0).min(6500.0) as usize {
        let y = top * rng.f();
        let a = turn + half * (rng.signed() + 0.4 * rng.signed());
        let edge = 1.0 - ((a - turn) / half).powi(2) * 0.5 - 0.75 * (y / top).powi(2);
        if noise(seed, a * 2.2 * s.bole.max(0.2) * 4.0, y * 1.3) * 0.7 + edge < 0.35 {
            continue;
        }
        let (c, r) = at(y);
        let out = flat(a);
        let foot = 0.45 * exp(-y / (0.05 + 0.42 * s.bole)) * r;
        let p = c + out * (r * 1.04 + foot + rng.range(0.005, 0.07)) + Vec3::Y * (y - c.y);
        let side = Vec3::Y.cross(out);
        let d = (Vec3::Y * rng.range(-0.3, 0.9) + side * rng.signed() + out * rng.range(0.0, 0.5)).normalize();
        let nn = (out + 0.35 * unit(rng) + Vec3::Y * 0.35).normalize();
        let nn = (nn - d * nn.dot(d)).normalize_or(any_perp(d));
        g.leaves.push(Shoot { p, axis: d, n: nn, size: -rng.range(0.10, 0.19) });
    }
}

/// Lays a tree on its side and gives it the root plate it tore out.
fn topple(g: &mut Grown, s: &Spec, rng: &mut Rng) {
    let plate = (s.bole * 4.2).clamp(0.5, 1.9);
    let lift = s.bole * 0.9;
    let tilt = 0.02;
    let turn = |p: Vec3| Vec3::new(p.y, lift + p.x + p.y * tilt * 0.0, p.z);
    for c in &mut g.chains {
        for p in &mut c.pts {
            p.0 = turn(p.0);
            // Limbs under the trunk were crushed.
            if p.0.y < 0.02 {
                p.0.y = 0.02 + 0.10 * (p.0.y - 0.02);
            }
        }
    }
    // Most dead trunks snap or rot through at the foot; one in five tears its roots out.
    if (s.seed >> 9) % 5 != 0 {
        let r = s.bole;
        let o = Vec3::new(0.02, lift, 0.0);
        // Snapped short, with long splinters: not whittled to a point.
        let pts = [(0.0, 1.02), (0.25, 1.00), (0.5, 0.96), (0.7, 0.88)]
            .map(|(x, k)| (o + Vec3::new(-x * r, 0.10 * x * r * rng.signed(), 0.12 * x * r * rng.signed()), r * k))
            .to_vec();
        g.chains.push(Chain { pts, tissue: Tissue::Bark, cap: true, collar: 0.0 });
        return;
    }
    // Torn roots radiate from the plate.
    for k in 0..64 {
        let a = k as f32 * 2.4 + rng.signed() * 0.3;
        let d = Vec3::new(rng.range(-0.55, 0.05), sin(a), cos(a)).normalize();
        let l = plate * rng.range(0.7, 1.35);
        let r = rng.range(0.10, 0.24).powi(2) * if k < 14 { 1.0 } else { 0.35 } * (s.bole / 0.2).clamp(0.6, 2.0);
        let o = Vec3::new(-0.05, lift, 0.0);
        let mut c = vec![(o, r * 1.4)];
        let mut p = o;
        let mut dir = d;
        for j in 1..=6 {
            dir = (dir + 0.28 * unit(rng)).normalize();
            p += dir * l / 6.0;
            p.y = p.y.max(-0.1);
            c.push((p, r * (1.15 - 0.17 * j as f32)));
        }
        g.chains.push(Chain { pts: c, tissue: Tissue::Bark, cap: true, collar: 0.0 });
    }
    // Earth caught between them: a lumpy disc, thick at the middle.
    g.chains.push(Chain {
        pts: vec![
            (Vec3::new(0.16, lift, 0.0), s.bole * 1.1),
            (Vec3::new(0.06, lift, 0.0), plate * 0.55),
            (Vec3::new(-0.05, lift, 0.0), plate * 0.80),
            (Vec3::new(-0.17, lift, 0.0), plate * 0.74),
            (Vec3::new(-0.30, lift, 0.0), plate * 0.46),
            (Vec3::new(-0.38, lift, 0.0), 0.02),
        ],
        tissue: Tissue::Soil,
        cap: false,
        collar: 0.0,
    });
}

fn stump(s: &Spec, rng: &mut Rng) -> Grown {
    let mut g = Grown::default();
    let n = 7;
    let l = Vec3::new(rng.signed(), 0.0, rng.signed()) * 0.06;
    g.chains.push(Chain {
        pts: (0..=n).map(|k| k as f32 / n as f32).map(|t| ((Vec3::Y + l) * s.height * t, s.bole)).collect(),
        tissue: Tissue::Bark,
        cap: true,
        collar: 0.0,
    });
    g
}

fn mesh(mut g: Grown, s: &Spec, rng: &mut Rng) -> Mesh {
    let lying = s.form == Form::Fallen;
    let fl = rng.range(3.0, 7.0).floor();
    let ph = [rng.f() * TAU, rng.f() * TAU, rng.f() * TAU];
    // A few burrs, and for old trees a cavity that opens into the hollow bole.
    let burrs: Vec<(f32, f32, f32)> = (0..(s.bole * 9.0) as usize)
        .map(|_| (rng.f() * TAU, rng.range(0.4, 1.0) * s.base.max(1.0), rng.range(0.05, 0.16)))
        .collect();
    let hollow = (s.form == Form::Veteran || (s.bole > 0.30 && rng.chance(0.25))) && !lying;
    let hole = (rng.f() * TAU, rng.range(0.25, 1.5) * if hollow { 1.0 } else { 0.0 }, s.bole * rng.range(0.4, 0.8));
    g.chains.sort_by(|a, b| b.pts[0].1.max(b.pts[1].1).total_cmp(&a.pts[0].1.max(a.pts[1].1)));
    let (mut v, mut idx, mut cuts) = (vec![], vec![], vec![]);
    let (mut top, mut wide) = (0.0f32, 0.0f32);
    let mut thr = [0.10f32, 0.05, 0.025, 0.012, 0.006, 0.0].into_iter().peekable();
    for c in &g.chains {
        let r = c.pts[0].1.max(c.pts[1].1);
        while thr.peek().is_some_and(|t| r < *t) {
            cuts.push((thr.next().unwrap(), idx.len() as u32));
        }
        let stem = c.tissue == Tissue::Bark && r > 0.045 && c.pts[0].0.y < 0.02 && c.pts.len() > 5 && !lying;
        let spurs: &[(f32, f32)] = g
            .spurs
            .iter()
            .find(|(f, _)| stem && f.distance_squared(c.pts[0].0) < 1e-6)
            .map_or(&[], |(_, v)| v.as_slice());
        // Close trees get rows a hand apart, so that burrs, flutes and cavities have a shape.
        let mut pts: Vec<(Vec3, f32)> = vec![];
        for q in c.pts.windows(2) {
            let l = q[0].0.distance(q[1].0);
            let cut = if s.fine && q[0].1 > 0.05 { 0.05 + 0.03 * q[0].0.y.max(0.0) } else { 9.0 };
            let m = (l / cut).ceil().clamp(1.0, 12.0) as usize;
            pts.extend((0..m).map(|k| k as f32 / m as f32).map(|t| (q[0].0.lerp(q[1].0, t), lerp(q[0].1, q[1].1, t))));
        }
        pts.push(*c.pts.last().unwrap());
        let seg = if r > 0.12 {
            if s.fine { 56 } else { 16 }
        } else if r > 0.05 {
            if s.fine { 24 } else { 9 }
        } else if r > 0.018 {
            if s.fine { 10 } else { 6 }
        } else if r > 0.006 {
            if s.fine { 6 } else { 4 }
        } else {
            3
        };
        let b0 = v.len() as u32;
        let mut sd = any_perp((pts[1].0 - pts[0].0).normalize_or_zero());
        let mut along = 0.0;
        for (k, (p, rad)) in pts.iter().enumerate() {
            let a = pts[k.saturating_sub(1)].0;
            let b = pts[(k + 1).min(pts.len() - 1)].0;
            let d = if c.tissue == Tissue::Soil { Vec3::NEG_X } else { (b - a).normalize_or(Vec3::Y) };
            sd = (sd - d * sd.dot(d)).normalize_or(any_perp(d));
            let bi = d.cross(sd);
            if k > 0 {
                along += p.distance(pts[k - 1].0);
            }
            let swell = if c.collar > 0.012 && r > 0.004 { 1.0 + 0.75 * exp(-(along - 0.9 * c.collar).max(0.0) / (1.5 * r + 0.2 * c.collar)) } else { 1.0 };
            let rad = &(rad * swell);
            top = top.max(p.y);
            wide = wide.max(Vec2::new(p.x, p.z).length());
            // Radius around the ring, then normals from its derivative.
            let shape = |an: f32| -> f32 {
                if c.tissue == Tissue::Soil {
                    // Continuous from ring to ring, or the plate folds like a fan.
                    let (x, z) = (cos(an) * rad, sin(an) * rad);
                    let q = noise(s.seed as u32, 2.2 * x + 1.9 * p.x, 2.2 * z - 1.4 * p.x)
                        + 0.55 * noise(s.seed as u32 ^ 5, 6.0 * x - 5.0 * p.x, 6.0 * z + 4.0 * p.x)
                        + 0.25 * noise(s.seed as u32 ^ 9, 17.0 * x + 13.0 * p.x, 17.0 * z + 9.0 * p.x);
                    return 1.0 + 0.38 * q;
                }
                if !stem && r < 0.07 {
                    return 1.0;
                }
                let y = p.y;
                let mut f = 1.0
                    + 0.035 * sin(an * 2.0 + ph[0] + y * 0.5)
                    + 0.030 * sin(an * 3.0 + ph[1] - y * 0.8)
                    + 0.022 * noise(s.seed as u32 ^ 3, an * 2.0, y * 2.2);
                if stem {
                    let foot = exp(-y / (0.16 + 1.1 * s.bole));
                    if spurs.is_empty() {
                        f += foot * (0.42 + 0.34 * sin(an * fl + ph[2]) + 0.12 * sin(an * (fl + 2.0) + ph[0]));
                    } else {
                        let dir = sd * cos(an) + bi * sin(an);
                        let world = atan2(dir.z, dir.x);
                        let low = 0.75 * exp(-y.max(0.0) / (0.05 + 0.42 * s.bole)) + 0.30 * foot;
                        f += 0.16 * foot;
                        for (a, strong) in spurs {
                            let da = (world - a + 9.0 * TAU + TAU * 0.5).rem_euclid(TAU) - TAU * 0.5;
                            f += low * strong * exp(-(da / 0.36).powi(2));
                        }
                    }
                    for (ba, by, bs) in &burrs {
                        let da = (an - ba + 9.0 * TAU + TAU * 0.5).rem_euclid(TAU) - TAU * 0.5;
                        let q = (da * rad).powi(2) + (y - by).powi(2);
                        f += 0.55 * exp(-q / (bs * bs)) * bs / s.bole.max(0.05);
                    }
                    if hollow {
                        let da = (an - hole.0 + 9.0 * TAU + TAU * 0.5).rem_euclid(TAU) - TAU * 0.5;
                        let q = ((da * rad) / hole.2).powi(2) + ((y - 0.2 - hole.1) / (hole.2 * 1.9)).powi(2);
                        // A lip of callus, then the dark.
                        f += 0.10 * exp(-(q - 1.15).powi(2) * 9.0) - 0.62 * (1.0 - smooth(0.55, 1.05, q));
                    }
                }
                f
            };
            for j in 0..=seg {
                let t = j as f32 / seg as f32;
                let an = (j % seg) as f32 / seg as f32 * TAU;
                let dir = sd * cos(an) + bi * sin(an);
                let f = shape(an);
                let e = TAU / seg as f32;
                let slope = if r > 0.05 { (shape(an + e) - shape(an - e)) / (2.0 * e) } else { 0.0 };
                let tan = bi * cos(an) - sd * sin(an);
                let mut nn = (dir - tan * slope / f).normalize_or(dir);
                if c.tissue == Tissue::Soil {
                    nn = (dir * 0.6 + Vec3::X * if k < 2 { 0.7 } else { -0.7 }).normalize();
                }
                let o = oct(nn);
                v.push(WoodVertex {
                    p: (*p + dir * *rad * f).to_array(),
                    n: [(o.x * 32767.0) as i16, (o.y * 32767.0) as i16],
                    uv: [along, t + 2.0 * c.tissue as u8 as f32, *rad * f, sat(1.0 - rad / 0.03)],
                    sp: [s.species as u16, 0],
                });
            }
        }
        let w = seg as u32 + 1;
        for k in 0..pts.len() as u32 - 1 {
            for j in 0..seg as u32 {
                let q = b0 + k * w + j;
                idx.extend([q, q + 1, q + w, q + 1, q + w + 1, q + w]);
            }
        }
        // Bark is laid along the skin, not along the axis: from the top down, so that only the
        // flare of the foot moves it.
        if stem || c.collar > 0.012 {
            // The lumps of a trunk do not lengthen it: only what a whole ring gains counts in full.
            let ring = |k: usize, j: usize| b0 as usize + k * w as usize + j;
            for k in (0..pts.len() - 1).rev() {
                let axis = pts[k].0.distance(pts[k + 1].0);
                let long: Vec<f32> = (0..w as usize)
                    .map(|j| Vec3::from(v[ring(k, j)].p).distance(Vec3::from(v[ring(k + 1, j)].p)).min(3.0 * axis + 0.02))
                    .collect();
                let mean = long.iter().sum::<f32>() / w as f32;
                for (j, l) in long.iter().enumerate() {
                    v[ring(k, j)].uv[0] = v[ring(k + 1, j)].uv[0] - lerp(mean, *l, 0.3);
                }
            }
        }
        let (end, er) = *pts.last().unwrap();
        if c.cap && er > 0.004 {
            // Broken wood is splintered, sawn wood nearly flat.
            let d = (end - pts[pts.len() - 2].0).normalize_or(Vec3::Y);
            let rough = if s.form == Form::Stump { 0.10 } else { 1.3 };
            let ring = v.len() - w as usize;
            let c0 = v.len() as u32;
            // Thick breaks are looked at closely: they get a mesh of their own, fine enough for the
            // torn fibres to stand out, instead of a few large facets.
            let (fine, rings) = if er > 0.05 { (4usize, 9usize) } else { (1, 1) };
            let n = seg * fine;
            let deep = (er * rough).min(if lying && er > 0.08 { 0.16 } else { 0.09 });
            let salt = s.seed as u32 ^ b0;
            let (ax, ay) = d.any_orthonormal_pair();
            let rim = |j: usize| {
                let (i, t) = ((j % n) / fine, (j % fine) as f32 / fine as f32);
                Vec3::from(v[ring + i].p).lerp(Vec3::from(v[ring + i + 1].p), t) - end
            };
            let rims: Vec<Vec3> = (0..=n).map(rim).collect();
            // It broke along two or three planes, and the fibres tore each at its own length.
            let torn = |q: Vec3| {
                let (x, y) = (q.dot(ax), q.dot(ay));
                let plane = noise(salt, x / (er * 0.9), y / (er * 0.9)) + 0.45 * noise(salt ^ 1, x / (er * 0.35), y / (er * 0.35));
                let fibre = noise(salt ^ 2, x / 0.011, y / 0.011) + 0.6 * noise(salt ^ 3, x / 0.005, y / 0.005);
                deep * (0.62 * plane + if fine > 1 { 0.16 * fibre } else { 0.0 })
            };
            let at = |q: usize, j: usize| {
                let f = 1.0 - q as f32 / (rings as f32 + 0.35);
                let a = rims[j % n] * f;
                end + a + d * torn(a) * if q == 0 { 0.6 } else { 1.0 }
            };
            for q in 0..=rings {
                let f = 1.0 - q as f32 / (rings as f32 + 0.35);
                for j in 0..=n {
                    let p = at(q, j);
                    let round = at(q, j + 1) - at(q, (j + n - 1) % n);
                    let inward = at((q + 1).min(rings), j) - at(q.saturating_sub(1), j);
                    let nn = round.cross(inward).normalize_or(d);
                    let nn = if nn.dot(d) < 0.0 { -nn } else { nn };
                    let o = oct(nn);
                    v.push(WoodVertex {
                        p: p.to_array(),
                        n: [(o.x * 32767.0) as i16, (o.y * 32767.0) as i16],
                        uv: [er * f, j as f32 / n as f32 + 2.0 * Tissue::Wood as u8 as f32, er, 0.0],
                        sp: [s.species as u16, 0],
                    });
                }
            }
            let w = n as u32 + 1;
            for q in 0..rings as u32 {
                for j in 0..n as u32 {
                    let a = c0 + q * w + j;
                    idx.extend([a, a + 1, a + w, a + 1, a + w + 1, a + w]);
                }
            }
            // The last ring closes on itself.
            let a = c0 + rings as u32 * w;
            for j in 1..n as u32 - 1 {
                idx.extend([a, a + j, a + j + 1]);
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
    let leaves: Vec<[u32; 4]> =
        lv.iter().map(|l| [half2(l.p.x, l.p.y), half2(l.p.z, l.size), oct16(l.axis), oct16(l.n)]).collect();
    let var = Variant {
        species: s.species as u32,
        form: s.form as u8,
        height: top,
        radius: wide,
        cuts,
        leaf_count: leaves.len() as u32,
        ..Default::default()
    };
    Mesh { var, verts: v, idx, leaves }
}

/// Axis and radius of the trunk, as the mesh of this tree has it, before `Tree::axis` bends it.
pub fn bole(s: &Spec) -> Vec<(Vec3, f32)> {
    let g = timber(s, &mut Rng::new(s.seed, 0x7ee5));
    g.chains.into_iter().find(|c| c.tissue == Tissue::Bark && c.pts[0].0.y < 0.05).map_or(vec![], |c| c.pts)
}
pub fn grow(s: &Spec) -> Mesh {
    let mut rng = Rng::new(s.seed, 0x7ee5);
    let g = timber(s, &mut rng);
    mesh(g, s, &mut rng)
}
fn timber(s: &Spec, rng: &mut Rng) -> Grown {
    let mut g = if s.form == Form::Stump {
        stump(s, rng)
    } else if WOODS[s.species].kind == Kind::Conifer {
        conifer(s, rng)
    } else {
        broadleaf(s, rng)
    };
    if s.form == Form::Fallen {
        topple(&mut g, s, rng);
    } else {
        roots(&mut g, s, rng);
        if ivied(s) {
            ivy(&mut g, s, rng);
        }
    }
    g
}

/// Shape of an ordinary tree of a species and form, for the library and for lone trees.
pub fn typical(species: usize, form: Form, rng: &mut Rng) -> Spec {
    let w = &WOODS[species];
    let k = rng.range(0.85, 1.12);
    let (h, r, base) = match form {
        Form::Forest => (w.height * k, w.crown * rng.range(0.85, 1.1), w.base * w.height * k * rng.range(0.85, 1.2)),
        Form::Open => (w.height * 0.78 * k, w.crown * 1.30 * k, w.height * 0.13),
        Form::Coppice => (w.height * 0.72 * k, w.crown * rng.range(0.8, 1.1), w.height * 0.72 * k * 0.36),
        Form::Veteran => (w.height * 0.74 * k, w.crown * 1.25 * k, w.height * 0.17),
        Form::Sapling => (w.height * rng.range(0.10, 0.24), w.crown * rng.range(0.16, 0.30), w.height * 0.02),
        Form::Snag => (w.height * 0.8 * k, w.crown * 0.7, w.height * 0.8 * k * 0.4),
        Form::Fallen => (w.height * 0.85 * k, w.crown * 0.7, w.height * 0.85 * k * 0.42),
        Form::Stump => (rng.range(0.18, 0.55), 0.3, 0.0),
        // Browsed low, drawn up between trees, or sprawling: no two bushes have the same build.
        Form::Bush => (w.height * rng.range(0.55, 1.15), w.crown * rng.range(0.60, 1.30), w.height * w.base * rng.range(0.4, 1.8)),
    };
    let bole = match form {
        Form::Veteran => h * rng.range(0.042, 0.058),
        Form::Stump => rng.range(0.14, 0.34),
        Form::Coppice => h * 0.0105 * rng.range(0.8, 1.3),
        Form::Sapling => 0.006 + 0.006 * h,
        Form::Bush => 0.010 + 0.007 * h,
        Form::Open => h * 0.021,
        _ => h * 0.0125 * rng.range(0.85, 1.2),
    };
    let sides = std::array::from_fn(|_| rng.range(0.72, 1.18));
    Spec { species, form, height: h, radius: r, bole, base, sides, fine: false, seed: rng.u32() as u64 }
}

/// Forms kept in the library for a species, most ordinary first.
fn stock(species: usize) -> &'static [Form] {
    use Form::*;
    match species {
        flora::CHESTNUT => &[Forest, Forest, Forest, Coppice, Coppice, Coppice, Coppice, Coppice, Open, Open, Open, Veteran, Veteran, Sapling, Sapling, Sapling, Sapling, Sapling, Snag, Fallen, Stump],
        flora::OAK | flora::BEECH => &[Forest, Forest, Forest, Forest, Open, Open, Open, Veteran, Sapling, Sapling, Sapling, Sapling, Sapling, Snag, Fallen, Stump],
        flora::DOWNY_OAK => &[Forest, Forest, Coppice, Open, Sapling, Sapling, Sapling, Snag],
        flora::BIRCH => &[Forest, Forest, Forest, Sapling, Sapling, Sapling, Snag, Fallen],
        flora::PINE => &[Forest, Forest, Open, Sapling, Snag, Fallen],
        flora::DOUGLAS => &[Forest, Forest, Sapling, Stump],
        flora::ALDER | flora::WILLOW => &[Forest, Forest, Coppice, Coppice, Sapling, Sapling, Sapling],
        flora::ASH => &[Forest, Forest, Open, Sapling, Sapling, Sapling],
        flora::APPLE | flora::WALNUT => &[Open, Open],
        flora::MAPLE | flora::CHERRY => &[Forest, Coppice, Sapling, Sapling, Sapling, Sapling],
        _ => &[Bush, Bush, Bush, Bush, Bush, Bush, Bush, Bush],
    }
}

/// The same library serves every seed: species do not change, forests do.
pub fn grow_library() -> Library {
    let mut specs = vec![];
    let mut lib = Library::default();
    for sp in 0..WOODS.len() {
        lib.first.push(specs.len());
        for (k, f) in stock(sp).iter().enumerate() {
            specs.push(typical(sp, *f, &mut Rng::new(0x7ee5, (sp * 64 + k) as u64)));
        }
        // Dead wood needs shapes of its own in every species.
        if WOODS[sp].kind != Kind::Shrub {
            for (k, f) in [Form::Snag, Form::Fallen, Form::Stump].iter().enumerate() {
                if !stock(sp).contains(f) {
                    specs.push(typical(sp, *f, &mut Rng::new(0x7ee5, (sp * 64 + 50 + k) as u64)));
                }
            }
        }
        if stock(sp).contains(&Form::Forest) {
            for k in 0..3 {
                let mut s = typical(sp, Form::Forest, &mut Rng::new(0x7ee5, (sp * 64 + 40 + k) as u64));
                let f = [0.30, 0.42, 0.52][k];
                (s.height, s.radius, s.base, s.bole) = (s.height * f, s.radius * (f + 0.12), s.base * f, s.bole * f * 0.9);
                specs.push(s);
            }
        }
    }
    lib.first.push(specs.len());
    let grown: Vec<Mesh> = specs.par_iter().map(grow).collect();
    for m in grown {
        let mut var = m.var;
        var.base_vertex = lib.verts.len() as i32;
        var.first_index = lib.idx.len() as u32;
        var.first_leaf = lib.leaves.len() as u32;
        lib.verts.extend(m.verts);
        lib.idx.extend(m.idx);
        lib.leaves.extend(m.leaves);
        lib.variants.push(var);
    }
    crate::beasts::stock(&mut lib);
    lib
}

impl Library {
    /// The variants that can stand in for a tree of this form and height, never none.
    pub fn kin(&self, species: usize, form: Form, height: f32) -> Vec<usize> {
        let all = self.first[species]..self.first[species + 1];
        let mut same: Vec<usize> = all.clone().filter(|&i| self.variants[i].form == form as u8).collect();
        // Trees held back in the shade are not small copies of the tall ones.
        let short = |h: f32| h < 0.58 * WOODS[species].height;
        if form == Form::Forest && same.iter().any(|&i| short(self.variants[i].height) == short(height)) {
            same.retain(|&i| short(self.variants[i].height) == short(height));
            if short(height) {
                let gap = |i: usize| ln(self.variants[i].height / height).abs();
                same.sort_by(|a, b| gap(*a).total_cmp(&gap(*b)));
                same.truncate(3);
            }
        }
        if !same.is_empty() {
            return same;
        }
        // Forms a species lacks fall back on the nearest one it has.
        let next: &[Form] = match form {
            Form::Veteran => &[Form::Open, Form::Forest, Form::Bush],
            Form::Coppice | Form::Open => &[Form::Forest, Form::Bush],
            Form::Snag | Form::Fallen | Form::Stump => &[Form::Snag, Form::Fallen, Form::Stump, Form::Bush],
            _ => &[Form::Forest, Form::Open, Form::Bush],
        };
        let near = next.iter().map(|f| all.clone().filter(|&i| self.variants[i].form == *f as u8).collect::<Vec<_>>());
        near.into_iter().find(|v| !v.is_empty()).unwrap_or(vec![all.start])
    }
}

impl crate::cache::Store for Form {
    fn put(&self, out: &mut Vec<u8>) {
        out.push(*self as u8)
    }
    fn get(b: &mut &[u8]) -> Option<Self> {
        use Form::*;
        [Forest, Open, Coppice, Veteran, Sapling, Snag, Fallen, Stump, Bush].get(u8::get(b)? as usize).copied()
    }
}
crate::stored!(Spec { species, form, height, radius, bole, base, sides, fine, seed });
crate::stored!(Variant { species, form, height, radius, base_vertex, first_index, cuts, first_leaf, leaf_count });
crate::stored!(Mesh { var, verts, idx, leaves });
