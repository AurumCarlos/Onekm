//! Paths, made by those who use them: carts between hamlet and fields, timber lorries, walkers
//! on a waymarked loop, herds driven to the causse, boar going down to drink. Use decides the
//! width, the ruts, the mud, what grows in the middle and how deep the bed has sunk.

use crate::plan::{Field, cell_of, cell_pos, route};
use crate::terrain::{HALF, Terrain};
use crate::util::*;
use crate::world::Maps;
use glam::Vec2;
use std::f32::consts::TAU;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Way {
    /// Metalled lane that serves the hamlet.
    Road,
    /// Forest track: wheels, puddles, a strip of grass.
    Track,
    /// Old lane worn deep between banks.
    Sunken,
    /// Waymarked footpath.
    Trail,
    /// Given up since the last herd used it.
    Lost,
    /// Game trail.
    Run,
}

impl Way {
    pub fn half(self) -> f32 {
        match self {
            Way::Road => 1.5,
            Way::Track => 1.4,
            Way::Sunken => 1.0,
            Way::Trail => 0.36,
            Way::Lost => 0.85,
            Way::Run => 0.16,
        }
    }
}

pub struct Path {
    pub pts: Vec<Vec2>,
    pub half: f32,
    pub kind: Way,
    /// Part of the two-kilometre walk.
    pub looped: bool,
}

impl Path {
    pub fn length(&self) -> f32 {
        self.pts.windows(2).map(|w| w[0].distance(w[1])).sum()
    }
}

/// Lines through cell centres become walked lines.
fn walked(pts: &[Vec2], kind: Way, s: u32) -> Vec<Vec2> {
    let mut q: Vec<Vec2> = pts.iter().step_by(2).copied().collect();
    q.extend(pts.last());
    q.dedup();
    let mut o = resample(&q, 1.4, 3);
    // Feet drift around every small obstacle; wheels do not.
    let k = match kind {
        Way::Road | Way::Track => 0.15,
        Way::Sunken => 0.45,
        _ => 0.8,
    };
    let n = o.len();
    let c = o.clone();
    for i in 1..n.saturating_sub(1) {
        let d = (c[i + 1] - c[i - 1]).normalize_or(Vec2::X).perp();
        let ends = smooth(0.0, 6.0, i.min(n - 1 - i) as f32);
        o[i] += d * k * ends * (noise(s, c[i].x / 7.0, c[i].y / 7.0) + 0.5 * noise(s ^ 9, c[i].x / 3.1, c[i].y / 3.1));
    }
    o
}

