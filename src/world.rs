//! The contract between generation and rendering: maps, parts, trees, lights, hash.

use crate::terrain::{self, HALF, N, Terrain};
use crate::trees::{self, Form, Library, Spec};
use crate::util::*;
use crate::{build, flora, plan};
use glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use rayon::prelude::*;
use std::f32::consts::TAU;

pub const INDOOR_N: usize = 2048;

pub mod shape {
    pub const BOX: u32 = 0;
    pub const CYL: u32 = 1;
    pub const ROCK: u32 = 2;
    pub const LATHE: u32 = 3;
    pub const TILE: u32 = 4;
    pub const RING: u32 = 5;
}
#[rustfmt::skip]
pub mod mat {
    pub const STONE: u32 = 0; pub const ROCK: u32 = 1; pub const RENDER: u32 = 2; pub const OLD_WOOD: u32 = 3;
    pub const WOOD: u32 = 4; pub const BARK: u32 = 5; pub const TERRACOTTA: u32 = 6; pub const SLATE: u32 = 7;
    pub const IRON: u32 = 8; pub const GLASS: u32 = 9; pub const CLOTH: u32 = 10; pub const STRAW: u32 = 11;
    pub const CERAMIC: u32 = 12; pub const COPPER: u32 = 13; pub const FIRE: u32 = 14; pub const LAMP: u32 = 15;  pub const BOOK: u32 = 17; pub const FOOD: u32 = 18; pub const PAINT: u32 = 19;
    pub const EARTH: u32 = 20; pub const WATER: u32 = 21; pub const SCHIST: u32 = 22; pub const LIMESTONE: u32 = 23;
    pub const SIGNAL: u32 = 24; pub const RUST: u32 = 25; pub const METAL: u32 = 26; pub const CHARCOAL: u32 = 27;
    pub const OLD_PAINT: u32 = 28; pub const BOTTLE: u32 = 29; pub const CHESTNUT: u32 = 30; pub const SAND: u32 = 31;
    pub const MUD: u32 = 32; pub const BONE: u32 = 33; pub const CLIFF: u32 = 34;
    pub const NAMES: [&str; 35] = ["stone", "rock", "render", "old wood", "wood", "bark", "terracotta", "slate", "iron", "glass",
        "cloth", "straw", "ceramic", "copper", "fire", "lamp", "leather", "book", "food", "paint", "earth", "water", "schist",
        "limestone", "signal", "rust", "metal", "charcoal", "old paint", "bottle", "chestnut", "sand", "mud", "bone", "cliff"];
}
/// Codes shared with the shaders, crops of other seasons included.
#[rustfmt::skip]
#[allow(dead_code)]
pub mod land {
    pub const WILD: u8 = 0; pub const PASTURE: u8 = 1; pub const WHEAT: u8 = 2; pub const PLOUGHED: u8 = 3;
    pub const ORCHARD: u8 = 4; pub const GARDEN: u8 = 5; pub const HAY: u8 = 6; pub const VILLAGE: u8 = 7;
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable, Debug)]
pub struct Part {
    pub pos: [f32; 3],
    /// shape | material << 8 | tint << 16
    pub shape_mat: u32,
    pub rot: [i16; 4],
    pub half: [f32; 3],
    pub seed: u32,
    pub p0: f32,
    pub p1: f32,
}

impl Part {
    pub fn new(shape: u32, mat: u32, pos: Vec3, rot: Quat, half: Vec3, seed: u32) -> Self {
        let q = rot.normalize();
        let s = |x: f32| (x * 32767.0) as i16;
        Part {
            pos: pos.to_array(),
            shape_mat: shape | mat << 8,
            rot: [s(q.x), s(q.y), s(q.z), s(q.w)],
            half: half.to_array(),
            seed,
            p0: 0.0,
            p1: 0.0,
        }
    }
    pub fn tint(mut self, t: f32) -> Self {
        self.shape_mat = (self.shape_mat & 0xff00_ffff) | ((sat(t) * 255.0) as u32) << 16;
        self
    }
    pub fn p(mut self, a: f32, b: f32) -> Self {
        self.p0 = a;
        self.p1 = b;
        self
    }
    pub fn max_half(&self) -> f32 {
        self.half[0].max(self.half[1]).max(self.half[2])
    }
}

/// Flag of parts that turn with the mill wheel.
pub const SPIN: u32 = 1 << 24;
/// Flag of undressed stones: no two corners alike.
pub const RUBBLE: u32 = 1 << 25;

/// Horizontal surface one can stand on.
#[derive(Clone, Copy)]
pub struct Slab {
    pub centre: Vec2,
    pub right: Vec2,
    pub half: Vec2,
    pub top: f32,
}
/// Upright obstacle around a segment.
#[derive(Clone, Copy)]
pub struct Solid {
    pub a: Vec2,
    pub b: Vec2,
    pub half: f32,
    pub y0: f32,
    pub y1: f32,
}

#[derive(Clone, Copy)]
pub struct Tree {
    pub pos: Vec3,
    pub species: u8,
    pub form: Form,
    /// Height, or length when it lies on the ground; crown radius; trunk radius; lowest branch.
    pub height: f32,
    pub radius: f32,
    pub bole: f32,
    pub base: f32,
    pub sides: [f32; 8],
    pub seed: u32,
    pub yaw: f32,
    /// How far into autumn, 0 to 1.
    pub phase: f32,
    /// Horizontal drift per metre of height.
    pub lean: Vec2,
    pub slope: Vec2,
    /// Library tree that stands in from afar, and its vertical and horizontal scale.
    pub variant: u32,
    pub scale: f32,
    pub wide: f32,
}

