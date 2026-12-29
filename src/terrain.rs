//! Relief: a 5 km macro terrain shaped by stream-power erosion, then a 1 km window
//! around its trunk river refined at 1 m with strata, droplet and thermal erosion.

use crate::util::*;
use glam::Vec2;
use rayon::prelude::*;
use std::cmp::Ordering;
use std::collections::BinaryHeap;
use std::f32::consts::{SQRT_2, TAU};

pub const SIZE: f32 = 1000.0;
pub const HALF: f32 = SIZE * 0.5;
/// Samples per side of the fine heightfield.
pub const N: usize = 1024;
pub const STEP: f32 = SIZE / (N - 1) as f32;
const MACRO_N: usize = 400;
const MACRO_STEP: f32 = 12.8;

pub const FAR_N: usize = 321;
/// Coordinate of column `i` of the surroundings grid.
pub fn far_axis(i: usize) -> f32 {
    let u = (i as f32 - 160.0) / 160.0;
    let t = (u.abs() - 0.5).max(0.0);
    u.signum() * (u.abs().min(0.5) * 1000.0 + 1600.0 * t + 38_000.0 * t * t)
}

#[derive(Clone)]
pub struct Stream {
    pub pts: Vec<Vec2>,
    /// Water level at each point, never rising downstream.
    pub level: Vec<f32>,
    /// Half width of the water surface at each point.
    pub half: Vec<f32>,
}

pub struct Terrain {
    /// Macro relief in window coordinates: the 1 km square is centred on the origin.
    /// Surroundings out to 11 km on a grid that widens with distance (see `far_axis`).
    pub far: Vec<f32>,
    pub h: Grid,
    /// 0..1 masks at the resolution of `h`.
    pub rock: Grid,
    pub scree: Grid,
    pub alluvium: Grid,
    pub moisture: Grid,
    pub flow: Grid,
    /// Signed distance to the nearest water edge, clamped; negative in the water.
    pub water_dist: Grid,
    pub water_level: Grid,
    /// The river, its tributaries, then the rills born at springs.
    pub streams: Vec<Stream>,
    pub springs: Vec<Vec2>,
    /// 0 on the crystalline rocks of the Ségala, 1 on the limestone of the causse.
    pub lime: Grid,
    /// Within the crystalline side: 0 schist, 1 gneiss.
    pub gneiss: Grid,
    /// Soil depth, 0 bare to 1 deep.
    pub depth: Grid,
    /// Exposure: 0 cold north slope, 1 hot south slope.
    pub warm: Grid,
    /// Water oozing out of the slope.
    pub seep: Grid,
}

/// The fault that brings the limestone of the causse against the older rocks. It crosses the
/// square on its highest side; the river keeps to the crystalline one.
struct Fault {
    dir: Vec2,
    offset: f32,
    /// Level of the edge of the plateau.
    rim: f32,
    seed: u32,
}

impl Fault {
    fn find(g: &Grid, river: &[Vec2], seed: u32) -> Fault {
        let cells: Vec<Vec2> =
            (0..41 * 41).map(|i| Vec2::new((i % 41) as f32 - 20.0, (i / 41) as f32 - 20.0) * (HALF / 20.5)).collect();
        let z: Vec<f32> = cells.iter().map(|p| g.cubic(*p)).collect();
        let mut best = (f32::MIN, Vec2::X, 0.0, 0.0);
        for k in 0..24 {
            let a = k as f32 * TAU / 24.0;
            let dir = Vec2::new(cos(a), sin(a));
            let mut along: Vec<f32> = cells.iter().map(|p| p.dot(dir)).collect();
            along.sort_by(f32::total_cmp);
            let offset = along[along.len() * 77 / 100];
            let mut top: Vec<f32> = cells.iter().zip(&z).filter(|(p, _)| p.dot(dir) > offset).map(|c| *c.1).collect();
            top.sort_by(f32::total_cmp);
            let wet = river.iter().filter(|p| p.abs().max_element() < HALF && p.dot(dir) > offset - 40.0).count();
            let score = top.iter().sum::<f32>() / top.len() as f32 - 0.5 * wet as f32;
            if score > best.0 {
                best = (score, dir, offset, top[top.len() * 45 / 100]);
            }
        }
        Fault { dir: best.1, offset: best.2, rim: best.3, seed }
    }
    fn lime(&self, p: Vec2) -> f32 {
        let d = p.dot(self.dir) - self.offset + 60.0 * fbm(self.seed, p.x / 260.0, p.y / 260.0, 4);
        smooth(-9.0, 9.0, d)
    }
    /// Limestone keeps a flat top above a low cliff; its beds make small steps below.
    fn causse(&self, p: Vec2, z: f32) -> (f32, f32) {
        let s = self.seed;
        let rim = self.rim + 5.0 * noise(s ^ 7, p.x / 150.0, p.y / 150.0) + 1.6 * noise(s ^ 8, p.x / 19.0, p.y / 19.0);
        let over = z - rim;
        let tall = (8.5 * smooth(-0.35, 0.30, noise(s ^ 9, p.x / 95.0, p.y / 95.0))).max(1.2);
        let cliff = smooth(-1.3, 0.5, over);
        let flat = if over > 0.0 { over * 0.28 } else { over };
        // Lower beds: broken ledges a man high.
        let q = (z + 0.05 * p.x) / 7.5;
        let t = q - q.floor();
        let gate = smooth(0.0, 0.4, noise(s ^ 10, p.x / 38.0, p.y / 38.0 + q.floor() * 3.7)) * (1.0 - cliff);
        let ledge = 7.5 * (lerp(t, smooth(0.36, 0.60, t), 0.42) - t) * gate;
        let edge = (1.0 - smooth(0.0, 1.6, (over + 0.3).abs())) * smooth(2.0, 6.0, tall);
        (rim + flat + tall * (cliff - 0.5) + ledge, edge.max(gate * (1.0 - smooth(0.10, 0.2, (t - 0.48).abs()))))
    }
}