/// The whole network beyond the streets of the hamlet, on top of `paths`.
pub fn network(seed: u64, t: &Terrain, f: &mut Field, centre: Vec2, goals: &[(Vec2, Way)], paths: &mut Vec<Path>) {
    let s = mix64(seed ^ 0x3a7) as u32;
    let mut rng = Rng::new(seed, 160);
    let add = |paths: &mut Vec<Path>, pts: Vec<Vec2>, kind: Way, looped: bool| {
        if pts.len() > 5 {
            paths.push(Path { pts: walked(&pts, kind, s ^ paths.len() as u32), half: kind.half(), kind, looped });
        }
    };
    // Lanes were laid from their far end toward the square.
    let ends: Vec<usize> = paths.iter().skip(2).filter_map(|p| p.pts.first()).map(|p| cell_of(*p)).collect();
    let ground = |p: Vec2| t.h.index(p);
    // The loop: a ring through the hamlet that crosses from acid woods to the causse and back.
    let mut rings: Vec<(f32, f32)> = vec![];
    for k in 0..32 {
        let a = k as f32 / 32.0 * TAU;
        let c = centre + Vec2::new(cos(a), sin(a)) * 265.0;
        let mut v = 0.0;
        let (mut lime, mut field) = (0.0, 0.0);
        for j in 0..32 {
            let b = j as f32 / 32.0 * TAU;
            let p = c + Vec2::new(cos(b), sin(b)) * 265.0;
            let i = ground(p);
            lime += t.lime.d[i] / 32.0;
            field += f.side[cell_of(p)] / 32.0;
            if p.abs().max_element() > HALF - 45.0 {
                v -= 0.25;
            }
            if f.bad[cell_of(p)] {
                v -= 0.10;
            }
        }
        v += 1.2 * smooth(0.0, 0.28, lime) - 1.5 * smooth(0.45, 0.8, lime) - field;
        rings.push((v, a));
    }
    rings.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut chosen: Option<(f32, Vec<Vec<Vec2>>, Vec<bool>)> = None;
    let (mut r, mut dir) = (255.0f32, rings[0].1);
    for round in 0..16 {
        if round % 4 == 0 {
            (r, dir) = (255.0, rings[round / 4 * 2].1);
        }
        let c = centre + Vec2::new(cos(dir), sin(dir)) * r;
        let mut stops = vec![centre];
        for k in 1..8 {
            let b = dir + TAU * 0.5 + k as f32 / 8.0 * TAU;
            // Settle on easy ground near the ideal spot, clear of the edge of the map.
            let mut q = (f32::MAX, c);
            for j in 0..60 {
                let a = j as f32 * 2.4;
                let p = (c + Vec2::new(cos(b), sin(b)) * r + Vec2::new(cos(a), sin(a)) * 5.5 * (j as f32).sqrt())
                    .clamp(Vec2::splat(-HALF + 28.0), Vec2::splat(HALF - 28.0));
                let i = cell_of(p);
                let v = f.side[i] * 60.0 + if f.bad[i] || f.river[i] || f.stream[i] { 500.0 } else { 0.0 } + j as f32 * 0.4;
                if v < q.0 {
                    q = (v, p);
                }
            }
            stops.push(q.1);
        }
        let used = f.used.clone();
        f.pull = 2.6;
        let mut legs = vec![];
        let rough = f.rough.clone();
        for k in 0..8 {
            let goal = cell_of(stops[(k + 1) % 8]);
            let leg = route(f, stops[k], |i| i == goal);
            // Nobody draws a walk that comes back beside itself.
            for q in leg.iter().filter(|q| q.distance(stops[(k + 1) % 8]) > 14.0 && q.distance(centre) > 45.0) {
                for (dx, dy) in (-4..=4).flat_map(|y| (-4..=4).map(move |x| (x, y))) {
                    let j = cell_of(*q + Vec2::new(dx as f32, dy as f32) * 4.0);
                    f.rough[j] = rough[j] + 14.0;
                }
            }
            legs.push(leg);
        }
        f.rough = rough;
        f.pull = 0.3;
        // Metres walked within sight of another leg.
        let twice: f32 = (0..8)
            .flat_map(|a| (a + 1..8).map(move |b| (a, b)))
            .map(|(a, b)| {
                legs[a]
                    .windows(2)
                    .filter(|w| w[0].distance(centre) > 45.0 && stops.iter().all(|q| q.distance(w[0]) > 26.0) && legs[b].iter().any(|q| q.distance(w[0]) < 14.0))
                    .map(|w| w[0].distance(w[1]))
                    .sum::<f32>()
            })
            .sum();
        let after = std::mem::replace(&mut f.used, used);
        // Measured on the line people walk, not on the staircase of cells.
        let len: f32 = legs
            .iter()
            .map(|l| walked(l, Way::Trail, s).windows(2).map(|w| w[0].distance(w[1])).sum::<f32>())
            .sum();
        let off = (len - 2000.0).abs();
        let miss = off + 2.0 * twice;
        if legs.iter().all(|l| l.len() > 2) && chosen.as_ref().is_none_or(|c| miss < c.0) {
            chosen = Some((miss, legs, after));
        }
        if miss < 110.0 {
            break;
        }
        // Winding differs from place to place: correct the radius by what it gave.
        r = (r * 2000.0 / len.max(700.0)).clamp(120.0, 380.0);
    }
    if let Some((_, mut legs, used)) = chosen {
        f.used = used;
        // Herds took the old lane through the acid woods, so it leaves on that side.
        let lime = |l: &[Vec2]| l.iter().map(|p| t.lime.d[ground(*p)]).sum::<f32>() / l.len() as f32;
        if lime(&legs[0]) + lime(&legs[1]) > lime(&legs[7]) + lime(&legs[6]) {
            legs.reverse();
            legs.iter_mut().for_each(|l| l.reverse());
        }
        use Way::*;
        for (leg, kind) in legs.into_iter().zip([Sunken, Sunken, Trail, Trail, Track, Trail, Trail, Track]) {
            add(paths, leg, kind, true);
        }
    }
    for (q, kind) in goals {
        let used = f.used.clone();
        let r = route(f, *q, |i| used[i]);
        add(paths, r, *kind, false);
    }
    // Timber leaves by a track that runs off the map; so do the long-distance footpaths.
    let total = |paths: &[Path]| paths.iter().filter(|p| !matches!(p.kind, Way::Run | Way::Lost)).map(Path::length).sum::<f32>();
    for k in 0..14 {
        if k > ends.len() + 1 && total(paths) > 6600.0 {
            break;
        }
        let mut b = (f32::MAX, Vec2::ZERO);
        for _ in 0..40 {
            let e = rng.range(-HALF + 40.0, HALF - 40.0);
            let m = HALF - 2.5;
            let p = [Vec2::new(e, -m), Vec2::new(m, e), Vec2::new(e, m), Vec2::new(-m, e)][rng.below(4)];
            let i = cell_of(p);
            let near = paths.iter().flat_map(|p| p.pts.iter().step_by(6)).map(|q| q.distance(p)).fold(f32::MAX, f32::min);
            let v = f.side[i] * 200.0 + (near - 230.0).abs() * 0.5 + if f.bad[i] || f.river[i] || f.stream[i] { 900.0 } else { 0.0 };
            if v < b.0 {
                b = (v, p);
            }
        }
        // The lanes of the hamlet go on as footpaths; the others join what is nearest.
        let used = f.used.clone();
        let r = match ends.get(k) {
            Some(e) => route(f, b.1, |i| i == *e),
            None => route(f, b.1, |i| used[i]),
        };
        add(paths, r, if k == ends.len() { Way::Track } else { Way::Trail }, false);
    }
    // Walkers cut the corners of the footpath.
    let mut cuts = vec![];
    for p in paths.iter().filter(|p| p.kind == Way::Trail) {
        let mut k = 0;
        while k + 24 < p.pts.len() {
            let far = (k + 16..(k + 60).min(p.pts.len())).find(|&j| {
                let d = p.pts[k].distance(p.pts[j]);
                d < 32.0 && d > 9.0 && (j - k) as f32 * 1.4 > 2.0 * d
            });
            if let Some(j) = far {
                cuts.push((p.pts[k], p.pts[j]));
                k = j;
            }
            k += 3;
        }
    }
    for (a, b) in cuts.into_iter().take(5) {
        let n = (a.distance(b) / 4.0) as usize + 5;
        add(paths, (0..=n).map(|k| a.lerp(b, k as f32 / n as f32)).collect(), Way::Trail, false);
    }
    // The old way: from the far end of one path to another, no longer kept.
    let mut lost = (f32::MIN, Vec2::ZERO);
    for k in 0..160 {
        let p = Vec2::new(rng.range(-HALF + 60.0, HALF - 60.0), rng.range(-HALF + 60.0, HALF - 60.0));
        let near = paths.iter().flat_map(|p| p.pts.iter().step_by(6)).map(|q| q.distance(p)).fold(f32::MAX, f32::min);
        let v = near.min(120.0) - 60.0 * f.side[cell_of(p)] - 200.0 * f.bad[cell_of(p)] as u8 as f32 - 0.05 * k as f32;
        if v > lost.0 {
            lost = (v, p);
        }
    }
    let used = f.used.clone();
    let mut r = route(f, lost.1, |i| used[i]);
    f.pull = 2.6;
    let end = r.first().copied().unwrap_or(centre);
    let skip = r.last().copied().unwrap_or(centre);
    let mut r2 = route(f, end, |i| used[i] && cell_pos(i).distance(skip) > 90.0);
    f.pull = 0.3;
    r2.reverse();
    r2.extend(r.drain(..).skip(1));
    add(paths, r2, Way::Lost, false);
    // Game goes from the thickets to water and grass, along the slope.
    let mut runs = 0;
    for _ in 0..200 {
        if runs >= 12 {
            break;
        }
        let mut p = Vec2::new(rng.range(-420.0, 420.0), rng.range(-420.0, 420.0));
        if f.bad[cell_of(p)] || f.used[cell_of(p)] || p.distance(centre) < 120.0 {
            continue;
        }
        let mut a = rng.f() * TAU;
        let mut pts = vec![p];
        for k in 0..rng.below(50) + 40 {
            a += 0.35 * noise(s ^ 77, k as f32 * 0.21, runs as f32 * 9.0);
            let g = t.h.gradient(p);
            // Contour lines are the easiest way; bend toward the one going forward.
            let along = g.perp().normalize_or(Vec2::X);
            let d = Vec2::new(cos(a), sin(a));
            let along = if along.dot(d) < 0.0 { -along } else { along };
            let d = d.lerp(along, 0.55 * smooth(0.1, 0.45, g.length())).normalize();
            p += d * 3.2;
            if p.abs().max_element() > HALF - 8.0 || f.bad[cell_of(p)] || f.river[cell_of(p)] {
                break;
            }
            pts.push(p);
        }
        if pts.len() > 24 {
            add(paths, pts, Way::Run, false);
            runs += 1;
        }
    }
}