impl Tree {
    pub fn new(s: &Spec, pos: Vec3, lib: &Library) -> Tree {
        let seed = s.seed as u32;
        let kin = lib.kin(s.species, s.form, s.height);
        let variant = kin[(seed >> 7) as usize % kin.len()];
        let mut tree = Tree {
            pos,
            species: s.species as u8,
            form: s.form,
            height: s.height,
            radius: s.radius,
            bole: s.bole,
            base: s.base,
            sides: s.sides,
            seed,
            yaw: (seed & 0xffff) as f32 / 65536.0 * TAU,
            phase: 0.5,
            lean: Vec2::ZERO,
            slope: Vec2::ZERO,
            variant: 0,
            scale: 1.0,
            wide: 1.0,
        };
        tree.cast(variant, lib);
        tree
    }
    /// Gives the tree another stand-in, stretched to its own size.
    fn cast(&mut self, variant: usize, lib: &Library) {
        let v = &lib.variants[variant];
        self.variant = variant as u32;
        (self.scale, self.wide) = if self.form == Form::Fallen {
            let k = self.height / v.radius.max(0.1);
            (k, k)
        } else {
            let k = self.height / v.height.max(0.05);
            (k, (self.radius * 1.12 / v.radius.max(0.05)).clamp(0.5 * k, 1.9 * k))
        };
    }
    /// What `trees::grow` needs to grow this very tree.
    pub fn spec(&self) -> Spec {
        Spec {
            species: self.species as usize,
            form: self.form,
            height: self.height,
            radius: self.radius,
            bole: self.bole,
            base: self.base,
            sides: self.sides,
            fine: true,
            seed: self.seed as u64,
        }
    }
    /// Sideways drift of the trunk at height `y`, as drawn by `tree_point` in trees.wgsl.
    pub fn axis(&self, y: f32) -> Vec2 {
        let part = |s: u32| ((self.seed >> s) & 1023) as f32 / 1023.0;
        let (a, b, c) = (part(0) * TAU, part(10) * TAU, part(20));
        let k = 3.7 / self.height.max(1.0);
        let amp = 0.011 * self.height * (0.4 + 2.2 * c * c);
        self.lean * y + Vec2::new(sin(y * k + a) - sin(a), sin(y * k * 0.83 + b) - sin(b)) * amp
            - self.slope * (0.18 + 0.30 * c) * (1.0 - exp(-y / 0.7))
    }
    /// Centre and radius of the trunk at height `y` above the foot, on a bole from `trees::bole`.
    pub fn on_bole(&self, bole: &[(Vec3, f32)], y: f32) -> Option<(Vec3, f32)> {
        let w = bole.windows(2).find(|w| w[0].0.y <= y && y < w[1].0.y)?;
        let t = (y - w[0].0.y) / (w[1].0.y - w[0].0.y).max(1e-4);
        let p = w[0].0.lerp(w[1].0, t);
        let (s, c) = (sin(self.yaw), cos(self.yaw));
        let off = self.axis(y);
        Some((self.pos + Vec3::new(c * p.x + s * p.z + off.x, y, c * p.z - s * p.x + off.y), lerp(w[0].1, w[1].1, t)))
    }
    pub fn alive(&self) -> bool {
        !matches!(self.form, Form::Snag | Form::Fallen | Form::Stump)
    }
}

#[derive(Clone, Copy)]
pub struct Lamp {
    pub pos: Vec3,
    pub radius: f32,
    pub col: Vec3,
    /// 0 flame, 1 opening that lets the sky into a room.
    pub portal: f32,
    pub night_only: bool,
}

/// Up to 64 consecutive parts with a common bound.
#[derive(Clone, Copy)]
pub struct Group {
    pub first: u32,
    pub count: u32,
    pub centre: Vec3,
    pub radius: f32,
    pub biggest: f32,
}

pub struct Maps {
    pub path: Grid,
    pub wear: Grid,
    pub canopy: Grid,
    pub conifer: Grid,
    /// `history::Stand` of each cell.
    pub stand: Vec<u8>,
    /// Height of the tree tops above the ground, metres.
    pub top: Grid,
    /// use, id, row angle
    pub parcel: Vec<[u8; 3]>,
    /// The two species that shed most here, and how much of each.
    pub litter: Vec<[u8; 4]>,
    /// Paths: offset from the axis (128 + 30 per metre), ruts, mud, stones.
    pub way: Vec<[u8; 4]>,
    /// Paths: grass between the wheels, depth of the sunken bed.
    pub way2: Vec<[u8; 2]>,
    /// roofed, roof height
    pub indoor: Vec<[f32; 2]>,
}

impl Maps {
    pub fn new(g: &Grid) -> Self {
        Maps {
            path: g.like(8.0),
            wear: g.like(0.0),
            canopy: g.like(0.0),
            conifer: g.like(0.0),
            stand: vec![0; N * N],
            top: g.like(0.0),
            parcel: vec![[0; 3]; N * N],
            litter: vec![[0; 4]; N * N],
            way: vec![[128, 0, 0, 0]; N * N],
            way2: vec![[0; 2]; N * N],
            indoor: vec![[0.0; 2]; INDOOR_N * INDOOR_N],
        }
    }
    pub fn indoor_pos(i: usize) -> Vec2 {
        let uv = |k: usize| ((k as f32 + 0.5) / INDOOR_N as f32 * N as f32 - 0.5) * terrain::STEP - HALF;
        Vec2::new(uv(i % INDOOR_N), uv(i / INDOOR_N))
    }
}

/// Places a camera can look at, found while planning.
#[derive(Clone, Copy, Default, Debug)]
pub struct Place {
    pub pos: Vec3,
    pub look: Vec3,
}

pub struct World {
    pub seed: u64,
    pub terrain: Terrain,
    pub maps: Maps,
    pub parts: Vec<Part>,
    pub groups: Vec<Group>,
    pub trees: Vec<Tree>,
    pub lamps: Vec<Lamp>,
    pub slabs: Vec<Slab>,
    pub solids: Vec<Solid>,
    /// Axle of the mill wheel: a point and a direction.
    pub mill: (Vec3, Vec3),
    pub places: std::collections::BTreeMap<&'static str, Place>,
    /// Walked and driven ways, and the things set down along them.
    pub paths: Vec<crate::ways::Path>,
    pub found: Vec<crate::build::things::Found>,
    pub beasts: Vec<crate::beasts::Beast>,
    pub hash: String,
}

impl World {
    /// The world of `seed`, read back when this version of the generator has already made it.
    pub fn open(seed: u64, lib: &Library) -> World {
        crate::cache::world(seed, || World::generate(seed, lib))
    }

    /// A small world made by hand, for `studio`.
    pub fn assemble(seed: u64, terrain: Terrain, maps: Maps, mut parts: Vec<Part>, trees: Vec<Tree>) -> World {
        let groups = group(&mut parts);
        World {
            seed,
            terrain,
            maps,
            parts,
            groups,
            trees,
            lamps: vec![],
            slabs: vec![],
            solids: vec![],
            mill: (Vec3::ZERO, Vec3::X),
            places: Default::default(),
            paths: vec![],
            found: vec![],
            beasts: vec![],
            hash: String::new(),
        }
    }