#[derive(PartialEq)]
struct Node(f32, u32);
impl Eq for Node {}
impl PartialOrd for Node {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Node {
    fn cmp(&self, o: &Self) -> Ordering {
        o.0.total_cmp(&self.0).then(o.1.cmp(&self.1))
    }
}

/// Priority flood. Fills pits and returns, for every cell, its downstream neighbour and
/// the visiting order (outlets first). `outlet` tells which border cells drain away.
fn flood(h: &mut Grid, outlet: impl Fn(usize, usize) -> bool) -> (Vec<u32>, Vec<u32>) {
    let n = h.n;
    let mut recv: Vec<u32> = (0..(n * n) as u32).collect();
    let mut order = Vec::with_capacity(n * n);
    let mut seen = vec![false; n * n];
    let mut heap = BinaryHeap::new();
    for y in 0..n {
        for x in 0..n {
            if (x == 0 || y == 0 || x == n - 1 || y == n - 1) && outlet(x, y) {
                let i = y * n + x;
                seen[i] = true;
                heap.push(Node(h.d[i], i as u32));
            }
        }
    }
    while let Some(Node(z, i)) = heap.pop() {
        order.push(i);
        let (x, y) = ((i as usize % n) as i32, (i as usize / n) as i32);
        for (dx, dy) in NEIGHBOURS {
            let (u, v) = (x + dx, y + dy);
            if u < 0 || v < 0 || u >= n as i32 || v >= n as i32 {
                continue;
            }
            let j = v as usize * n + u as usize;
            if seen[j] {
                continue;
            }
            seen[j] = true;
            recv[j] = i;
            h.d[j] = h.d[j].max(z + 1e-3);
            heap.push(Node(h.d[j], j as u32));
        }
    }
    // The flood tree is a valid drainage, but the steepest descent looks more natural.
    let hd = &h.d;
    let steep: Vec<u32> = (0..n * n)
        .into_par_iter()
        .map(|i| {
            if recv[i] == i as u32 {
                return i as u32;
            }
            let (x, y) = ((i % n) as i32, (i / n) as i32);
            let mut best = (0.0, recv[i]);
            for (k, (dx, dy)) in NEIGHBOURS.iter().enumerate() {
                let (u, v) = (x + dx, y + dy);
                if u < 0 || v < 0 || u >= n as i32 || v >= n as i32 {
                    continue;
                }
                let j = v as usize * n + u as usize;
                let s = (hd[i] - hd[j]) / if k < 4 { 1.0 } else { SQRT_2 };
                if s > best.0 {
                    best = (s, j as u32);
                }
            }
            best.1
        })
        .collect();
    (steep, order)
}

const NEIGHBOURS: [(i32, i32); 8] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, 1), (1, -1), (-1, -1)];

fn accumulate(recv: &[u32], order: &[u32], cell: f32, inflow: Option<(usize, f32)>) -> Vec<f32> {
    let mut a = vec![cell; recv.len()];
    if let Some((i, v)) = inflow {
        a[i] += v;
    }
    for &i in order.iter().rev() {
        let r = recv[i as usize] as usize;
        if r != i as usize {
            a[r] += a[i as usize];
        }
    }
    a
}

struct Macro {
    h: Grid,
    recv: Vec<u32>,
    area: Vec<f32>,
}