/// How each point of a path is: what the wheels, the feet and the water have made of it.
struct Wear {
    ruts: f32,
    mud: f32,
    stones: f32,
    grass: f32,
    /// Depth of the bed below the old surface, metres.
    deep: f32,
    /// Widening where people walk around the mud.
    wide: f32,
}

fn wear(t: &Terrain, p: &Path, k: usize, s: u32) -> Wear {
    let q = p.pts[k];
    let i = t.h.index(q);
    let (a, b) = (p.pts[k.saturating_sub(4)], p.pts[(k + 4).min(p.pts.len() - 1)]);
    let grade = (t.height(b) - t.height(a)).abs() / a.distance(b).max(1.0);
    let n = noise(s, q.x / 16.0, q.y / 16.0);
    let wet = sat(0.15 + 0.75 * t.moisture.d[i] + 0.6 * t.seep.d[i] - 0.35 * t.lime.d[i] + 0.35 * n);
    let flat = 1.0 - smooth(0.03, 0.16, grade);
    let mud = sat(wet * (0.35 + 0.75 * flat) + 0.5 * (1.0 - smooth(0.5, 5.0, t.water_dist.d[i])) - 0.12);
    let stones = sat(0.9 * smooth(0.08, 0.26, grade) + 0.5 * t.rock.d[i] + 0.35 * t.lime.d[i] + 0.25 * n - 0.4 * mud);
    let ends = smooth(0.0, 14.0, k.min(p.pts.len() - 1 - k) as f32);
    match p.kind {
        Way::Road => Wear { ruts: 0.25, mud: mud * 0.35, stones: 0.65, grass: 0.35, deep: 0.0, wide: 0.0 },
        Way::Track => Wear {
            ruts: sat(0.45 + 0.6 * mud),
            mud,
            stones: sat(stones + 0.15),
            grass: sat(0.85 - 0.5 * mud + 0.3 * n),
            deep: 0.05,
            wide: 0.25 * mud,
        },
        Way::Sunken => {
            let old = 0.75 + 0.55 * noise(s ^ 5, q.x / 45.0, q.y / 45.0);
            let deep = (0.45 + 1.25 * smooth(0.02, 0.16, grade)) * old * ends * smooth(1.0, 7.0, t.water_dist.d[i]) * (1.0 - 0.55 * t.lime.d[i]);
            Wear { ruts: 0.30, mud: mud * 0.9, stones: sat(stones + 0.12), grass: 0.10, deep, wide: 0.0 }
        }
        Way::Trail => Wear { ruts: 0.0, mud, stones, grass: 0.0, deep: 0.10 + 0.12 * smooth(0.10, 0.3, grade), wide: 0.45 * smooth(0.45, 0.8, mud) },
        Way::Lost => Wear { ruts: 0.12, mud: mud * 0.4, stones: stones * 0.6, grass: 1.0, deep: 0.35 * ends, wide: 0.0 },
        Way::Run => Wear { ruts: 0.0, mud: mud * 0.7, stones: 0.0, grass: 0.0, deep: 0.03, wide: 0.0 },
    }
}