    pub fn generate(seed: u64, lib: &Library) -> World {
        let t0 = std::time::Instant::now();
        let lap = |what: &str| log(&format!("{what:<12} {:>6.2} s", t0.elapsed().as_secs_f32()));
        let mut terrain = terrain::generate(seed);
        lap("relief");
        let mut maps = Maps::new(&terrain.h);
        let plan = plan::make(seed, &mut terrain, &mut maps);
        lap("plan");
        let mut built = build::build(seed, &plan, &terrain, &mut maps);
        let mut parts = std::mem::take(&mut built.parts);
        let mut places = std::mem::take(&mut built.places);
        let mill = places.remove("mill axis").map_or((Vec3::ZERO, Vec3::X), |p| (p.pos, p.look));
        log(&format!("{} buildings, {} bridges, {} built parts", plan.lots.len(), plan.bridges.len(), parts.len()));
        let km = |f: &dyn Fn(&crate::ways::Path) -> bool| plan.paths.iter().filter(|p| f(p)).map(|p| p.length()).sum::<f32>() / 1000.0;
        use crate::ways::Way;
        log(&format!(
            "paths {:.2} km (loop {:.2}, road {:.2}, track {:.2}, sunken {:.2}, trail {:.2}), lost {:.2}, game {:.2}",
            km(&|p| !matches!(p.kind, Way::Lost | Way::Run)),
            km(&|p| p.looped),
            km(&|p| p.kind == Way::Road),
            km(&|p| p.kind == Way::Track),
            km(&|p| p.kind == Way::Sunken),
            km(&|p| p.kind == Way::Trail),
            km(&|p| p.kind == Way::Lost),
            km(&|p| p.kind == Way::Run)
        ));
        lap("buildings");
        let mut reserved: Vec<(Vec2, f32)> = plan.lots.iter().map(|l| (l.centre, l.half.length() + 2.6)).collect();
        reserved.push((plan.centre, plan.square + 1.0));
        reserved.push((plan.ruin, 15.0));
        reserved.extend(plan.bridges.iter().map(|b| ((b.a + b.b) * 0.5, b.a.distance(b.b) * 0.5 + 4.0)));
        reserved.extend(built.found.iter().map(|f| (f.at, f.r + 0.35)));
        for p in places.values() {
            reserved.push((Vec2::new(p.pos.x, p.pos.z), 4.5));
        }
        conifer_map(seed, &terrain, &mut maps);
        let forest = crate::history::run(seed, &terrain, &maps, &reserved, lib);
        let mut trees = forest.trees;
        maps.stand = forest.stand;
        bar_lost_ways(&terrain, &plan.paths, &mut trees);
        clear_logs(&mut trees);
        // Nobody leaves a dead trunk standing over a roof or alone in a meadow: it went to the stove.
        // At the edge of a wood or in a clearing it is the first thing cut, and the first to be blown down.
        let alone = lonely_dead(&trees);
        let mut k = 0;
        trees.retain(|o| {
            k += 1;
            if alone[k - 1] {
                return false;
            }
            let p = Vec2::new(o.pos.x, o.pos.z);
            let kept = maps.parcel[terrain.h.index(p)][0] != land::WILD || plan.lots.iter().any(|l| l.centre.distance(p) < l.half.length() + 45.0);
            o.form != Form::Snag || !kept
        });
        lap("history");
        let mut rng = Rng::new(seed, 60);
        let orchard = plan.orchard.iter().map(|p| (*p, flora::APPLE, 0.95));
        for (p, sp, scale) in orchard.chain(built.plants.iter().copied()) {
            trees.push(lone(p, sp, scale, &terrain, &mut rng, lib));
        }
        shade(&trees, &mut maps);
        slide(&terrain, &trees, &mut maps);
        recast(&mut trees, lib);
        let trees = plant_outside(seed, &terrain, trees, lib);
        lap("trees");
        let marks = build::things::blazes(seed, &plan.paths, &trees, &mut parts);
        build::things::brackets(seed, &plan.paths, &trees, &mut parts);
        build::things::bare_roots(seed, &terrain, &plan.paths, &trees, &mut parts);
        let turned = build::things::rootings(seed, &terrain, &maps, &plan.paths, &mut parts);
        log(&format!("{marks} blazes on trees, {turned} beds turned by boar, {} objects", built.found.len()));
        scatter_rocks(seed, &terrain, &maps, &mut parts);
        dead_wood(seed, &terrain, &maps, &mut parts);
        lap("rocks");
        find_places(&terrain, &maps, &trees, &mut places);
        crate::views::find(&terrain, &maps, &trees, &plan.paths, plan.centre, &mut places);
        let beasts = crate::beasts::settle(seed, &terrain, &maps, &trees, &plan.paths, &reserved);
        log(&format!("{} large animals", beasts.len()));
        let groups = group(&mut parts);
        let mut w = World {
            seed,
            terrain,
            maps,
            parts,
            groups,
            trees,
            lamps: built.lamps,
            slabs: built.slabs,
            solids: built.solids,
            mill,
            places,
            paths: plan.paths,
            found: built.found,
            beasts,
            hash: String::new(),
        };
        w.hash = w.digest();
        lap("done");
        w
    }

    /// Hash of everything that decides where things are.
    pub fn digest(&self) -> String {
        let mut h = blake3::Hasher::new();
        h.update(bytemuck::cast_slice(&self.terrain.h.d));
        h.update(bytemuck::cast_slice(&self.terrain.water_level.d));
        h.update(bytemuck::cast_slice(&self.maps.path.d));
        h.update(bytemuck::cast_slice(&self.maps.canopy.d));
        h.update(bytemuck::cast_slice(self.maps.parcel.as_flattened()));
        h.update(bytemuck::cast_slice(&self.parts));
        for t in &self.trees {
            h.update(bytemuck::cast_slice(&[t.pos.x, t.pos.y, t.pos.z, t.scale, t.yaw]));
            h.update(bytemuck::cast_slice(&[t.seed, t.variant]));
        }
        for b in &self.beasts {
            h.update(bytemuck::cast_slice(&[b.pos.x, b.pos.y, b.pos.z, b.yaw, b.kind as f32]));
        }
        h.finalize().to_hex()[..32].to_string()
    }

    pub fn ground(&self, p: Vec2) -> f32 {
        self.terrain.height(p)
    }

    /// Whether a point is under a roof, and the height of that roof.
    pub fn indoor(&self, p: Vec2) -> [f32; 2] {
        let uv = ((p + crate::terrain::HALF) / crate::terrain::STEP + 0.5) / N as f32 * INDOOR_N as f32;
        let q = uv.clamp(Vec2::ZERO, Vec2::splat(INDOOR_N as f32 - 1.0)).as_uvec2();
        self.maps.indoor[q.y as usize * INDOOR_N + q.x as usize]
    }

