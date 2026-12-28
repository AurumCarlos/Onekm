//! The human layer: where people settled, how they walk, what they farm.
//! Every choice is a cost or a score read from the terrain.

use crate::terrain::{HALF, SIZE, Terrain};
use crate::util::*;
use crate::ways::{self, Crossing, Path, Way};
use crate::world::{Maps, land};
use glam::Vec2;
use std::collections::BinaryHeap;
use std::f32::consts::{FRAC_PI_6, PI, TAU};

pub const G: usize = 250;
const CELL: f32 = SIZE / G as f32;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    House,
    Barn,
    Church,
    Mill,
    Hut,
}

#[derive(Clone, Copy, Debug)]
pub struct Lot {
    pub centre: Vec2,
    /// Direction of the facade, pointing from the house to the street.
    pub front: Vec2,
    /// Half width along the street, half depth.
    pub half: Vec2,
    pub kind: Kind,
    pub floor: f32,
    pub seed: u64,
    /// Furnished and open.
    pub open: bool,
    pub storeys: u32,
}

impl Lot {
    pub fn right(&self) -> Vec2 {
        // x axis of the building frame; z points away from the street.
        Vec2::new(self.front.y, -self.front.x)
    }
    pub fn to_world(self, l: Vec2) -> Vec2 {
        self.centre + self.right() * l.x - self.front * l.y
    }
    pub fn to_local(self, p: Vec2) -> Vec2 {
        let d = p - self.centre;
        Vec2::new(d.dot(self.right()), -d.dot(self.front))
    }
    fn overlaps(&self, o: &Lot, gap: f32) -> bool {
        let axes = [self.right(), self.front, o.right(), o.front];
        axes.iter().all(|a| {
            let r = |l: &Lot| (l.right().dot(*a) * l.half.x).abs() + (l.front.dot(*a) * l.half.y).abs();
            (self.centre - o.centre).dot(*a).abs() < r(self) + r(o) + gap
        })
    }
}