/// Cells within `r` of the segments of a path: (cell, distance, segment, position on it, side).
fn along(g: &Grid, p: &Path, r: f32, mut f: impl FnMut(usize, f32, usize, f32, f32)) {
    let n = (r / g.step).ceil() as i32 + 1;
    for (k, w) in p.pts.windows(2).enumerate() {
        let c = (w[0] - g.origin) / g.step;
        for y in (c.y as i32 - n).max(0)..=(c.y as i32 + n).min(g.n as i32 - 1) {
            for x in (c.x as i32 - n).max(0)..=(c.x as i32 + n).min(g.n as i32 - 1) {
                let i = y as usize * g.n + x as usize;
                let q = g.pos(i);
                let (d, s) = seg_dist(q, w[0], w[1]);
                if d < r {
                    f(i, d, k, s, (w[1] - w[0]).perp_dot(q - w[0]).signum());
                }
            }
        }
    }
}

/// Cuts and fills the bed of every path. `raise` lifts the ground toward bridge decks.
pub fn grade(seed: u64, t: &mut Terrain, paths: &[Path], raise: impl Fn(Vec2, f32) -> f32) {
    let s = mix64(seed ^ 0x9d3) as u32;
    let mut target = t.h.like(0.0);
    let mut weight = t.h.like(0.0);
    for p in paths.iter().filter(|p| p.kind != Way::Run) {
        // Built ways are level lengthwise, old ones follow the ground more closely.
        let (even, reach) = match p.kind {
            Way::Road | Way::Track => (24, 2.6),
            Way::Sunken => (14, 1.9),
            Way::Lost => (8, 1.6),
            _ => (5, 1.1),
        };
        let mut z: Vec<f32> = p.pts.iter().map(|q| t.height(*q)).collect();
        for _ in 0..even {
            let c = z.clone();
            for k in 1..z.len() - 1 {
                z[k] = (c[k - 1] + c[k] + c[k + 1]) / 3.0;
            }
        }
        for (k, q) in p.pts.iter().enumerate() {
            z[k] = raise(*q, z[k] - wear(t, p, k, s).deep);
        }
        let r = p.half + reach;
        along(&t.h, p, r, |i, d, k, e, _| {
            let wt = 1.0 - smooth(p.half + 0.3, r, d);
            if wt > weight.d[i] {
                weight.d[i] = wt;
                target.d[i] = lerp(z[k], z[k + 1], e);
            }
        });
    }
    for i in 0..t.h.d.len() {
        if weight.d[i] > 0.0 && t.water_dist.d[i] > -0.2 {
            // Embankments stop where the arches begin; cuttings may come down to the water.
            let from = if target.d[i] > t.h.d[i] + 0.35 { 1.3 } else { -0.2 };
            let bank = smooth(from, from + 1.1, t.water_dist.d[i]);
            t.h.d[i] = lerp(t.h.d[i], target.d[i], weight.d[i] * bank);
        }
    }
}