fn macro_terrain(seed: u64) -> Macro {
    let s = mix64(seed) as u32;
    let mut rng = Rng::new(seed, 1);
    let side = rng.below(4);
    let n = MACRO_N;
    let mut h = Grid::new(n, 0.0, MACRO_STEP, 0.0);
    let ext = (n - 1) as f32 * MACRO_STEP;
    // Distance from the outlet side, 0..1.
    let inland = |p: Vec2| match side {
        0 => p.x / ext,
        1 => 1.0 - p.x / ext,
        2 => p.y / ext,
        _ => 1.0 - p.y / ext,
    };
    for i in 0..n * n {
        let p = h.pos(i);
        h.d[i] = inland(p) * 60.0 + 30.0 * (1.0 + fbm(s, p.x / 900.0, p.y / 900.0, 5));
    }
    let uplift: Vec<f32> = (0..n * n)
        .into_par_iter()
        .map(|i| {
            let p = h.pos(i);
            let a = 1.0 + 0.9 * fbm(s ^ 11, p.x / 1700.0, p.y / 1700.0, 3);
            a.max(0.25) * smooth(0.0, 0.25, inland(p) + 0.04)
        })
        .collect();
    let soft: Vec<f32> = (0..n * n)
        .into_par_iter()
        .map(|i| {
            let p = h.pos(i);
            exp(0.9 * fbm(s ^ 23, p.x / 620.0, p.y / 620.0, 4))
        })
        .collect();
    let outlet = |x: usize, y: usize| match side {
        0 => x == 0,
        1 => x == n - 1,
        2 => y == 0,
        _ => y == n - 1,
    };
    let (dt, k) = (14.0, 1.0 / 38.0);
    for it in 0..70 {
        let (recv, order) = flood(&mut h, outlet);
        let area = accumulate(&recv, &order, MACRO_STEP * MACRO_STEP, None);
        // Implicit stream-power step; receivers are solved before their donors.
        for &i in &order {
            let i = i as usize;
            let r = recv[i] as usize;
            if r == i {
                h.d[i] = 0.0;
                continue;
            }
            let diag = (i % n != r % n) && (i / n != r / n);
            let dx = MACRO_STEP * if diag { SQRT_2 } else { 1.0 };
            let f = k * soft[i] * area[i].sqrt() * dt / dx;
            let z = h.d[i] + uplift[i] * dt * 0.7;
            h.d[i] = (z + f * h.d[r].min(z)) / (1.0 + f);
        }
        // Hillslope creep sets the spacing between valleys.
        for _ in 0..if it < 55 { 7 } else { 3 } {
            let src = h.clone();
            h.d.par_iter_mut().enumerate().for_each(|(i, v)| {
                let (x, y) = ((i % n) as i32, (i / n) as i32);
                let m = (src.at(x + 1, y) + src.at(x - 1, y) + src.at(x, y + 1) + src.at(x, y - 1)) * 0.25;
                *v = lerp(*v, m, 0.5 * (1.0 - smooth(1.0e5, 8.0e5, area[i])));
            });
        }
    }
    let (recv, order) = flood(&mut h, outlet);
    let area = accumulate(&recv, &order, MACRO_STEP * MACRO_STEP, None);

    // Bring the relief to the scale of a mid-altitude valley.
    h.d.iter_mut().for_each(|z| *z *= 0.62);
    // An old, worn plateau: rivers have cut into it, and nothing rises much above it.
    let mut sorted = h.d.clone();
    sorted.sort_by(f32::total_cmp);
    let level = sorted[sorted.len() * 60 / 100];
    for i in 0..n * n {
        let p = h.pos(i);
        let top = level + 9.0 * fbm(s ^ 41, p.x / 1300.0, p.y / 1300.0, 3) + 14.0 * (inland(p) - 0.5);
        let x = ((h.d[i] - top) / 13.0).clamp(-40.0, 40.0);
        // Softly folds what stands above down to a sixth of its height.
        let over = 13.0 * ln(1.0 + exp(x));
        h.d[i] -= 0.84 * over;
    }

    // Alluvial fill: flatten what lies just above the nearest river.
    let is_river = |i: usize| area[i] > 4.0e5;
    let mut base = h.d.clone();
    let mut wide = vec![0.0f32; n * n];
    for &i in &order {
        let i = i as usize;
        if is_river(i) || recv[i] as usize == i {
            wide[i] = smooth(4.0e5, 5.0e6, area[i]);
        } else {
            base[i] = base[recv[i] as usize];
            wide[i] = wide[recv[i] as usize];
        }
    }
    let mut cut = h.like(0.0);
    for i in 0..n * n {
        let p = h.pos(i);
        let a = (4.0 + 36.0 * wide[i]) * (1.0 + 0.8 * noise(s ^ 77, p.x / 420.0, p.y / 420.0));
        let x = h.d[i] - base[i];
        // Gentle below `a`, original slope above, with a soft toe in between.
        let b = 0.22 * a;
        let hill = b * ln(1.0 + exp(((x - a) / b).min(40.0))) + ((x - a) - 40.0 * b).max(0.0);
        cut.d[i] = x - (0.07 * x.min(a) + hill);
    }
    cut.blur(1, 2);
    for i in 0..n * n {
        h.d[i] -= cut.d[i];
    }
    Macro { h, recv, area }
}

/// Picks the kilometre to keep: a trunk river near the middle, a flat floor beside it,
/// and strong relief in view.
fn choose_window(m: &Macro, seed: u64) -> (Vec2, usize) {
    let n = MACRO_N;
    let margin = 48;
    let mut best = (f32::MIN, 0);
    for y in margin..n - margin {
        for x in margin..n - margin {
            let i = y * n + x;
            let a = m.area[i];
            if !(1.6e6..1.1e7).contains(&a) {
                continue;
            }
            let (mut lo, mut hi, mut flat, mut cnt) = (f32::MAX, f32::MIN, 0, 0);
            for dy in (-38i32..=38).step_by(4) {
                for dx in (-38i32..=38).step_by(4) {
                    let z = m.h.at(x as i32 + dx, y as i32 + dy);
                    lo = lo.min(z);
                    hi = hi.max(z);
                    let g = (m.h.at(x as i32 + dx + 1, y as i32 + dy) - z).abs()
                        + (m.h.at(x as i32 + dx, y as i32 + dy + 1) - z).abs();
                    flat += (g < 0.12 * MACRO_STEP) as i32;
                    cnt += 1;
                }
            }
            let flat = flat as f32 / cnt as f32;
            let score = 2.0 * smooth(0.08, 0.30, flat) - 1.5 * smooth(0.45, 0.7, flat)
                + 1.8 * smooth(70.0, 190.0, hi - lo)
                - 1.2 * smooth(260.0, 420.0, hi - lo)
                + smooth(1.6e6, 5.0e6, a)
                + 0.35 * hash2f(seed as u32, x as i32, y as i32);
            if score > best.0 {
                best = (score, i);
            }
        }
    }
    (m.h.pos(best.1), best.1)
}