    /// Highest surface under someone whose feet are at `feet`: ground, floor, step or deck.
    pub fn footing(&self, p: Vec2, feet: f32) -> f32 {
        let mut y = self.ground(p);
        for s in &self.slabs {
            let d = p - s.centre;
            let q = Vec2::new(d.dot(s.right), d.dot(s.right.perp())).abs();
            if q.cmple(s.half).all() && s.top < feet + 0.55 {
                y = y.max(s.top);
            }
        }
        y
    }

    /// Pushes a walker out of walls, fences and trunks.
    pub fn collide(&self, mut p: Vec2, feet: f32) -> Vec2 {
        const R: f32 = 0.24;
        for _ in 0..2 {
            for s in &self.solids {
                if feet + 0.4 > s.y1 || feet + 1.6 < s.y0 {
                    continue;
                }
                let (d, t) = seg_dist(p, s.a, s.b);
                let min = s.half + R;
                if d < min && d > 1e-5 {
                    let c = s.a.lerp(s.b, t);
                    p = c + (p - c) / d * min;
                }
            }
            for t in &self.trees {
                let c = Vec2::new(t.pos.x, t.pos.z);
                if t.form == Form::Fallen || t.form == Form::Bush || t.bole < 0.03 {
                    continue;
                }
                let r = t.bole * if t.form == Form::Coppice { 5.0 } else { 1.15 } + R;
                let d = c.distance(p);
                if d < r && d > 1e-5 {
                    p = c + (p - c) / d * r;
                }
            }
        }
        p
    }
}

/// A trunk cannot lie through a standing one: it crushed the young when it fell, and where a big
/// tree stands in its way it never came to rest there.
fn clear_logs(trees: &mut Vec<Tree>) {
    let cell = |p: Vec2| ((p.x / 6.0).floor() as i32, (p.y / 6.0).floor() as i32);
    let mut at: std::collections::HashMap<(i32, i32), Vec<usize>> = Default::default();
    for (i, t) in trees.iter().enumerate().filter(|(_, t)| t.form != Form::Fallen) {
        at.entry(cell(Vec2::new(t.pos.x, t.pos.z))).or_default().push(i);
    }
    let mut gone = vec![false; trees.len()];
    for (k, log) in trees.iter().enumerate().filter(|(_, t)| t.form == Form::Fallen && t.bole > 0.05) {
        let a = Vec2::new(log.pos.x, log.pos.z);
        let d = Vec2::new(cos(log.yaw), -sin(log.yaw)) * log.height * 0.85;
        let (lo, hi) = (cell(a.min(a + d) - 1.0), cell(a.max(a + d) + 1.0));
        let hit: Vec<usize> = (lo.0..=hi.0)
            .flat_map(|x| (lo.1..=hi.1).map(move |y| (x, y)))
            .filter_map(|c| at.get(&c))
            .flatten()
            .copied()
            .filter(|&i| {
                let q = Vec2::new(trees[i].pos.x, trees[i].pos.z) - a;
                let t = sat(q.dot(d) / d.length_squared());
                q.distance(d * t) < log.bole * (1.1 - 0.7 * t) + trees[i].bole + if trees[i].form == Form::Coppice { 0.8 } else { 0.10 }
            })
            .collect();
        if hit.iter().any(|&i| trees[i].bole > 0.16 && trees[i].alive()) {
            gone[k] = true;
        } else {
            hit.iter().for_each(|&i| gone[i] = true);
        }
    }
    let mut i = 0;
    trees.retain(|_| {
        i += 1;
        !gone[i - 1]
    });
}

/// Nobody clears the old way any more: the nearest big windfalls lie across it.
fn bar_lost_ways(t: &Terrain, paths: &[crate::ways::Path], trees: &mut [Tree]) {
    for path in paths.iter().filter(|p| p.kind == crate::ways::Way::Lost) {
        let n = path.pts.len();
        for share in [0.3, 0.62] {
            let k = ((n as f32 * share) as usize).clamp(1, n - 2);
            let (p, d) = (path.pts[k], (path.pts[k + 1] - path.pts[k - 1]).normalize_or(Vec2::X));
            let far = |t: &Tree| Vec2::new(t.pos.x, t.pos.z).distance(p);
            let Some(x) = trees
                .iter_mut()
                .filter(|t| t.form == Form::Fallen && t.bole > 0.12 && t.height > 7.0 && far(t) < 90.0)
                .min_by(|a, b| far(a).total_cmp(&far(b)))
            else {
                continue;
            };
            // It came from uphill and lies askew, crown on the lower side.
            let g = t.h.gradient(p);
            let side = d.perp() * if d.perp().dot(g) > 0.0 { 1.0 } else { -1.0 };
            let fell = (-side + 0.35 * d).normalize();
            let foot = p - fell * (path.half + 0.22 * x.height);
            let end = foot + fell * x.height * 0.55;
            let slope = t.h.gradient(foot);
            let along = (t.height(end).max(t.height(p) + 0.15) - t.height(foot)) / (x.height * 0.55);
            x.pos = Vec3::new(foot.x, t.height(foot) - 0.03, foot.y);
            x.yaw = -fell.to_angle();
            x.slope = slope + fell * (along - slope.dot(fell));
        }
    }
}

pub fn log(s: &str) {
    if std::env::var_os("ONEKM_QUIET").is_none() {
        eprintln!("[onekm] {s}");
    }
}

fn ground_quat(t: &Terrain, p: Vec2, yaw: f32) -> Quat {
    let g = t.h.gradient(p);
    Quat::from_rotation_arc(Vec3::Y, Vec3::new(-g.x, 1.0, -g.y).normalize()) * Quat::from_rotation_y(yaw)
}

fn conifer_map(seed: u64, t: &Terrain, maps: &mut Maps) {
    let s = mix64(seed ^ 0x9a) as u32;
    for i in 0..N * N {
        let p = t.h.pos(i);
        maps.conifer.d[i] = sat(0.25 + 0.45 * fbm(s ^ 3, p.x / 140.0, p.y / 140.0, 3));
    }
}

/// A tree set by hand of man: orchards, hedges, squares.
fn lone(p: Vec2, sp: usize, scale: f32, t: &Terrain, rng: &mut Rng, lib: &Library) -> Tree {
    let form = if flora::WOODS[sp].kind == flora::Kind::Shrub { Form::Bush } else { Form::Open };
    let mut s = trees::typical(sp, form, rng);
    let k = scale * rng.range(0.85, 1.15);
    s.height *= k;
    s.radius *= k;
    s.bole *= k;
    s.base *= k;
    s.fine = true;
    let mut o = Tree::new(&s, Vec3::new(p.x, t.height(p) - 0.03, p.y), lib);
    o.slope = t.h.gradient(p);
    o.phase = sat(0.45 + 0.4 * rng.signed());
    o.lean = Vec2::new(rng.signed(), rng.signed()) * 0.04;
    o
}