/// Writes the paths into the maps read by the shaders and by whatever is placed later.
pub fn stamp(seed: u64, t: &Terrain, maps: &mut Maps, paths: &[Path]) {
    let s = mix64(seed ^ 0x9d3) as u32;
    let mut near = t.h.like(1e9);
    let g = t.h.like(0.0);
    for p in paths {
        let w: Vec<Wear> = (0..p.pts.len()).map(|k| wear(t, p, k, s)).collect();
        along(&g, p, 9.0, |i, d, k, _, side| {
            let w = &w[k];
            let q = g.pos(i);
            let edge = d - p.half - w.wide;
            let used = match p.kind {
                Way::Lost => 0.35,
                Way::Run => 0.55,
                _ => 1.0,
            };
            // A forgotten bed shows only in patches.
            let hid = if p.kind == Way::Lost { 0.7 + 0.9 * noise(s ^ 12, q.x / 5.0, q.y / 5.0) } else { 0.0 };
            maps.path.d[i] = maps.path.d[i].min(edge + hid);
            maps.wear.d[i] = maps.wear.d[i].max(used * (1.0 - smooth(-0.5, 1.6, edge)));
            if edge < near.d[i] {
                near.d[i] = edge;
                let b = |x: f32| (sat(x) * 255.0) as u8;
                maps.way[i] = [(128.0 + d * side * 30.0).clamp(0.0, 255.0) as u8, b(w.ruts), b(w.mud), b(w.stones)];
                maps.way2[i] = [b(w.grass), b(w.deep / 2.0)];
            }
        });
    }
    // Beyond the paths these marks mean nothing.
    for i in 0..near.d.len() {
        let k = 1.0 - smooth(0.8, 3.5, near.d[i]);
        for c in 1..4 {
            maps.way[i][c] = (maps.way[i][c] as f32 * k) as u8;
        }
        maps.way2[i][0] = (maps.way2[i][0] as f32 * k) as u8;
    }
}

/// Bridges, planks, stones or nothing at all, by who crosses and how wide the water is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Crossing {
    Arch,
    Planks,
    /// Stone slabs laid from bank to bank.
    Clapper,
    Stones,
    Ford,
}

pub fn crossing(kind: Way, river: bool, wide: f32) -> Crossing {
    match (kind, river) {
        (Way::Trail | Way::Run | Way::Lost, true) if wide < 9.0 => Crossing::Stones,
        (Way::Trail | Way::Run | Way::Lost, true) => Crossing::Planks,
        (_, true) => Crossing::Arch,
        (Way::Road, _) => Crossing::Planks,
        (Way::Track, _) => Crossing::Ford,
        (Way::Sunken, _) => Crossing::Clapper,
        _ => Crossing::Stones,
    }
}

impl crate::cache::Store for Way {
    fn put(&self, out: &mut Vec<u8>) {
        out.push(*self as u8)
    }
    fn get(b: &mut &[u8]) -> Option<Self> {
        use Way::*;
        [Road, Track, Sunken, Trail, Lost, Run].get(u8::get(b)? as usize).copied()
    }
}
crate::stored!(Path { pts, half, kind, looped });