fn droplets(h: &mut Grid, hardness: &Grid, flow: &mut Grid, seed: u64, count: usize) {
    let n = h.n;
    let mut rng = Rng::new(seed, 3);
    let edge = 4.0;
    for _ in 0..count {
        let mut p = Vec2::new(rng.range(edge, n as f32 - edge), rng.range(edge, n as f32 - edge));
        let (mut dir, mut speed, mut water, mut load) = (Vec2::ZERO, 1.0f32, 1.0f32, 0.0f32);
        for _ in 0..56 {
            let (x, y) = (p.x as usize, p.y as usize);
            let (u, v) = (p.x - x as f32, p.y - y as f32);
            let i = y * n + x;
            let (a, b, c, d) = (h.d[i], h.d[i + 1], h.d[i + n], h.d[i + n + 1]);
            let g = Vec2::new(lerp(b - a, d - c, v), lerp(c - a, d - b, u));
            let z = lerp(lerp(a, b, u), lerp(c, d, u), v);
            dir = dir * 0.25 - g * 0.75;
            let len = dir.length();
            if len < 1e-5 {
                break;
            }
            dir /= len;
            let q = p + dir;
            if q.x < edge || q.y < edge || q.x >= n as f32 - edge || q.y >= n as f32 - edge {
                break;
            }
            let (qx, qy) = (q.x as usize, q.y as usize);
            let j = qy * n + qx;
            let (qu, qv) = (q.x - qx as f32, q.y - qy as f32);
            let z2 = lerp(lerp(h.d[j], h.d[j + 1], qu), lerp(h.d[j + n], h.d[j + n + 1], qu), qv);
            let dz = z2 - z;
            let cap = (-dz).max(0.012) * speed * water * 3.2;
            let w = [(i, (1.0 - u) * (1.0 - v)), (i + 1, u * (1.0 - v)), (i + n, (1.0 - u) * v), (i + n + 1, u * v)];
            if load > cap || dz > 0.0 {
                let drop = if dz > 0.0 { load.min(dz) } else { (load - cap) * 0.22 };
                load -= drop;
                for (k, wk) in w {
                    h.d[k] += drop * wk;
                }
            } else {
                let take = ((cap - load) * 0.28 * (1.0 - 0.8 * hardness.d[i])).min(-dz);
                load += take;
                for (k, wk) in w {
                    h.d[k] -= take * wk;
                }
            }
            flow.d[i] += water;
            speed = (speed * speed - dz * 3.0).max(0.05).sqrt().min(5.0);
            water *= 0.975;
            p = q;
        }
    }
}

/// Moves material down slopes steeper than the local angle of repose.
fn thermal(h: &mut Grid, rock: &Grid, debris: &mut Grid, iters: usize) {
    let n = h.n;
    for _ in 0..iters {
        let src = &h.d;
        let talus = |i: usize| STEP * lerp(0.72, 2.9, rock.d[i]);
        let delta: Vec<f32> = (0..n * n)
            .into_par_iter()
            .map(|i| {
                let (x, y) = (i % n, i / n);
                if x == 0 || y == 0 || x == n - 1 || y == n - 1 {
                    return 0.0;
                }
                let mut d = 0.0;
                for j in [i - 1, i + 1, i - n, i + n] {
                    let out = (src[i] - src[j] - talus(i)).max(0.0);
                    let inn = (src[j] - src[i] - talus(j)).max(0.0);
                    d += (inn - out) * 0.18;
                }
                d
            })
            .collect();
        for (i, d) in delta.iter().enumerate() {
            h.d[i] += d;
            debris.d[i] = (debris.d[i] + d.max(0.0) - 0.3 * (-d).max(0.0)).max(0.0);
        }
    }
}

/// Follows drainage from `start` in both directions and returns window coordinates.
fn trunk(m: &Macro, start: usize, centre: Vec2) -> Vec<Vec2> {
    let n = MACRO_N;
    let inside = |i: usize| {
        let p = m.h.pos(i) - centre;
        p.x.abs() < HALF + 70.0 && p.y.abs() < HALF + 70.0
    };
    let mut up = vec![];
    let mut i = start;
    while inside(i) {
        let mut best = (0.0, i);
        for (dx, dy) in NEIGHBOURS {
            let j = ((i / n) as i32 + dy) as usize * n + ((i % n) as i32 + dx) as usize;
            if m.recv[j] as usize == i && m.area[j] > best.0 {
                best = (m.area[j], j);
            }
        }
        if best.1 == i {
            break;
        }
        i = best.1;
        up.push(m.h.pos(i) - centre);
    }
    up.reverse();
    let mut i = start;
    loop {
        up.push(m.h.pos(i) - centre);
        let r = m.recv[i] as usize;
        if r == i || !inside(i) {
            break;
        }
        i = r;
    }
    up
}

/// Paints distance, level and channel shape of one stream into the maps.
struct Channel<'a> {
    stream: &'a Stream,
    reach: f32,
}

impl Channel<'_> {
    /// For each cell in reach: (index, distance to axis, level, half width).
    fn cells(&self, g: &Grid) -> Vec<(usize, f32, f32, f32)> {
        let mut best: std::collections::BTreeMap<usize, (f32, f32, f32)> = Default::default();
        let r = (self.reach / g.step).ceil() as i32;
        for (k, w) in self.stream.pts.windows(2).enumerate() {
            let c = (w[0] - g.origin) / g.step;
            let (cx, cy) = (c.x as i32, c.y as i32);
            for y in cy - r..=cy + r {
                for x in cx - r..=cx + r {
                    if x < 0 || y < 0 || x >= g.n as i32 || y >= g.n as i32 {
                        continue;
                    }
                    let i = y as usize * g.n + x as usize;
                    let (d, t) = seg_dist(g.pos(i), w[0], w[1]);
                    if d < self.reach && best.get(&i).is_none_or(|b| d < b.0) {
                        let l = lerp(self.stream.level[k], self.stream.level[k + 1], t);
                        let hw = lerp(self.stream.half[k], self.stream.half[k + 1], t);
                        best.insert(i, (d, l, hw));
                    }
                }
            }
        }
        best.into_iter().map(|(i, (d, l, w))| (i, d, l, w)).collect()
    }
}