/// Woods go on past the edge of the square, on the mask the far shader paints with.
fn plant_outside(seed: u64, t: &Terrain, mut trees: Vec<Tree>, lib: &Library) -> Vec<Tree> {
    let out = HALF + 260.0;
    let cell = 5.2;
    let m = (2.0 * out / cell) as i32;
    for k in 0..m * m {
        let h = hash2(mix64(seed) as u32 ^ 0x0f5, k % m, k / m);
        let r = u01x4(h);
        let p = Vec2::new((k % m) as f32 + r[0], (k / m) as f32 + r[1]) * cell - out;
        if p.abs().max_element() < HALF + 1.0 {
            continue;
        }
        let e = 6.0;
        let g = Vec2::new(
            t.far_height(p + Vec2::X * e) - t.far_height(p - Vec2::X * e),
            t.far_height(p + Vec2::Y * e) - t.far_height(p - Vec2::Y * e),
        ) / (2.0 * e);
        let sl = 1.0 - 1.0 / (1.0 + g.length_squared()).sqrt();
        let n = shader_noise(p * 0.011, 5) + 0.5 * shader_noise(p * 0.03, 6);
        if smooth(-0.25, 0.15, n + 1.6 * sl) < 0.25 + 0.6 * r[2] || sl > 0.24 {
            continue;
        }
        let r2 = u01x4(mix64(h as u64) as u32);
        let mix = [flora::OAK, flora::CHESTNUT, flora::BEECH, flora::DOWNY_OAK, flora::ASH, flora::BIRCH, flora::PINE];
        let sp = mix[(r2[0] * r2[0].sqrt() * 6.99) as usize];
        let mut rng = Rng::new(h as u64, 7);
        let mut s = trees::typical(sp, Form::Forest, &mut rng);
        let k = 0.6 + 0.45 * r2[1];
        s.height *= k;
        s.radius *= k * 1.25;
        s.bole *= k;
        s.base *= k;
        let mut o = Tree::new(&s, Vec3::new(p.x, t.far_height(p) - 0.4, p.y), lib);
        o.phase = sat(0.5 + 0.4 * rng.signed());
        trees.push(o);
    }
    trees
}

/// Port of `noise2` from common.wgsl.
fn shader_noise(p: Vec2, s: u32) -> f32 {
    let i = p.floor();
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    let g = |ox: f32, oy: f32| {
        let h = hash2(s, (i.x + ox) as i32, (i.y + oy) as i32);
        let v = Vec2::new((h & 0xffff) as f32, (h >> 16) as f32) / 65536.0 * 2.0 - 1.0;
        (v * 1.2).dot(f - Vec2::new(ox, oy))
    };
    lerp(lerp(g(0.0, 0.0), g(1.0, 0.0), u.x), lerp(g(0.0, 1.0), g(1.0, 1.0), u.x), u.y) * 1.3
}

pub fn u01x4(h: u32) -> [f32; 4] {
    h.to_le_bytes().map(|b| b as f32 / 255.0)
}

/// Splats crowns into the canopy map.
pub fn shade(trees: &[Tree], maps: &mut Maps) {
    let g = &mut maps.canopy;
    let mut shed = vec![[(0u8, 0.0f32); 2]; g.d.len()];
    for t in trees {
        if !t.alive() {
            continue;
        }
        let (sp, tall) = (t.species, t.height);
        let r = t.radius * 1.15;
        let p = Vec2::new(t.pos.x, t.pos.z);
        let c = (p - g.origin) / g.step;
        let k = (r / g.step).ceil() as i32;
        for y in c.y as i32 - k..=c.y as i32 + k {
            for x in c.x as i32 - k..=c.x as i32 + k {
                if x < 0 || y < 0 || x >= g.n as i32 || y >= g.n as i32 {
                    continue;
                }
                let i = y as usize * g.n + x as usize;
                let d = g.pos(i).distance(p) / r;
                g.d[i] = g.d[i].max((1.0 - smooth(0.55, 1.05, d)) * smooth(0.8, 4.0, tall));
                if d < 1.0 {
                    maps.top.d[i] = maps.top.d[i].max(tall * (1.0 - 0.3 * d));
                }
                // Leaves drift a little past the crown.
                let fall = (1.0 - smooth(0.5, 1.15, d)) * (0.4 + 0.05 * tall);
                let two = &mut shed[i];
                if two[0].0 == sp || two[0].1 == 0.0 {
                    two[0] = (sp, two[0].1 + fall);
                } else if two[1].0 == sp || fall > two[1].1 {
                    let old = if two[1].0 == sp { two[1].1 } else { 0.0 };
                    two[1] = (sp, old + fall);
                    if two[1].1 > two[0].1 {
                        two.swap(0, 1);
                    }
                }
            }
        }
    }
    g.blur(1, 1);
    maps.top.blur(2, 1);
    for (o, two) in maps.litter.iter_mut().zip(&shed) {
        let q = |x: f32| (sat(x / 1.5) * 255.0) as u8;
        *o = [two[0].0, two[1].0, q(two[0].1), q(two[1].1)];
    }
}

/// Share of the fallen leaves that stay where they land: all of them on gentle ground, none
/// beyond 42 degrees. Past 35 most have slid.
pub fn holds(slope: f32) -> f32 {
    1.0 - smooth(0.60, 0.90, slope)
}

