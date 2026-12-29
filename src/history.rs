//! A century and a half of forest. Every tree of the world is what remains of a population
//! that sprouted, fought for light, was cut, grazed, blown over or forgotten since 1875.
//!
//! Steps are five years long. Light is measured from the crowns of taller neighbours; it sets
//! growth, death, the height of the lowest branch and, in the end, the reach of the crown on
//! each side. Nothing here knows how a tree is drawn.

use crate::flora::{self, Kind, WOODS};
use crate::terrain::{HALF, N, SIZE, Terrain};
use crate::trees::{Form, Library, Spec};
use crate::util::*;
use crate::world::{Maps, Tree, land};
use glam::{Vec2, Vec3};
use rayon::prelude::*;
use std::f32::consts::TAU;

const START: i32 = 1875;
const END: i32 = 2025;
const YEARS: f32 = 5.0;

/// What people did with a piece of land.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Stand {
    /// Fields and meadows still in use.
    Field = 0,
    /// Never cleared: tall beech and oak.
    High = 1,
    /// Cut to the stool every generation until the war.
    Coppice = 2,
    /// Grafted chestnuts, tended until the rural exodus.
    Orchard = 3,
    /// Pasture or heath, left to itself in some year.
    Fallow = 4,
    /// Dry grazing on limestone, some of it still alive.
    Causse = 5,
    /// Alders and willows along the water.
    Bank = 6,
    /// Conifers planted in rows.
    Rows = 7,
    /// Kept open by deer and boar.
    Glade = 8,
}

#[derive(Clone, Copy)]
struct Site {
    stand: Stand,
    /// Year the grazing stopped.
    left: i32,
    /// Year of the last coppice cut.
    cut: i32,
}

#[derive(Clone, Copy)]
struct Plant {
    p: Vec2,
    sp: u8,
    form: Form,
    /// Years since it sprouted, or since the stool was cut.
    age: f32,
    height: f32,
    crown: f32,
    base: f32,
    bole: f32,
    /// Share of the open sky its top receives.
    light: f32,
    /// How well the ground suits it.
    suit: f32,
    /// Years since death, 0 when alive.
    dead: f32,
    fell: f32,
    seed: u32,
}

/// How far a species is at home here, 0 to 1.
pub fn suit(t: &Terrain, i: usize, sp: usize) -> f32 {
    let w = &WOODS[sp];
    let lime = t.lime.d[i];
    let rock = if w.lime >= 0.0 { 1.0 - w.lime * (1.0 - lime) } else { 1.0 + w.lime * lime };
    // Shallow soil dries out; water oozes at seeps and along streams.
    let near = 1.0 - smooth(1.0, 11.0, t.water_dist.d[i]);
    let wet = sat(0.10 + 0.52 * t.moisture.d[i] + 0.16 * t.depth.d[i] + 0.5 * near + 0.35 * t.seep.d[i] - 0.22 * lime);
    let d = (wet - w.wet) / (0.34 / w.narrow.sqrt());
    let h = (t.warm.d[i] - w.warm) / 0.62;
    sat(rock) * exp(-d * d) * exp(-h * h)
}