fn carve(h: &mut Grid, s: &Stream, depth: f32, bank: f32, seed: u32) {
    let reach = s.half.iter().cloned().fold(0.0, f32::max) + bank * 5.0;
    for (i, d, level, half) in (Channel { stream: s, reach }).cells(h) {
        let p = h.pos(i);
        let wob = 1.0 + 0.22 * noise(seed, p.x / 7.0, p.y / 7.0) + 0.1 * noise(seed ^ 5, p.x / 2.3, p.y / 2.3);
        let q = d / (half * wob).max(0.2);
        let z = h.d[i];
        h.d[i] = if q < 1.0 {
            // Bed: deeper in the axis, with pools and riffles along the way.
            let pool = 1.0 + 0.5 * noise(seed ^ 9, p.x / 17.0, p.y / 17.0);
            level - depth * pool * (1.0 - q * q) - 0.02
        } else {
            let t = sat((d - half * wob) / bank);
            let shore = level + 0.05 + 0.55 * t * (0.6 + 0.4 * noise(seed ^ 3, p.x / 11.0, p.y / 11.0));
            let far = sat((d - half * wob) / (bank * 4.0));
            // Lower high banks and raise anything that would sit below the water.
            lerp(shore, z.max(shore), smooth(0.0, 1.0, far * 1.3))
        };
    }
}