/// Leaves slide off steep ground, catch against the upper side of trunks and pile up below.
pub fn slide(t: &Terrain, trees: &[Tree], maps: &mut Maps) {
    let n = N;
    let slope: Vec<f32> = (0..n * n)
        .into_par_iter()
        .map(|i| {
            let p = t.h.pos(i);
            let e = 1.0;
            Vec2::new(t.height(p + Vec2::X * e) - t.height(p - Vec2::X * e), t.height(p + Vec2::Y * e) - t.height(p - Vec2::Y * e)).length() / (2.0 * e)
        })
        .collect();
    let amount = |l: [u8; 4]| l[2] as f32 + l[3] as f32;
    let mut order: Vec<u32> = (0..(n * n) as u32).filter(|&i| amount(maps.litter[i as usize]) > 0.0).collect();
    order.sort_unstable_by(|a, b| t.h.d[*b as usize].total_cmp(&t.h.d[*a as usize]).then(a.cmp(b)));
    let mut moving = vec![0.0f32; n * n];
    let mut left: Vec<f32> = maps.litter.iter().map(|l| amount(*l)).collect();
    // From the top down, so that a leaf slides all the way in one pass.
    for i in order {
        let i = i as usize;
        let (x, y) = (i % n, i / n);
        let k = holds(slope[i]);
        let come = moving[i];
        let stay = left[i] * k + come * 0.45 * k;
        let go = left[i] * (1.0 - k) + come * (1.0 - 0.45 * k);
        left[i] = stay;
        if x == 0 || y == 0 || x == n - 1 || y == n - 1 || go < 0.5 {
            continue;
        }
        let low = [i - 1, i + 1, i - n, i + n, i - n - 1, i - n + 1, i + n - 1, i + n + 1]
            .into_iter()
            .min_by(|a, b| t.h.d[*a].total_cmp(&t.h.d[*b]))
            .unwrap();
        if t.h.d[low] < t.h.d[i] {
            moving[low] += go;
        } else {
            left[i] += go;
        }
    }
    for o in trees.iter().filter(|o| o.alive() && o.bole > 0.07) {
        let p = Vec2::new(o.pos.x, o.pos.z);
        if p.abs().max_element() > HALF - 3.0 {
            continue;
        }
        let g = t.h.gradient(p);
        let i = t.h.index(p + g.normalize_or_zero() * (o.bole + 0.35));
        if slope[i] > 0.45 {
            left[i] = left[i].max(amount(maps.litter[i]) * 0.9);
        }
    }
    for (l, a) in maps.litter.iter_mut().zip(&left) {
        // Piles reach the ceiling of the map; beyond it they only grow deeper.
        let f = a / amount(*l).max(1.0);
        for c in 2..4 {
            l[c] = (l[c] as f32 * f).min(255.0) as u8;
        }
    }
}

/// Dead trees, standing or down, that have fewer than four grown living ones within 11 m.
pub fn lonely_dead(trees: &[Tree]) -> Vec<bool> {
    let cell = |p: Vec3| ((p.x / 11.0).floor() as i32, (p.z / 11.0).floor() as i32);
    let mut near = std::collections::HashMap::<(i32, i32), Vec<Vec2>>::new();
    for t in trees.iter().filter(|t| t.alive() && t.height > 6.0) {
        near.entry(cell(t.pos)).or_default().push(t.pos.xz());
    }
    trees
        .par_iter()
        .map(|t| {
            if t.alive() || t.form == Form::Stump {
                return false;
            }
            let (x, y) = cell(t.pos);
            let around = (-1..=1).flat_map(|i| (-1..=1).map(move |j| (x + i, y + j))).filter_map(|c| near.get(&c));
            around.flatten().filter(|p| p.distance(t.pos.xz()) < 11.0).count() < 4
        })
        .collect()
}

/// A loose block lying where it broke or was dropped. Schist splits into angular slabs, limestone
/// and gneiss into blocks; the larger it is, the deeper it has sunk.
pub fn boulder(m: u32, at: Vec3, rot: Quat, size: f32, r: [f32; 3], seed: u32) -> Part {
    let half = Vec3::new(1.0, 0.50 + 0.30 * r[0], 0.65 + 0.35 * r[1]) * size;
    let half = match m {
        mat::SCHIST => half * Vec3::new(1.15, 0.45, 1.0),
        mat::LIMESTONE => half * Vec3::new(1.0, 0.85, 1.0),
        _ => half,
    };
    let sunk = half.y * (0.30 - 0.45 * r[1] * smooth(0.2, 0.6, size));
    let square = if m == mat::ROCK { 0.35 } else { 0.70 };
    Part::new(shape::ROCK, m, at + Vec3::Y * sunk, rot, half, seed).tint(r[0]).p(0.8 + 0.5 * r[2], square)
}

/// Boulders: talus under cliffs sorted by size, river blocks, and a few erratics.
pub fn scatter_rocks(seed: u64, t: &Terrain, maps: &Maps, out: &mut Vec<Part>) {
    let s = mix64(seed ^ 0x80cc) as u32;
    let cell = 0.9;
    let m = (terrain::SIZE / cell) as i32;
    let found: Vec<Part> = (0..m * m)
        .into_par_iter()
        .filter_map(|k| {
            let h = hash2(s, k % m, k / m);
            let r = u01x4(h);
            let r2 = u01x4(mix64(h as u64) as u32);
            let p = Vec2::new((k % m) as f32 + r[0], (k / m) as f32 + r[1]) * cell - HALF;
            let i = t.h.index(p);
            let use_ = maps.parcel[i][0];
            if maps.path.d[i] < 0.5 || (use_ != land::WILD && use_ != land::PASTURE) {
                return None;
            }
            let (rock, scree, al, wd) = (t.rock.d[i], t.scree.d[i], t.alluvium.d[i], t.water_dist.d[i]);
            let clump = 0.5 + 0.5 * noise(s ^ 5, p.x / 13.0, p.y / 13.0);
            let small = r2[0] * r2[0];
            let trunk = t.water_level.d[i] > -900.0;
            let (q, size, round) = if scree > 0.15 {
                (0.42 * scree * (0.3 + clump), 0.10 + 0.55 * small * small + 0.14 * small, 1.0)
            } else if rock > 0.25 {
                if t.lime.d[i] > 0.5 {
                    // `cliff` lays those beds one by one; between and below them lies what broke off.
                    if r[2] > 0.62 * (0.4 + clump) || t.h.slope(p) > 1.1 {
                        return None;
                    }
                    let half = Vec3::new(1.0, 0.45 + 0.3 * r2[1], 0.6 + 0.35 * r2[2]) * (0.06 + 0.12 * small + 0.34 * small * small);
                    let rot = ground_quat(t, p, r2[3] * TAU) * Quat::from_rotation_x((r[3] - 0.5) * 0.8);
                    let c = Vec3::new(p.x, t.height(p) + half.y * 0.35, p.y);
                    let mut q = Part::new(shape::BOX, mat::CLIFF, c, rot, half, h).tint(r2[1]).p(0.012, 0.12 * half.x);
                    q.shape_mat |= RUBBLE;
                    return Some(q);
                }
                // Bedrock blocks: they follow the bedding and stay embedded in the slope. Broken along
                // joints, they are as deep as they are long, and only their edge comes out.
                let half = Vec3::new(
                    0.50 + 0.75 * small,
                    0.16 + 0.42 * r2[1] * r2[1],
                    0.5 + 1.1 * r2[2] * small + 0.25 * r2[2],
                );
                if r[2] > 0.80 * smooth(0.25, 0.7, rock) {
                    return None;
                }
                let g = t.h.gradient(p);
                let out_ = Vec3::new(-g.x, 0.0, -g.y).normalize_or(Vec3::X);
                let bed = Quat::from_rotation_arc(Vec3::Y, Vec3::new(-0.10, 1.0, -0.06).normalize());
                let yaw = (-out_.z).atan2(out_.x) + (r2[3] - 0.5) * 0.7;
                let rot = bed * Quat::from_rotation_y(yaw) * Quat::from_rotation_z((r[3] - 0.5) * 0.16);
                let c = Vec3::new(p.x, t.height(p) - half.y * 0.25, p.y) - out_ * half.x * (0.62 + 0.3 * r2[1]);
                let m = if t.gneiss.d[i] > 0.5 { mat::ROCK } else { mat::SCHIST };
                return Some(Part::new(shape::ROCK, m, c, rot, half, h).tint(r2[1]).p(0.8 + 0.4 * r2[3], 0.85));
            } else if trunk && wd < 2.5 && wd > -5.0 {
                (0.16 * (0.2 + clump * clump), 0.10 + 0.52 * small * small, 0.55)
            } else if al > 0.4 {
                (0.05 * clump, 0.07 + 0.25 * small, 0.5)
            } else {
                // Glacial blocks, half buried and rare.
                (
                    0.0020 + 0.020 * smooth(0.72, 0.95, clump) + 0.02 * smooth(0.4, 0.7, t.h.slope(p)),
                    0.10 + 1.0 * small * small,
                    0.8,
                )
            };
            // Stones a man can move were moved off the meadows long ago, and the rest blasted.
            if r[2] > q || (use_ == land::PASTURE && size > 0.22 && scree <= 0.15) {
                return None;
            }
            let half = Vec3::new(1.0, 0.55 + 0.35 * r2[1], 0.65 + 0.35 * r2[2]) * size;
            let rot = ground_quat(t, p, r2[3] * TAU) * Quat::from_rotation_x((r[3] - 0.5) * 0.7);
            let y = t.height(p) + half.y * (0.25 - 0.45 * r2[2] * smooth(0.2, 0.6, size));
            if trunk && wd < 2.5 || al > 0.4 {
                // Water rounds them all.
                return Some(Part::new(shape::ROCK, mat::ROCK, Vec3::new(p.x, y, p.y), rot, half, h).tint(r2[1]).p(round, 0.0));
            }
            let m = if t.lime.d[i] > 0.5 {
                mat::LIMESTONE
            } else if t.gneiss.d[i] > 0.5 {
                mat::ROCK
            } else {
                mat::SCHIST
            };
            Some(boulder(m, Vec3::new(p.x, t.height(p), p.y), rot, size, [r2[1], r2[2], r2[3]], h))
        })
        .collect();
    out.extend(found);
    crate::cliff::beds(seed, t, out);
}