fn sites(seed: u64, t: &Terrain, maps: &Maps) -> Vec<Site> {
    let s = mix64(seed ^ 0x1875) as u32;
    // One block of plantation on gentle acid land, squared off by its owner.
    let mut rng = Rng::new(seed, 310);
    let mut best = (f32::MIN, Vec2::ZERO);
    for _ in 0..400 {
        let c = Vec2::new(rng.range(-380.0, 380.0), rng.range(-380.0, 380.0));
        let mut v = 0.0;
        for k in 0..25 {
            let i = t.h.index(c + Vec2::new((k % 5) as f32 - 2.0, (k / 5) as f32 - 2.0) * 22.0);
            v += (maps.parcel[i][0] == land::WILD) as u8 as f32 - t.lime.d[i] - t.rock.d[i] - 1.5 * t.h.slope(t.h.pos(i));
        }
        if v > best.0 {
            best = (v, c);
        }
    }
    let turn = Vec2::from_angle(rng.f() * TAU);
    let block = best.1;
    (0..N * N)
        .into_par_iter()
        .map(|i| {
            let p = t.h.pos(i);
            let at = |k: u32, size: f32| fbm(s ^ k, p.x / size, p.y / size, 3);
            let (a, b) = (at(1, 130.0), at(2, 95.0));
            let left = 1955 + ((at(3, 170.0) * 90.0) as i32).clamp(-45, 45);
            // Coupes of about a hectare, each with its own turn in the rotation.
            let (cx, cy) = ((p.x / 90.0 + 0.3 * b).floor() as i32, (p.y / 90.0 + 0.3 * a).floor() as i32);
            let cut = 1935 + (hash2(s ^ 4, cx, cy) % 34) as i32;
            let q = turn.rotate(p - block);
            let sl = t.h.slope(p);
            let stand = if maps.parcel[i][0] != land::WILD {
                Stand::Field
            } else if t.water_dist.d[i] < 7.0 + 5.0 * a && t.water_level.d[i] > -900.0 {
                Stand::Bank
            } else if t.lime.d[i] > 0.5 {
                if sl > 0.42 || b > 0.16 { Stand::Coppice } else { Stand::Causse }
            } else if q.abs().cmplt(Vec2::new(62.0, 48.0)).all() {
                Stand::Rows
            } else if at(5, 60.0) > 0.36 && sl < 0.35 {
                Stand::Glade
            } else if t.warm.d[i] < 0.42 && a > -0.12 {
                Stand::High
            } else if t.warm.d[i] > 0.36 && a + 0.4 * b > 0.02 {
                Stand::Orchard
            } else if b > -0.13 {
                Stand::Coppice
            } else {
                Stand::Fallow
            };
            Site { stand, left, cut }
        })
        .collect()
}

/// Neighbour search on 6 m cells.
struct Bins {
    d: Vec<Vec<u32>>,
}
impl Bins {
    const W: i32 = (SIZE / 6.0) as i32 + 1;
    fn new(v: &[Plant]) -> Bins {
        let mut d = vec![vec![]; (Self::W * Self::W) as usize];
        for (k, q) in v.iter().enumerate() {
            let c = Self::cell(q.p);
            d[(c.1 * Self::W + c.0) as usize].push(k as u32);
        }
        Bins { d }
    }
    fn cell(p: Vec2) -> (i32, i32) {
        let c = |x: f32| (((x + HALF) / 6.0) as i32).clamp(0, Self::W - 1);
        (c(p.x), c(p.y))
    }
    fn near(&self, p: Vec2, r: f32) -> impl Iterator<Item = u32> + '_ {
        let (a, b) = (Self::cell(p - r), Self::cell(p + r));
        (a.1..=b.1).flat_map(move |y| (a.0..=b.0).map(move |x| (y * Self::W + x) as usize)).flat_map(|i| self.d[i].iter().copied())
    }
}

/// Light left at height `h` over `p` by the crowns of others.
fn light(v: &[Plant], bins: &Bins, me: u32, p: Vec2, h: f32, r: f32) -> f32 {
    let mut sum = 0.0;
    for k in bins.near(p, 11.0) {
        let q = &v[k as usize];
        if k == me || q.dead > 0.0 || q.height < h * 0.8 {
            continue;
        }
        let over = sat((q.height - 0.8 * h) / (0.45 * q.height).max(0.5));
        let cover = 1.0 - smooth(0.45, 1.15, q.p.distance(p) / (q.crown + 0.45 * r).max(0.3));
        sum += over * cover * WOODS[q.sp as usize].lai * 0.30;
    }
    exp(-sum)
}

pub struct Forest {
    pub trees: Vec<Tree>,
    /// Stand of each terrain cell, see `Stand`.
    pub stand: Vec<u8>,
}

