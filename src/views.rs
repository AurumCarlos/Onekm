//! Fixed cameras of the forest and the countryside, chosen by rule from the generated world.

use crate::terrain::{HALF, N, Terrain};
use crate::util::*;
use crate::ways::{Path, Way};
use crate::world::{Maps, Place, Tree};
use glam::{Vec2, Vec3};
use std::collections::BTreeMap;

/// Names in display order: eight in the forest, four of them on paths, then the open country.
pub const NAMES: [&str; 12] = [
    "wood_old",
    "wood_north",
    "wood_slope",
    "wood_glade",
    "lane_track",
    "lane_sunken",
    "lane_trail",
    "lane_lost",
    "land_meadow",
    "land_hamlet",
    "land_causse",
    "land_stream",
];

/// Finds open standing room: no trunk within a metre and a half, and nothing right ahead.
struct Trunks {
    bins: Vec<Vec<Vec2>>,
}
impl Trunks {
    const W: usize = 126;
    fn new(trees: &[Tree]) -> Self {
        let mut bins = vec![vec![]; Self::W * Self::W];
        for t in trees {
            let p = Vec2::new(t.pos.x, t.pos.z);
            bins[Self::cell(p)].push(p);
        }
        Trunks { bins }
    }
    fn cell(p: Vec2) -> usize {
        let q = ((p + HALF) / 8.0).clamp(Vec2::ZERO, Vec2::splat(Self::W as f32 - 1.0));
        q.y as usize * Self::W + q.x as usize
    }
    fn near(&self, p: Vec2, r: f32) -> impl Iterator<Item = Vec2> + '_ {
        let k = (r / 8.0).ceil() as i32;
        (-k..=k).flat_map(move |y| (-k..=k).map(move |x| p + Vec2::new(x as f32, y as f32) * 8.0)).flat_map(move |q| {
            let ok = q.abs().max_element() < HALF;
            self.bins[Self::cell(q)].iter().copied().filter(move |t| ok && t.distance_squared(p) < r * r)
        })
    }
    /// Length of free sight at breast height, up to 14 m.
    fn sight(&self, p: Vec2, d: Vec2) -> f32 {
        let mut s = 14.0f32;
        for t in self.near(p, 14.0) {
            let l = (t - p).dot(d);
            if l > 0.0 && (t - p - d * l).length() < 0.25 + 0.06 * l {
                s = s.min(l);
            }
        }
        s
    }
}