pub struct Bridge {
    pub a: Vec2,
    pub b: Vec2,
    pub half: f32,
    pub deck: f32,
    pub water: f32,
    pub kind: Crossing,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Fence {
    DryWall,
    Rails,
    Hedge,
    /// Barbed wire on split chestnut stakes.
    Wire,
    /// A gate left open where a path goes through.
    Gate,
}

pub struct Boundary {
    pub a: Vec2,
    pub b: Vec2,
    pub kind: Fence,
}

pub struct Plan {
    pub centre: Vec2,
    pub square: f32,
    pub paths: Vec<Path>,
    pub lots: Vec<Lot>,
    pub bridges: Vec<Bridge>,
    pub bounds: Vec<Boundary>,
    pub ruin: Vec2,
    /// Where the forest track ends and the timber is stacked.
    pub landing: Vec2,
    pub mill_axis: Option<(Vec2, Vec2, f32)>,
    pub orchard: Vec<Vec2>,
    /// Slate or canal tiles dominate, depending on the valley.
    pub slate: bool,
}

/// What a walker looking for a way knows of the ground.
pub struct Field {
    pub h: Vec<f32>,
    pub side: Vec<f32>,
    pub river: Vec<bool>,
    pub stream: Vec<bool>,
    pub bad: Vec<bool>,
    pub used: Vec<bool>,
    /// Cost of walking on an existing path, relative to open ground.
    pub pull: f32,
    /// Small obstacles nobody maps: thickets, hollows, a neighbour's wall.
    pub rough: Vec<f32>,
}

pub fn cell_pos(i: usize) -> Vec2 {
    Vec2::new((i % G) as f32 + 0.5, (i / G) as f32 + 0.5) * CELL - HALF
}
pub fn cell_of(p: Vec2) -> usize {
    let q = ((p + HALF) / CELL).clamp(Vec2::ZERO, Vec2::splat(G as f32 - 1.0));
    q.y as usize * G + q.x as usize
}

/// Cheapest walk between two cells. Climbing costs far more than distance, wading more
/// still, and an existing path is always tempting, which merges routes into a network.
pub fn route(f: &mut Field, from: Vec2, to: impl Fn(usize) -> bool) -> Vec<Vec2> {
    let s = cell_of(from);
    let mut dist = vec![f32::MAX; G * G];
    let mut prev = vec![usize::MAX; G * G];
    let mut heap = BinaryHeap::new();
    dist[s] = 0.0;
    heap.push((std::cmp::Reverse(0u64), s));
    let mut end = None;
    while let Some((std::cmp::Reverse(d), i)) = heap.pop() {
        if d as f32 > dist[i] * 100.0 + 1.0 {
            continue;
        }
        if to(i) {
            end = Some(i);
            break;
        }
        let (x, y) = ((i % G) as i32, (i / G) as i32);
        // Sixteen directions keep routes from following the grid.
        const D: [(i32, i32); 16] = [
            (1, 0),
            (-1, 0),
            (0, 1),
            (0, -1),
            (1, 1),
            (1, -1),
            (-1, 1),
            (-1, -1),
            (2, 1),
            (1, 2),
            (-2, 1),
            (-1, 2),
            (2, -1),
            (1, -2),
            (-2, -1),
            (-1, -2),
        ];
        for (dx, dy) in D {
            let (u, v) = (x + dx, y + dy);
            if u < 0 || v < 0 || u >= G as i32 || v >= G as i32 {
                continue;
            }
            let j = v as usize * G + u as usize;
            let l = ((dx * dx + dy * dy) as f32).sqrt() * CELL;
            let grade = (f.h[j] - f.h[i]).abs() / l;
            let mid = (y + dy / 2) as usize * G + (x + dx / 2) as usize;
            let wet = f.river[j] || f.river[mid];
            let mut c = l * (f.rough[j] + (grade / 0.10).powi(2) + (f.side[j] / 0.5).powi(2) * 1.5);
            if f.used[j] && f.used[i] {
                c *= f.pull;
            } else if wet {
                c += 60.0;
            } else if f.stream[j] {
                c += 9.0;
            }
            if f.bad[j] {
                c += 80.0;
            }
            let nd = dist[i] + c;
            if nd < dist[j] {
                dist[j] = nd;
                prev[j] = i;
                heap.push((std::cmp::Reverse((nd * 100.0) as u64), j));
            }
        }
    }
    let Some(mut i) = end else { return vec![] };
    let mut out = vec![];
    loop {
        out.push(cell_pos(i));
        f.used[i] = true;
        if prev[i] == usize::MAX {
            break;
        }
        i = prev[i];
    }
    out.reverse();
    if let Some(p) = out.first_mut() {
        *p = from;
    }
    out
}

pub fn make(seed: u64, t: &mut Terrain, maps: &mut Maps) -> Plan {
    let s = mix64(seed ^ 0x51a) as u32;
    let mut rng = Rng::new(seed, 100);
    let river = t.streams[0].clone();
    let mut f = Field {
        h: vec![0.0; G * G],
        side: vec![0.0; G * G],
        river: vec![false; G * G],
        stream: vec![false; G * G],
        bad: vec![false; G * G],
        used: vec![false; G * G],
        pull: 0.3,
        rough: (0..G * G)
            .map(|i| {
                let p = cell_pos(i);
                1.0 + 1.3 * noise(s ^ 21, p.x / 46.0, p.y / 46.0).max(-0.6) + 0.5 * noise(s ^ 22, p.x / 15.0, p.y / 15.0)
            })
            .map(|r| r.max(0.35))
            .collect(),
    };
    for i in 0..G * G {
        let p = cell_pos(i);
        let k = t.h.index(p);
        f.h[i] = t.height(p);
        f.side[i] = t.h.slope(p);
        let near_river = river.pts.iter().step_by(2).map(|q| q.distance(p)).fold(f32::MAX, f32::min);
        f.river[i] = near_river < 6.5;
        f.stream[i] = !f.river[i] && t.water_dist.d[k] < 1.5;
        f.bad[i] = t.rock.d[k] > 0.5 || f.side[i] > 0.75;
    }
    let river_at = |p: Vec2| {
        let (k, d) =
            river.pts.iter().enumerate().map(|(k, q)| (k, q.distance(p))).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
        (k, d, river.level[k])
    };

    // Village: flat, near water, above floods, sheltered from the edge of the map.
    let mut best = (f32::MIN, Vec2::ZERO);
    for i in (0..G * G).step_by(3) {
        let p = cell_pos(i);
        if p.abs().max_element() > 330.0 {
            continue;
        }
        let (_, d, level) = river_at(p);
        if !(28.0..130.0).contains(&d) {
            continue;
        }
        let up = f.h[i] - level;
        let (mut sl, mut n, mut bad) = (0.0, 0.0, 0.0);
        for y in -5i32..=5 {
            for x in -5i32..=5 {
                let q = p + Vec2::new(x as f32, y as f32) * 13.0;
                let k = cell_of(q);
                sl += f.side[k];
                bad += (f.river[k] || f.bad[k]) as u8 as f32;
                n += 1.0;
            }
        }
        let score = -9.0 * sl / n
            - 2.6 * bad / n
            - 1.2 * smooth(2.6, 1.0, up)
            - 0.06 * (up - 12.0).max(0.0)
            - 0.0016 * p.length()
            - 0.004 * (d - 55.0).max(0.0);
        if score > best.0 {
            best = (score, p);
        }
    }
    let centre = best.1;
    let mut paths: Vec<Path> = vec![];

    // Valley road: enters and leaves near the river, wherever the edge is easiest.
    let gate = |f: &Field, upstream: bool| -> Vec2 {
        let end = if upstream {
            river.pts.iter().find(|p| p.abs().max_element() < HALF)
        } else {
            river.pts.iter().rev().find(|p| p.abs().max_element() < HALF)
        }
        .copied()
        .unwrap();
        let mut b = (f32::MAX, Vec2::ZERO);
        for i in 0..G * G {
            let (x, y) = (i % G, i / G);
            if x != 0 && y != 0 && x != G - 1 && y != G - 1 {
                continue;
            }
            let p = cell_pos(i);
            let d = p.distance(end);
            let c = (d - 24.0).abs() * 0.5
                + f.side[i] * 90.0
                + if f.river[i] || f.stream[i] { 500.0 } else { 0.0 }
                + 0.02 * p.distance(centre);
            if c < b.0 {
                b = (c, p);
            }
        }
        b.1
    };
    let c0 = cell_of(centre);
    for up in [true, false] {
        let g = gate(&f, up);
        let r = route(&mut f, g, |i| i == c0);
        paths.push(Path { pts: r, half: Way::Road.half(), kind: Way::Road, looped: false });
    }
    // Lanes leave the square toward the gentlest ground around it.
    let mut dirs: Vec<(f32, Vec2)> = (0..24)
        .map(|k| {
            let a = k as f32 / 24.0 * TAU;
            let d = Vec2::new(cos(a), sin(a));
            let q = centre + d * rng.range(62.0, 92.0);
            let (_, dr, _) = river_at(q);
            let c = f.side[cell_of(q)] * 6.0
                + if dr < 16.0 { 9.0 } else { 0.0 }
                + (t.height(q) - t.height(centre)).abs() * 0.05;
            (c, q)
        })
        .collect();
    dirs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut lanes: Vec<Vec2> = vec![];
    for (_, q) in dirs {
        let on_road = paths.iter().flat_map(|p| &p.pts).any(|p| p.distance(q) < 30.0);
        if lanes.len() < 2 && !on_road && lanes.iter().all(|l| l.distance(q) > 62.0) {
            lanes.push(q);
            let r = route(&mut f, q, |i| i == c0);
            paths.push(Path { pts: r, half: 1.1, kind: Way::Road, looped: false });
        }
    }

    // Mill: on the river, downstream or up, where it drops fastest near the village.
    let (kc, _, _) = river_at(centre);
    let mut mill = (f32::MIN, 0usize);
    for k in 12..river.pts.len() - 12 {
        let p = river.pts[k];
        let d = p.distance(centre);
        if !(75.0..270.0).contains(&d) || p.abs().max_element() > 440.0 {
            continue;
        }
        let drop = (river.level[k - 8] - river.level[k + 8]) / 48.0;
        let sc = drop * 40.0 - d * 0.004 + if k > kc { 0.3 } else { 0.0 };
        if sc > mill.0 {
            mill = (sc, k);
        }
    }
    let mk = mill.1;
    let flow = (river.pts[mk + 3] - river.pts[mk - 3]).normalize();
    let mut side = flow.perp();
    if (centre - river.pts[mk]).dot(side) < 0.0 {
        side = -side;
    }
    let mill_half = Vec2::new(4.6, 3.6);
    let mill_c = river.pts[mk] + side * (river.half[mk] + 2.2 + mill_half.y);
    let mill_door = mill_c + side * (mill_half.y + 3.0);

    // Ruin: a prominent knoll in sight of the village.
    let mut ruin = (f32::MIN, Vec2::ZERO);
    for i in 0..G * G {
        let p = cell_pos(i);
        let d = p.distance(centre);
        if !(130.0..360.0).contains(&d) || p.abs().max_element() > 450.0 || f.side[i] > 0.38 {
            continue;
        }
        let mut ring = 0.0;
        for k in 0..12 {
            let a = k as f32 * FRAC_PI_6;
            ring += f.h[i] - f.h[cell_of(p + Vec2::new(cos(a), sin(a)) * 38.0)];
        }
        let sc = ring / 12.0 + 0.10 * (f.h[i] - t.height(centre)).min(70.0) - f.side[i] * 9.0 - d * 0.01;
        if sc > ruin.0 {
            ruin = (sc, p);
        }
    }
    let ruin = ruin.1;

    // Upper pasture hut and fields across the river: reasons to walk further.
    let mut hut = (f32::MIN, Vec2::ZERO);
    let mut across = (f32::MIN, Vec2::ZERO);
    let sidedness = |p: Vec2| {
        let (k, _, _) = river_at(p);
        let fl = river.pts[(k + 3).min(river.pts.len() - 1)] - river.pts[k.saturating_sub(3)];
        (p - river.pts[k]).perp_dot(fl).signum()
    };
    let home = sidedness(centre);
    for i in (0..G * G).step_by(2) {
        let p = cell_pos(i);
        if p.abs().max_element() > 430.0 {
            continue;
        }
        let d = p.distance(centre);
        let j = 0.6 * hash2f(s, i as i32, 1);
        if (220.0..470.0).contains(&d) && p.distance(ruin) > 170.0 {
            let sc = 0.02 * (f.h[i] - f.h[c0]).min(90.0) - 7.0 * f.side[i] + j;
            if sc > hut.0 {
                hut = (sc, p);
            }
        }
        if (90.0..300.0).contains(&d) && sidedness(p) != home {
            let (_, dr, _) = river_at(p);
            let sc = -9.0 * f.side[i] - 0.004 * d + 0.6 * smooth(20.0, 45.0, dr) + 0.5 * j;
            if sc > across.0 {
                across = (sc, p);
            }
        }
    }
    let hut = hut.1;
    // Straight cells become walked lines.
    for p in &mut paths {
        if p.pts.len() > 2 {
            let mut q: Vec<Vec2> = p.pts.iter().step_by(2).copied().collect();
            q.push(*p.pts.last().unwrap());
            q.dedup();
            p.pts = resample(&q, 1.4, 3);
        }
    }
    let goals = [(mill_door, Way::Road), (across.1, Way::Track), (hut, Way::Trail), (ruin, Way::Trail)];
    ways::network(seed, t, &mut f, centre, &goals, &mut paths);
    paths.retain(|p| p.pts.len() > 3);

    let bridges = find_bridges(t, &paths, &river);
    onto_bridges(&mut paths, &bridges);
    ways::grade(seed, t, &paths, |q, z| {
        bridges.iter().filter(|b| b.kind == Crossing::Arch).fold(z, |z, b| {
            let d = q.distance(b.a).min(q.distance(b.b));
            z.max(lerp(b.deck - 0.02, z, smooth(0.5, 16.0, d)))
        })
    });
    ways::stamp(seed, t, maps, &paths);

    // Buildings along the streets, dense at the square, sparse at the ends.
    let square = 9.5;
    let mut lots: Vec<Lot> = vec![];
    let try_lot = |lots: &mut Vec<Lot>, l: Lot, t: &Terrain, maps: &Maps, gap: f32| -> bool {
        if lots.iter().any(|o| l.overlaps(o, gap)) {
            return false;
        }
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        let nx = (l.half.x / 0.9).ceil() as i32;
        let ny = (l.half.y / 0.9).ceil() as i32;
        for y in -ny..=ny {
            for x in -nx..=nx {
                let q = l.to_world(Vec2::new(x as f32 / nx as f32, y as f32 / ny as f32) * l.half);
                let i = t.h.index(q);
                if q.abs().max_element() > 480.0
                    || maps.path.d[i] < 0.15
                    || t.water_dist.d[i] < 3.0
                    || t.rock.d[i] > 0.4
                {
                    return false;
                }
                let h = t.height(q);
                lo = lo.min(h);
                hi = hi.max(h);
            }
        }
        hi - lo <= 2.4
    };
    // The church takes the best edge of the square first.
    for k in 0..36 {
        let a = k as f32 / 36.0 * TAU;
        let d = Vec2::new(cos(a), sin(a));
        let l = Lot {
            centre: centre + d * (square + 9.6),
            front: -d,
            half: Vec2::new(4.3, 8.6),
            kind: Kind::Church,
            floor: 0.0,
            seed: rng.u32() as u64,
            open: true,
            storeys: 1,
        };
        if try_lot(&mut lots, l, t, maps, 1.0) {
            lots.push(l);
            break;
        }
    }
    // Roads and lanes only: the paths beyond have no houses.
    let streets = paths.iter().take_while(|p| p.kind == Way::Road).count().min(4);
    // Narrow valleys need the later passes, which build further out, to reach a hamlet.
    for pass in 0..5 {
        if pass > 1 && lots.len() >= 14 {
            break;
        }
        let reach = [62.0, 85.0, 130.0, 200.0, 330.0][pass];
        for path in &paths[..streets] {
            for sd in [-1.0f32, 1.0] {
                let mut k = 0usize;
                while k + 1 < path.pts.len() {
                    let p = path.pts[k];
                    let d = p.distance(centre);
                    if d > reach || lots.len() >= 16 {
                        k += 1;
                        continue;
                    }
                    let dir = (path.pts[k + 1] - p).normalize_or(Vec2::X);
                    let out = dir.perp() * sd;
                    let barn = rng.chance(0.30 + 0.25 * smooth(30.0, 80.0, d));
                    let half = if barn {
                        Vec2::new(rng.range(4.2, 6.0), rng.range(3.4, 4.3))
                    } else {
                        Vec2::new(rng.range(3.3, 5.2), rng.range(3.0, 4.0))
                    };
                    let back = rng.range(0.4, 1.6) + if d > 70.0 { rng.range(0.0, 3.5) } else { 0.0 };
                    let l = Lot {
                        centre: p + out * (path.half + back + half.y),
                        front: -out,
                        half,
                        kind: if barn { Kind::Barn } else { Kind::House },
                        floor: 0.0,
                        seed: rng.u32() as u64,
                        open: false,
                        storeys: if barn {
                            1
                        } else if rng.chance(0.68 - 0.004 * d) {
                            2
                        } else {
                            1
                        },
                    };
                    let on_square = l.centre.distance(centre) < square + half.y + 0.5;
                    let gap = if rng.chance(0.30) { 0.06 } else { rng.range(1.2, 4.0) };
                    if !on_square
                        && rng.chance(if pass == 0 { 0.8 - 0.004 * d } else { 0.7 })
                        && try_lot(&mut lots, l, t, maps, gap)
                    {
                        lots.push(l);
                        k += (half.x * 1.2) as usize;
                    } else {
                        k += 1 + rng.below(2);
                    }
                }
            }
        }
    }
    // Doors open on the houses nearest to the square, furnished for a visit.
    let mut order: Vec<usize> = (0..lots.len()).filter(|&i| lots[i].kind == Kind::House).collect();
    order.sort_by(|a, b| lots[*a].centre.distance(centre).total_cmp(&lots[*b].centre.distance(centre)));
    for i in order.into_iter().take(9) {
        lots[i].open = true;
    }
    lots.push(Lot {
        centre: mill_c,
        front: side,
        half: mill_half,
        kind: Kind::Mill,
        floor: 0.0,
        seed: rng.u32() as u64,
        open: true,
        storeys: 2,
    });
    let hut_front = (centre - hut).normalize_or(Vec2::X);
    lots.push(Lot {
        centre: hut - hut_front * 5.0,
        front: hut_front,
        half: Vec2::new(3.0, 2.4),
        kind: Kind::Hut,
        floor: 0.0,
        seed: rng.u32() as u64,
        open: true,
        storeys: 1,
    });
    level_lots(t, maps, &mut lots);

    // The river is led along the back wall of the mill, deep enough for the wheel.
    let ml = lots[lots.len() - 2];
    let level = river.level[mk];
    for i in 0..t.h.d.len() {
        let p = t.h.pos(i);
        if p.distance(mill_c) > 16.0 || t.water_dist.d[i] < 0.05 && t.h.d[i] < level - 0.8 {
            continue;
        }
        let q = ml.to_local(p);
        let k = smooth(ml.half.y + 0.1, ml.half.y + 0.5, q.y) * (1.0 - smooth(3.4, 7.5, q.x.abs()));
        if k > 0.0 && q.y < ml.half.y + 7.0 {
            t.h.d[i] = t.h.d[i].min(lerp(t.h.d[i], level - 0.85, k));
            t.water_level.d[i] = level;
        }
    }

    let (bounds, orchard) = parcels(seed, t, maps, &lots, centre, &river.pts);
    // The village itself is trodden ground.
    for i in 0..t.h.d.len() {
        let p = t.h.pos(i);
        let d = p.distance(centre);
        if d > 190.0 {
            continue;
        }
        let near = lots
            .iter()
            .map(|l| {
                let q = l.to_local(p).abs() - l.half;
                q.max(Vec2::ZERO).length()
            })
            .fold(f32::MAX, f32::min);
        if maps.parcel[i][0] == land::WILD && (near < 7.0 || d < 30.0) {
            maps.parcel[i] = [land::VILLAGE, 0, 0];
        }
        maps.wear.d[i] =
            maps.wear.d[i].max(0.8 * (1.0 - smooth(0.5, 3.5, near))).max(1.0 - smooth(square, square + 5.0, d));
        if d < square + 1.0 {
            maps.path.d[i] = maps.path.d[i].min(d - square);
        }
    }
    let mill_axis = Some((river.pts[mk], flow, river.level[mk]));
    Plan { centre, square, paths, lots, bridges, bounds, ruin, landing: across.1, mill_axis, orchard, slate: true }
}

/// Two ways that cross at the same spot share one bridge, and a bridge is straight where the way
/// over the water was not: bring every way onto the axis of the bridge it uses.
fn onto_bridges(paths: &mut [Path], bridges: &[Bridge]) {
    for b in bridges {
        let (m, long) = ((b.a + b.b) * 0.5, b.a.distance(b.b) * 0.5);
        let u = (b.b - b.a).normalize_or(Vec2::X);
        for path in paths.iter_mut().filter(|p| p.kind != Way::Run) {
            // Only a way that really goes from one bank to the other.
            let side = |p: Vec2| ((p - m).dot(u), (p - m).dot(u.perp()));
            let near = |p: Vec2| side(p).0.abs() < long + 9.0 && side(p).1.abs() < 8.0;
            let (lo, hi) = path.pts.iter().filter(|p| near(**p)).map(|p| side(*p).0).fold((f32::MAX, f32::MIN), |r, x| (r.0.min(x), r.1.max(x)));
            if lo > -long * 0.8 || hi < long * 0.8 {
                continue;
            }
            for p in path.pts.iter_mut().filter(|p| near(**p)) {
                let (x, y) = side(*p);
                let k = 1.0 - smooth(long + 0.8, long + 8.0, x.abs());
                *p -= u.perp() * y * k * (1.0 - smooth(6.0, 8.0, y.abs()));
            }
        }
    }
}

fn find_bridges(t: &Terrain, paths: &[Path], river: &crate::terrain::Stream) -> Vec<Bridge> {
    let mut out: Vec<Bridge> = vec![];
    // The widest user decides what is built, so he comes first.
    let mut order: Vec<&Path> = paths.iter().filter(|p| p.kind != Way::Run).collect();
    order.sort_by(|a, b| b.half.total_cmp(&a.half));
    for p in order {
        let mut start: Option<usize> = None;
        for k in 0..p.pts.len() {
            let i = t.h.index(p.pts[k]);
            let main = river.pts.iter().map(|q| q.distance(p.pts[k])).fold(f32::MAX, f32::min) < 9.0;
            let over = t.water_dist.d[i] < if main { 1.6 } else { 0.5 };
            match (over, start) {
                (true, None) => start = Some(k),
                (false, Some(s)) => {
                    start = None;
                    let (a, b) = (p.pts[s.saturating_sub(1)], p.pts[k]);
                    let m = (a + b) * 0.5;
                    if out.iter().any(|x| ((x.a + x.b) * 0.5).distance(m) < 7.0) || a.distance(b) > 42.0 {
                        continue;
                    }
                    let main = main || river.pts.iter().map(|q| q.distance(m)).fold(f32::MAX, f32::min) < 7.0;
                    let wl = t.water_level.d[t.h.index(m)].max(t.water_level.d[t.h.index(p.pts[(s + k) / 2])]);
                    let kind = ways::crossing(p.kind, main, a.distance(b));
                    let up = match kind {
                        Crossing::Arch => 2.1,
                        Crossing::Planks if main => 1.0,
                        Crossing::Planks | Crossing::Clapper => 0.42,
                        _ => 0.12,
                    };
                    let deck = match kind {
                        Crossing::Stones | Crossing::Ford => wl + up,
                        _ => t.height(a).max(t.height(b)).max(wl + up),
                    };
                    let half = if p.kind == Way::Trail { 0.48 } else { p.half + 0.25 };
                    out.push(Bridge { a, b, half, deck, water: wl, kind });
                }
                _ => {}
            }
        }
    }
    out
}

/// A building stands on a cut-and-fill platform; its floor clears the highest corner.
fn level_lots(t: &mut Terrain, maps: &mut Maps, lots: &mut [Lot]) {
    for l in lots.iter_mut() {
        let door = l.to_world(Vec2::new(0.0, -l.half.y - 0.9));
        let mut z = t.height(door);
        for c in [Vec2::new(-1.0, 1.0), Vec2::new(1.0, 1.0), Vec2::new(1.0, -1.0), Vec2::new(-1.0, -1.0), Vec2::ZERO] {
            z += t.height(l.to_world(c * l.half));
        }
        z /= 6.0;
        if l.kind == Kind::Mill {
            z = z.max(t.water_level.d[t.h.index(l.to_world(Vec2::new(0.0, l.half.y + 2.6)))] + 0.9);
        }
        l.floor = z.max(t.height(door) - 0.25) + 0.16;
        let r = l.half.length() + 6.0;
        let n = (r / t.h.step).ceil() as i32;
        let c = (l.centre - t.h.origin) / t.h.step;
        for y in c.y as i32 - n..=c.y as i32 + n {
            for x in c.x as i32 - n..=c.x as i32 + n {
                if x < 0 || y < 0 || x >= t.h.n as i32 || y >= t.h.n as i32 {
                    continue;
                }
                let i = y as usize * t.h.n + x as usize;
                let q = l.to_local(t.h.pos(i)).abs() - l.half;
                let d = q.max(Vec2::ZERO).length();
                let k = (1.0 - smooth(1.0, 4.6, d))
                    * smooth(0.4, 2.0, t.water_dist.d[i])
                    * if d > 0.4 { smooth(-0.6, 1.2, maps.path.d[i]).max(0.25) } else { 1.0 };
                t.h.d[i] = lerp(t.h.d[i], l.floor - 0.16, k);
            }
        }
    }
}

/// Fields: the farmable ground is cut again and again along the grain of the valley,
/// finer near the village. Use follows distance, slope and water.
fn parcels(
    seed: u64,
    t: &Terrain,
    maps: &mut Maps,
    lots: &[Lot],
    centre: Vec2,
    river: &[Vec2],
) -> (Vec<Boundary>, Vec<Vec2>) {
    let s = mix64(seed ^ 0xfa) as u32;
    let mut rng = Rng::new(seed, 140);
    let near = river.iter().copied().min_by(|a, b| a.distance(centre).total_cmp(&b.distance(centre))).unwrap();
    let k = river.iter().position(|p| *p == near).unwrap();
    let u = (river[(k + 14).min(river.len() - 1)] - river[k.saturating_sub(14)]).normalize_or(Vec2::X);
    let v = u.perp();
    struct Leaf {
        a: Vec2,
        b: Vec2,
        kind: u8,
        row: u8,
        effort: f32,
        area: f32,
    }
    let mut leaves: Vec<Leaf> = vec![];
    let mut stack = vec![(Vec2::splat(-420.0), Vec2::splat(420.0))];
    // Nobody laid these fields out with a ruler: their edges bend with the ground.
    let bend = |p: Vec2| {
        Vec2::new(noise(s ^ 31, p.x / 74.0, p.y / 74.0), noise(s ^ 32, p.x / 74.0, p.y / 74.0)) * 15.0
            + Vec2::new(noise(s ^ 33, p.x / 23.0, p.y / 23.0), noise(s ^ 34, p.x / 23.0, p.y / 23.0)) * 3.6
    };
    let world = |q: Vec2| {
        let mut p = centre + u * q.x + v * q.y;
        for _ in 0..5 {
            let e = q - bend(p);
            p = centre + u * e.x + v * e.y;
        }
        p
    };
    while let Some((a, b)) = stack.pop() {
        let sz = b - a;
        let c = (a + b) * 0.5;
        let want = lerp(24.0, 62.0, smooth(40.0, 280.0, c.length())) * rng.range(0.75, 1.35);
        if sz.max_element() > want {
            let cut = rng.range(0.36, 0.64);
            if sz.x * rng.range(0.8, 1.25) > sz.y {
                let m = a.x + sz.x * cut;
                stack.extend([(a, Vec2::new(m, b.y)), (Vec2::new(m, a.y), b)]);
            } else {
                let m = a.y + sz.y * cut;
                stack.extend([(a, Vec2::new(b.x, m)), (Vec2::new(a.x, m), b)]);
            }
            continue;
        }
        let (mut sl, mut good, mut n) = (0.0, 0.0, 0.0);
        for y in 0..7 {
            for x in 0..7 {
                let q = world(a + sz * Vec2::new(x as f32 + 0.5, y as f32 + 0.5) / 7.0);
                n += 1.0;
                if q.abs().max_element() > HALF - 8.0 {
                    continue;
                }
                let i = t.h.index(q);
                sl += t.h.slope(q);
                good += (t.rock.d[i] < 0.25 && t.scree.d[i] < 0.3 && t.water_dist.d[i] > 3.0 && t.h.slope(q) < 0.42)
                    as u8 as f32;
            }
        }
        let (sl, good) = (sl / n, good / n);
        let d = c.length();
        let r = rng.f();
        // Crops went with the last horse: grass, hay and a few old orchards remain.
        // What is easiest to work and nearest to the houses stays open; see the ranking below.
        let effort = if good > 0.45 && sl < 0.48 { 2.2 * sl + 0.0013 * d + 0.9 * (1.0 - good) + 0.30 * r } else { f32::MAX };
        let kind = if effort == f32::MAX {
            land::WILD
        } else if d < 48.0 {
            if r < 0.45 { land::GARDEN } else { land::ORCHARD }
        } else if d < 120.0 {
            if r < 0.30 {
                land::ORCHARD
            } else if r < 0.70 {
                land::PASTURE
            } else {
                land::HAY
            }
        } else if r < 0.60 || sl > 0.17 {
            land::PASTURE
        } else {
            land::HAY
        };
        // Rows run along the long side, which here is also across the slope.
        let dir = if sz.x > sz.y { v } else { u };
        let mut a_ = atan2(dir.y, dir.x);
        if a_ < 0.0 {
            a_ += PI;
        }
        let area = sz.x * sz.y * good;
        leaves.push(Leaf { a, b, kind, row: (a_ / PI * 256.0) as u32 as u8, effort, area });
    }
    // A quarter of the square is farmed; the woods took back the rest.
    let mut rank: Vec<usize> = (0..leaves.len()).filter(|&k| leaves[k].kind != land::WILD).collect();
    rank.sort_by(|&x, &y| leaves[x].effort.total_cmp(&leaves[y].effort));
    let mut open = 0.0;
    for k in rank {
        if open > 0.262e6 {
            leaves[k].kind = land::WILD;
        }
        open += leaves[k].area;
    }
    for i in 0..t.h.d.len() {
        let w = t.h.pos(i);
        let p = w - centre;
        let q = Vec2::new(p.dot(u), p.dot(v)) + bend(w);
        if q.abs().max_element() >= 420.0 {
            continue;
        }
        if t.water_dist.d[i] < 2.5 || t.rock.d[i] > 0.3 {
            continue;
        }
        if let Some((k, l)) = leaves.iter().enumerate().find(|(_, l)| q.cmpge(l.a).all() && q.cmplt(l.b).all())
            && l.kind != land::WILD
        {
            maps.parcel[i] = [l.kind, (k % 251) as u8 + 1, l.row];
        }
    }
    let at = |q: Vec2| leaves.iter().find(|l| q.cmpge(l.a).all() && q.cmplt(l.b).all()).map_or(land::WILD, |l| l.kind);
    let mut bounds = vec![];
    for l in &leaves {
        let sz = l.b - l.a;
        for (p, d, len) in [
            (l.a, Vec2::X, sz.x),
            (l.a, Vec2::Y, sz.y),
            (Vec2::new(l.a.x, l.b.y), Vec2::X, sz.x),
            (Vec2::new(l.b.x, l.a.y), Vec2::Y, sz.y),
        ] {
            // Each edge is owned by the farmed side, or by the lower leaf when both are.
            let inward = if p == l.a { d.perp().abs() } else { -d.perp().abs() };
            let other = at(p + d * len * 0.5 - inward * 0.5);
            if l.kind == land::WILD || (other != land::WILD && p != l.a) {
                continue;
            }
            let h = hash2f(s, (p.x * 3.0) as i32, (p.y * 3.0 + d.x * 7.0) as i32);
            let kind = if h < 0.26 {
                Fence::DryWall
            } else if h < 0.60 {
                Fence::Wire
            } else if h < 0.66 {
                Fence::Rails
            } else {
                Fence::Hedge
            };
            // Straight runs are cut into 4 m bays; bays on paths, water and rock are left out,
            // which is where the gates are.
            let bays = (len / 4.0).ceil().max(1.0) as i32;
            for b in 0..bays {
                let (qa, qb) =
                    (world(p + d * len * b as f32 / bays as f32), world(p + d * len * (b + 1) as f32 / bays as f32));
                let clear = [0.0f32, 0.25, 0.5, 0.75, 1.0].iter().all(|k| {
                    let q = qa.lerp(qb, *k);
                    if q.abs().max_element() > HALF - 6.0 {
                        return false;
                    }
                    let i = t.h.index(q);
                    maps.path.d[i] > 0.7
                        && t.water_dist.d[i] > 1.2
                        && t.rock.d[i] < 0.4
                        && t.h.slope(q) < 0.55
                        && lots.iter().all(|l| {
                            let e = l.to_local(q).abs() - l.half;
                            e.max_element() > 0.9
                        })
                });
                if clear {
                    bounds.push(Boundary { a: qa, b: qb, kind });
                } else if kind != Fence::Hedge {
                    let mid = t.h.index((qa + qb) * 0.5);
                    let end = |q: Vec2| maps.path.d[t.h.index(q)] > 0.3;
                    let dry = t.water_dist.d[mid] > 2.0 && maps.parcel[mid][0] != land::VILLAGE;
                    if maps.path.d[mid] < 0.0 && dry && end(qa) && end(qb) && qa.distance(centre) > 40.0 {
                        bounds.push(Boundary { a: qa, b: qb, kind: Fence::Gate });
                    }
                }
            }
        }
    }
    let mut orchard = vec![];
    for l in leaves.iter().filter(|l| l.kind == land::ORCHARD) {
        let sz = l.b - l.a;
        let (nx, ny) = (((sz.x - 3.0) / 5.6) as i32, ((sz.y - 3.0) / 5.6) as i32);
        for y in 0..=ny {
            for x in 0..=nx {
                let q = world(
                    l.a + (sz - Vec2::new(nx as f32, ny as f32) * 5.6) * 0.5 + Vec2::new(x as f32, y as f32) * 5.6,
                ) + Vec2::new(rng.signed(), rng.signed()) * 0.35;
                if q.abs().max_element() > HALF - 6.0 || rng.chance(0.07) {
                    continue;
                }
                let i = t.h.index(q);
                if maps.path.d[i] > 1.4
                    && maps.parcel[i][0] == land::ORCHARD
                    && lots.iter().all(|l| (l.to_local(q).abs() - l.half).max_element() > 2.2)
                {
                    orchard.push(q);
                }
            }
        }
    }
    (bounds, orchard)
}