pub fn run(seed: u64, t: &Terrain, maps: &Maps, reserved: &[(Vec2, f32)], lib: &Library) -> Forest {
    let site = sites(seed, t, maps);
    let s = mix64(seed ^ 0x0f0e) as u32;
    let free = |p: Vec2| -> bool {
        if p.abs().max_element() > HALF - 1.0 {
            return false;
        }
        let i = t.h.index(p);
        t.rock.d[i] < 0.62
            && t.water_dist.d[i] > 0.4
            && t.scree.d[i] < 0.8
            && maps.path.d[i] > 0.75
            && t.alluvium.d[i] < 0.7
            && !reserved.iter().any(|(c, r)| c.distance_squared(p) < r * r)
    };
    // Which species a seed falling here belongs to: suitability, rarity and nearby parents,
    // the last one standing in as slow noise of its own for each species.
    let draw = |p: Vec2, stand: Stand, shade: f32, r: f32| -> Option<usize> {
        let i = t.h.index(p);
        let mut w = [0.0f32; WOODS.len()];
        for (sp, w) in w.iter_mut().enumerate() {
            let f = &WOODS[sp];
            let parents = pow(sat(0.5 + 1.1 * fbm(s ^ (900 + sp as u32), p.x / 70.0, p.y / 70.0, 3)), 2.0);
            // Light-hungry seeds need open ground, the others wait under cover.
            let lit = sat((shade - 0.55 * (1.0 - f.shade)) / 0.25);
            let bush = if f.kind == Kind::Shrub { 0.55 } else { 1.0 };
            *w = suit(t, i, sp) * f.seeds * parents * lit * bush;
            if stand == Stand::Causse && matches!(sp, flora::BOX | flora::JUNIPER | flora::DOWNY_OAK) {
                *w *= 2.2;
            }
        }
        let sum: f32 = w.iter().sum();
        if sum < 0.02 {
            return None;
        }
        let mut q = r * sum;
        w.iter().position(|x| {
            q -= x;
            q <= 0.0
        })
    };
    let born = |p: Vec2, sp: usize, form: Form, height: f32, age: f32, seed: u32| Plant {
        p,
        sp: sp as u8,
        form,
        age,
        height,
        crown: 0.25 + 0.2 * height,
        base: 0.0,
        bole: 0.006 + 0.008 * height,
        light: 1.0,
        suit: suit(t, t.h.index(p), sp),
        dead: 0.0,
        fell: 0.0,
        seed,
    };
    let mut v: Vec<Plant> = vec![];
    let grid = |cell: f32, salt: u32| -> Vec<(Vec2, u32)> {
        let m = (SIZE / cell) as i32;
        (0..m * m)
            .into_par_iter()
            .filter_map(|k| {
                let h = hash2(s ^ salt, k % m, k / m);
                let q = Vec2::new((h & 0xffff) as f32, (h >> 16) as f32) / 65536.0;
                let p = (Vec2::new((k % m) as f32, (k / m) as f32) + 0.08 + 0.84 * q) * cell - HALF;
                free(p).then_some((p, mix64(h as u64) as u32))
            })
            .collect()
    };
    // 1875: old trees already there.
    for (p, h) in grid(8.5, 11) {
        let r = |k: u64| (mix64(h as u64 ^ (k << 40)) >> 40) as f32 / 16_777_216.0;
        let i = t.h.index(p);
        match site[i].stand {
            Stand::Orchard if r(1) < 0.72 && suit(t, i, flora::CHESTNUT) > 0.15 => {
                v.push(born(p, flora::CHESTNUT, Form::Open, 8.0 + 4.0 * r(2), 60.0 + 150.0 * r(3), h));
            }
            Stand::High if r(1) < 0.8 => {
                if let Some(sp) = draw(p, Stand::High, 0.5, r(4))
                    && WOODS[sp].height > 12.0
                {
                    v.push(born(p, sp, Form::Forest, 5.0 + 12.0 * r(2), 20.0 + 70.0 * r(3), h));
                }
            }
            Stand::Field | Stand::Fallow | Stand::Glade if r(1) < 0.012 => {
                let sp = if t.lime.d[i] > 0.5 { flora::DOWNY_OAK } else { flora::OAK };
                v.push(born(p, sp, Form::Open, 8.0, 50.0 + 60.0 * r(2), h));
            }
            _ => {}
        }
    }
    let rain = grid(2.15, 12);
    let mut year = START;
    let mut fallen_dir = 0.0f32;
    while year < END {
        let step = ((year - START) / 5) as u32;
        year += 5;
        let bins = Bins::new(&v);
        // Storms of the record, then the ordinary bad winters.
        let storm: f32 = match year {
            1930 => 0.05,
            1985 => 0.10,
            2000 => 0.20,
            2010 => 0.12,
            2025 => 0.05,
            _ => 0.012,
        };
        if storm > 0.02 {
            // Autumn gales come from the south and west.
            fallen_dir = -0.5 + 0.9 * hash2f(s ^ 77, year, 0);
        }
        let next: Vec<Option<Plant>> = v
            .par_iter()
            .enumerate()
            .map(|(k, q)| {
                let mut q = *q;
                let i = t.h.index(q.p);
                let st = site[i];
                let mut rng = Rng::new(q.seed as u64, year as u64);
                let w = &WOODS[q.sp as usize];
                if q.dead > 0.0 {
                    q.dead += YEARS;
                    // Birch rots in a decade, chestnut stands for half a century.
                    let last = match q.sp as usize {
                        flora::CHESTNUT | flora::OAK | flora::DOWNY_OAK => 45.0,
                        flora::BIRCH | flora::ALDER | flora::WILLOW => 14.0,
                        _ => 25.0,
                    };
                    if q.form == Form::Snag && rng.chance(YEARS / last) {
                        if q.height < 7.0 {
                            return None;
                        }
                        q.form = Form::Fallen;
                        q.fell = fallen_dir + rng.signed() * 2.0;
                        q.dead = YEARS;
                    }
                    return (q.dead < last + 10.0).then_some(q);
                }
                q.light = light(&v, &bins, k as u32, q.p, q.height, q.crown);
                let need = 0.34 * (1.0 - w.shade) + 0.02;
                let fed = sat((q.light - need) / (0.62 - need));
                let site_h = w.height * (0.55 + 0.55 * q.suit.sqrt()) * (0.72 + 0.35 * t.depth.d[i]);
                let open = smooth(0.75, 0.98, q.light);
                let goal = site_h * if q.form == Form::Open { 0.80 } else { 1.0 };
                let was = q.height;
                q.age += YEARS;
                q.height += w.speed * YEARS * (0.35 + 0.65 * q.suit) * fed * sat(1.15 - q.height / goal);
                let widest = w.crown * pow(q.height / w.height, 0.75) * lerp(0.86, 1.38, open);
                q.crown += (widest - q.crown) * 0.22 * (0.3 + 0.7 * fed);
                // Branches die from below as light leaves them. They never come back.
                if q.height > 3.0 && w.kind != Kind::Shrub {
                    q.base = q.base.max(w.base * q.height * lerp(1.15, 0.12, open)).min(q.height * 0.8);
                }
                q.bole += YEARS * (0.0009 + 0.0016 * fed) * (0.6 + w.speed) + 0.0035 * (q.height - was).max(0.0);
                q.bole = q.bole.min(0.030 * q.height + 0.0022 * q.age);
                // Grazing keeps the seedlings down until the herd leaves.
                let grazed = matches!(st.stand, Stand::Fallow | Stand::Causse | Stand::Orchard) && year < st.left;
                if grazed && q.height < 2.2 && rng.chance(if q.sp as usize == flora::JUNIPER { 0.25 } else { 0.85 }) {
                    return None;
                }
                if st.stand == Stand::Field && q.form != Form::Open {
                    return None;
                }
                if st.stand == Stand::Glade && q.form != Form::Open && rng.chance(0.55) {
                    return None;
                }
                // The coppice is cut and sprouts again from the stool.
                if st.stand == Stand::Coppice && year <= st.cut && (st.cut - year) % 25 < 5 && w.kind == Kind::Tree {
                    if q.height > 14.0 && rng.chance(0.06) {
                        return Some(q); // a standard left for timber
                    }
                    q.form = Form::Coppice;
                    q.height = 1.2;
                    q.crown = 0.6;
                    q.base = 0.0;
                    q.bole = 0.02;
                    q.age = 0.0;
                    return Some(q);
                }
                // Firewood is still taken here and there.
                if year > 1995 && q.height > 9.0 && w.kind == Kind::Tree && rng.chance(0.010) {
                    q.form = Form::Stump;
                    q.dead = 1.0;
                    return Some(q);
                }
                // Thinning of the plantation.
                if st.stand == Stand::Rows && year == 2005 && q.sp as usize == flora::DOUGLAS && rng.chance(0.38) {
                    q.form = Form::Stump;
                    q.dead = 1.0;
                    return Some(q);
                }
                // Under the crowns of its betters a stem lingers for a while, then goes.
                let squeezed = if w.kind == Kind::Shrub || q.height < 4.0 {
                    0
                } else {
                    bins.near(q.p, 6.0)
                        .filter(|m| {
                            let o = &v[*m as usize];
                            *m as usize != k && o.dead <= 0.0 && o.height > 1.02 * q.height && o.p.distance(q.p) < 0.42 * (o.crown + q.crown)
                        })
                        .count()
                };
                let starve = if fed < 0.04 { 0.42 } else { 0.10 * (1.0 - smooth(0.0, 0.25, fed)) };
                let old = 0.25 * smooth(0.8, 1.35, q.age / w.life);
                if rng.chance(starve + old + 0.006 + 0.13 * squeezed.min(4) as f32) {
                    // Thin dead stems are down and rotten within the five years.
                    if q.height < 8.0 || w.kind == Kind::Shrub || rng.chance(0.78) {
                        return None;
                    }
                    q.form = Form::Snag;
                    q.dead = YEARS;
                    return Some(q);
                }
                // Wind takes tall trees on wet or shallow ground first.
                let hold = sat(0.15 + 0.6 * (1.0 - t.depth.d[i]) + 0.5 * t.moisture.d[i]);
                if q.height > 11.0 && rng.chance(storm * hold * smooth(10.0, 24.0, q.height) * 1.3) {
                    q.form = if rng.chance(0.30) { Form::Snag } else { Form::Fallen };
                    q.fell = fallen_dir + rng.signed() * 0.55;
                    q.dead = YEARS;
                }
                Some(q)
            })
            .collect();
        v = next.into_iter().flatten().collect();
        // Seeds. A cell that stays empty tries again five years later.
        let bins = Bins::new(&v);
        let young: Vec<Plant> = rain
            .par_iter()
            .filter_map(|&(p0, h)| {
                let mut rng = Rng::new(h as u64, year as u64 ^ 0x5eed);
                let i0 = t.h.index(p0);
                let st = site[i0];
                let rate = match st.stand {
                    Stand::Field => return None,
                    Stand::Glade => 0.03,
                    Stand::Causse => 0.040,
                    Stand::Rows if year == 1975 => 0.0,
                    Stand::Rows => 0.05,
                    Stand::Fallow | Stand::Orchard if year < st.left => 0.02,
                    // Bracken, brooms and bramble hold the ground in patches.
                    _ => 0.17 * smooth(-0.55, 0.1, noise(s ^ 31 ^ step, p0.x / 17.0, p0.y / 17.0)),
                };
                if !rng.chance(rate) {
                    return None;
                }
                let p = p0 + Vec2::new(rng.signed(), rng.signed()) * 0.9;
                if !free(p) || bins.near(p, 1.2).any(|k| v[k as usize].p.distance_squared(p) < 0.7) {
                    return None;
                }
                let l = light(&v, &bins, u32::MAX, p, 0.5, 0.3);
                let sp = draw(p, st.stand, l, rng.f())?;
                // In this country a chestnut in the woods is most often an old stool that sprouted again.
                let form = match sp {
                    _ if WOODS[sp].kind == Kind::Shrub => Form::Bush,
                    flora::CHESTNUT if rng.chance(0.70) => Form::Coppice,
                    _ => Form::Forest,
                };
                Some(born(p, sp, form, rng.range(0.3, 0.9), 2.0, rng.u32()))
            })
            .collect();
        v.extend(young);
        if year == 1975 {
            // Rows 3 m apart, on ground ploughed clear of what grew there.
            v.retain(|q| site[t.h.index(q.p)].stand != Stand::Rows);
            let mut rng = Rng::new(seed, 311);
            let turn = Vec2::from_angle(rng.f() * TAU);
            for k in 0..380 * 380 {
                let q = Vec2::new((k % 380) as f32 - 190.0, (k / 380) as f32 - 190.0) * 3.0;
                let p = turn.rotate(q) + Vec2::new(rng.signed(), rng.signed()) * 0.35;
                if free(p) && site[t.h.index(p)].stand == Stand::Rows && rng.chance(0.93) {
                    v.push(born(p, flora::DOUGLAS, Form::Forest, 0.6, 3.0, rng.u32()));
                }
            }
        }
    }
    let bins = Bins::new(&v);
    // A falling trunk finds its way between its neighbours, and whoever keeps the paths and
    // the walls has cut away what fell across them.
    let falls: Vec<(usize, Option<f32>)> = v
        .par_iter()
        .enumerate()
        .filter(|(_, q)| q.form == Form::Fallen)
        .map(|(k, q)| {
            let long = q.height * 0.8;
            let mut best = (f32::MAX, 0.0);
            for j in 0..12 {
                let turn = (j as f32 * 0.5).ceil() * if j % 2 == 0 { 0.52 } else { -0.52 };
                let a = q.fell + turn;
                let d = Vec2::new(cos(a), sin(a));
                let mut bad = 0.12 * turn.abs();
                let n = (long / 0.8) as i32;
                // Nor does a trunk bridge a hollow or stand on end for long: it breaks.
                let (h0, h1) = (t.height(q.p), t.height(q.p + d * q.height * 0.55));
                let along = (h1 - h0) / (q.height * 0.55);
                bad += 3.0 * smooth(0.40, 0.60, along.abs());
                // A torn plate of roots beside a way is cleared with the rest.
                bad += 9.0 * (maps.path.d[t.h.index(q.p)] < 3.6) as u8 as f32;
                for i in 1..=n {
                    let p = q.p + d * i as f32 * 0.8;
                    if p.abs().max_element() > crate::terrain::HALF {
                        break;
                    }
                    let c = t.h.index(p);
                    let kept = maps.path.d[c] < 0.4;
                    bad += (h0 + along * i as f32 * 0.8 - t.height(p) > 0.6) as u8 as f32;
                    bad += 3.0 * kept as u8 as f32 + 0.5 * (t.water_dist.d[c] < 0.0) as u8 as f32;
                    bad += 9.0 * reserved.iter().any(|(o, r)| o.distance_squared(p) < (r + 0.2) * (r + 0.2)) as u8 as f32;
                    bad += bins
                        .near(p, 0.7)
                        .filter(|m| {
                            let o = &v[*m as usize];
                            *m as usize != k && o.dead <= 0.0 && o.bole > 0.05 && o.p.distance(p) < o.bole + q.bole + 0.1
                        })
                        .count() as f32;
                }
                if bad < best.0 {
                    best = (bad, a);
                }
            }
            (k, (best.0 < 3.0).then_some(best.1))
        })
        .collect();
    for (k, a) in falls {
        match a {
            Some(a) => v[k].fell = a,
            None => v[k].form = Form::Stump,
        }
    }
    let trees: Vec<Tree> = v
        .par_iter()
        .enumerate()
        .filter(|(_, q)| q.height > 0.28 || q.form == Form::Stump)
        .map(|(k, q)| settle(s, t, maps, &v, &bins, k, q, lib))
        .collect();
    report(&v);
    Forest { trees, stand: site.iter().map(|s| s.stand as u8).collect() }
}