pub fn generate(seed: u64) -> Terrain {
    let s = mix64(seed ^ 0x7e44) as u32;
    let mac = macro_terrain(seed);
    let (centre, start) = choose_window(&mac, seed);
    let mut macro_h = mac.h.clone();
    macro_h.origin = 0.0;
    let datum = mac.h.d[start];
    // Shift the macro grid into window coordinates. Both axes share one origin value, so
    // resample on a grid aligned with the window instead of keeping two origins.
    let wn = 321;
    let ws = 8.0;
    let mut win = Grid::new(wn, -(wn as f32 - 1.0) * 0.5 * ws, ws, 0.0);
    for i in 0..wn * wn {
        win.d[i] = mac.h.cubic(win.pos(i) + centre) - datum;
    }
    let macro_h = win;
    // Outside its domain the macro relief is mirrored: still valleys, never an edge.
    let ext = (MACRO_N - 1) as f32 * MACRO_STEP;
    let fold = |x: f32| {
        let m = x.rem_euclid(2.0 * ext);
        if m > ext { 2.0 * ext - m } else { m }
    };
    let far = (0..FAR_N * FAR_N)
        .map(|i| {
            let p = Vec2::new(far_axis(i % FAR_N), far_axis(i / FAR_N)) + centre;
            let d = (p - centre).length();
            // Distant ridges climb a little, as they do around a valley.
            mac.h.cubic(Vec2::new(fold(p.x), fold(p.y))) - datum + 130.0 * smooth(1500.0, 6000.0, d)
        })
        .collect();

    // Trunk river: macro drainage path, rounded, with meanders on the flat.
    let raw = trunk(&mac, start, centre);
    let smooth_path = resample(&raw, 6.0, 4);
    let fault = Fault::find(&macro_h, &smooth_path, s ^ 0x4c1);

    // Fine relief.
    let mut h = Grid::new(N, -HALF, STEP, 0.0);
    let mut rock = h.like(0.0);
    let mut hard = h.like(0.0);
    let mut lime = h.like(0.0);
    let mut gneiss = h.like(0.0);
    let fine: Vec<[f32; 5]> = (0..N * N)
        .into_par_iter()
        .map(|i| {
            let p = h.pos(i);
            let b = macro_h.cubic(p);
            let sl = macro_h.slope(p);
            let edge = smooth(0.0, 60.0, HALF - p.x.abs().max(p.y.abs()));
            let steep = smooth(0.24, 0.60, sl);
            let li = fault.lime(p);
            // Bands of gneiss cross the schist; they stand out as tors on the spurs.
            let band = noise(s ^ 33, (p.x + 0.6 * p.y) / 120.0, (p.y - 0.6 * p.x) / 420.0);
            let gn = smooth(-0.04, 0.10, band + 0.12 * noise(s ^ 34, p.x / 24.0, p.y / 24.0));
            let tor =
                smooth(0.26, 0.42, fbm(s ^ 31, p.x / 90.0, p.y / 90.0, 4) + 0.35 * (sl - 0.45)) * lerp(0.35, 1.0, gn);
            let warp = Vec2::new(noise(s ^ 41, p.x / 60.0, p.y / 60.0), noise(s ^ 42, p.x / 60.0, p.y / 60.0)) * 14.0;
            let q = p + warp;
            let mut z = b;
            // Spurs and hollows of the hillside, 40 m and up. Nothing shorter without a cause: rock,
            // water, a path or a fallen tree make the small forms, each where it is.
            z += edge * steep * 3.4 * (ridged(s ^ 51, q.x / 85.0, q.y / 85.0, 2) - 0.45);
            z += edge * (0.3 + 0.7 * steep) * 1.4 * fbm(s ^ 61, p.x / 46.0, p.y / 46.0, 2);
            z += edge * smooth(0.25, 0.6, tor * steep) * 2.6 * smooth(-0.1, 0.3, noise(s ^ 62, q.x / 11.0, q.y / 11.0)) * (1.0 - li);
            let (c, ledge) = fault.causse(p, z);
            z = lerp(z, c, li * edge.max(0.3));
            let bare = lerp(tor * steep, ledge, li);
            [z, bare, sat(0.35 + 0.65 * bare), li, gn]
        })
        .collect();
    for (i, [z, r, k, l, g]) in fine.into_iter().enumerate() {
        h.d[i] = z;
        rock.d[i] = r;
        hard.d[i] = k;
        lime.d[i] = l;
        gneiss.d[i] = g;
    }
    let mut flow = h.like(0.0);
    droplets(&mut h, &hard, &mut flow, seed, 120_000);
    // Soil creeps: under trees and turf ten thousand years have rubbed out every bump and rill of a
    // few metres. Rock keeps them.
    let mut soft = h.clone();
    soft.blur((3.0 / STEP).round() as usize, 3);
    for i in 0..N * N {
        h.d[i] = lerp(soft.d[i], h.d[i], 0.06 + 0.94 * smooth(0.25, 0.6, rock.d[i]));
    }
    let mut debris = h.like(0.0);
    // Only real outcrops may stand steeper than loose ground.
    let mut stand = h.like(0.0);
    for i in 0..N * N {
        stand.d[i] = smooth(0.25, 0.6, rock.d[i]);
    }
    thermal(&mut h, &stand, &mut debris, 40);

    let mut pts = Vec::with_capacity(smooth_path.len());
    let mut rng = Rng::new(seed, 5);
    let (ph1, ph2) = (rng.range(0.0, TAU), rng.range(0.0, TAU));
    for (k, p) in smooth_path.iter().enumerate() {
        let a = smooth_path[k.saturating_sub(4)];
        let b = smooth_path[(k + 4).min(smooth_path.len() - 1)];
        let t = (b - a).normalize_or_zero();
        let l = k as f32 * 6.0;
        let off = 11.0 * sin(l / 34.0 + ph1 + 1.4 * noise(s ^ 81, l / 160.0, 0.0)) + 5.0 * sin(l / 15.0 + ph2);
        let flat = 1.0 - smooth(0.12, 0.45, macro_h.slope(*p));
        pts.push(*p + t.perp() * off * (0.35 + 0.65 * flat));
    }
    let pts = resample(&pts, 3.0, 2);
    let mut level: Vec<f32> = pts.iter().map(|p| macro_h.cubic(*p) - 0.6).collect();
    for k in 1..level.len() {
        level[k] = level[k].min(level[k - 1] - 0.004);
    }
    for _ in 0..30 {
        let c = level.clone();
        for k in 1..level.len() - 1 {
            level[k] = (c[k - 1] + 2.0 * c[k] + c[k + 1]) * 0.25;
        }
    }
    let half = (0..pts.len()).map(|k| 4.2 + 1.3 * noise(s ^ 91, k as f32 * 3.0 / 55.0, 3.0)).collect();
    let river = Stream { pts, level, half };
    carve(&mut h, &river, 0.85, 4.6, s ^ 1);

    // Tributaries: the strongest drainage lines of the fine relief that join the river.
    let mut filled = h.clone();
    let (recv, order) = flood(&mut filled, |_, _| true);
    let area = accumulate(&recv, &order, STEP * STEP, None);
    let mut near = vec![false; N * N];
    for (i, d, _, w) in (Channel { stream: &river, reach: 9.0 }).cells(&h) {
        near[i] = d < w + 2.0;
    }
    let mut mouths: Vec<(f32, usize)> =
        (0..N * N).filter(|&i| !near[i] && near[recv[i] as usize] && area[i] > 9_000.0).map(|i| (area[i], i)).collect();
    mouths.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut donors: Vec<Vec<u32>> = vec![vec![]; N * N];
    for i in 0..N * N {
        if recv[i] as usize != i && area[i] > 1_500.0 {
            donors[recv[i] as usize].push(i as u32);
        }
    }
    let mut streams = vec![river];
    let mut taken: Vec<Vec2> = vec![];
    for (_, m) in mouths {
        if streams.len() >= 5 {
            break;
        }
        let pm = h.pos(m);
        if taken.iter().any(|q| q.distance(pm) < 90.0) {
            continue;
        }
        let mut line = vec![h.pos(recv[m] as usize), pm];
        let mut i = m;
        while let Some(&j) =
            donors[i].iter().max_by(|a, b| area[**a as usize].total_cmp(&area[**b as usize]).then(b.cmp(a)))
        {
            i = j as usize;
            line.push(h.pos(i));
            if area[i] < 3_000.0 {
                break;
            }
        }
        if line.len() < 70 {
            continue;
        }
        taken.push(pm);
        line.reverse();
        let end = *line.last().unwrap();
        let axis = streams[0].pts.iter().copied().min_by(|a, b| a.distance(end).total_cmp(&b.distance(end)));
        line.extend(axis);
        let pts = resample(&line.iter().step_by(4).cloned().chain([*line.last().unwrap()]).collect::<Vec<_>>(), 2.0, 3);
        // Steepest descent on a grid runs dead straight on even slopes; water does not.
        let n = pts.len();
        let bent: Vec<Vec2> = (0..n)
            .map(|k| {
                let q = pts[k];
                let d = (pts[(k + 1).min(n - 1)] - pts[k.saturating_sub(1)]).normalize_or(Vec2::X).perp();
                let ease = smooth(0.0, 12.0, k.min(n - 1 - k) as f32);
                q + d * ease
                    * (7.0 * noise(s ^ 83, q.x / 37.0, q.y / 37.0)
                        + 3.2 * noise(s ^ 84, q.x / 13.0, q.y / 13.0)
                        + 0.9 * noise(s ^ 85, q.x / 4.5, q.y / 4.5))
            })
            .collect();
        let mut level: Vec<f32> =
            (0..n).map(|k| filled.cubic(bent[k]).min(filled.cubic(pts[k]) + 0.5) - 0.12).collect();
        let pts = bent;
        for k in 1..level.len() {
            level[k] = level[k].min(level[k - 1] - 0.002);
        }
        let len = pts.len() as f32;
        let half = (0..pts.len()).map(|k| 0.62 + 0.45 * k as f32 / len).collect();
        let st = Stream { pts, level, half };
        carve(&mut h, &st, 0.28, 1.6, s ^ 2);
        streams.push(st);
    }

    let springs = rills(&h, &recv, &area, &donors, &lime, &mut streams, s);
    for st in &streams[streams.len() - springs.len()..] {
        carve(&mut h, st, 0.17, 0.8, s ^ 3);
    }

    let mut t = Terrain {
        far,
        rock,
        scree: h.like(0.0),
        alluvium: h.like(0.0),
        moisture: h.like(0.0),
        flow: h.like(0.0),
        water_dist: h.like(16.0),
        water_level: h.like(-1000.0),
        streams,
        springs,
        depth: h.like(0.0),
        warm: h.like(0.0),
        seep: h.like(0.0),
        lime,
        gneiss,
        h,
    };
    t.water_maps();
    let (recv, order) = flood(&mut t.h.clone(), |_, _| true);
    let area = accumulate(&recv, &order, STEP * STEP, None);
    for i in 0..N * N {
        t.flow.d[i] = smooth(4.0, 9.5, ln(area[i].max(1.0)));
    }
    t.flow.blur(1, 1);
    t.surface_masks(&debris, s);
    t
}