/// Among the stand-ins that suit a tree, takes the one whose nearest double is farthest away.
fn recast(trees: &mut [Tree], lib: &Library) {
    const CELL: f32 = 12.0;
    const M: i32 = 88;
    let cell = |p: Vec3| (((p.x + 528.0) / CELL) as i32).clamp(0, M - 1) + ((p.z + 528.0) / CELL).clamp(0.0, M as f32 - 1.0) as i32 * M;
    let mut cast: Vec<Vec<(Vec2, u32)>> = vec![vec![]; (M * M) as usize];
    // The tallest are seen from farthest: they choose first.
    let mut order: Vec<usize> = (0..trees.len()).collect();
    order.sort_by(|a, b| trees[*b].height.total_cmp(&trees[*a].height).then(a.cmp(b)));
    for k in order {
        let t = &trees[k];
        let kin = lib.kin(t.species as usize, t.form, t.height);
        let (p, c) = (Vec2::new(t.pos.x, t.pos.z), cell(t.pos));
        if kin.len() > 1 {
            let mut clear = vec![(3.0 * CELL).powi(2); kin.len()];
            for dz in -2..=2 {
                for dx in -2..=2 {
                    let (x, z) = (c % M + dx, c / M + dz);
                    if x < 0 || z < 0 || x >= M || z >= M {
                        continue;
                    }
                    for (q, v) in &cast[(z * M + x) as usize] {
                        if let Some(i) = kin.iter().position(|x| *x == *v as usize) {
                            clear[i] = clear[i].min(q.distance_squared(p));
                        }
                    }
                }
            }
            let turn = (t.seed >> 7) as usize % kin.len();
            let best = (0..kin.len()).map(|i| (i + turn) % kin.len()).reduce(|a, b| if clear[b] > clear[a] { b } else { a }).unwrap();
            trees[k].cast(kin[best], lib);
        }
        cast[c as usize].push((p, trees[k].variant));
    }
}

/// Shed branches and twigs under old trees.
fn dead_wood(seed: u64, t: &Terrain, maps: &Maps, out: &mut Vec<Part>) {
    let s = mix64(seed ^ 0xdead) as u32;
    let mut rng = Rng::new(seed, 41);
    for _ in 0..26_000 {
        let p = Vec2::new(rng.range(-HALF + 4.0, HALF - 4.0), rng.range(-HALF + 4.0, HALF - 4.0));
        let i = t.h.index(p);
        let yaw = rng.f() * TAU;
        rng.f();
        let sd = rng.u32();
        if maps.canopy.d[i] < 0.35 || maps.path.d[i] < 1.2 || t.water_dist.d[i] < 1.5 || t.rock.d[i] > 0.4 {
            continue;
        }
        if noise(s, p.x / 19.0, p.y / 19.0) < -0.25 {
            continue;
        }
        let y = t.height(p);
        // Trunks and stumps come out of the forest's history; here are the shed branches.
        {
            let l = rng.range(0.10, 0.62);
            let r = rng.range(0.004, 0.013) * (0.5 + l * 2.0);
            let q = ground_quat(t, p, yaw) * Quat::from_rotation_z(1.57 + rng.signed() * 0.12);
            let c = Vec3::new(p.x, y + r + 0.012, p.y);
            out.push(Part::new(shape::CYL, mat::BARK, c, q, Vec3::new(r, l, r), sd).p(0.4, 0.05));
            for k in 0..rng.below(4) {
                let along = rng.range(-0.5, 0.8) * l;
                let d = q
                    * (Vec3::new(rng.signed(), rng.range(0.5, 1.2), rng.signed()) * Vec3::new(0.3, 1.0, 1.0))
                        .normalize();
                let ll = l * rng.range(0.15, 0.35);
                out.push(
                    Part::new(
                        shape::CYL,
                        mat::BARK,
                        c + q * Vec3::Y * along + d * ll,
                        Quat::from_rotation_arc(Vec3::Y, d),
                        Vec3::new(r * 0.5, ll, r * 0.5),
                        sd ^ k as u32,
                    )
                    .p(0.4, 0.03),
                );
            }
        }
    }
}