/// Turns the end state of a plant into the shape of a tree.
#[allow(clippy::too_many_arguments)]
fn settle(s: u32, t: &Terrain, maps: &Maps, v: &[Plant], bins: &Bins, k: usize, q: &Plant, lib: &Library) -> Tree {
    let mut rng = Rng::new(q.seed as u64, 0x5e771e);
    let w = &WOODS[q.sp as usize];
    let mut form = q.form;
    let old = q.age / w.life;
    if form == Form::Open && (old > 0.42 && q.sp as usize == flora::CHESTNUT || old > 0.7) {
        form = Form::Veteran;
    }
    if form == Form::Forest && q.height < 0.26 * w.height {
        form = Form::Sapling;
    }
    // Neighbours of the same storey stop the crown half way; gaps let it out.
    let mut sides = [0.0f32; 8];
    let mut lean = Vec2::ZERO;
    let mut free = 0u32;
    for (n, side) in sides.iter_mut().enumerate() {
        let a = n as f32 / 8.0 * TAU;
        let d = Vec2::new(cos(a), sin(a));
        let mut reach = q.crown * 1.45;
        for m in bins.near(q.p, 11.0) {
            let o = &v[m as usize];
            let to = o.p - q.p;
            let l = to.length();
            if m as usize == k || o.dead > 0.0 || o.height < 0.55 * q.height || l < 0.05 || l > 12.0 {
                continue;
            }
            let facing = sat((to.dot(d) / l - 0.35) / 0.65);
            if facing > 0.0 {
                let share = q.crown / (q.crown + o.crown);
                reach = reach.min(lerp(q.crown * 1.45, l * share * 1.12, facing));
            }
        }
        free |= ((reach > q.crown * 1.42) as u32) << n;
        *side = (reach / q.crown).clamp(0.30, 1.45) * rng.range(0.9, 1.1);
        lean += d * *side;
    }
    // Trees at the edge of a wood, lit from the side, keep their branches down to the grass.
    let ring = free | free << 8;
    let run = (0..8).map(|n| (0..8).take_while(|k| ring >> (n + k) & 1 == 1).count()).max().unwrap_or(0);
    let low = if form == Form::Forest { lerp(1.0, 0.22, sat(run as f32 / 2.0)) } else { 1.0 };
    if form == Form::Forest && run >= 2 && w.kind != Kind::Shrub {
        form = Form::Open;
    }
    let i = t.h.index(q.p);
    // Whoever walks here breaks the twigs in the way: low crowns stop at the edge of a path, and
    // tall trees keep no branch under head height above it.
    let mut base = q.base * low;
    if maps.path.d[i] < q.crown * 1.4 {
        for (n, side) in sides.iter_mut().enumerate() {
            let a = n as f32 / 8.0 * TAU;
            let d = Vec2::new(cos(a), sin(a));
            let far = *side * q.crown;
            let clear = (1..16).map(|m| m as f32 * 0.25).take_while(|x| *x < far).find(|x| maps.path.d[t.h.index(q.p + d * *x)] < 0.25);
            if let Some(x) = clear {
                if q.height > 6.5 {
                    base = base.max(2.6);
                } else {
                    *side = (x / q.crown).max(0.12);
                }
            }
        }
    }
    let slope = t.h.gradient(q.p);
    // Crowns move toward the gap, and trunks creep downhill with the soil.
    let lean = lean / 8.0 * 0.13 - slope * 0.05 * rng.f() + Vec2::new(rng.signed(), rng.signed()) * 0.025;
    let bole = match form {
        Form::Coppice => (0.0070 * q.height + 0.0006 * q.age) * rng.range(0.75, 1.45),
        Form::Veteran => (0.0020 * q.age).clamp(0.30, 0.85),
        Form::Sapling => 0.006 + 0.006 * q.height,
        Form::Bush => 0.010 + 0.007 * q.height,
        _ => q.bole.max(0.0085 * q.height),
    };
    let lean = if form == Form::Snag { lean * 0.3 } else { lean };
    let height = if form == Form::Stump { 0.16 + 0.4 * rng.f() * rng.f() } else { q.height };
    let spec = Spec {
        species: q.sp as usize,
        form,
        height,
        radius: q.crown.max(0.2),
        bole,
        base,
        sides,
        fine: true,
        seed: q.seed as u64,
    };
    // Cold hollows and dry ground turn first; every tree keeps its own calendar.
    let turn = 0.45 + 0.30 * noise(s ^ 91, q.p.x / 60.0, q.p.y / 60.0) + 0.25 * (0.5 - t.warm.d[i]) + 0.42 * rng.signed()
        + 0.15 * (1.0 - t.depth.d[i]);
    // A trunk that has lain for years has sunk into the litter.
    let sunk = if form == Form::Fallen { 0.10 + 0.30 * (q.p.x * 7.3).sin().abs() } else { 0.0 };
    let mut tree = Tree::new(&spec, Vec3::new(q.p.x, t.height(q.p) - 0.03 - sunk * spec.bole, q.p.y), lib);
    tree.lean = lean.clamp_length_max(0.16);
    tree.slope = slope;
    tree.phase = sat(turn);
    if form == Form::Fallen {
        tree.yaw = -q.fell;
        // The trunk follows the ground between its two ends.
        let d = Vec2::new(cos(q.fell), sin(q.fell));
        let far = q.p + d * height * 0.55;
        let along = (t.height(far) - t.height(q.p)) / (height * 0.55);
        tree.slope = slope + d * (along - slope.dot(d));
    }
    tree
}

fn report(v: &[Plant]) {
    if std::env::var_os("ONEKM_QUIET").is_some() {
        return;
    }
    let mut n = [[0u32; 3]; WOODS.len()];
    for q in v {
        n[q.sp as usize][if q.dead > 0.0 { 2 } else { (q.height > 5.0) as usize }] += 1;
    }
    let mut o = String::from("[onekm] forest (young, tall, dead):");
    for (w, c) in WOODS.iter().zip(&n) {
        o += &format!(" {} {}/{}/{},", w.name, c[0], c[1], c[2]);
    }
    eprintln!("{o}");
}