/// Springs come out at the foot of the limestone and at the heads of the small valleys. Each
/// feeds a rill that runs down the drainage to the next stream. Returns the springs, in the
/// order their rills were added.
fn rills(
    h: &Grid,
    recv: &[u32],
    area: &[f32],
    donors: &[Vec<u32>],
    lime: &Grid,
    streams: &mut Vec<Stream>,
    s: u32,
) -> Vec<Vec2> {
    let near = |streams: &[Stream], p: Vec2, r: f32| {
        streams.iter().flat_map(|t| &t.pts).any(|q| q.distance_squared(p) < r * r)
    };
    // Heads: enough drainage to be fed all year, none of the donors having as much.
    let mut heads: Vec<(f32, usize)> = (0..N * N)
        .filter(|&i| {
            let p = h.pos(i);
            let want = 2_600.0 * (0.6 + 0.8 * hash2f(s ^ 77, (p.x / 60.0) as i32, (p.y / 60.0) as i32));
            area[i] > want
                && donors[i].iter().all(|j| area[*j as usize] <= want)
                && p.abs().max_element() < HALF - 25.0
                && lime.d[i] < 0.6
        })
        .map(|i| {
            let p = h.pos(i);
            let contact = 1.0 - (lime.sample(p) - 0.4).abs() * 2.0;
            (contact + 0.5 * hash2f(s ^ 78, i as i32, 0) + 0.8 * h.slope(p).min(0.6), i)
        })
        .collect();
    heads.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut springs: Vec<Vec2> = vec![];
    for (_, head) in heads {
        if springs.len() >= 11 {
            break;
        }
        let p = h.pos(head);
        if near(streams, p, 26.0) || springs.iter().any(|q| q.distance(p) < 85.0) {
            continue;
        }
        let mut line = vec![p];
        let mut i = head;
        let mut joined = None;
        for _ in 0..900 {
            let j = recv[i] as usize;
            if j == i {
                break;
            }
            i = j;
            let q = h.pos(i);
            line.push(q);
            let hit = streams
                .iter()
                .flat_map(|t| t.pts.iter().zip(&t.half))
                .filter(|(a, w)| a.distance(q) < **w + 1.6)
                .map(|(a, _)| *a)
                .next();
            if hit.is_some() {
                joined = hit;
                break;
            }
        }
        if line.len() < 24 {
            continue;
        }
        line.extend(joined);
        let pts = resample(&line.iter().step_by(3).copied().chain([*line.last().unwrap()]).collect::<Vec<_>>(), 1.0, 3);
        // Water wanders between the stones instead of following the grid.
        let pts: Vec<Vec2> = pts
            .iter()
            .enumerate()
            .map(|(k, q)| {
                let ease = smooth(0.0, 6.0, k.min(pts.len() - 1 - k) as f32);
                *q + Vec2::new(noise(s ^ 81, q.x / 3.1, q.y / 3.1), noise(s ^ 82, q.x / 3.1, q.y / 3.1)) * 0.9 * ease
            })
            .collect();
        let mut level: Vec<f32> = pts.iter().map(|p| h.cubic(*p) - 0.07).collect();
        for k in 1..level.len() {
            level[k] = level[k].min(level[k - 1] - 0.002);
        }
        // Never narrower than the grid can hold, or the bed would run dry between two samples.
        let half = (0..pts.len()).map(|k| 0.58 + 0.16 * smooth(0.0, 260.0, k as f32)).collect();
        streams.push(Stream { pts, level, half });
        springs.push(p);
    }
    springs
}

impl Terrain {
    /// Even ground for `studio`, with water where `streams` says.
    pub fn plain(s: u32, lime: bool, streams: Vec<Stream>, relief: &dyn Fn(Vec2) -> f32) -> Terrain {
        let mut h = Grid::new(N, -HALF, STEP, 0.0);
        for i in 0..N * N {
            h.d[i] = relief(h.pos(i));
        }
        for st in &streams {
            carve(&mut h, st, 0.28, 1.6, s ^ 2);
        }
        let mut t = Terrain {
            far: vec![0.0; FAR_N * FAR_N],
            rock: h.like(0.0),
            scree: h.like(0.0),
            alluvium: h.like(0.0),
            moisture: h.like(0.0),
            flow: h.like(0.0),
            water_dist: h.like(16.0),
            water_level: h.like(-1000.0),
            streams,
            springs: vec![],
            depth: h.like(0.0),
            warm: h.like(0.0),
            seep: h.like(0.0),
            lime: h.like(lime as u8 as f32),
            gneiss: h.like(0.0),
            h,
        };
        t.water_maps();
        t.surface_masks(&t.h.like(0.0), s);
        t
    }