pub fn find(
    t: &Terrain,
    maps: &Maps,
    trees: &[Tree],
    paths: &[Path],
    centre: Vec2,
    out: &mut BTreeMap<&'static str, Place>,
) {
    let trunks = Trunks::new(trees);
    let at = |p: Vec2, h: f32| Vec3::new(p.x, t.height(p) + h, p.y);
    let mut taken: Vec<Vec2> = vec![];
    let turn = |p: Vec2| -> Vec2 {
        // Across the slope if the view is free that way.
        let g = t.h.gradient(p).normalize_or(Vec2::X).perp();
        let mut b = (f32::MIN, g);
        for k in 0..16 {
            let a = k as f32 * std::f32::consts::TAU / 16.0;
            let d = Vec2::new(cos(a), sin(a));
            let s = trunks.sight(p, d) + 3.0 * d.dot(g).abs();
            if s > b.0 {
                b = (s, d);
            }
        }
        b.1
    };
    let mut wood = |name: &'static str, score: &dyn Fn(usize, Vec2) -> f32| {
        let mut b = (f32::MIN, Vec2::ZERO);
        for i in (0..N * N).step_by(13) {
            let p = t.h.pos(i);
            if p.abs().max_element() > 440.0
                || taken.iter().any(|q| q.distance(p) < 70.0)
                || t.water_dist.d[i] < 2.0
                || trunks.near(p, 1.3).next().is_some()
            {
                continue;
            }
            let s = score(i, p) + 0.4 * hash2f(77, p.x as i32, p.y as i32);
            if s > b.0 {
                b = (s, p);
            }
        }
        let (p, d) = (b.1, turn(b.1));
        taken.push(p);
        out.insert(name, Place { pos: at(p, 1.62), look: at(p + d * 11.0, 0.9) });
    };
    // Deep in the wood: covered here and all around, far from water and houses.
    let cover = |i: usize| {
        let p = t.h.pos(i);
        (0..8).fold(maps.canopy.d[i], |m, k| {
            let a = k as f32 * 0.785;
            m.min(maps.canopy.d[t.h.index(p + Vec2::new(cos(a), sin(a)) * 11.0)])
        })
    };
    let deep = |i: usize| smooth(0.35, 0.75, cover(i)) * 5.0 + 2.0 * smooth(4.0, 14.0, t.water_dist.d[i])
        + 3.0 * smooth(60.0, 130.0, t.h.pos(i).distance(centre)) - 5.0 * t.scree.d[i] - 5.0 * t.rock.d[i] - if maps.path.d[i] < 4.0 { 3.0 } else { 0.0 };
    let north = |p: Vec2| t.h.gradient(p).y;
    wood("wood_old", &|i, p| deep(i) - 4.0 * t.h.slope(p));
    wood("wood_north", &|i, p| deep(i) + 3.0 * north(p).clamp(-0.5, 0.5));
    wood("wood_slope", &|i, p| deep(i) + 3.0 * smooth(0.25, 0.55, t.h.slope(p)) - 3.0 * north(p).clamp(-0.5, 0.5));
    wood("wood_glade", &|i, p| {
        let ring = (0..8)
            .map(|k| {
                let a = k as f32 * 0.785;
                maps.canopy.d[t.h.index(p + Vec2::new(cos(a), sin(a)) * 13.0)]
            })
            .sum::<f32>()
            / 8.0;
        4.0 * ring - 3.0 * maps.canopy.d[i] - t.rock.d[i] - 2.0 * (maps.parcel[i][0] != 0) as u8 as f32
    });
    wood("land_meadow", &|i, p| {
        let edge =
            maps.canopy.d[t.h.index(p + Vec2::new(22.0, 0.0))] + maps.canopy.d[t.h.index(p - Vec2::new(0.0, 22.0))];
        2.0 * (maps.parcel[i][0] == 1) as u8 as f32 + edge - 3.0 * maps.canopy.d[i] - 2.0 * t.h.slope(p)
            - 4.0 * smooth(130.0, 60.0, p.distance(centre))
    });
    // Paths: the best shaded stretch of each kind, looking along it.
    let mut lane = |name: &'static str, pick: &dyn Fn(usize, &Path) -> f32| {
        let mut b = (f32::MIN, Vec2::ZERO, Vec2::X);
        for (n, path) in paths.iter().enumerate() {
            let base = pick(n, path);
            for k in (0..path.pts.len().saturating_sub(12)).step_by(3) {
                let p = path.pts[k];
                if p.abs().max_element() > 450.0
                    || taken.iter().any(|q| q.distance(p) < 60.0)
                    || t.water_dist.d[t.h.index(p)] < 1.0
                {
                    continue;
                }
                let q = path.pts[k + 8];
                let s = base
                    + 3.0 * maps.canopy.d[t.h.index(p)]
                    + 2.0 * maps.canopy.d[t.h.index(q)]
                    + 0.004 * p.distance(centre).min(250.0);
                if s > b.0 {
                    b = (s, p, q);
                }
            }
        }
        taken.push(b.1);
        out.insert(name, Place { pos: at(b.1, 1.62), look: at(b.2, 0.7) });
    };
    lane("lane_track", &|_, p| if p.kind == Way::Track { 9.0 } else { 0.0 });
    lane("lane_sunken", &|_, p| if p.kind == Way::Sunken { 9.0 } else { 0.0 });
    lane("lane_trail", &|_, p| if p.kind == Way::Trail { 9.0 } else { 0.0 });
    lane("lane_lost", &|_, p| if p.kind == Way::Lost { 9.0 } else { 0.0 });
    // Hamlet from the slope above it, open country from its highest open edge.
    let mut far = |name: &'static str, r: (f32, f32), up: f32, goal: Vec2| {
        let mut b = (f32::MIN, Vec2::ZERO);
        for k in 0..700 {
            let a = k as f32 * 2.399_963;
            let p = goal + Vec2::new(cos(a), sin(a)) * lerp(r.0, r.1, (k as f32 + 0.5) / 700.0);
            if p.abs().max_element() > 480.0 {
                continue;
            }
            let i = t.h.index(p);
            let s = up * (t.height(p) - t.height(goal)).min(60.0)
                - 30.0 * maps.canopy.d[i]
                - 2.0 * trunks.near(p, 9.0).count() as f32
                - {
                    // Nothing may stand between the eye and what it came to see.
                    let (a, b) = (at(p, 1.8), at(goal, 5.0));
                    let far = p.distance(goal);
                    let clear = trunks.sight(p, (goal - p).normalize_or(Vec2::X));
                    20.0 - 1.4 * clear
                        + (1..24)
                        .map(|k| k as f32 / 24.0)
                        .filter(|k| far * (1.0 - k) > 30.0)
                        .map(|k| {
                            let q = a.lerp(b, k);
                            let c = Vec2::new(q.x, q.z);
                            let g = t.height(c);
                            let crown = maps.canopy.d[t.h.index(c)] * smooth(21.0, 9.0, q.y - g);
                            9.0 * crown + 20.0 * smooth(1.0, -1.0, q.y - g)
                        })
                        .sum::<f32>()
                };
            if s > b.0 {
                b = (s, p);
            }
        }
        out.insert(name, Place { pos: at(b.1, 1.8), look: at(goal, 3.0) });
    };
    far("land_hamlet", (55.0, 230.0), 0.25, centre);
    far("land_causse", (300.0, 640.0), 1.0, Vec2::ZERO);
    let s = t.streams.get(1).unwrap_or(&t.streams[0]);
    let inside: Vec<usize> = (4..s.pts.len() - 8).filter(|&k| s.pts[k].abs().max_element() < 430.0).collect();
    let shade = |k: usize| maps.canopy.d[t.h.index(s.pts[k])] + (k as f32 / s.pts.len() as f32) * 0.5;
    if let Some(k) = inside.into_iter().max_by(|a, b| shade(*a).total_cmp(&shade(*b))) {
        let d = (s.pts[k - 4] - s.pts[k]).normalize_or(Vec2::X);
        let p = s.pts[k] + d.perp() * (s.half[k] + 0.6);
        out.insert("land_stream", Place { pos: at(p, 1.25), look: at(s.pts[k] + d * 6.0, 0.1) });
    }
}