fn find_places(t: &Terrain, maps: &Maps, trees: &[Tree], out: &mut std::collections::BTreeMap<&'static str, Place>) {
    let at = |p: Vec2, h: f32| Vec3::new(p.x, t.height(p) + h, p.y);
    let river = &t.streams[0];
    let inside: Vec<usize> = (4..river.pts.len() - 5).filter(|&k| river.pts[k].abs().max_element() < 420.0).collect();
    let mid = inside[inside.len() / 2];
    let dir = (river.pts[mid + 4] - river.pts[mid]).normalize();
    let bank = river.pts[mid] + dir.perp() * (river.half[mid] + 2.0);
    out.insert(
        "river",
        Place {
            pos: at(bank, 1.5).max(Vec3::new(-1e9, river.level[mid] + 1.4, -1e9)),
            look: at(river.pts[mid] + dir * 30.0, 0.5),
        },
    );
    let best = |f: &dyn Fn(usize) -> f32| -> Vec2 {
        let mut b = (f32::MIN, 0);
        for i in (0..N * N).step_by(7) {
            let p = t.h.pos(i);
            if p.abs().max_element() < 430.0 {
                let v = f(i) - p.length() * 0.0004;
                if v > b.0 {
                    b = (v, i);
                }
            }
        }
        t.h.pos(b.1)
    };
    // Columns 8 m wide keep the neighbour search short.
    let bin = |x: f32| (((x + HALF) / 8.0) as usize).min(125);
    let mut bins: Vec<Vec<Vec3>> = vec![vec![]; 126];
    for t in trees {
        bins[bin(t.pos.x)].push(t.pos);
    }
    let forest = best(&|i| {
        let p = t.h.pos(i);
        if maps.canopy.d[i] < 0.6 || t.h.slope(p) > 0.35 {
            return -9.0;
        }
        let (mut near, mut touch) = (0.0f32, false);
        for q in bins.iter().skip(bin(p.x - 12.0)).take(4).flatten() {
            let d = Vec2::new(q.x, q.z).distance_squared(p);
            near += (d < 144.0) as u8 as f32;
            touch |= d < 2.2;
        }
        near.min(14.0) - if touch { 20.0 } else { 0.0 }
    });
    let g = t.h.gradient(forest).normalize_or(Vec2::X).perp();
    out.insert("forest", Place { pos: at(forest, 1.65), look: at(forest + g * 12.0, 1.9) });
    let meadow = best(&|i| {
        let p = t.h.pos(i);
        let bad = maps.canopy.d[i]
            + t.rock.d[i]
            + t.scree.d[i]
            + t.alluvium.d[i]
            + if maps.path.d[i] < 5.0 { 1.0 } else { 0.0 }
            + if maps.parcel[i][0] > 1 { 2.0 } else { 0.0 };
        smooth(0.0, 0.1, t.h.slope(p)) - 4.0 * bad - if t.water_dist.d[i] < 10.0 { 3.0 } else { 0.0 }
    });
    out.insert("meadow", Place { pos: at(meadow, 0.20), look: at(meadow + Vec2::new(1.3, 0.8), 0.10) });
    let cliff = best(&|i| {
        let p = t.h.pos(i);
        let mut r = 0.0;
        for k in 0..6 {
            let a = k as f32 * 1.05;
            r += t.rock.d[t.h.index(p + Vec2::new(cos(a), sin(a)) * 14.0)];
        }
        r * 0.35 + 1.4 * t.scree.d[i] - 3.0 * t.rock.d[i] - 1.5 * maps.canopy.d[i]
    });
    let up = t.h.gradient(cliff).normalize_or(Vec2::X);
    out.insert("cliff", Place { pos: at(cliff - up * 9.0, 2.2), look: at(cliff + up * 14.0, 3.0) });
    let shore = river.pts[mid] + dir.perp() * (river.half[mid] + 0.5) + dir * 9.0;
    out.insert(
        "gravel",
        Place {
            pos: at(shore, 0.20).max(Vec3::new(-1e9, river.level[mid] + 0.12, -1e9)),
            look: at(shore + dir * 0.9, 0.0),
        },
    );
}

/// Sorts parts along a coarse Morton curve and cuts them into culling groups.
fn group(parts: &mut [Part]) -> Vec<Group> {
    let key = |p: &Part| {
        let (x, y) = (((p.pos[0] + 512.0) / 6.0) as u32, ((p.pos[2] + 512.0) / 6.0) as u32);
        let mut k = 0u32;
        for b in 0..8 {
            k |= ((x >> b) & 1) << (2 * b) | ((y >> b) & 1) << (2 * b + 1);
        }
        // Big and small things are kept apart so small ones can be skipped far away.
        let size = if p.max_half() > 0.6 {
            0
        } else if p.max_half() > 0.12 {
            1
        } else {
            2
        };
        (k, size, (p.pos[1] * 0.6) as i32)
    };
    parts.sort_by_cached_key(|p| (key(p), p.seed, p.pos[0].to_bits(), p.pos[2].to_bits()));
    let mut out = vec![];
    let mut a = 0;
    while a < parts.len() {
        let k = key(&parts[a]);
        let mut b = a;
        while b < parts.len() && b - a < 64 && key(&parts[b]).0 == k.0 && key(&parts[b]).1 == k.1 {
            b += 1;
        }
        let (mut lo, mut hi, mut big) = (Vec3::MAX, Vec3::MIN, 0.0f32);
        for p in &parts[a..b] {
            let c = Vec3::from(p.pos);
            let r = Vec3::splat(Vec3::from(p.half).length() * 1.15);
            lo = lo.min(c - r);
            hi = hi.max(c + r);
            big = big.max(p.max_half());
        }
        out.push(Group {
            first: a as u32,
            count: (b - a) as u32,
            centre: (lo + hi) * 0.5,
            radius: (hi - lo).length() * 0.5,
            biggest: big,
        });
        a = b;
    }
    out
}

crate::stored!(Slab { centre, right, half, top });
crate::stored!(Solid { a, b, half, y0, y1 });
crate::stored!(Tree { pos, species, form, height, radius, bole, base, sides, seed, yaw, phase, lean, slope, variant, scale, wide });
crate::stored!(Lamp { pos, radius, col, portal, night_only });
crate::stored!(Group { first, count, centre, radius, biggest });
crate::stored!(Maps { path, wear, canopy, conifer, stand, top, parcel, litter, way, way2, indoor });
crate::stored!(World { seed, terrain, maps, parts, groups, trees, lamps, slabs, solids, mill, places, paths, found, beasts, hash });