    /// The edge of the causse as `generate` shapes it: it faces south for x < 0, north beyond.
    pub fn ledge(s: u32) -> Terrain {
        let fault = Fault { dir: Vec2::X, offset: -1e6, rim: 0.0, seed: s };
        let cut = |p: Vec2| fault.causse(p, -0.42 * p.y * if p.x < 0.0 { 1.0 } else { -1.0 } + 0.6 * noise(s, p.x / 9.0, p.y / 9.0));
        let mut t = Terrain::plain(s, true, vec![], &|p| cut(p).0);
        for i in 0..N * N {
            t.rock.d[i] = cut(t.h.pos(i)).1;
        }
        t.surface_masks(&t.h.like(0.0), s);
        t
    }

    fn water_maps(&mut self) {
        for (k, s) in self.streams.iter().enumerate() {
            let reach = if k == 0 { 40.0 } else { 14.0 };
            let rill = k + self.springs.len() >= self.streams.len();
            for (i, d, level, half) in (Channel { stream: s, reach }).cells(&self.h) {
                let e = d - half;
                let wet = if k == 0 { true } else { e < if rill { 1.2 } else { 2.2 } };
                if e < self.water_dist.d[i] {
                    self.water_dist.d[i] = e;
                }
                // The trunk level wins where both reach, unless it runs far under this ground:
                // a tributary keeps its own water until it comes down to the river.
                let under = self.water_level.d[i] < (self.h.d[i] - 0.6).min(level);
                if wet && (k == 0 || under) {
                    self.water_level.d[i] = level;
                }
            }
        }
    }

    fn surface_masks(&mut self, debris: &Grid, s: u32) {
        let h = &self.h;
        let res: Vec<[f32; 7]> = (0..N * N)
            .into_par_iter()
            .map(|i| {
                let p = h.pos(i);
                let g = h.gradient(p);
                let sl = g.length();
                let n1 = fbm(s ^ 101, p.x / 9.0, p.y / 9.0, 3);
                let n2 = fbm(s ^ 102, p.x / 34.0, p.y / 34.0, 3);
                let li = self.lime.d[i];
                // Woods hold soil on slopes that would be bare elsewhere; limestone sheds it.
                let start = lerp(0.90, 0.80, li);
                let rock = smooth(start, start + 0.42, sl + 0.35 * n1 + lerp(0.30, 0.45, li) * self.rock.d[i]);
                let scree =
                    smooth(0.25, 1.5, debris.d[i] + 0.5 * n1 + 0.35 * li) * (1.0 - rock) * smooth(0.34, 0.60, sl);
                let wd = self.water_dist.d[i];
                let above = h.d[i] - self.water_level.d[i];
                let all = if self.water_level.d[i] > -900.0 {
                    (1.0 - smooth(0.25, 1.0, above + 0.5 * n1)) * (1.0 - smooth(3.0, 11.0, wd + 6.0 * n1))
                } else {
                    0.0
                };
                // North is -z: ground facing it stays damp and cool.
                let warm = sat(0.5 - 0.95 * g.y / (0.35 + sl) * smooth(0.03, 0.4, sl));
                let near = 1.0 - smooth(0.0, 16.0, wd);
                let spring = self.springs.iter().map(|q| q.distance_squared(p)).fold(f32::MAX, f32::min).sqrt();
                let seep = sat(1.0 - spring / (5.0 + 4.0 * n1)).max(
                    // Slopes ooze where drainage gathers over crystalline rock.
                    smooth(0.55, 0.85, self.flow.d[i] + 0.35 * n2) * smooth(0.18, 0.45, sl) * (1.0 - li) * 0.8,
                );
                let depth = sat(0.92 - 0.75 * smooth(0.35, 0.95, sl) - 0.62 * li
                    + 0.35 * self.flow.d[i]
                    + 0.45 * n2
                    + 0.35 * all)
                    * (1.0 - rock);
                let m = 0.20
                    + 0.34 * (0.5 - warm)
                    + 0.45 * near
                    + 0.35 * self.flow.d[i]
                    + 0.16 * n1
                    + 0.12 * n2
                    + 0.5 * seep
                    - 0.20 * li
                    - 0.25 * rock;
                [rock, scree, all, sat(m), depth, warm, sat(seep)]
            })
            .collect();
        for (i, [a, b, c, d, e, f, g]) in res.into_iter().enumerate() {
            self.rock.d[i] = a;
            self.scree.d[i] = b;
            self.alluvium.d[i] = c;
            self.moisture.d[i] = d;
            self.depth.d[i] = e;
            self.warm.d[i] = f;
            self.seep.d[i] = g;
        }
    }

    /// Relief outside the square, as the shader interpolates it.
    pub fn far_height(&self, p: Vec2) -> f32 {
        let idx = |x: f32| {
            let o = (x.abs() - 500.0).max(0.0);
            let t = (-1600.0 + (1600.0f32 * 1600.0 + 4.0 * 38_000.0 * o).sqrt()) / 76_000.0;
            160.0 + x.signum() * 160.0 * (x.abs().min(500.0) / 1000.0 + t)
        };
        let q = Vec2::new(idx(p.x), idx(p.y));
        let f = q.floor();
        let at = |x: f32, y: f32| self.far[(y.clamp(0.0, 320.0) * FAR_N as f32 + x.clamp(0.0, 320.0)) as usize];
        let t = q - f;
        lerp(lerp(at(f.x, f.y), at(f.x + 1.0, f.y), t.x), lerp(at(f.x, f.y + 1.0), at(f.x + 1.0, f.y + 1.0), t.x), t.y)
    }

    pub fn height(&self, p: Vec2) -> f32 {
        self.h.cubic(p)
    }
}

crate::stored!(Stream { pts, level, half });
crate::stored!(Terrain { far, h, rock, scree, alluvium, moisture, flow, water_dist, water_level, streams, springs, lime, gneiss, depth, warm, seep });
