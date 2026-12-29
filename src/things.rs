//! What people and animals have left outside: small heritage, work in progress, forgotten
//! tools, burrows. Every kind is a short recipe with its own sizes and wear, and says where
//! it may stand; `furnish` then walks the paths, the fields and the yards.

use super::*;
use crate::masonry;
use crate::ways::{Path, Way};
use crate::world::land;

/// Where a thing belongs. A site offers some of these; a thing asks for all of its own.
pub const WOOD: u32 = 1;
pub const OPEN: u32 = 2;
pub const YARD: u32 = 4;
pub const WET: u32 = 8;
pub const LIME: u32 = 16;
pub const ACID: u32 = 32;
pub const WIDE: u32 = 64;
pub const FOOT: u32 = 128;
pub const FAR: u32 = 256;
pub const FARM: u32 = 512;
pub const EVEN: u32 = 1024;

pub struct Thing {
    pub name: &'static str,
    /// Radius of the ground it takes.
    pub r: f32,
    pub site: u32,
    /// How common it is.
    pub rate: f32,
    build: fn(&mut Kit, &Terrain),
}

/// One thing standing in the world.
#[derive(Clone)]
pub struct Found {
    pub kind: usize,
    pub at: Vec2,
    pub front: Vec2,
    pub r: f32,
    pub seed: u64,
}

#[rustfmt::skip]
/// A find farther than this from the path does not belong to the walk.
pub const NEAR_PATH: f32 = 5.0;

pub const THINGS: &[Thing] = &[
    Thing { name: "wayside cross", r: 1.0, site: EVEN, rate: 0.5, build: cross_stone },
    Thing { name: "iron cross on a plinth", r: 1.1, site: YARD | EVEN, rate: 0.7, build: cross_iron },
    Thing { name: "oratory", r: 1.0, site: EVEN, rate: 0.4, build: oratory },
    Thing { name: "fingerpost", r: 0.8, site: 0, rate: 0.9, build: fingerpost },
    Thing { name: "waymark post", r: 0.4, site: FOOT, rate: 1.1, build: waymark_post },
    Thing { name: "trail board", r: 1.0, site: YARD | EVEN, rate: 0.6, build: trail_board },
    Thing { name: "cairn", r: 0.7, site: FOOT | OPEN, rate: 0.8, build: cairn },
    Thing { name: "boundary stone", r: 0.4, site: 0, rate: 0.9, build: boundary_stone },
    Thing { name: "milestone", r: 0.5, site: WIDE, rate: 0.7, build: milestone },
    Thing { name: "stone bench", r: 1.1, site: EVEN, rate: 0.5, build: stone_bench },
    Thing { name: "log bench", r: 1.3, site: WOOD | EVEN, rate: 0.6, build: log_bench },
    Thing { name: "spring box", r: 1.5, site: WET, rate: 1.4, build: spring_box },
    Thing { name: "fountain with a trough", r: 1.9, site: YARD, rate: 0.8, build: fountain },
    Thing { name: "washhouse", r: 3.6, site: YARD | EVEN, rate: 1.2, build: washhouse },
    Thing { name: "hollow-log trough", r: 1.6, site: OPEN, rate: 0.8, build: log_trough },
    Thing { name: "granite trough", r: 1.2, site: 0, rate: 0.6, build: stone_trough },
    Thing { name: "bathtub trough", r: 1.2, site: OPEN | FARM, rate: 0.9, build: bathtub },
    Thing { name: "water tank on wheels", r: 2.0, site: OPEN | FARM | EVEN, rate: 0.5, build: water_tank },
    Thing { name: "hay rack", r: 1.7, site: OPEN | FARM | EVEN, rate: 0.8, build: hay_rack },
    Thing { name: "round bale", r: 1.0, site: OPEN | FARM | EVEN, rate: 0.9, build: round_bale },
    Thing { name: "wrapped bales", r: 2.6, site: OPEN | FARM | EVEN, rate: 0.5, build: wrapped_bales },
    Thing { name: "small haystack", r: 1.8, site: OPEN | FARM | EVEN, rate: 0.4, build: haystack },
    Thing { name: "stone stile", r: 1.0, site: OPEN, rate: 0.6, build: stone_stile },
    Thing { name: "wooden stile", r: 1.0, site: OPEN | FOOT, rate: 0.8, build: wood_stile },
    Thing { name: "timber stack", r: 4.6, site: WOOD | WIDE, rate: 1.4, build: timber_stack },
    Thing { name: "cordwood", r: 2.4, site: WOOD, rate: 1.0, build: cordwood },
    Thing { name: "splitting place", r: 1.7, site: WOOD | EVEN, rate: 0.7, build: splitting_place },
    Thing { name: "brash pile", r: 2.0, site: WOOD, rate: 0.9, build: brash_pile },
    Thing { name: "bundle of stakes", r: 1.3, site: 0, rate: 0.6, build: stakes },
    Thing { name: "two-man saw in a log", r: 1.8, site: WOOD, rate: 0.35, build: old_saw },
    Thing { name: "axe head in a stump", r: 0.7, site: WOOD, rate: 0.35, build: old_axe },
    Thing { name: "charcoal platform", r: 4.2, site: WOOD | ACID | FAR, rate: 1.1, build: charcoal },
    Thing { name: "chestnut drying house", r: 4.6, site: WOOD | ACID, rate: 1.4, build: drying_house },
    Thing { name: "dry-stone hut", r: 2.8, site: LIME, rate: 1.4, build: cazelle },
    Thing { name: "clearance cairn", r: 3.0, site: LIME, rate: 0.9, build: clapas },
    Thing { name: "abandoned terrace", r: 4.5, site: WOOD, rate: 1.0, build: terrace },
    Thing { name: "tumbled wall", r: 3.4, site: WOOD, rate: 1.2, build: tumbled_wall },
    Thing { name: "sheep fold", r: 5.0, site: LIME | EVEN | FAR, rate: 0.7, build: sheep_fold },
    Thing { name: "slab fence", r: 3.0, site: YARD, rate: 0.6, build: slab_fence },
    Thing { name: "hunting tower", r: 1.8, site: FAR, rate: 0.8, build: high_seat },
    Thing { name: "hide of branches", r: 1.8, site: WOOD | FAR, rate: 0.8, build: hide },
    Thing { name: "salt lick", r: 0.5, site: FAR, rate: 0.6, build: salt_lick },
    Thing { name: "grain feeder", r: 0.8, site: WOOD | FAR, rate: 0.6, build: feeder },
    Thing { name: "spent cartridges", r: 0.5, site: FAR, rate: 0.8, build: cartridges },
    Thing { name: "hunting sign", r: 0.4, site: 0, rate: 0.6, build: hunting_sign },
    Thing { name: "row of hives", r: 2.6, site: EVEN, rate: 0.9, build: hives },
    Thing { name: "trunk hives", r: 1.4, site: ACID, rate: 0.7, build: trunk_hives },
    Thing { name: "rusty plough", r: 1.4, site: 0, rate: 0.7, build: plough },
    Thing { name: "old harrow", r: 1.2, site: 0, rate: 0.6, build: harrow },
    Thing { name: "horse rake", r: 1.8, site: OPEN, rate: 0.5, build: horse_rake },
    Thing { name: "lost cart wheel", r: 0.9, site: 0, rate: 0.6, build: lost_wheel },
    Thing { name: "derelict cart", r: 2.4, site: WIDE | EVEN, rate: 0.6, build: old_cart },
    Thing { name: "wrecked van", r: 3.0, site: WOOD | WIDE, rate: 0.35, build: wreck },
    Thing { name: "oil drum", r: 0.6, site: FARM, rate: 0.6, build: drum },
    Thing { name: "roll of wire", r: 0.6, site: 0, rate: 0.6, build: wire_roll },
    Thing { name: "rusty bucket", r: 0.4, site: 0, rate: 0.5, build: old_bucket },
    Thing { name: "enamel pot", r: 0.35, site: 0, rate: 0.4, build: enamel_pot },
    Thing { name: "old bottles", r: 0.5, site: WOOD, rate: 0.4, build: bottles },
    Thing { name: "horseshoe on a stone", r: 0.4, site: 0, rate: 0.4, build: horseshoe },
    Thing { name: "broken sickle", r: 0.4, site: 0, rate: 0.4, build: sickle },
    Thing { name: "scythe in a tree fork", r: 0.7, site: OPEN, rate: 0.3, build: scythe },
    Thing { name: "wooden rake", r: 0.9, site: OPEN, rate: 0.5, build: hay_rake },
    Thing { name: "wheelbarrow", r: 1.0, site: YARD, rate: 0.8, build: wheelbarrow },
    Thing { name: "chestnut basket", r: 0.5, site: ACID | WOOD, rate: 0.9, build: basket },
    Thing { name: "apple crates", r: 0.9, site: YARD, rate: 0.7, build: crates },
    Thing { name: "orchard ladder", r: 0.9, site: YARD, rate: 0.5, build: ladder },
    Thing { name: "scarecrow", r: 0.6, site: YARD | OPEN, rate: 0.4, build: scarecrow },
    Thing { name: "bean poles", r: 1.6, site: YARD | EVEN, rate: 0.8, build: bean_poles },
    Thing { name: "compost heap", r: 1.4, site: YARD, rate: 0.7, build: compost },
    Thing { name: "cold frame", r: 1.1, site: YARD | EVEN, rate: 0.5, build: cold_frame },
    Thing { name: "watering can", r: 0.4, site: YARD, rate: 0.6, build: watering_can },
    Thing { name: "washing line", r: 2.6, site: YARD | EVEN, rate: 0.6, build: washing_line },
    Thing { name: "hen house", r: 1.7, site: YARD | EVEN, rate: 0.8, build: hen_house },
    Thing { name: "rabbit hutch", r: 1.0, site: YARD, rate: 0.5, build: hutch },
    Thing { name: "kennel", r: 0.9, site: YARD, rate: 0.5, build: kennel },
    Thing { name: "well", r: 1.3, site: YARD | EVEN, rate: 0.9, build: well },
    Thing { name: "bread oven", r: 2.4, site: YARD | EVEN, rate: 1.0, build: bread_oven },
    Thing { name: "pigsty", r: 2.2, site: YARD | EVEN, rate: 0.7, build: pigsty },
    Thing { name: "letterbox", r: 0.4, site: YARD, rate: 0.7, build: letterbox },
    Thing { name: "power pole", r: 0.4, site: YARD | WIDE, rate: 0.8, build: power_pole },
    Thing { name: "grindstone", r: 0.8, site: YARD, rate: 0.6, build: grindstone },
    Thing { name: "millstone", r: 0.9, site: 0, rate: 0.5, build: millstone },
    Thing { name: "field roller", r: 1.1, site: OPEN, rate: 0.5, build: roller },
    Thing { name: "pile of roof slabs", r: 1.1, site: YARD, rate: 0.8, build: lauze_pile },
    Thing { name: "heap of sand", r: 1.4, site: YARD, rate: 0.4, build: sand_heap },
    Thing { name: "tarpaulin on logs", r: 1.7, site: 0, rate: 0.6, build: tarpaulin },
    Thing { name: "children's den", r: 1.7, site: WOOD, rate: 0.6, build: den },
    Thing { name: "swing", r: 1.8, site: YARD, rate: 0.4, build: swing },
    Thing { name: "camp fire ring", r: 1.0, site: EVEN, rate: 0.5, build: fire_ring },
    Thing { name: "nest box", r: 0.4, site: WOOD, rate: 0.6, build: nest_box },
    Thing { name: "walking stick", r: 0.5, site: FOOT, rate: 0.4, build: walking_stick },
    Thing { name: "lost cap", r: 0.3, site: FOOT, rate: 0.3, build: lost_cap },
    Thing { name: "spider's web", r: 0.6, site: 0, rate: 1.6, build: web },
    Thing { name: "ants' nest", r: 0.9, site: WOOD, rate: 1.0, build: ant_hill },
    Thing { name: "badger sett", r: 2.2, site: WOOD | FAR, rate: 0.9, build: sett },
    Thing { name: "boar wallow", r: 1.8, site: WOOD | WET, rate: 1.4, build: wallow },
    Thing { name: "rubbing post of boars", r: 0.5, site: WOOD | FAR, rate: 0.7, build: rubbing_post },
    Thing { name: "plucked feathers", r: 0.6, site: 0, rate: 0.5, build: feathers },
    Thing { name: "shed antler", r: 0.4, site: WOOD | FAR, rate: 0.3, build: antler },
    Thing { name: "gnawed cones on a stone", r: 0.4, site: WOOD, rate: 0.5, build: cones },
    Thing { name: "molehills", r: 1.4, site: OPEN, rate: 1.0, build: molehills },
    Thing { name: "pile of field stones", r: 1.3, site: OPEN, rate: 0.8, build: field_stones },
    Thing { name: "split boulder", r: 1.6, site: 0, rate: 0.8, build: split_boulder },
    Thing { name: "standing stone", r: 0.8, site: LIME, rate: 0.5, build: menhir },
    Thing { name: "dolmen", r: 2.6, site: LIME | FAR | EVEN, rate: 0.8, build: dolmen },
];

// ---- Common pieces ----

/// Height of the ground at a local point, relative to the origin of the kit.
fn gy(k: &Kit, t: &Terrain, x: f32, z: f32) -> f32 {
    let w = k.o + k.r * v3(x, 0.0, z);
    t.height(Vec2::new(w.x, w.z)) - w.y
}
fn any(k: &mut Kit, a: f32) -> Quat {
    Quat::from_euler(glam::EulerRot::XYZ, k.rng.signed() * a, k.rng.f() * TAU, k.rng.signed() * a)
}
/// Stone of the place: brown schist or pale limestone.
fn local(k: &Kit, t: &Terrain) -> u32 {
    if t.lime.sample(Vec2::new(k.o.x, k.o.z)) > 0.45 { mat::LIMESTONE } else { mat::SCHIST }
}
/// A dressed or split stone.
fn block(k: &mut Kit, m: u32, p: Vec3, q: Quat, h: Vec3) {
    let rough = h.min_element() * 0.22;
    let tint = k.rng.f();
    let s = k.put(shape::BOX, m, p, q, h);
    s.p0 = rough.min(0.05);
    s.p1 = rough.min(0.035);
    *s = s.tint(tint);
}
fn boulder(k: &mut Kit, m: u32, p: Vec3, h: Vec3) {
    let q = any(k, 0.25);
    let tint = k.rng.f();
    let s = k.put(shape::ROCK, m, p, q, h);
    s.p0 = 0.7;
    s.p1 = if m == mat::SCHIST { 0.75 } else { 0.35 };
    *s = s.tint(tint);
}
/// Rubble spread over a disc, bedded in the ground.
fn rubble(k: &mut Kit, t: &Terrain, n: usize, c: Vec2, r: f32, size: (f32, f32)) {
    let m = local(k, t);
    for _ in 0..n {
        let a = k.rng.f() * TAU;
        let d = r * k.rng.f().sqrt();
        let (x, z) = (c.x + cos(a) * d, c.y + sin(a) * d);
        let s = lerp(size.0, size.1, k.rng.f().powi(2));
        let y = gy(k, t, x, z) + s * 0.15;
        boulder(k, m, v3(x, y, z), v3(s, s * 0.55, s * 0.75));
    }
}
/// A round pole with its bark.
fn pole(k: &mut Kit, a: Vec3, b: Vec3, r: f32) {
    let d = b - a;
    let p = k.put(shape::CYL, mat::BARK, (a + b) * 0.5, along(d), v3(r, d.length() * 0.5, r));
    p.p0 = 0.85;
    p.p1 = r * 0.35;
}
/// A log with two sawn ends.
fn log_(k: &mut Kit, a: Vec3, b: Vec3, r: f32) {
    pole(k, a, b, r);
    let d = (b - a).normalize();
    for (p, s, w) in [(a, -1.0, 1.0f32), (b, 1.0, 0.85)] {
        k.put(shape::CYL, mat::OLD_WOOD, p + d * s * 0.002, along(d), v3(r * 0.90 * w, 0.003, r * 0.90 * w)).p0 = 1.0;
    }
}
/// A split stake driven in the ground, weathered grey and never quite upright.
fn stake(k: &mut Kit, t: &Terrain, x: f32, z: f32, h: f32, r: f32) -> Vec3 {
    let y = gy(k, t, x, z);
    let top = v3(x + k.rng.signed() * 0.07 * h, y + h, z + k.rng.signed() * 0.07 * h);
    let p = k.beam(mat::OLD_WOOD, v3(x, y - 0.35, z), top, r * 2.0, r * 1.6);
    p.p1 = 0.012;
    top
}
fn plank(k: &mut Kit, a: Vec3, b: Vec3, w: f32, th: f32) {
    let p = k.beam(mat::OLD_WOOD, a, b, w, th);
    p.p1 = 0.004;
}
fn wire(k: &mut Kit, a: Vec3, b: Vec3, sag: f32, barbs: bool) {
    let n = ((b - a).length() / 0.45).ceil().max(1.0) as i32;
    let at = |s: f32| a.lerp(b, s) - Vec3::Y * sag * 4.0 * s * (1.0 - s);
    for i in 0..n {
        let (p, q) = (at(i as f32 / n as f32), at((i + 1) as f32 / n as f32));
        k.rod(mat::RUST, p, q, 0.0014);
        if barbs {
            for j in 0..4 {
                let c = p.lerp(q, (j as f32 + 0.5) / 4.0);
                let d = v3(k.rng.signed(), k.rng.signed(), k.rng.signed()).normalize_or(Vec3::Y);
                k.rod(mat::RUST, c - d * 0.011, c + d * 0.011, 0.0009);
            }
        }
    }
}
/// Flat paint, enamel or plastic, by index in the palette of the shader.
fn signal(k: &mut Kit, p: Vec3, q: Quat, h: Vec3, colour: usize) {
    let s = k.put(shape::BOX, mat::SIGNAL, p, q, h);
    s.p0 = (h.min_element() * 0.4).min(0.004);
    *s = s.tint((colour as f32 + 0.5) / 8.0);
}
const WHITE: usize = 0;
const RED: usize = 1;
const YELLOW: usize = 2;
const BLUE: usize = 3;
const GREEN: usize = 4;
const BLACK: usize = 5;
const CREAM: usize = 6;
const ORANGE: usize = 7;

fn water(k: &mut Kit, p: Vec3, hx: f32, hz: f32) {
    k.put(shape::BOX, mat::WATER, p, Quat::IDENTITY, v3(hx, 0.003, hz)).p0 = 0.0;
}
/// Dry-stone wall between two local points, following the ground. `keep` is what still stands.
fn dry_wall(k: &mut Kit, t: &Terrain, a: Vec2, b: Vec2, h: f32, thick: f32, keep: f32) {
    let s = k.rng.u32();
    let at = |p: Vec2| {
        let w = k.o + k.r * v3(p.x, 0.0, p.y);
        Vec2::new(w.x, w.z)
    };
    let standing = |x: f32| {
        let gap = 0.5 + 0.5 * noise(s, (x + 40.0) * 0.45, 3.0);
        keep + (1.0 - keep) * (1.6 * gap - 0.5)
    };
    let w = masonry::Wall { a: at(a), b: at(b), h, thick, keep: &standing };
    masonry::dry_wall(&mut k.out.parts, t, &w, &mut k.rng);
    k.solid(v3(a.x, gy(k, t, a.x, a.y) - 0.5, a.y), v3(b.x, 0.0, b.y), thick * 0.5, h * keep + 0.7);
}

// ---- Crosses, signs, stones ----

fn cross_stone(k: &mut Kit, t: &Terrain) {
    let m = local(k, t);
    let g = gy(k, t, 0.0, 0.0);
    block(k, m, v3(0.0, g + 0.10, 0.0), Quat::IDENTITY, v3(0.62, 0.20, 0.55));
    block(k, m, v3(0.02, g + 0.42, 0.0), Quat::from_rotation_y(0.03), v3(0.40, 0.14, 0.36));
    let lean = Quat::from_rotation_z(k.rng.signed() * 0.05) * Quat::from_rotation_x(k.rng.signed() * 0.05);
    let o = v3(0.0, g + 0.55, 0.0);
    block(k, m, o + lean * v3(0.0, 0.72, 0.0), lean, v3(0.115, 0.74, 0.085));
    block(k, m, o + lean * v3(0.0, 1.02, 0.0), lean, v3(0.36, 0.105, 0.08));
    k.solid(v3(-0.3, g, 0.0), v3(0.3, g, 0.0), 0.45, 2.0);
}
fn cross_iron(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    let m = local(k, t);
    k.sub(v3(0.0, g, 0.0), 0.0).stack(v3(0.0, -0.2, 0.0), Vec2::new(0.42, 0.42), 1.15, 0.5);
    block(k, m, v3(0.0, g + 1.0, 0.0), Quat::IDENTITY, v3(0.50, 0.06, 0.50));
    let o = v3(0.0, g + 1.06, 0.0);
    k.rod(mat::RUST, o, o + v3(0.0, 1.35, 0.0), 0.016);
    k.rod(mat::RUST, o + v3(-0.36, 0.95, 0.0), o + v3(0.36, 0.95, 0.0), 0.014);
    for (x, y) in [(-0.38f32, 0.95f32), (0.38, 0.95), (0.0, 1.38)] {
        k.pot(mat::RUST, 5.0, o + v3(x, y - 0.03, 0.0), 0.030, 0.06);
    }
    for s in 0..4 {
        let a = FRAC_PI_4 + s as f32 * FRAC_PI_2;
        let c = o + v3(cos(a) * 0.13, 0.95 + sin(a) * 0.13, 0.0);
        k.put(shape::RING, mat::RUST, c, Quat::from_rotation_x(FRAC_PI_2), v3(0.055, 0.006, 0.006));
    }
    k.solid(v3(-0.1, g, 0.0), v3(0.1, g, 0.0), 0.5, 1.4);
}
fn oratory(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    let m = local(k, t);
    for (x, w) in [(-0.33f32, 0.11f32), (0.33, 0.11)] {
        k.sub(v3(x, g, 0.0), 0.0).stack(v3(0.0, 0.7, 0.0), Vec2::new(w, 0.27), 0.75, 0.6);
    }
    k.sub(v3(0.0, g, 0.0), 0.0).stack(v3(0.0, -0.2, 0.0), Vec2::new(0.46, 0.32), 0.95, 0.6);
    block(k, m, v3(0.0, g + 1.05, -0.24), Quat::IDENTITY, v3(0.30, 0.40, 0.04));
    block(k, m, v3(0.0, g + 1.50, 0.0), Quat::IDENTITY, v3(0.54, 0.045, 0.38));
    for s in [-1.0f32, 1.0] {
        block(k, m, v3(s * 0.24, g + 1.66, 0.0), Quat::from_rotation_z(-s * 0.6), v3(0.34, 0.025, 0.40));
    }
    // A plaster figure and flowers somebody still changes.
    k.pot(mat::RENDER, 6.0, v3(0.0, g + 0.77, -0.05), 0.075, 0.30);
    k.pot(mat::RENDER, 5.0, v3(0.0, g + 1.02, -0.05), 0.036, 0.075);
    k.pot(mat::CERAMIC, 1.0, v3(0.16, g + 0.77, 0.08), 0.04, 0.11);
    for _ in 0..7 {
        let d = v3(0.16 + k.rng.signed() * 0.07, g + 0.90 + k.rng.f() * 0.08, 0.08 + k.rng.signed() * 0.05);
        k.flower(d);
    }
}
fn fingerpost(k: &mut Kit, t: &Terrain) {
    let top = stake(k, t, 0.0, 0.0, 2.15, 0.05);
    let n = 2 + k.rng.below(2);
    for i in 0..n {
        let yaw = k.rng.f() * TAU;
        let q = Quat::from_rotation_y(yaw) * Quat::from_rotation_z(k.rng.signed() * 0.03);
        let c = top - Vec3::Y * (0.12 + 0.19 * i as f32);
        k.bxr(mat::OLD_WOOD, c + q * v3(0.30, 0.0, 0.06), q, v3(0.33, 0.07, 0.012)).p1 = 0.003;
        k.bxr(mat::OLD_WOOD, c + q * v3(0.63, 0.0, 0.06), q * Quat::from_rotation_z(FRAC_PI_4), v3(0.05, 0.05, 0.011));
        // Letters routed in the wood: rows of short strokes.
        let mut x = 0.05;
        while x < 0.52 {
            let h = k.rng.range(0.012, 0.024);
            let j1 = k.rng_y();
            signal(k, c + q * v3(x, j1, 0.0735), q, v3(0.0035, h, 0.0008), CREAM);
            x += k.rng.range(0.016, 0.034);
        }
        signal(k, c + q * v3(0.57, 0.0, 0.0735), q, v3(0.022, 0.013, 0.0008), YELLOW);
    }
}
fn waymark_post(k: &mut Kit, t: &Terrain) {
    let top = stake(k, t, 0.0, 0.0, 1.05, 0.042);
    for s in [-1.0f32, 1.0] {
        signal(k, top - v3(0.0, 0.10, -s * 0.036), Quat::IDENTITY, v3(0.036, 0.020, 0.0015), WHITE);
        signal(k, top - v3(0.0, 0.145, -s * 0.0365), Quat::IDENTITY, v3(0.036, 0.020, 0.0015), RED);
    }
}
fn trail_board(k: &mut Kit, t: &Terrain) {
    let a = stake(k, t, -0.62, 0.0, 1.9, 0.05);
    let b = stake(k, t, 0.62, 0.0, 1.9, 0.05);
    let y = (a.y + b.y) * 0.5;
    k.bx(mat::OLD_WOOD, v3(0.0, y - 0.55, 0.05), v3(0.66, 0.42, 0.015));
    signal(k, v3(0.0, y - 0.55, 0.068), Quat::IDENTITY, v3(0.58, 0.35, 0.002), CREAM);
    // The map: woods, a river, the walk.
    for i in 0..26 {
        let c = v3(k.rng.signed() * 0.42 - 0.08, y - 0.55 + k.rng.signed() * 0.26, 0.0705);
        let s = k.rng.range(0.02, 0.09);
        let q = Quat::from_rotation_z(k.rng.f() * TAU);
        signal(k, c, q, v3(s, s * 0.6, 0.0004), if i % 9 == 0 { YELLOW } else { GREEN });
    }
    for i in 0..18 {
        let u = i as f32 / 17.0;
        let c = v3(-0.5 + 0.85 * u, y - 0.55 + 0.16 * sin(u * 5.0), 0.0712);
        signal(k, c, Quat::from_rotation_z(0.7 * cos(u * 5.0)), v3(0.028, 0.004, 0.0003), if i % 2 == 0 { BLUE } else { RED });
    }
    for s in [-1.0f32, 1.0] {
        let q = Quat::from_rotation_x(s * 0.5);
        k.bxr(mat::OLD_WOOD, v3(0.0, y + 0.06, 0.05 + s * 0.15), q, v3(0.82, 0.012, 0.19)).p1 = 0.004;
    }
    k.solid(v3(-0.6, a.y - 2.0, 0.0), v3(0.6, 0.0, 0.0), 0.08, 2.0);
}
fn cairn(k: &mut Kit, t: &Terrain) {
    let m = local(k, t);
    let mut y = gy(k, t, 0.0, 0.0);
    let h = k.rng.range(0.4, 1.0);
    let y0 = y;
    // Whatever stone a passer-by picked up, set where it would hold: a heap, not a tower.
    while y < y0 + h {
        let u = 1.0 - (y - y0) / h;
        let n = 1 + (u * 9.0) as i32;
        let th = k.rng.range(0.022, 0.050);
        for i in 0..n {
            let a = i as f32 * 2.4 + k.rng.f();
            let d = 0.34 * u * ((i as f32 + 0.3) / n as f32).sqrt();
            let q = Quat::from_rotation_y(k.rng.f() * TAU) * any(k, 0.16);
            let s = k.rng.range(0.06, 0.15) * (0.6 + 0.4 * u);
            let (up, thick) = (th * k.rng.range(0.7, 1.2), th * k.rng.range(0.8, 1.5));
            block(k, m, v3(cos(a) * d, y + up, sin(a) * d), q, v3(s * 1.2, thick, s));
        }
        y += th * 1.6;
    }
}
fn boundary_stone(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    let m = local(k, t);
    let q = Quat::from_rotation_z(k.rng.signed() * 0.14) * Quat::from_rotation_x(k.rng.signed() * 0.14);
    block(k, m, v3(0.0, g + 0.18, 0.0), q, v3(0.11, 0.34, 0.09));
    signal(k, v3(0.0, g + 0.32, 0.0) + q * v3(0.0, 0.0, 0.094), q, v3(0.05, 0.05, 0.001), RED);
}
fn milestone(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    k.bx(mat::RENDER, v3(0.0, g + 0.26, 0.0), v3(0.20, 0.32, 0.12)).p0 = 0.02;
    k.put(shape::CYL, mat::RENDER, v3(0.0, g + 0.58, 0.0), Quat::from_rotation_x(FRAC_PI_2), v3(0.20, 0.12, 0.20)).p0 = 1.0;
    k.put(shape::CYL, mat::SIGNAL, v3(0.0, g + 0.585, 0.0), Quat::from_rotation_x(FRAC_PI_2), v3(0.202, 0.121, 0.202)).p0 = 1.0;
    let last = k.out.parts.last_mut().unwrap();
    *last = last.tint((YELLOW as f32 + 0.5) / 8.0);
    k.bx(mat::RENDER, v3(0.0, g + 0.40, 0.0), v3(0.205, 0.16, 0.125)).p0 = 0.01;
    for x in [-0.08f32, -0.02, 0.05, 0.10] {
        signal(k, v3(x, g + 0.36, 0.1262), Quat::IDENTITY, v3(0.008, 0.035, 0.0006), BLACK);
    }
}
fn stone_bench(k: &mut Kit, t: &Terrain) {
    let m = local(k, t);
    let g = gy(k, t, 0.0, 0.0);
    for x in [-0.58f32, 0.58] {
        block(k, m, v3(x, g + 0.17, 0.0), Quat::IDENTITY, v3(0.14, 0.26, 0.17));
    }
    let j1 = k.rng.signed();
    block(k, m, v3(0.0, g + 0.475, 0.0), Quat::from_rotation_z(j1 * 0.02), v3(0.88, 0.06, 0.22));
}
fn log_bench(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    for x in [-0.6f32, 0.62] {
        log_(k, v3(x, g + 0.10, -0.22), v3(x, g + 0.10, 0.22), 0.13);
    }
    let p = k.put(shape::CYL, mat::BARK, v3(0.0, g + 0.30, 0.0), Quat::from_rotation_z(FRAC_PI_2), v3(0.10, 1.0, 0.19));
    p.p0 = 0.9;
    k.bx(mat::OLD_WOOD, v3(0.0, g + 0.38, 0.0), v3(0.99, 0.022, 0.165)).p1 = 0.006;
}

// ---- Water ----

fn spring_box(k: &mut Kit, t: &Terrain) {
    let m = local(k, t);
    let g = gy(k, t, 0.0, 0.0);
    for (x, z, hx, hz) in [(-0.45f32, 0.0f32, 0.09f32, 0.42f32), (0.45, 0.0, 0.09, 0.42), (0.0, -0.40, 0.45, 0.09)] {
        for j in 0..4 {
            let q = Quat::from_rotation_y(k.rng.signed() * 0.05);
            block(k, m, v3(x, g - 0.05 + 0.19 * j as f32, z), q, v3(hx, 0.093, hz));
        }
    }
    block(k, m, v3(0.0, g + 0.72, -0.05), Quat::from_rotation_x(0.06), v3(0.66, 0.05, 0.56));
    block(k, m, v3(0.0, g + 0.02, 0.42), Quat::IDENTITY, v3(0.44, 0.10, 0.07));
    water(k, v3(0.0, g + 0.09, 0.0), 0.37, 0.36);
    // The overflow runs away over a few flat stones.
    for i in 0..9 {
        let (x, z) = (k.rng.signed() * 0.35, 0.6 + 0.13 * i as f32);
        let y = gy(k, t, x, z);
        let q = any(k, 0.08);
        block(k, m, v3(x, y + 0.01, z), q, v3(0.17, 0.035, 0.13));
    }
}
fn fountain(k: &mut Kit, t: &Terrain) {
    let m = local(k, t);
    let g = gy(k, t, 0.0, 0.0);
    k.sub(v3(0.0, g, -0.55), 0.0).stack(v3(0.0, -0.3, 0.0), Vec2::new(0.62, 0.24), 1.75, 0.6);
    block(k, m, v3(0.0, g + 1.50, -0.55), Quat::IDENTITY, v3(0.72, 0.055, 0.33));
    k.rod(mat::RUST, v3(0.0, g + 0.92, -0.32), v3(0.0, g + 0.90, -0.02), 0.018);
    for j in 0..8 {
        let at = |u: f32| v3(0.0, g + 0.90 - 1.6 * u * u, -0.02 + 0.30 * u);
        let (a, b) = (at(j as f32 / 14.0), at((j + 1) as f32 / 14.0));
        k.rod(mat::WATER, a, b, 0.008);
    }
    for (x, z, hx, hz) in [(-0.95f32, 0.1f32, 0.08f32, 0.38f32), (0.95, 0.1, 0.08, 0.38), (0.0, -0.22, 0.95, 0.07), (0.0, 0.44, 1.02, 0.08)] {
        block(k, m, v3(x, g + 0.22, z), Quat::IDENTITY, v3(hx, 0.34, hz));
    }
    water(k, v3(0.0, g + 0.47, 0.1), 0.88, 0.30);
    k.solid(v3(-0.9, g, 0.0), v3(0.9, g, 0.0), 0.5, 0.8);
}
fn washhouse(k: &mut Kit, t: &Terrain) {
    let m = local(k, t);
    let g = (gy(k, t, -2.0, 0.0) + gy(k, t, 2.0, 0.0)) * 0.5;
    // Basin with slanting washing stones around it.
    for s in [-1.0f32, 1.0] {
        for i in 0..5 {
            let x = -1.6 + 0.8 * i as f32;
            let q = Quat::from_rotation_x(s * 0.28);
            block(k, m, v3(x, g + 0.42, s * 1.08), q, v3(0.39, 0.055, 0.27));
            block(k, m, v3(x, g + 0.12, s * 1.02), Quat::IDENTITY, v3(0.39, 0.28, 0.10));
        }
        block(k, m, v3(s * 2.02, g + 0.17, 0.0), Quat::IDENTITY, v3(0.11, 0.30, 1.05));
    }
    water(k, v3(0.0, g + 0.30, 0.0), 1.92, 0.93);
    // Four stone pillars and an open roof of slabs.
    for (x, z) in [(-2.35f32, -1.65f32), (2.35, -1.65), (-2.35, 1.65), (2.35, 1.65)] {
        let y = gy(k, t, x, z);
        k.sub(v3(x, y, z), 0.0).stack(v3(0.0, -0.4, 0.0), Vec2::new(0.21, 0.21), 2.45 + g - y, 0.6);
        k.solid(v3(x, y, z), v3(x, y, z), 0.24, 2.2);
    }
    let e = g + 2.10;
    for z in [-1.65f32, 1.65] {
        k.beam(mat::OLD_WOOD, v3(-2.7, e, z), v3(2.7, e, z), 0.17, 0.17);
    }
    for i in 0..7 {
        let x = -2.6 + 5.2 * i as f32 / 6.0;
        for s in [-1.0f32, 1.0] {
            k.beam(mat::OLD_WOOD, v3(x, e + 0.05, s * 1.95), v3(x, e + 1.38, 0.0), 0.09, 0.09);
        }
    }
    let mut r = k.sub(v3(0.0, 0.0, 0.0), 0.0);
    r.roof(Vec2::new(2.65, 1.85), e + 0.12, 0.70, true, 0.25);
}
fn log_trough(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    let q = Quat::from_rotation_z(FRAC_PI_2);
    let p = k.put(shape::CYL, mat::BARK, v3(0.0, g + 0.24, 0.0), q, v3(0.21, 1.3, 0.25));
    p.p0 = 0.95;
    for s in [-1.0f32, 1.0] {
        k.put(shape::CYL, mat::OLD_WOOD, v3(s * 1.301, g + 0.24, 0.0), q, v3(0.19, 0.002, 0.23)).p0 = 1.0;
        k.bx(mat::OLD_WOOD, v3(0.0, g + 0.452, s * 0.165), v3(1.28, 0.012, 0.045)).p1 = 0.004;
    }
    water(k, v3(0.0, g + 0.448, 0.0), 1.08, 0.125);
    for x in [-0.8f32, 0.8] {
        block(k, local(k, t), v3(x, g + 0.02, 0.0), Quat::IDENTITY, v3(0.15, 0.10, 0.30));
    }
    k.solid(v3(-1.2, g, 0.0), v3(1.2, g, 0.0), 0.25, 0.6);
}
fn stone_trough(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    let m = local(k, t);
    for (x, z, hx, hz) in [(-0.62f32, 0.0f32, 0.07f32, 0.30f32), (0.62, 0.0, 0.07, 0.30), (0.0, -0.25, 0.62, 0.06), (0.0, 0.25, 0.62, 0.06)] {
        block(k, m, v3(x, g + 0.18, z), Quat::IDENTITY, v3(hx, 0.22, hz));
    }
    if k.rng.chance(0.6) {
        water(k, v3(0.0, g + 0.30, 0.0), 0.56, 0.20);
    } else {
        k.bx(mat::EARTH, v3(0.0, g + 0.24, 0.0), v3(0.56, 0.02, 0.20));
    }
}
fn bathtub(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    let shell = |k: &mut Kit, x: f32, z: f32, yaw: f32, l: f32| {
        let q = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(-0.16);
        signal(k, v3(x, g + 0.33, z), q, v3(l, 0.24, 0.012), WHITE);
    };
    for s in [-1.0f32, 1.0] {
        shell(k, 0.0, s * 0.33, if s > 0.0 { 0.0 } else { PI }, 0.62);
        for j in 0..5 {
            let a = -FRAC_PI_2 + PI * (j as f32 + 0.5) / 5.0;
            let (x, z) = (s * (0.60 + 0.33 * cos(a)), 0.33 * sin(a));
            shell(k, x, z, FRAC_PI_2 - if s > 0.0 { a } else { PI - a }, 0.115);
        }
    }
    signal(k, v3(0.0, g + 0.10, 0.0), Quat::IDENTITY, v3(0.80, 0.012, 0.28), WHITE);
    water(k, v3(0.0, g + 0.47, 0.0), 0.72, 0.30);
    for x in [-0.55f32, 0.55] {
        for z in [-0.2f32, 0.2] {
            k.pot(mat::RUST, 5.0, v3(x, g - 0.02, z), 0.035, 0.13);
        }
    }
    let top = stake(k, t, 1.05, 0.25, 0.8, 0.04);
    let a = v3(0.85, g + 0.62, 0.05);
    k.rod(mat::SIGNAL, top - Vec3::Y * 0.1, a, 0.013);
    let last = k.out.parts.last_mut().unwrap();
    *last = last.tint((BLACK as f32 + 0.5) / 8.0);
}
fn water_tank(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    let q = Quat::from_rotation_z(FRAC_PI_2);
    k.put(shape::CYL, mat::METAL, v3(0.0, g + 1.12, 0.0), q, v3(0.56, 1.15, 0.56)).p0 = 1.0;
    for x in [-0.8f32, 0.0, 0.8] {
        k.put(shape::RING, mat::RUST, v3(x, g + 1.12, 0.0), q, v3(0.568, 0.025, 0.006));
    }
    k.put(shape::CYL, mat::METAL, v3(0.1, g + 1.72, 0.0), Quat::IDENTITY, v3(0.19, 0.06, 0.19)).p0 = 1.0;
    for z in [-0.42f32, 0.42] {
        k.beam(mat::RUST, v3(-1.2, g + 0.55, z), v3(1.9, g + 0.50, z * 0.35), 0.07, 0.09);
    }
    tyre(k, v3(-0.1, g + 0.36, 0.72), 0.36);
    tyre(k, v3(-0.1, g + 0.36, -0.72), 0.36);
    k.rod(mat::RUST, v3(1.85, g + 0.5, 0.0), v3(1.85, (g - 0.14).min(gy(k, t, 1.85, 0.0) - 0.04), 0.0), 0.025);
    k.beam(mat::RUST, v3(1.85, g + 0.50, -0.20), v3(1.85, g + 0.50, 0.20), 0.07, 0.07);
    k.rod(mat::RUST, v3(-0.1, g + 0.36, -0.75), v3(-0.1, g + 0.36, 0.75), 0.03);
    for z in [-0.42f32, 0.42] {
        k.beam(mat::RUST, v3(-0.1, g + 0.33, z), v3(-0.1, g + 0.60, z), 0.06, 0.06);
    }
    k.solid(v3(-1.0, g, 0.0), v3(1.0, g, 0.0), 0.65, 1.8);
}
fn tyre(k: &mut Kit, c: Vec3, r: f32) {
    let q = Quat::from_rotation_x(FRAC_PI_2);
    let p = k.put(shape::RING, mat::SIGNAL, c, q, v3(r - 0.09, 0.09, 0.09));
    *p = p.tint((BLACK as f32 + 0.5) / 8.0);
    k.put(shape::CYL, mat::RUST, c, q, v3(r * 0.55, 0.05, r * 0.55)).p0 = 1.0;
}

// ---- Farm ----

fn hay_rack(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    for s in 0..16 {
        let a = s as f32 / 16.0 * TAU;
        let d = v3(cos(a), 0.0, sin(a));
        k.rod(mat::METAL, d * 1.02 + Vec3::Y * (g + 0.55), d * 1.08 + Vec3::Y * (g + 1.12), 0.014);
    }
    for (y, r) in [(0.10f32, 1.0f32), (0.55, 1.02), (1.12, 1.08)] {
        k.put(shape::RING, mat::METAL, v3(0.0, g + y, 0.0), Quat::IDENTITY, v3(r, 0.018, 0.018));
    }
    for s in 0..12 {
        let a = s as f32 / 12.0 * TAU;
        let d = v3(cos(a), 0.0, sin(a));
        let q = axes(d.cross(Vec3::Y), Vec3::Y);
        k.bxr(mat::METAL, d * 1.0 + Vec3::Y * (g + 0.32), q, v3(0.26, 0.21, 0.004));
    }
    k.put(shape::ROCK, mat::STRAW, v3(0.05, g + 0.48, 0.0), Quat::IDENTITY, v3(0.82, 0.48, 0.80)).p0 = 0.5;
    for _ in 0..160 {
        let a = k.rng.f() * TAU;
        let d = k.rng.range(0.2, 1.7);
        let (x, z) = (cos(a) * d, sin(a) * d);
        let y = if d < 0.8 { g + 0.75 + 0.2 * k.rng.f() } else { gy(k, t, x, z) + 0.015 };
        let dir = v3(k.rng.signed(), 0.12 * k.rng.signed(), k.rng.signed());
        k.straw(v3(x, y, z), dir);
    }
    k.solid(v3(-0.2, g, 0.0), v3(0.2, g, 0.0), 1.0, 1.2);
}
fn bale(k: &mut Kit, c: Vec3, net: bool) {
    let q = Quat::from_rotation_z(FRAC_PI_2);
    k.put(shape::CYL, mat::STRAW, c, q, v3(0.64, 0.60, 0.67)).p0 = 1.0;
    if net {
        for i in 0..7 {
            let x = -0.54 + 0.18 * i as f32;
            k.put(shape::RING, mat::SIGNAL, c + v3(x, 0.0, 0.0), q, v3(0.665, 0.0014, 0.0014));
        }
    }
    for _ in 0..260 {
        let a = k.rng.f() * TAU;
        let side = if k.rng.chance(0.5) { 1.0 } else { -1.0 };
        let r = 0.64 * k.rng.f().sqrt();
        let d = v3(side, k.rng.signed() * 0.8, k.rng.signed() * 0.8);
        k.straw(c + v3(side * 0.60, sin(a) * r, cos(a) * r), d);
    }
    k.solid(c - v3(0.4, 0.7, 0.0), c + v3(0.4, -0.7, 0.0), 0.6, 1.3);
}
fn round_bale(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    bale(k, v3(0.0, g + 0.60, 0.0), true);
}
fn wrapped_bales(k: &mut Kit, t: &Terrain) {
    let c = [BLACK, GREEN, WHITE][k.rng.below(3)];
    for i in 0..5 {
        let x = -2.0 + 1.28 * (i % 4) as f32;
        let z = if i > 3 { 1.35 } else { 0.0 };
        let y = gy(k, t, x, z) + 0.60;
        let q = Quat::from_rotation_z(FRAC_PI_2) * Quat::from_rotation_y(k.rng.f());
        let p = k.put(shape::CYL, mat::SIGNAL, v3(x, y, z), q, v3(0.63, 0.59, 0.66));
        *p = p.tint((c as f32 + 0.5) / 8.0);
        p.p0 = 0.96;
        p.p1 = 0.03;
        k.solid(v3(x, y - 0.7, z), v3(x, y, z), 0.62, 1.3);
    }
}
fn haystack(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    pole(k, v3(0.0, g - 0.2, 0.0), v3(0.05, g + 3.0, 0.0), 0.045);
    k.put(shape::ROCK, mat::STRAW, v3(0.0, g + 0.75, 0.0), Quat::IDENTITY, v3(1.25, 0.95, 1.2)).p0 = 0.25;
    k.pot(mat::STRAW, 6.0, v3(0.0, g + 1.25, 0.0), 1.05, 1.45);
    for _ in 0..260 {
        let a = k.rng.f() * TAU;
        let h = k.rng.f();
        let r = lerp(1.22, 0.25, h * h);
        let d = v3(cos(a) * 0.4 + k.rng.signed() * 0.4, -1.0, sin(a) * 0.4 + k.rng.signed() * 0.4);
        k.straw(v3(cos(a) * r, g + 0.1 + 2.3 * h, sin(a) * r), d);
    }
    k.solid(v3(0.0, g, 0.0), v3(0.0, g, 0.0), 1.1, 2.0);
}
fn stone_stile(k: &mut Kit, t: &Terrain) {
    dry_wall(k, t, Vec2::new(-1.1, 0.0), Vec2::new(-0.35, 0.0), 1.0, 0.5, 0.95);
    dry_wall(k, t, Vec2::new(0.35, 0.0), Vec2::new(1.1, 0.0), 1.0, 0.5, 0.95);
    let m = local(k, t);
    for (y, z) in [(0.18f32, 0.32f32), (0.42, 0.10), (0.42, -0.12), (0.18, -0.36)] {
        let g = gy(k, t, 0.0, z);
        block(k, m, v3(0.0, g + y, z), Quat::IDENTITY, v3(0.40, 0.05, 0.16));
    }
}
fn wood_stile(k: &mut Kit, t: &Terrain) {
    let a = stake(k, t, -0.55, 0.0, 1.35, 0.05);
    let b = stake(k, t, 0.55, 0.0, 1.35, 0.05);
    for y in [0.32f32, 0.70, 1.05] {
        plank(k, a - Vec3::Y * y, b - Vec3::Y * y, 0.09, 0.03);
    }
    let g = gy(k, t, 0.0, 0.0);
    for (y, z) in [(0.28f32, 0.34f32), (0.55, 0.10)] {
        k.bx(mat::OLD_WOOD, v3(0.0, g + y, z), v3(0.34, 0.022, 0.12)).p1 = 0.004;
        for x in [-0.26f32, 0.26] {
            k.beam(mat::OLD_WOOD, v3(x, g - 0.2, z), v3(x, g + y, z), 0.07, 0.07);
        }
    }
    for s in [-1.0f32, 1.0] {
        let e = stake(k, t, s * 2.0, 0.0, 1.15, 0.045);
        for y in [0.12f32, 0.42, 0.75] {
            let c = if s < 0.0 { a } else { b };
            wire(k, c - Vec3::Y * (y + 0.18), e - Vec3::Y * y, 0.03, true);
        }
    }
}

/// Four strands on stakes, or a gate swung back against its post.
pub fn field_fence(out: &mut Out, t: &Terrain, b: &Boundary, seed: u64) {
    let mid = (b.a + b.b) * 0.5;
    let mut kit = Kit { out, rng: Rng::new(seed, 812), o: v3(mid.x, t.height(mid), mid.y), r: Quat::IDENTITY };
    let k = &mut kit;
    let (a, e) = (b.a - mid, b.b - mid);
    if b.kind == Fence::Gate {
        for p in [a, e] {
            let y = gy(k, t, p.x, p.y);
            log_(k, v3(p.x, y - 0.4, p.y), v3(p.x, y + 1.45, p.y), 0.085);
        }
        // The leaf: five bars, a brace, hung low on one side.
        let u = (e - a).normalize();
        let open = u.rotate(Vec2::new(0.18, 0.98));
        let l = (e - a).length().min(3.6);
        let y = gy(k, t, a.x, a.y);
        let foot = |s: f32, h: f32| v3(a.x + open.x * (0.12 + s), y + h - 0.02 * s, a.y + open.y * (0.12 + s));
        let ground = gy(k, t, a.x + open.x * l, a.y + open.y * l) - y;
        let up = ground.max(0.0) * 0.7;
        for h in [0.28f32, 0.52, 0.78, 1.02, 1.22] {
            plank(k, foot(0.0, h + up), foot(l, h + up), 0.085, 0.026);
        }
        for s in [0.05f32, l * 0.5, l - 0.05] {
            plank(k, foot(s, 0.22 + up), foot(s, 1.28 + up), 0.03, 0.085);
        }
        plank(k, foot(0.05, 0.28 + up), foot(l * 0.5, 1.22 + up), 0.03, 0.08);
        return;
    }
    let n = 2;
    // Stakes are shared with the next bay, so only the first ones are set here.
    let mut tops: Vec<Vec3> = vec![];
    for i in 0..=n {
        let p = a.lerp(e, i as f32 / n as f32);
        let y = gy(k, t, p.x, p.y);
        if i < n {
            tops.push(stake(k, t, p.x, p.y, 1.22, 0.042));
        } else {
            tops.push(v3(p.x, y + 1.22, p.y));
        }
    }
    let sag = k.rng.range(0.004, 0.05);
    for w in tops.windows(2) {
        for h in [0.07f32, 0.34, 0.62, 0.92] {
            wire(k, w[0] - Vec3::Y * h, w[1] - Vec3::Y * h, sag, true);
        }
        // Sheep leave wool on the barbs.
        if k.rng.chance(0.25) {
            let c = w[0].lerp(w[1], k.rng.f()) - Vec3::Y * 0.93;
            let p = k.put(shape::ROCK, mat::STRAW, c, Quat::IDENTITY, v3(0.028, 0.035, 0.012));
            p.p0 = 0.9;
        }
    }
    let y = gy(k, t, a.x, a.y);
    k.solid(v3(a.x, y - 0.5, a.y), v3(e.x, y, e.y), 0.06, 1.8);
}

// ---- Forest work ----

fn timber_stack(k: &mut Kit, t: &Terrain) {
    let l = k.rng.range(2.6, 3.8);
    let base = gy(k, t, 0.0, 0.0);
    for x in [-1.5f32, 1.5] {
        log_(k, v3(x, base + 0.05, -1.4), v3(x, base + 0.05, 1.4), 0.10);
    }
    let rows = 3 + k.rng.below(2);
    let r0 = 0.23;
    for row in 0..rows {
        let n = 6 - row;
        for i in 0..n {
            let r = k.rng.range(0.195, 0.235);
            let z = (i as f32 - (n - 1) as f32 * 0.5) * r0 * 1.92;
            let y = base + 0.145 + r + row as f32 * r0 * 1.62;
            let (e, f) = (k.rng.signed() * 0.35, k.rng.signed() * 0.35);
            log_(k, v3(-l + e, y, z), v3(l + f, y, z), r);
            // Grade marks sprayed on the butt.
            if k.rng.chance(0.4) {
                let q = Quat::from_rotation_y(FRAC_PI_2) * Quat::from_rotation_z(k.rng.f() * PI);
                signal(k, v3(l + f + 0.006, y, z), q, v3(0.06, 0.009, 0.001), if row % 2 == 0 { BLUE } else { ORANGE });
            }
        }
    }
    for _ in 0..70 {
        // Flakes of bark all around.
        let (x, z) = (k.rng.signed() * (l + 0.5), k.rng.signed() * 2.3);
        let y = gy(k, t, x, z) + 0.012;
        let q = any(k, 0.25);
        let s = k.rng.range(0.03, 0.12);
        k.put(shape::BOX, mat::BARK, v3(x, y, z), q, v3(s, 0.005, s * 0.4)).p1 = 0.01;
    }
    k.solid(v3(-l + 0.5, base, 0.0), v3(l - 0.5, base, 0.0), 1.2, 1.5);
}
fn cordwood(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    let l = k.rng.range(2.0, 3.6);
    let mut y = g + 0.08;
    let mut row = 0;
    while y < g + 1.05 {
        let mut x = -l * 0.5 + (row % 2) as f32 * 0.05;
        while x < l * 0.5 {
            let r = k.rng.range(0.045, 0.095);
            let z = k.rng.signed() * 0.06;
            let q = Quat::from_rotation_x(FRAC_PI_2) * Quat::from_rotation_y(k.rng.f() * TAU);
            if k.rng.chance(0.5) {
                let p = k.bxr(mat::OLD_WOOD, v3(x + r, y, z), q, v3(r * 0.9, 0.5, r * 0.62));
                p.p0 = 0.012;
                p.p1 = 0.012;
            } else {
                log_(k, v3(x + r, y, z - 0.5), v3(x + r, y, z + 0.5), r);
            }
            x += 2.0 * r + 0.004;
        }
        y += 0.135;
        row += 1;
    }
    for x in [-l * 0.5 - 0.08, l * 0.5 + 0.13] {
        for z in [-0.35f32, 0.35] {
            pole(k, v3(x, g - 0.3, z), v3(x + 0.03, g + 1.2, z), 0.035);
        }
    }
    k.solid(v3(-l * 0.5, g, 0.0), v3(l * 0.5, g, 0.0), 0.5, 1.1);
}
fn splitting_place(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    log_(k, v3(0.0, g - 0.05, 0.0), v3(0.0, g + 0.46, 0.0), 0.27);
    let a = v3(0.02, g + 0.50, 0.03);
    let h = v3(0.62, g + 0.93, 0.12);
    k.rod(mat::WOOD, a, h, 0.016);
    let q = axes((h - a).normalize(), v3(0.0, 0.0, 1.0));
    k.bxr(mat::IRON, a, q, v3(0.03, 0.022, 0.085));
    for _ in 0..46 {
        let an = k.rng.f() * TAU;
        let d = 0.4 + 1.2 * k.rng.f();
        let (x, z) = (cos(an) * d, sin(an) * d);
        let y = gy(k, t, x, z);
        let r = k.rng.range(0.035, 0.075);
        let q = any(k, 0.35) * Quat::from_rotation_z(FRAC_PI_2);
        let j1 = k.rng_len();
        let p = k.bxr(mat::OLD_WOOD, v3(x, y + r * 0.6, z), q, v3(r, j1, r * 0.6));
        p.p0 = 0.008;
        p.p1 = 0.008;
    }
    for _ in 0..120 {
        let an = k.rng.f() * TAU;
        let d = 1.5 * k.rng.f().sqrt();
        let (x, z) = (cos(an) * d, sin(an) * d);
        let y = gy(k, t, x, z) + 0.008;
        let q = any(k, 0.3);
        let s = k.rng.range(0.008, 0.035);
        k.put(shape::BOX, mat::WOOD, v3(x, y, z), q, v3(s, 0.003, s * 0.5));
    }
}
fn brash_pile(k: &mut Kit, t: &Terrain) {
    for _ in 0..130 {
        let a = k.rng.f() * TAU;
        let d = 1.5 * k.rng.f().sqrt();
        let (x, z) = (cos(a) * d, sin(a) * d);
        let y = gy(k, t, x, z) + 0.75 * (1.0 - (d / 1.6).powi(2)) * k.rng.f() + 0.02;
        let yaw = 0.5 * k.rng.signed() + if k.rng.chance(0.3) { 1.2 } else { 0.0 };
        let l = k.rng.range(0.4, 1.3);
        let u = v3(cos(yaw), 0.22 * k.rng.signed(), sin(yaw)) * l;
        let r = k.rng.range(0.004, 0.022);
        let (p, q) = (v3(x, y, z) - u, v3(x, y, z) + u);
        pole(k, p, q, r);
        for _ in 0..3 {
            let c = p.lerp(q, k.rng.range(0.3, 0.95));
            let e = u.normalize() * 0.25 + v3(k.rng.signed(), k.rng.signed() * 0.5, k.rng.signed()) * 0.25;
            pole(k, c, c + e, r * 0.4);
        }
    }
}
fn stakes(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    for i in 0..24 {
        let (r, c) = (i / 7, i % 7);
        let y = g + 0.06 + 0.085 * r as f32;
        let z = -0.3 + 0.095 * c as f32 + 0.04 * (r % 2) as f32;
        let e = k.rng.signed() * 0.09;
        let j1 = k.rng.signed();
        plank(k, v3(-0.95 + e, y, z), v3(0.95 + e, y + j1 * 0.02, z), 0.075, 0.06);
    }
    for x in [-0.5f32, 0.5] {
        k.put(shape::RING, mat::RUST, v3(x, g + 0.19, 0.0), Quat::from_rotation_z(FRAC_PI_2), v3(0.33, 0.003, 0.003));
    }
}
fn old_saw(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    log_(k, v3(-1.5, g + 0.20, 0.0), v3(1.5, g + 0.24, 0.15), 0.24);
    let c = v3(0.3, g + 0.34, 0.1);
    k.bxr(mat::RUST, c, Quat::from_rotation_z(0.05), v3(0.0016, 0.085, 0.75));
    for i in 0..60 {
        let z = -0.74 + 0.025 * i as f32;
        let q = Quat::from_rotation_x(FRAC_PI_4);
        k.bxr(mat::RUST, c + v3(0.0, -0.085, z), q, v3(0.0015, 0.008, 0.008));
    }
    for s in [-1.0f32, 1.0] {
        k.rod(mat::OLD_WOOD, c + v3(0.0, -0.03, s * 0.76), c + v3(0.0, 0.27, s * 0.78), 0.016);
    }
}
fn old_axe(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    log_(k, v3(0.0, g - 0.2, 0.0), v3(0.02, g + 0.34, 0.0), 0.22);
    let q = Quat::from_rotation_z(-0.5) * Quat::from_rotation_y(0.4);
    k.bxr(mat::RUST, v3(0.05, g + 0.40, 0.0), q, v3(0.018, 0.075, 0.045));
    k.bxr(mat::RUST, v3(0.02, g + 0.34, 0.0), q, v3(0.004, 0.05, 0.062));
    // The handle rotted off long ago.
    k.rod(mat::OLD_WOOD, v3(0.08, g + 0.45, 0.02), v3(0.20, g + 0.52, 0.05), 0.014);
}
fn charcoal(k: &mut Kit, t: &Terrain) {
    // A level disc cut in the slope, black earth, lumps of charcoal.
    for _ in 0..420 {
        let a = k.rng.f() * TAU;
        let d = 3.6 * k.rng.f().sqrt();
        let (x, z) = (cos(a) * d, sin(a) * d);
        let y = gy(k, t, x, z);
        let s = 0.008 + 0.045 * k.rng.f().powi(3);
        let q = any(k, 1.0);
        let p = k.put(shape::ROCK, mat::CHARCOAL, v3(x, y + s * 0.2, z), q, v3(s * 1.3, s, s));
        p.p0 = 0.8;
        p.p1 = 0.6;
    }
    let m = local(k, t);
    for i in 0..26 {
        let a = -0.2 + PI * 1.1 * i as f32 / 25.0;
        let (x, z) = (cos(a) * 3.9, sin(a) * 3.9);
        for j in 0..2 {
            let y = gy(k, t, x, z) + 0.05 + 0.15 * j as f32;
            let q = any(k, 0.1);
            block(k, m, v3(x, y, z), q, v3(0.20, 0.075, 0.15));
        }
    }
}

// ---- Stone buildings of the woods and the causse ----

fn drying_house(k: &mut Kit, t: &Terrain) {
    // Secadou: two storeys once, a slatted floor between them. Half of it stands.
    let (hx, hz) = (2.3, 1.9);
    let c = [Vec2::new(-hx, hz), Vec2::new(hx, hz), Vec2::new(hx, -hz), Vec2::new(-hx, -hz)];
    let h = [1.3f32, 2.9, 3.6, 2.2];
    for s in 0..4 {
        let (a, b) = (c[s], c[(s + 1) % 4]);
        if s == 0 {
            // The door side.
            dry_wall(k, t, a, a.lerp(b, 0.36), 1.6, 0.55, 0.7);
            dry_wall(k, t, a.lerp(b, 0.60), b, 2.2, 0.55, 0.8);
        } else {
            dry_wall(k, t, a, b, h[s], 0.55, 0.62);
        }
    }
    let g = gy(k, t, 0.0, 0.0);
    // Fallen beams and what is left of the slats.
    for i in 0..4 {
        let z = -1.4 + 0.9 * i as f32;
        let up = 2.0 - 0.6 * i as f32;
        plank(k, v3(-1.9, g + 0.12, z + 0.3), v3(2.1, g + up.max(0.2), z), 0.17, 0.17);
    }
    for i in 0..9 {
        let (x, z) = (k.rng.signed() * 1.6, k.rng.signed() * 1.3);
        let d = v3(cos(i as f32), 0.12, sin(i as f32)) * 0.7;
        plank(k, v3(x, g + 0.10, z) - d, v3(x, g + 0.28, z) + d, 0.06, 0.03);
    }
    let m = mat::SCHIST;
    for _ in 0..60 {
        let (x, z) = (k.rng.signed() * 1.8, k.rng.signed() * 1.5);
        let q = any(k, 0.4);
        let s = k.rng.range(0.12, 0.28);
        let y = gy(k, t, x, z);
        let j1 = k.rng_unit();
        block(k, m, v3(x, y + 0.05 + 0.1 * j1, z), q, v3(s, 0.014, s * 0.7));
    }
}
fn cazelle(k: &mut Kit, t: &Terrain) {
    // Round hut of the shepherds, corbelled without a beam.
    let m = local(k, t);
    let g = gy(k, t, 0.0, 0.0);
    let mut y = -0.1f32;
    while y < 2.75 {
        let ch = k.rng.range(0.055, 0.10);
        let r: f32 = if y < 1.15 { 1.75 } else { 1.75 * (1.0 - ((y - 1.15) / 1.62).clamp(0.0, 1.0)).powf(0.62) + 0.10 };
        let n = ((r * TAU) / 0.33).ceil().max(3.0) as i32;
        let turn = k.rng.f();
        for i in 0..n {
            let a = (i as f32 + turn) / n as f32 * TAU;
            // The door looks south-east, away from the rain.
            let da = (a - FRAC_PI_2 + PI).rem_euclid(TAU) - PI;
            if y < 1.18 && da.abs() * r < 0.36 {
                continue;
            }
            let d = v3(cos(a), 0.0, sin(a));
            let q = axes(d.cross(Vec3::Y), Vec3::Y) * Quat::from_rotation_x(k.rng.signed() * 0.05 - 0.04);
            let w = r * TAU / n as f32 * 0.5 * k.rng.range(0.90, 1.0);
            let out_ = k.rng.signed() * 0.035;
            block(k, m, d * (r - 0.18 + out_) + Vec3::Y * (g + y + ch * 0.5), q, v3(w, ch * 0.5, 0.24));
        }
        y += ch;
    }
    block(k, m, v3(0.0, g + 1.24, 1.62), Quat::IDENTITY, v3(0.62, 0.075, 0.24));
    block(k, m, v3(0.0, g + 2.80, 0.0), Quat::from_rotation_y(0.4), v3(0.30, 0.045, 0.27));
    for s in 0..10 {
        let a = FRAC_PI_2 + 0.45 + (TAU - 0.9) * s as f32 / 9.0;
        let p = v3(cos(a) * 1.6, g, sin(a) * 1.6);
        k.solid(p, p, 0.42, 2.2);
    }
}
fn clapas(k: &mut Kit, t: &Terrain) {
    // Stones picked from the field by generations of children.
    let m = local(k, t);
    for _ in 0..620 {
        let a = k.rng.f() * TAU;
        let d = 2.5 * k.rng.f().sqrt();
        let (x, z) = (cos(a) * d * 1.15, sin(a) * d * 0.85);
        let top = 1.05 * (1.0 - (d / 2.5).powi(2));
        let s = k.rng.range(0.06, 0.20);
        let y = gy(k, t, x, z) + top - s * 0.3;
        boulder(k, m, v3(x, y, z), v3(s * 1.2, s * 0.6, s));
    }
    k.solid(v3(-0.8, gy(k, t, 0.0, 0.0), 0.0), v3(0.8, 0.0, 0.0), 1.5, 1.0);
}
fn terrace(k: &mut Kit, t: &Terrain) {
    for (z, keep) in [(-1.2f32, 0.75f32), (1.9, 0.45)] {
        let bow = k.rng.range(0.2, 0.6);
        let mut a = Vec2::new(-4.2, z + bow);
        for i in 1..=4 {
            let u = i as f32 / 4.0;
            let b = Vec2::new(-4.2 + 8.4 * u, z + bow * (2.0 * u - 1.0).powi(2));
            dry_wall(k, t, a, b, 0.95, 0.5, keep);
            a = b;
        }
    }
}
fn tumbled_wall(k: &mut Kit, t: &Terrain) {
    let mut a = Vec2::new(-3.2, k.rng.signed() * 0.4);
    for i in 1..=4 {
        let b = Vec2::new(-3.2 + 1.6 * i as f32, k.rng.signed() * 0.4);
        let keep = k.rng.range(0.25, 0.8);
        dry_wall(k, t, a, b, 1.0, 0.55, keep);
        a = b;
    }
    rubble(k, t, 30, Vec2::ZERO, 2.6, (0.06, 0.20));
}
fn sheep_fold(k: &mut Kit, t: &Terrain) {
    let n = 14;
    let p = |i: i32| {
        let a = FRAC_PI_2 + 0.24 + (TAU - 0.48) * i as f32 / n as f32;
        Vec2::new(cos(a) * 4.5, sin(a) * 3.9)
    };
    for i in 0..n {
        let keep = 0.55 + 0.4 * k.rng.f();
        dry_wall(k, t, p(i), p(i + 1), 1.15, 0.55, keep);
    }
}
fn slab_fence(k: &mut Kit, t: &Terrain) {
    let m = local(k, t);
    let mut x = -2.7;
    while x < 2.7 {
        let w = k.rng.range(0.20, 0.36);
        let h = k.rng.range(0.75, 1.15);
        let y = gy(k, t, x + w, 0.0);
        let q = Quat::from_rotation_z(k.rng.signed() * 0.05) * Quat::from_rotation_x(k.rng.signed() * 0.07);
        block(k, m, v3(x + w, y + h * 0.5 - 0.12, 0.0), q, v3(w - 0.01, h * 0.5 + 0.12, 0.035));
        x += 2.0 * w;
    }
    k.solid(v3(-2.7, gy(k, t, 0.0, 0.0) - 0.5, 0.0), v3(2.7, 0.0, 0.0), 0.1, 1.5);
}

// ---- Hunters, beekeepers ----

fn high_seat(k: &mut Kit, t: &Terrain) {
    let h = 3.1;
    let g = gy(k, t, 0.0, 0.0);
    let mut tops = vec![];
    for (x, z) in [(-0.95f32, -0.85f32), (0.95, -0.85), (-0.95, 0.85), (0.95, 0.85)] {
        let y = gy(k, t, x, z);
        let top = v3(x * 0.62, g + h + 1.05, z * 0.62);
        pole(k, v3(x, y - 0.3, z), top, 0.055);
        tops.push((v3(x, y, z), top));
    }
    for (a, b) in [(0usize, 1usize), (1, 3), (3, 2), (2, 0)] {
        for (u, v) in [(0.08f32, 0.62f32), (0.62, 0.08)] {
            let p = tops[a].0.lerp(tops[a].1, u);
            let q = tops[b].0.lerp(tops[b].1, v);
            pole(k, p, q, 0.03);
        }
        for u in [0.74f32, 0.86, 0.97] {
            let (p, q) = (tops[a].0.lerp(tops[a].1, u), tops[b].0.lerp(tops[b].1, u));
            plank(k, p, q, 0.10, 0.02);
        }
    }
    for i in 0..9 {
        k.bx(mat::OLD_WOOD, v3(-0.62 + 0.155 * i as f32, g + h, 0.0), v3(0.07, 0.014, 0.60)).p1 = 0.003;
    }
    k.bx(mat::OLD_WOOD, v3(0.0, g + h + 0.45, -0.40), v3(0.66, 0.016, 0.16));
    k.put(shape::BOX, mat::RUST, v3(0.0, g + h + 1.09, 0.0), Quat::from_rotation_x(0.12), v3(0.85, 0.004, 0.78));
    for s in [-0.2f32, 0.2] {
        pole(k, v3(s, g - 0.1, 1.55), v3(s, g + h + 0.35, 0.62), 0.032);
    }
    for i in 0..10 {
        let u = (i as f32 + 0.8) / 11.0;
        let c = v3(0.0, g - 0.1, 1.55).lerp(v3(0.0, g + h + 0.35, 0.62), u);
        pole(k, c - Vec3::X * 0.25, c + Vec3::X * 0.25, 0.017);
    }
}
fn hide(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    for i in 0..46 {
        let a = 0.5 + 5.2 * i as f32 / 45.0;
        let r = 1.25 + 0.08 * k.rng.signed();
        let (x, z) = (cos(a) * r, sin(a) * r);
        let h = k.rng.range(1.0, 1.7);
        let e = v3(k.rng.signed() * 0.3, h, k.rng.signed() * 0.3);
        let y = gy(k, t, x, z);
        let rr = k.rng.range(0.008, 0.024);
        pole(k, v3(x, y - 0.05, z), v3(x, y, z) + e, rr);
    }
    for y in [0.45f32, 0.95] {
        for i in 0..8 {
            let (a, b) = (0.5 + 5.2 * i as f32 / 8.0, 0.5 + 5.2 * (i + 1) as f32 / 8.0);
            pole(k, v3(cos(a) * 1.28, g + y, sin(a) * 1.28), v3(cos(b) * 1.28, g + y + 0.05, sin(b) * 1.28), 0.022);
        }
    }
    log_(k, v3(-0.2, g - 0.02, 0.0), v3(-0.2, g + 0.36, 0.0), 0.15);
}
fn salt_lick(k: &mut Kit, t: &Terrain) {
    let top = stake(k, t, 0.0, 0.0, 0.95, 0.06);
    k.bx(mat::RENDER, top + v3(0.0, 0.07, 0.0), v3(0.08, 0.07, 0.07)).p1 = 0.02;
}
fn feeder(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    for s in 0..3 {
        let a = s as f32 / 3.0 * TAU;
        pole(k, v3(cos(a) * 0.55, g - 0.1, sin(a) * 0.55), v3(cos(a) * 0.24, g + 1.4, sin(a) * 0.24), 0.028);
    }
    let p = k.pot(mat::SIGNAL, 0.0, v3(0.0, g + 0.75, 0.0), 0.27, 0.75);
    *p = p.tint((BLUE as f32 + 0.5) / 8.0);
    for _ in 0..90 {
        let a = k.rng.f() * TAU;
        let d = 0.75 * k.rng.f().sqrt();
        let (x, z) = (cos(a) * d, sin(a) * d);
        let y = gy(k, t, x, z) + 0.004;
        signal(k, v3(x, y, z), Quat::IDENTITY, v3(0.004, 0.003, 0.004), YELLOW);
    }
}
fn cartridges(k: &mut Kit, t: &Terrain) {
    for i in 0..5 {
        let (x, z) = (k.rng.signed() * 0.35, k.rng.signed() * 0.35);
        let y = gy(k, t, x, z) + 0.018;
        let d = v3(cos(i as f32 * 2.0), 0.15 * k.rng.signed(), sin(i as f32 * 2.0));
        let p = k.rod(mat::SIGNAL, v3(x, y, z) - d * 0.030, v3(x, y, z) + d * 0.030, 0.0102);
        *p = p.tint(([RED, GREEN, RED, BLUE, RED][i] as f32 + 0.5) / 8.0);
        k.rod(mat::COPPER, v3(x, y, z) - d * 0.036, v3(x, y, z) - d * 0.022, 0.0106);
    }
}
fn hunting_sign(k: &mut Kit, t: &Terrain) {
    let top = stake(k, t, 0.0, 0.0, 1.9, 0.04);
    let q = Quat::from_rotation_z(k.rng.signed() * 0.06);
    let c = top - v3(0.0, 0.14, -0.04);
    k.bxr(mat::RUST, c, q, v3(0.17, 0.115, 0.002));
    signal(k, c + v3(0.0, 0.0, 0.0025), q, v3(0.16, 0.105, 0.001), YELLOW);
    for (y, w) in [(0.05f32, 0.10f32), (0.0, 0.13), (-0.05, 0.08)] {
        let mut x = -w;
        while x < w {
            let h = 0.015;
            signal(k, c + q * v3(x, y, 0.004), q, v3(0.0045, h, 0.0005), BLACK);
            x += k.rng.range(0.016, 0.028);
        }
    }
}
fn hives(k: &mut Kit, t: &Terrain) {
    for i in 0..5 {
        let x = -2.0 + 1.0 * i as f32 + k.rng.signed() * 0.08;
        let g = gy(k, t, x, 0.0);
        let c = [WHITE, BLUE, YELLOW, GREEN, CREAM][(i + k.rng.below(2)) % 5];
        for z in [-0.16f32, 0.16] {
            k.bx(mat::OLD_WOOD, v3(x, g + 0.12, z), v3(0.30, 0.13, 0.04));
        }
        let q = Quat::from_rotation_y(k.rng.signed() * 0.08);
        signal(k, v3(x, g + 0.42, 0.0), q, v3(0.25, 0.16, 0.22), c);
        let two = k.rng.chance(0.4);
        if two {
            signal(k, v3(x, g + 0.665, 0.0), q, v3(0.25, 0.085, 0.22), CREAM);
        }
        let y = g + if two { 0.755 } else { 0.585 };
        k.bxr(mat::METAL, v3(x, y + 0.03, 0.0), q, v3(0.27, 0.035, 0.24));
        k.bxr(mat::OLD_WOOD, v3(x, g + 0.265, 0.26), q, v3(0.22, 0.008, 0.06));
        signal(k, v3(x, g + 0.29, 0.2215), q, v3(0.14, 0.006, 0.001), BLACK);
        let m = local(k, t);
        block(k, m, v3(x + 0.05, y + 0.11, 0.0), q, v3(0.13, 0.045, 0.10));
        k.solid(v3(x, g, 0.0), v3(x, g, 0.0), 0.3, 0.9);
    }
}
fn trunk_hives(k: &mut Kit, t: &Terrain) {
    for (x, z) in [(-0.75f32, 0.1f32), (0.0, -0.1), (0.72, 0.12)] {
        let g = gy(k, t, x, z);
        let m = local(k, t);
        block(k, m, v3(x, g + 0.03, z), Quat::IDENTITY, v3(0.32, 0.06, 0.30));
        let h = k.rng.range(0.55, 0.75);
        let j1 = k.rng.signed();
        log_(k, v3(x, g + 0.08, z), v3(x + j1 * 0.03, g + h, z), 0.21);
        signal(k, v3(x, g + 0.16, z + 0.205), Quat::IDENTITY, v3(0.045, 0.012, 0.006), BLACK);
        let q = any(k, 0.06);
        block(k, mat::SCHIST, v3(x, g + h + 0.04, z), q, v3(0.34, 0.025, 0.31));
        let q = any(k, 0.06);
        block(k, m, v3(x, g + h + 0.12, z), q, v3(0.14, 0.055, 0.11));
    }
}

// ---- Things that rust ----

fn plough(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    k.beam(mat::RUST, v3(-0.9, g + 0.42, 0.0), v3(0.75, g + 0.52, 0.0), 0.055, 0.075);
    let q = Quat::from_euler(glam::EulerRot::YXZ, 0.5, 0.35, 0.2);
    k.bxr(mat::RUST, v3(0.05, g + 0.18, 0.08), q, v3(0.30, 0.17, 0.008)).p1 = 0.10;
    k.bxr(mat::RUST, v3(-0.25, g + 0.06, 0.03), Quat::from_rotation_y(0.4), v3(0.18, 0.045, 0.008));
    k.beam(mat::RUST, v3(0.05, g + 0.05, 0.0), v3(0.12, g + 0.48, 0.0), 0.05, 0.05);
    for s in [-1.0f32, 1.0] {
        k.rod(mat::RUST, v3(0.4, g + 0.50, 0.0), v3(1.25, g + 0.88, s * 0.28), 0.015);
        k.rod(mat::OLD_WOOD, v3(1.22, g + 0.87, s * 0.27), v3(1.42, g + 0.92, s * 0.31), 0.020);
    }
    let w = Quat::from_rotation_x(FRAC_PI_2);
    k.put(shape::RING, mat::RUST, v3(-0.85, g + 0.17, 0.05), w, v3(0.17, 0.02, 0.007));
    for i in 0..4 {
        let a = i as f32 * FRAC_PI_4;
        let d = v3(cos(a), sin(a), 0.0) * 0.165;
        k.rod(mat::RUST, v3(-0.85, g + 0.17, 0.05) - d, v3(-0.85, g + 0.17, 0.05) + d, 0.006);
    }
    k.rod(mat::RUST, v3(-0.85, g + 0.17, 0.05), v3(-0.85, g + 0.45, 0.0), 0.012);
}
fn harrow(k: &mut Kit, t: &Terrain) {
    // Leans upright, vines will have it soon.
    let g = gy(k, t, 0.0, 0.0);
    let q = Quat::from_rotation_x(-0.32);
    let o = v3(0.0, g, 0.12);
    let mut sh = |a: Vec3, b: Vec3, r: f32| {
        k.rod(mat::RUST, o + q * a, o + q * b, r);
    };
    for i in 0..5 {
        let y = 0.08 + 0.26 * i as f32;
        sh(v3(-0.75, y, 0.0), v3(0.75, y + 0.10, 0.0), 0.013);
        for j in 0..6 {
            let x = -0.65 + 0.26 * j as f32;
            sh(v3(x, y + 0.05, -0.02), v3(x, y + 0.05, 0.16), 0.008);
        }
    }
    for x in [-0.7f32, 0.0, 0.7] {
        sh(v3(x, 0.02, 0.0), v3(x, 1.25, 0.0), 0.013);
    }
}
fn horse_rake(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    let w = Quat::from_rotation_z(FRAC_PI_2);
    for x in [-1.15f32, 1.15] {
        let c = v3(x, g + 0.58, 0.0);
        k.put(shape::RING, mat::RUST, c, w, v3(0.60, 0.022, 0.006));
        for i in 0..6 {
            let a = i as f32 * FRAC_PI_6;
            let d = v3(0.0, cos(a), sin(a)) * 0.59;
            k.rod(mat::RUST, c - d, c + d, 0.007);
        }
    }
    k.rod(mat::RUST, v3(-1.2, g + 0.58, 0.0), v3(1.2, g + 0.58, 0.0), 0.022);
    for i in 0..22 {
        let x = -1.05 + 0.1 * i as f32;
        for j in 0..7 {
            let at = |u: f32| v3(x, g + 0.47 + 0.42 * sin(u * 3.4 + 0.3) - 0.30 * u, -0.02 - 0.62 * sin(u * 2.6));
            k.rod(mat::RUST, at(j as f32 / 7.0), at((j + 1) as f32 / 7.0), 0.0045);
        }
    }
    for s in [-0.45f32, 0.45] {
        k.beam(mat::OLD_WOOD, v3(s, g + 0.60, 0.1), v3(s * 0.8, g + 0.12, 1.9), 0.06, 0.06);
    }
}
fn lost_wheel(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    let mut w = k.sub(v3(0.0, g + 0.52, 0.0), 0.0);
    w.r *= Quat::from_rotation_x(-0.28);
    w.wheel(0.60, 0.03);
}
fn old_cart(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    let mut c = k.sub(v3(0.0, g - 0.10, 0.0), 0.0);
    c.r *= Quat::from_rotation_x(0.10) * Quat::from_rotation_z(0.04);
    let first = c.out.parts.len();
    c.cart();
    // Years outside: no hay, a third of the boards gone.
    let mut i = first;
    while i < k.out.parts.len() {
        let m = k.out.parts[i].shape_mat >> 8 & 255;
        let gone = m == mat::STRAW || (m == mat::OLD_WOOD && k.out.parts[i].half[0] > 1.0 && k.rng.chance(0.35));
        if gone {
            k.out.parts.swap_remove(i);
        } else {
            i += 1;
        }
    }
    k.solid(v3(-1.0, g, 0.0), v3(1.0, g, 0.0), 0.7, 1.2);
}
fn wreck(k: &mut Kit, t: &Terrain) {
    // A small van that never made it out of the wood.
    let g = gy(k, t, 0.0, 0.0) - 0.16;
    let tilt = Quat::from_rotation_z(0.05) * Quat::from_rotation_x(-0.06);
    let mut b = k.sub(v3(0.0, g, 0.0), 0.0);
    b.r *= tilt;
    let k = &mut b;
    let panel = |k: &mut Kit, p: Vec3, q: Quat, h: Vec3| {
        let s = k.bxr(mat::OLD_PAINT, p, q, h);
        s.p0 = 0.02;
        s.p1 = 0.02;
        *s = s.tint(0.3);
    };
    panel(k, v3(-0.55, 1.05, 0.0), Quat::IDENTITY, v3(0.95, 0.62, 0.68));
    panel(k, v3(1.0, 0.72, 0.0), Quat::from_rotation_z(-0.10), v3(0.62, 0.26, 0.60));
    for i in 0..9 {
        let x = -1.4 + 0.2 * i as f32;
        for s in [-1.0f32, 1.0] {
            k.bx(mat::OLD_PAINT, v3(x, 1.10, s * 0.685), v3(0.035, 0.52, 0.012));
        }
    }
    signal(k, v3(0.46, 1.32, 0.0), Quat::from_rotation_z(0.35), v3(0.02, 0.24, 0.56), BLACK);
    for s in [-1.0f32, 1.0] {
        signal(k, v3(0.18, 1.33, s * 0.69), Quat::IDENTITY, v3(0.20, 0.19, 0.006), BLACK);
        k.put(shape::LATHE, mat::GLASS, v3(1.62, 0.80, s * 0.42), Quat::from_rotation_z(FRAC_PI_2), v3(0.085, 0.04, 0.085)).p0 = 5.0;
        for x in [-0.95f32, 1.05] {
            tyre(k, v3(x, 0.36, s * 0.66), 0.29);
            k.put(shape::RING, mat::OLD_PAINT, v3(x, 0.44, s * 0.62), Quat::from_rotation_x(FRAC_PI_2), v3(0.36, 0.10, 0.035));
        }
    }
    k.beam(mat::RUST, v3(1.68, 0.45, -0.65), v3(1.68, 0.47, 0.65), 0.05, 0.10);
    k.solid(v3(-1.0, 0.0, 0.0), v3(1.2, 0.0, 0.0), 0.75, 1.7);
}
fn drum(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    let lying = k.rng.chance(0.4);
    let q = if lying { Quat::from_rotation_z(FRAC_PI_2) } else { Quat::IDENTITY };
    let c = v3(0.0, g + if lying { 0.24 } else { 0.42 }, 0.0);
    let p = k.put(shape::CYL, mat::OLD_PAINT, c, q, v3(0.285, 0.44, 0.285));
    p.p0 = 1.0;
    *p = p.tint(0.7);
    for y in [-0.43f32, -0.15, 0.15, 0.43] {
        k.put(shape::RING, mat::RUST, c + q * v3(0.0, y, 0.0), q, v3(0.285, 0.010, 0.008));
    }
}
fn wire_roll(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    for i in 0..15 {
        let r = 0.26 + k.rng.signed() * 0.035;
        let q = any(k, 0.13);
        let j1 = k.rng_y();
        k.put(shape::RING, mat::RUST, v3(j1, g + 0.03 + 0.011 * i as f32, 0.0), q, v3(r, 0.0016, 0.0016));
    }
}
fn old_bucket(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    let q = Quat::from_rotation_z(1.25) * Quat::from_rotation_y(k.rng.f());
    let p = k.put(shape::LATHE, mat::RUST, v3(0.0, g + 0.11, 0.0), q, v3(0.145, 0.13, 0.145));
    p.p0 = 4.0;
    p.p1 = 0.9;
    k.put(shape::RING, mat::RUST, v3(-0.12, g + 0.13, 0.0), Quat::from_rotation_z(1.2), v3(0.147, 0.004, 0.004));
}
fn enamel_pot(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    let q = Quat::from_rotation_x(0.5) * Quat::from_rotation_z(0.3);
    let p = k.put(shape::LATHE, mat::OLD_PAINT, v3(0.0, g + 0.07, 0.0), q, v3(0.13, 0.09, 0.13));
    p.p0 = 7.0;
    p.p1 = 0.85;
    *p = p.tint(0.95);
    k.put(shape::RING, mat::SIGNAL, v3(0.0, g + 0.07, 0.0) + q * v3(0.0, 0.09, 0.0), q, v3(0.131, 0.004, 0.004));
}
fn bottles(k: &mut Kit, t: &Terrain) {
    for i in 0..4 {
        let (x, z) = (k.rng.signed() * 0.3, k.rng.signed() * 0.3);
        let g = gy(k, t, x, z);
        let q = if i == 0 { Quat::from_rotation_x(0.12) } else { Quat::from_rotation_y(k.rng.f() * TAU) * Quat::from_rotation_z(1.45) };
        let y = if i == 0 { 0.10 } else { 0.03 };
        k.put(shape::LATHE, mat::BOTTLE, v3(x, g + y, z), q, v3(0.038, 0.145, 0.038)).p0 = 3.0;
    }
}
fn horseshoe(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    let m = local(k, t);
    block(k, m, v3(0.0, g + 0.10, 0.0), Quat::from_rotation_y(0.3), v3(0.26, 0.14, 0.20));
    for i in 0..9 {
        let a = -0.5 + 4.1 * i as f32 / 8.0;
        let c = v3(cos(a) * 0.052, g + 0.247, sin(a) * 0.062);
        k.bxr(mat::RUST, c, Quat::from_rotation_y(-a), v3(0.011, 0.005, 0.0145));
    }
}
fn sickle(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0) + 0.03;
    k.rod(mat::OLD_WOOD, v3(-0.30, g, 0.0), v3(-0.17, g + 0.01, 0.0), 0.014);
    for i in 0..12 {
        let at = |u: f32| v3(-0.17 + 0.17 * (1.0 - cos(u * 2.7)), g + 0.01, 0.17 * sin(u * 2.7));
        let (a, b) = (at(i as f32 / 12.0), at((i + 1) as f32 / 12.0));
        k.beam(mat::RUST, a, b, 0.024 * (1.0 - i as f32 / 14.0) + 0.002, 0.0025);
    }
}
fn scythe(k: &mut Kit, t: &Terrain) {
    let top = stake(k, t, 0.0, 0.0, 1.25, 0.05);
    let a = top + v3(0.45, 0.20, 0.06);
    let b = top + v3(-0.65, -0.95, 0.10);
    k.rod(mat::OLD_WOOD, a, b, 0.016);
    for i in 0..10 {
        let at = |u: f32| a + v3(0.05 - 0.75 * u, 0.02 + 0.16 * sin(u * 2.2), 0.02);
        k.beam(mat::RUST, at(i as f32 / 10.0), at((i + 1) as f32 / 10.0), 0.055 * (1.0 - i as f32 / 12.0), 0.002);
    }
    k.rod(mat::OLD_WOOD, a.lerp(b, 0.55), a.lerp(b, 0.55) + v3(0.09, 0.05, 0.06), 0.013);
}

// ---- Yards and gardens ----

fn hay_rake(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0) + 0.03;
    k.rod(mat::WOOD, v3(-0.85, g + 0.03, 0.0), v3(0.75, g + 0.04, 0.05), 0.013);
    k.beam(mat::WOOD, v3(0.76, g + 0.06, -0.33), v3(0.76, g + 0.06, 0.42), 0.032, 0.028);
    for i in 0..12 {
        let z = -0.30 + 0.062 * i as f32;
        k.rod(mat::WOOD, v3(0.76, g + 0.08, z), v3(0.77, g - 0.03, z), 0.005);
    }
}
fn wheelbarrow(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    for s in [-1.0f32, 1.0] {
        k.beam(mat::OLD_WOOD, v3(-0.75, g + 0.48, s * 0.30), v3(0.72, g + 0.22, s * 0.10), 0.045, 0.045);
        k.beam(mat::OLD_WOOD, v3(-0.25, g + 0.40, s * 0.27), v3(-0.32, g, s * 0.30), 0.045, 0.045);
        k.bxr(mat::OLD_WOOD, v3(0.02, g + 0.52, s * 0.27), Quat::from_rotation_x(s * 0.25), v3(0.42, 0.13, 0.011));
    }
    k.bxr(mat::OLD_WOOD, v3(0.02, g + 0.39, 0.0), Quat::from_rotation_z(-0.17), v3(0.43, 0.011, 0.24));
    k.bxr(mat::OLD_WOOD, v3(0.44, g + 0.47, 0.0), Quat::from_rotation_z(-0.35), v3(0.011, 0.16, 0.25));
    k.sub(v3(0.72, g + 0.20, 0.0), 0.0).wheel(0.20, 0.022);
    for _ in 0..40 {
        let c = v3(0.02 + k.rng.signed() * 0.34, g + 0.46 + 0.1 * k.rng.f(), k.rng.signed() * 0.18);
        let d = v3(k.rng.signed(), k.rng.signed() * 0.3, k.rng.signed());
        k.straw(c, d);
    }
}
/// Woven basket: hoops, stakes, and what is in it.
fn weave(k: &mut Kit, c: Vec3, r: f32, h: f32) {
    for i in 0..10 {
        let u = i as f32 / 9.0;
        let rr = r * lerp(0.78, 1.0, u);
        k.put(shape::RING, mat::WOOD, c + Vec3::Y * (0.01 + h * u), Quat::IDENTITY, v3(rr, h * 0.055, 0.006));
    }
    for i in 0..18 {
        let a = i as f32 / 18.0 * TAU;
        let d = v3(cos(a), 0.0, sin(a));
        k.rod(mat::WOOD, c + d * r * 0.79, c + d * (r * 1.015) + Vec3::Y * h, 0.005);
    }
    k.put(shape::CYL, mat::WOOD, c + Vec3::Y * 0.01, Quat::IDENTITY, v3(r * 0.78, 0.008, r * 0.78)).p0 = 1.0;
    let q = Quat::from_rotation_x(FRAC_PI_2);
    k.put(shape::RING, mat::WOOD, c + Vec3::Y * h, q, v3(r * 0.99, 0.009, 0.009));
}
fn basket(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    weave(k, v3(0.0, g, 0.0), 0.21, 0.20);
    for _ in 0..75 {
        let a = k.rng.f() * TAU;
        let d = 0.17 * k.rng.f().sqrt();
        let c = v3(cos(a) * d, g + 0.15 + 0.035 * k.rng.f(), sin(a) * d);
        let q = any(k, 1.2);
        k.put(shape::LATHE, mat::CHESTNUT, c, q, v3(0.017, 0.014, 0.012)).p0 = 5.0;
    }
}
fn crates(k: &mut Kit, t: &Terrain) {
    for (i, (x, y, z)) in [(-0.35f32, 0.0f32, 0.0f32), (0.30, 0.0, 0.08), (-0.05, 0.29, 0.02)].into_iter().enumerate() {
        let g = gy(k, t, x, z) + y;
        let mut c = k.sub(v3(x, g, z), 0.1 * i as f32 - 0.1);
        for s in [-1.0f32, 1.0] {
            for j in 0..3 {
                c.bx(mat::OLD_WOOD, v3(0.0, 0.05 + 0.09 * j as f32, s * 0.19), v3(0.29, 0.036, 0.005));
                c.bx(mat::OLD_WOOD, v3(s * 0.29, 0.05 + 0.09 * j as f32, 0.0), v3(0.005, 0.036, 0.19));
            }
            for e in [-1.0f32, 1.0] {
                c.bx(mat::OLD_WOOD, v3(s * 0.275, 0.14, e * 0.175), v3(0.012, 0.14, 0.012));
            }
        }
        c.bx(mat::OLD_WOOD, v3(0.0, 0.012, 0.0), v3(0.29, 0.006, 0.19));
        if i != 1 {
            for _ in 0..48 {
                let p = v3(c.rng.signed() * 0.24, 0.17 + 0.07 * c.rng.f(), c.rng.signed() * 0.145);
                let tint = if c.rng.chance(0.6) { 0.1 } else { 0.4 };
                let a = c.pot(mat::FOOD, 5.0, p, 0.036, 0.066);
                *a = a.tint(tint);
            }
        }
    }
}
fn ladder(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    let (a, b) = (v3(0.0, g, 0.5), v3(0.0, g + 3.1, -0.55));
    for s in [-1.0f32, 1.0] {
        pole(k, a + v3(s * 0.26, 0.0, 0.0), b + v3(s * 0.15, 0.0, 0.0), 0.027);
    }
    for i in 0..10 {
        let u = (i as f32 + 0.7) / 10.7;
        let w = lerp(0.26, 0.15, u);
        k.rod(mat::OLD_WOOD, a.lerp(b, u) - Vec3::X * w, a.lerp(b, u) + Vec3::X * w, 0.014);
    }
    pole(k, v3(0.0, g, -1.3), b - Vec3::Y * 0.1, 0.03);
}
fn scarecrow(k: &mut Kit, t: &Terrain) {
    let top = stake(k, t, 0.0, 0.0, 1.75, 0.025);
    k.rod(mat::OLD_WOOD, top - v3(0.62, 0.36, 0.0), top - v3(-0.62, 0.33, 0.0), 0.016);
    let p = k.bx(mat::CLOTH, top - v3(0.0, 0.62, 0.0), v3(0.21, 0.32, 0.055));
    p.p0 = 0.05;
    p.p1 = 0.05;
    *p = p.tint(0.7);
    for s in [-1.0f32, 1.0] {
        let p = k.bxr(mat::CLOTH, top - v3(s * 0.38, 0.40, 0.0), Quat::from_rotation_z(s * 0.10), v3(0.22, 0.075, 0.045));
        p.p0 = 0.04;
        p.p1 = 0.03;
        *p = p.tint(0.7);
        for _ in 0..12 {
            let d = v3(s, k.rng.signed() * 0.7, k.rng.signed() * 0.7);
            k.straw(top - v3(s * -0.60, 0.40, 0.0), d);
        }
    }
    k.pot(mat::CLOTH, 5.0, top - v3(0.0, 0.20, 0.0), 0.10, 0.24);
    let hat = k.put(shape::CYL, mat::STRAW, top + v3(0.0, 0.0, 0.0), Quat::from_rotation_x(0.1), v3(0.20, 0.008, 0.20));
    hat.p0 = 1.0;
    k.pot(mat::STRAW, 7.0, top, 0.105, 0.10);
}
fn bean_poles(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    for i in 0..8 {
        let x = -1.4 + 0.4 * i as f32;
        for s in [-1.0f32, 1.0] {
            let lean = k.rng.signed() * 0.06;
            pole(k, v3(x, g - 0.1, s * 0.32), v3(x + lean, g + 1.95, -s * 0.06), 0.012);
        }
    }
    pole(k, v3(-1.55, g + 1.72, 0.0), v3(1.55, g + 1.74, 0.0), 0.014);
}
fn compost(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    for (x, z) in [(-0.8f32, -0.7f32), (0.8, -0.7), (-0.8, 0.7), (0.8, 0.7)] {
        k.beam(mat::OLD_WOOD, v3(x, g - 0.2, z), v3(x, g + 0.9, z), 0.08, 0.08);
    }
    for j in 0..5 {
        let y = g + 0.10 + 0.17 * j as f32;
        k.bx(mat::OLD_WOOD, v3(0.0, y, -0.74), v3(0.84, 0.06, 0.012)).p1 = 0.004;
        for s in [-1.0f32, 1.0] {
            k.bx(mat::OLD_WOOD, v3(s * 0.84, y, 0.0), v3(0.012, 0.06, 0.74)).p1 = 0.004;
        }
    }
    for _ in 0..46 {
        let (x, z) = (k.rng.signed() * 0.62, k.rng.signed() * 0.58);
        let s = k.rng.range(0.10, 0.24);
        let h = 0.52 * (1.0 - 0.5 * (x * x + z * z)) * k.rng.range(0.6, 1.0);
        let q = any(k, 0.5);
        let p = k.put(shape::ROCK, mat::EARTH, v3(x, g + h, z), q, v3(s * 1.2, s * 0.5, s));
        p.p0 = 0.9;
    }
    k.bx(mat::EARTH, v3(0.0, g + 0.18, 0.0), v3(0.80, 0.24, 0.70));
    for _ in 0..140 {
        let c = v3(k.rng.signed() * 0.6, g + 0.62 + 0.06 * k.rng.f(), k.rng.signed() * 0.55);
        let d = v3(k.rng.signed(), k.rng.signed() * 0.3, k.rng.signed());
        k.straw(c, d);
    }
}
fn cold_frame(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    let q = Quat::from_rotation_x(0.16);
    for (z, h) in [(-0.5f32, 0.24f32), (0.5, 0.15)] {
        k.bx(mat::OLD_WOOD, v3(0.0, g + h * 0.7, z), v3(0.85, h * 0.8, 0.015));
    }
    for s in [-1.0f32, 1.0] {
        k.bx(mat::OLD_WOOD, v3(s * 0.85, g + 0.13, 0.0), v3(0.015, 0.16, 0.5));
        k.bxr(mat::GLASS, v3(s * 0.42, g + 0.345, 0.0), q, v3(0.40, 0.003, 0.50));
        for e in [-0.41f32, 0.0, 0.41] {
            k.bxr(mat::OLD_WOOD, v3(s * 0.42 + e, g + 0.35, 0.0), q, v3(0.016, 0.012, 0.52));
        }
    }
}
fn watering_can(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    k.pot(mat::METAL, 7.0, v3(0.0, g, 0.0), 0.11, 0.24).p1 = 0.8;
    k.rod(mat::METAL, v3(0.09, g + 0.05, 0.0), v3(0.34, g + 0.29, 0.0), 0.014);
    k.put(shape::LATHE, mat::METAL, v3(0.36, g + 0.31, 0.0), along(v3(-0.72, -0.7, 0.0)), v3(0.045, 0.028, 0.045)).p0 = 6.0;
    k.put(shape::RING, mat::METAL, v3(-0.05, g + 0.24, 0.0), Quat::from_rotation_x(FRAC_PI_2), v3(0.10, 0.006, 0.006));
}
fn washing_line(k: &mut Kit, t: &Terrain) {
    let a = stake(k, t, -2.4, 0.0, 1.95, 0.045);
    let b = stake(k, t, 2.4, 0.0, 1.95, 0.045);
    wire(k, a - Vec3::Y * 0.05, b - Vec3::Y * 0.05, 0.10, false);
    let mut x = -1.9;
    while x < 1.7 {
        let w = k.rng.range(0.16, 0.42);
        let h = k.rng.range(0.24, 0.50);
        let u = (x + w + 2.4) / 4.8;
        let c = v3(x + w, lerp(a.y, b.y, u) - 0.05 - 0.4 * u * (1.0 - u) - h, 0.0);
        let q = Quat::from_rotation_x(k.rng.signed() * 0.12);
        let tint = k.rng.f();
        let p = k.bxr(mat::CLOTH, c, q, v3(w, h, 0.004));
        p.p1 = 0.03;
        *p = p.tint(tint);
        x += 2.0 * w + 0.12;
    }
}
fn hen_house(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    for x in [-0.6f32, 0.6] {
        for z in [-0.45f32, 0.45] {
            k.beam(mat::OLD_WOOD, v3(x, g - 0.2, z), v3(x, g + 0.45, z), 0.07, 0.07);
        }
    }
    for i in 0..11 {
        let x = -0.70 + 0.14 * i as f32;
        for s in [-1.0f32, 1.0] {
            if s > 0.0 && (4..=5).contains(&i) {
                k.bx(mat::OLD_WOOD, v3(x, g + 1.08, s * 0.52), v3(0.066, 0.16, 0.009));
                continue;
            }
            k.bx(mat::OLD_WOOD, v3(x, g + 0.83, s * 0.52), v3(0.066, 0.41, 0.009)).p1 = 0.003;
        }
    }
    for s in [-1.0f32, 1.0] {
        for i in 0..7 {
            k.bx(mat::OLD_WOOD, v3(s * 0.77, g + 0.86, -0.45 + 0.15 * i as f32), v3(0.009, 0.44, 0.071)).p1 = 0.003;
        }
        k.bxr(mat::RUST, v3(0.0, g + 1.40, s * 0.32), Quat::from_rotation_x(s * 0.42), v3(0.90, 0.006, 0.36));
    }
    plank(k, v3(-0.05, g + 0.44, 0.55), v3(-0.05, g - 0.02, 1.35), 0.20, 0.018);
    for i in 0..5 {
        let c = v3(-0.05, g + 0.44, 0.55).lerp(v3(-0.05, g, 1.35), (i as f32 + 0.5) / 5.0);
        k.bx(mat::OLD_WOOD, c + Vec3::Y * 0.018, v3(0.10, 0.010, 0.010));
    }
    k.solid(v3(-0.5, g, 0.0), v3(0.5, g, 0.0), 0.55, 1.5);
}
fn hutch(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    for lv in 0..2 {
        let y = g + 0.45 + 0.49 * lv as f32;
        k.bx(mat::OLD_WOOD, v3(0.0, y - 0.24, 0.0), v3(0.75, 0.012, 0.28));
        k.bx(mat::OLD_WOOD, v3(0.0, y, -0.27), v3(0.75, 0.24, 0.010));
        for x in [-0.74f32, 0.0, 0.74] {
            k.bx(mat::OLD_WOOD, v3(x, y, 0.0), v3(0.012, 0.24, 0.27));
        }
        for i in 0..30 {
            let x = -0.72 + 0.05 * i as f32;
            k.rod(mat::METAL, v3(x, y - 0.23, 0.275), v3(x, y + 0.23, 0.275), 0.0015);
        }
        for i in 0..14 {
            let c = v3(k.rng.signed() * 0.6, y - 0.21, k.rng.signed() * 0.2);
            k.straw(c, v3(cos(i as f32), 0.1, sin(i as f32)));
        }
    }
    k.bxr(mat::RUST, v3(0.0, g + 1.20, 0.0), Quat::from_rotation_x(0.10), v3(0.85, 0.006, 0.38));
    for x in [-0.7f32, 0.7] {
        for z in [-0.22f32, 0.22] {
            k.beam(mat::OLD_WOOD, v3(x, g - 0.1, z), v3(x, g + 0.25, z), 0.05, 0.05);
        }
    }
}
fn kennel(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    for s in [-1.0f32, 1.0] {
        k.bx(mat::OLD_WOOD, v3(s * 0.36, g + 0.30, 0.0), v3(0.011, 0.30, 0.48)).p1 = 0.004;
        k.bxr(mat::OLD_WOOD, v3(s * 0.24, g + 0.74, 0.0), Quat::from_rotation_z(-s * 0.65), v3(0.33, 0.012, 0.56));
        k.bx(mat::OLD_WOOD, v3(s * 0.28, g + 0.30, 0.47), v3(0.085, 0.30, 0.010));
    }
    k.bx(mat::OLD_WOOD, v3(0.0, g + 0.62, 0.47), v3(0.34, 0.09, 0.010));
    k.bx(mat::OLD_WOOD, v3(0.0, g + 0.32, -0.47), v3(0.36, 0.34, 0.010));
    k.pot(mat::METAL, 2.0, v3(0.55, g, 0.75), 0.11, 0.07).p1 = 0.6;
    for i in 0..22 {
        let u = i as f32 / 22.0;
        let (cx, cz) = (0.3 + 0.5 * u, 0.6 + 0.25 * sin(u * 7.0));
        let c = v3(cx, gy(k, t, cx, cz) + 0.008, cz);
        let q = Quat::from_rotation_y(u * 9.0) * Quat::from_rotation_x(if i % 2 == 0 { FRAC_PI_2 } else { 0.0 });
        k.put(shape::RING, mat::RUST, c, q, v3(0.012, 0.0028, 0.0028));
    }
}
fn well(k: &mut Kit, t: &Terrain) {
    let m = local(k, t);
    let g = gy(k, t, 0.0, 0.0);
    for j in 0..5 {
        for i in 0..11 {
            let a = (i as f32 + 0.5 * (j % 2) as f32) / 11.0 * TAU;
            let d = v3(cos(a), 0.0, sin(a));
            let q = axes(d.cross(Vec3::Y), Vec3::Y);
            block(k, m, d * 0.72 + Vec3::Y * (g + 0.02 + 0.17 * j as f32), q, v3(0.20, 0.083, 0.13));
        }
    }
    signal(k, v3(0.0, g + 0.30, 0.0), Quat::IDENTITY, v3(0.45, 0.004, 0.45), BLACK);
    for s in [-1.0f32, 1.0] {
        k.beam(mat::OLD_WOOD, v3(s * 0.78, g, 0.0), v3(s * 0.78, g + 2.0, 0.0), 0.11, 0.11);
        let q = Quat::from_rotation_x(s * 0.75);
        for i in 0..6 {
            let x = -0.85 + 0.34 * i as f32;
            block(k, mat::SCHIST, v3(x, g + 2.17, s * 0.30), q, v3(0.18, 0.016, 0.42));
        }
    }
    k.rod(mat::OLD_WOOD, v3(-0.85, g + 1.45, 0.0), v3(0.85, g + 1.45, 0.0), 0.065);
    for i in 0..9 {
        let x = -0.12 + 0.028 * i as f32;
        k.put(shape::RING, mat::RUST, v3(x, g + 1.45, 0.0), Quat::from_rotation_z(FRAC_PI_2), v3(0.072, 0.006, 0.006));
    }
    k.rod(mat::RUST, v3(0.85, g + 1.45, 0.0), v3(1.0, g + 1.45, 0.0), 0.012);
    k.rod(mat::RUST, v3(1.0, g + 1.45, 0.0), v3(1.0, g + 1.16, 0.1), 0.012);
    k.sub(v3(0.1, g + 0.80, 0.62), 0.4).bucket();
    k.solid(v3(-0.1, g, 0.0), v3(0.1, g, 0.0), 0.85, 1.2);
}
fn bread_oven(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    let m = local(k, t);
    // A square front wall, the vault behind it under earth and slabs.
    for (x, w) in [(-0.85f32, 0.42f32), (0.85, 0.42)] {
        k.sub(v3(x, g, 0.9), 0.0).stack(v3(0.0, -0.3, 0.0), Vec2::new(w, 0.28), 2.0, 0.6);
    }
    k.sub(v3(0.0, g, 0.9), 0.0).stack(v3(0.0, -0.3, 0.0), Vec2::new(0.45, 0.28), 1.15, 0.6);
    block(k, m, v3(0.0, g + 0.88, 1.0), Quat::IDENTITY, v3(0.55, 0.05, 0.36));
    for i in 0..7 {
        let a = PI * (i as f32 + 0.5) / 7.0;
        let q = Quat::from_rotation_z(a - FRAC_PI_2);
        block(k, m, v3(cos(a) * 0.40, g + 0.98 + sin(a) * 0.40, 1.05), q, v3(0.085, 0.10, 0.18));
    }
    signal(k, v3(0.0, g + 1.12, 0.86), Quat::IDENTITY, v3(0.32, 0.22, 0.01), BLACK);
    block(k, m, v3(0.0, g + 1.62, 0.92), Quat::IDENTITY, v3(1.25, 0.11, 0.30));
    dry_wall(k, t, Vec2::new(-1.35, 0.8), Vec2::new(-1.2, -1.3), 1.45, 0.5, 0.97);
    dry_wall(k, t, Vec2::new(-1.2, -1.3), Vec2::new(1.2, -1.3), 1.45, 0.5, 0.97);
    dry_wall(k, t, Vec2::new(1.2, -1.3), Vec2::new(1.35, 0.8), 1.45, 0.5, 0.97);
    let mut r = k.sub(v3(0.0, 0.0, -0.15), 0.0);
    r.roof(Vec2::new(1.55, 1.50), g + 1.65, 0.62, true, 0.15);
    k.solid(v3(-0.6, g, 0.0), v3(0.6, g, 0.0), 1.2, 2.5);
}
fn pigsty(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    dry_wall(k, t, Vec2::new(-1.6, -1.0), Vec2::new(1.6, -1.0), 1.5, 0.45, 0.95);
    dry_wall(k, t, Vec2::new(-1.6, -1.0), Vec2::new(-1.6, 0.9), 1.3, 0.45, 0.95);
    dry_wall(k, t, Vec2::new(1.6, -1.0), Vec2::new(1.6, 0.9), 1.3, 0.45, 0.95);
    dry_wall(k, t, Vec2::new(-1.6, 0.9), Vec2::new(-0.35, 0.9), 1.15, 0.45, 0.95);
    dry_wall(k, t, Vec2::new(0.35, 0.9), Vec2::new(1.6, 0.9), 1.15, 0.45, 0.95);
    for i in 0..4 {
        k.bx(mat::OLD_WOOD, v3(-0.24 + 0.16 * i as f32, g + 0.5, 0.92), v3(0.074, 0.46, 0.013)).p1 = 0.004;
    }
    for i in 0..3 {
        plank(k, v3(-1.8, g + 1.28, -0.9 + 0.8 * i as f32), v3(1.8, g + 1.28, -0.9 + 0.8 * i as f32), 0.10, 0.10);
    }
    for r in 0..5 {
        for c in 0..9 {
            let x = -1.75 + 0.42 * c as f32 + 0.2 * (r % 2) as f32;
            let z = 1.10 - 0.48 * r as f32;
            let q = Quat::from_rotation_x(0.16) * Quat::from_rotation_y(k.rng.signed() * 0.1);
            block(k, mat::SCHIST, v3(x, g + 1.36 + 0.075 * r as f32, z), q, v3(0.24, 0.018, 0.34));
        }
    }
}
fn letterbox(k: &mut Kit, t: &Terrain) {
    let top = stake(k, t, 0.0, 0.0, 1.05, 0.045);
    let c = [GREEN, CREAM, RED][k.rng.below(3)];
    signal(k, top + v3(0.0, 0.13, 0.02), Quat::IDENTITY, v3(0.13, 0.14, 0.17), c);
    signal(k, top + v3(0.0, 0.21, 0.192), Quat::IDENTITY, v3(0.10, 0.010, 0.002), BLACK);
}
fn power_pole(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    pole(k, v3(0.0, g - 0.5, 0.0), v3(0.08, g + 7.6, 0.03), 0.12);
    k.beam(mat::RUST, v3(-0.45, g + 7.2, 0.0), v3(0.6, g + 7.2, 0.0), 0.05, 0.05);
    for x in [-0.40f32, 0.0, 0.52] {
        k.pot(mat::CERAMIC, 1.0, v3(x, g + 7.24, 0.0), 0.045, 0.13);
    }
    signal(k, v3(0.03, g + 2.3, 0.122), Quat::IDENTITY, v3(0.05, 0.07, 0.002), YELLOW);
    k.solid(v3(0.0, g, 0.0), v3(0.0, g, 0.0), 0.15, 5.0);
}
fn grindstone(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    for s in [-1.0f32, 1.0] {
        k.beam(mat::OLD_WOOD, v3(-0.4, g, s * 0.14), v3(-0.05, g + 0.72, s * 0.12), 0.06, 0.06);
        k.beam(mat::OLD_WOOD, v3(0.4, g, s * 0.14), v3(0.05, g + 0.72, s * 0.12), 0.06, 0.06);
    }
    let q = Quat::from_rotation_x(FRAC_PI_2);
    k.put(shape::CYL, mat::LIMESTONE, v3(0.0, g + 0.72, 0.0), q, v3(0.31, 0.045, 0.31)).p0 = 1.0;
    k.rod(mat::RUST, v3(0.0, g + 0.72, -0.2), v3(0.0, g + 0.72, 0.30), 0.012);
    k.rod(mat::RUST, v3(0.0, g + 0.72, 0.30), v3(0.13, g + 0.60, 0.30), 0.010);
}
fn millstone(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    // Broken and left flat by the way: nothing would hold it upright.
    let q = Quat::from_rotation_x(0.13) * Quat::from_rotation_z(k.rng.signed() * 0.1);
    let m = local(k, t);
    let c = v3(0.0, g + 0.08, 0.0);
    k.put(shape::CYL, m, c, q, v3(0.66, 0.12, 0.66)).p0 = 1.0;
    k.put(shape::CYL, mat::SIGNAL, c + q * v3(0.0, 0.1202, 0.0), q, v3(0.11, 0.001, 0.11)).p0 = 1.0;
    let l = k.out.parts.last_mut().unwrap();
    *l = l.tint((BLACK as f32 + 0.5) / 8.0);
    for i in 0..10 {
        let a = i as f32 / 10.0 * TAU;
        let d = v3(cos(a), 0.0, sin(a));
        k.bxr(m, c + q * (d * 0.38 + v3(0.0, 0.119, 0.0)), q * Quat::from_rotation_y(-a + 0.2), v3(0.24, 0.004, 0.010));
    }
}
fn roller(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    let m = local(k, t);
    k.put(shape::CYL, m, v3(0.0, g + 0.24, 0.0), Quat::from_rotation_z(FRAC_PI_2), v3(0.27, 0.75, 0.27)).p0 = 0.97;
    for s in [-1.0f32, 1.0] {
        k.beam(mat::OLD_WOOD, v3(s * 0.84, g + 0.24, -0.15), v3(s * 0.84, g + 0.30, 0.55), 0.07, 0.07);
    }
    k.beam(mat::OLD_WOOD, v3(-0.88, g + 0.30, 0.55), v3(0.88, g + 0.30, 0.55), 0.08, 0.08);
}
fn lauze_pile(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    for s in 0..3 {
        let x = -0.6 + 0.6 * s as f32;
        let n = 7 + k.rng.below(12);
        let mut y = g + 0.02;
        for _ in 0..n {
            let q = Quat::from_rotation_y(k.rng.signed() * 0.25) * Quat::from_rotation_z(k.rng.signed() * 0.04);
            let h = k.rng.range(0.012, 0.022);
            let (w, d) = (k.rng.range(0.20, 0.30), k.rng.range(0.24, 0.38));
            let j1 = k.rng_y();
            block(k, mat::SCHIST, v3(x + j1, y + h, 0.0), q, v3(w, h, d));
            y += 2.0 * h + 0.002;
        }
    }
}
fn sand_heap(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    let p = k.put(shape::ROCK, mat::SAND, v3(0.0, g + 0.05, 0.0), Quat::IDENTITY, v3(1.15, 0.62, 1.0));
    p.p0 = 0.12;
    let a = v3(0.35, g + 0.42, 0.25);
    k.rod(mat::WOOD, a, a + v3(0.35, 1.05, 0.3), 0.016);
    k.bxr(mat::RUST, a - v3(0.03, 0.10, 0.03), along(v3(0.35, 1.05, 0.3)), v3(0.11, 0.14, 0.003));
}
fn tarpaulin(k: &mut Kit, t: &Terrain) {
    cordwood(k, t);
    let g = gy(k, t, 0.0, 0.0);
    let c = [BLUE, GREEN, BLACK][k.rng.below(3)];
    for i in 0..6 {
        let x = -1.25 + 0.5 * i as f32;
        for s in [-1.0f32, 1.0] {
            let q = Quat::from_rotation_x(s * (0.30 + 0.1 * k.rng_unit())) * Quat::from_rotation_z(k.rng.signed() * 0.05);
            let p = k.put(shape::BOX, mat::SIGNAL, v3(x, g + 1.19, s * 0.28), q, v3(0.26, 0.004, 0.33));
            p.p1 = 0.05;
            *p = p.tint((c as f32 + 0.5) / 8.0);
        }
    }
}
fn den(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    let top = v3(0.0, g + 1.75, 0.0);
    for i in 0..34 {
        let a = 0.55 + (TAU - 1.1) * i as f32 / 33.0;
        let r = k.rng.range(1.1, 1.4);
        let (x, z) = (cos(a) * r, sin(a) * r);
        let y = gy(k, t, x, z);
        let e = v3(k.rng.signed() * 0.15, k.rng.range(0.0, 0.45), k.rng.signed() * 0.15) + v3(-cos(a), 0.0, -sin(a)) * 0.15;
        let rr = k.rng.range(0.010, 0.030);
        pole(k, v3(x, y - 0.03, z), top + e, rr);
    }
}
fn swing(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    for x in [-1.1f32, 1.1] {
        for z in [-0.75f32, 0.75] {
            pole(k, v3(x * 1.1, g - 0.2, z), v3(x, g + 2.25, 0.0), 0.05);
        }
    }
    pole(k, v3(-1.35, g + 2.25, 0.0), v3(1.35, g + 2.25, 0.0), 0.055);
    let q = Quat::from_rotation_y(0.15);
    for s in [-1.0f32, 1.0] {
        k.rod(mat::STRAW, v3(s * 0.22, g + 2.22, 0.0), v3(s * 0.21, g + 0.46, 0.10), 0.008);
    }
    k.bxr(mat::OLD_WOOD, v3(0.0, g + 0.45, 0.10), q, v3(0.25, 0.013, 0.09)).p1 = 0.004;
}
fn fire_ring(k: &mut Kit, t: &Terrain) {
    let m = local(k, t);
    for i in 0..11 {
        let a = i as f32 / 11.0 * TAU;
        let (x, z) = (cos(a) * 0.48, sin(a) * 0.48);
        let s = k.rng.range(0.09, 0.15);
        let y = gy(k, t, x, z) + s * 0.4;
        boulder(k, m, v3(x, y, z), v3(s, s * 0.75, s * 0.85));
    }
    for i in 0..9 {
        let a = i as f32 * 1.7;
        let (x, z) = (cos(a) * 0.22 * k.rng.f(), sin(a) * 0.22);
        let y = gy(k, t, x, z) + 0.05;
        let d = v3(cos(a * 1.3), 0.16 * k.rng.signed(), sin(a * 1.3)) * 0.19;
        let p = k.rod(mat::CHARCOAL, v3(x, y, z) - d, v3(x, y, z) + d, 0.022);
        p.p0 = 0.7;
    }
}
fn nest_box(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    pole(k, v3(0.0, g - 0.3, 0.0), v3(0.03, g + 2.6, 0.0), 0.05);
    let c = v3(0.02, g + 2.35, 0.13);
    k.bx(mat::OLD_WOOD, c, v3(0.075, 0.125, 0.075));
    k.bxr(mat::OLD_WOOD, c + v3(0.0, 0.14, 0.015), Quat::from_rotation_x(0.2), v3(0.095, 0.009, 0.11));
    let q = Quat::from_rotation_x(FRAC_PI_2);
    k.put(shape::CYL, mat::SIGNAL, c + v3(0.0, 0.05, 0.0755), q, v3(0.017, 0.0008, 0.017)).p0 = 1.0;
    let l = k.out.parts.last_mut().unwrap();
    *l = l.tint((BLACK as f32 + 0.5) / 8.0);
}
fn walking_stick(k: &mut Kit, t: &Terrain) {
    let m = local(k, t);
    let g = gy(k, t, 0.0, 0.0);
    boulder(k, m, v3(0.0, g + 0.12, 0.0), v3(0.32, 0.26, 0.26));
    k.rod(mat::WOOD, v3(0.42, g, 0.18), v3(0.02, g + 1.02, -0.04), 0.012);
}
fn lost_cap(k: &mut Kit, t: &Terrain) {
    let top = stake(k, t, 0.0, 0.0, 0.8, 0.03);
    let p = k.pot(mat::CLOTH, 5.0, top - Vec3::Y * 0.03, 0.10, 0.12);
    *p = p.tint(0.55);
    let p = k.bxr(mat::CLOTH, top + v3(0.0, 0.02, 0.12), Quat::from_rotation_x(0.2), v3(0.075, 0.004, 0.05));
    *p = p.tint(0.55);
}

// ---- Animals and stones ----

fn ant_hill(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    let p = k.put(shape::ROCK, mat::EARTH, v3(0.0, g + 0.05, 0.0), Quat::IDENTITY, v3(0.72, 0.52, 0.66));
    p.p0 = 0.10;
    for _ in 0..620 {
        // Thatched with needles, leaf stalks and twigs.
        let a = k.rng.f() * TAU;
        let u = k.rng.f().sqrt();
        let y = g + 0.05 + 0.50 * (1.0 - u * u).max(0.0).sqrt();
        let c = v3(cos(a) * 0.70 * u, y, sin(a) * 0.64 * u);
        let d = v3(k.rng.signed() + cos(a) * 0.4, -0.35, k.rng.signed() + sin(a) * 0.4).normalize_or(Vec3::X);
        let l = k.rng.range(0.015, 0.055);
        k.put(shape::CYL, mat::OLD_WOOD, c, along(d), v3(0.0014, l, 0.0014)).p0 = 0.8;
    }
}
fn sett(k: &mut Kit, t: &Terrain) {
    for (i, (x, z)) in [(-1.1f32, 0.0f32), (0.7, -0.5), (0.9, 1.0)].into_iter().enumerate() {
        let g = gy(k, t, x, z);
        // A dark mouth, wider than high, and the spoil thrown in front.
        signal(k, v3(x, g + 0.10, z), Quat::from_rotation_x(-0.5), v3(0.15, 0.10, 0.02), BLACK);
        for j in 0..7 {
            let a = PI * j as f32 / 6.0;
            let c = v3(x + cos(a) * 0.23, g + 0.05 + sin(a) * 0.17, z - 0.02);
            k.put(shape::ROCK, mat::EARTH, c, Quat::IDENTITY, v3(0.10, 0.09, 0.12)).p0 = 0.5;
        }
        let zz = z + 0.65;
        let y = gy(k, t, x, zz);
        k.put(shape::ROCK, mat::EARTH, v3(x, y - 0.04, zz), Quat::IDENTITY, v3(0.52, 0.20, 0.46)).p0 = 0.35;
        if i == 0 {
            for _ in 0..30 {
                let c = v3(x + k.rng.signed() * 0.4, y + 0.10, zz + k.rng.signed() * 0.35);
                let d = v3(k.rng.signed(), 0.1, k.rng.signed());
                k.straw(c, d);
            }
        }
    }
}
fn wallow(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    let p = k.put(shape::CYL, mat::MUD, v3(0.0, g + 0.012, 0.0), Quat::IDENTITY, v3(1.05, 0.02, 0.75));
    p.p0 = 1.0;
    for i in 0..26 {
        let a = i as f32 / 26.0 * TAU;
        let w = 0.92 + 0.12 * k.rng.signed();
        let (x, z) = (cos(a) * 1.15 * w, sin(a) * 0.85 * w);
        let y = gy(k, t, x, z);
        let s = k.rng.range(0.12, 0.26);
        k.put(shape::ROCK, mat::MUD, v3(x, y - 0.02, z), Quat::from_rotation_y(a), v3(s, 0.075, s * 0.8)).p0 = 0.4;
    }
    water(k, v3(0.1, g + 0.036, 0.05), 0.42, 0.26);
}
fn rubbing_post(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    log_(k, v3(0.0, g - 0.3, 0.0), v3(0.06, g + 1.3, 0.0), 0.12);
    let p = k.put(shape::CYL, mat::MUD, v3(0.02, g + 0.40, 0.0), Quat::IDENTITY, v3(0.126, 0.27, 0.126));
    p.p0 = 1.0;
    for _ in 0..40 {
        // Bristles caught in the bark.
        let a = k.rng.f() * TAU;
        let c = v3(0.02 + cos(a) * 0.128, g + k.rng.range(0.2, 0.75), sin(a) * 0.128);
        let d = v3(cos(a), k.rng.signed(), sin(a));
        k.rod(mat::CHARCOAL, c, c + d * 0.03, 0.0006);
    }
}
fn feathers(k: &mut Kit, t: &Terrain) {
    for _ in 0..34 {
        let a = k.rng.f() * TAU;
        let d = 0.42 * k.rng.f().sqrt();
        let (x, z) = (cos(a) * d, sin(a) * d);
        let y = gy(k, t, x, z) + 0.014;
        let q = any(k, 0.4);
        let l = k.rng.range(0.018, 0.055);
        let c = if k.rng.chance(0.6) { WHITE } else { BLUE };
        signal(k, v3(x, y, z), q, v3(l, 0.0006, l * 0.24), c);
    }
}
/// An orb web between two dead stems, heavy with the morning mist.
fn web(k: &mut Kit, t: &Terrain) {
    let (a, b) = (gy(k, t, -0.33, 0.0), gy(k, t, 0.33, 0.0));
    let c = v3(0.0, (a + b) * 0.5 + 0.82, 0.0);
    for (x, g) in [(-0.33f32, a), (0.33, b)] {
        let (l1, l2) = (k.rng.signed() * 0.05, k.rng.signed() * 0.07);
        let mid = v3(x * 0.98, g + 0.65, l1);
        k.rod(mat::OLD_WOOD, v3(x * 1.1, g - 0.1, 0.0), mid, 0.0055);
        k.rod(mat::OLD_WOOD, mid, v3(x * 0.90, g + 1.28, l2), 0.0035);
        for j in 0..5 {
            let y = 0.35 + 0.18 * j as f32;
            let s = if k.rng.chance(0.5) { 1.0 } else { -1.0 };
            let e = v3(x * 1.0 + x.signum() * 0.10, g + y + 0.10, s * k.rng.range(0.05, 0.16));
            k.rod(mat::OLD_WOOD, v3(x, g + y, l1 * 0.6), e, 0.0018);
        }
    }
    let n = 17;
    let spoke = |j: usize, r: f32| {
        let an = j as f32 / n as f32 * TAU + 0.10 * sin(j as f32 * 7.0);
        // Threads sag a little under the dew.
        c + v3(cos(an) * r, sin(an) * r * 1.06 - 0.05 * r * r, 0.010 * sin(an * 2.0))
    };
    for j in 0..n {
        let an = j as f32 / n as f32 * TAU;
        let out = 0.31 / cos(an).abs().max(0.80);
        k.rod(mat::BONE, c, spoke(j, out), 0.00035);
    }
    let rings = 15;
    for q in 0..rings {
        let r = 0.045 + 0.0145 * q as f32;
        for j in 0..n {
            let (p, e) = (spoke(j, r + 0.0145 * j as f32 / n as f32), spoke((j + 1) % n, r + 0.0145 * (j + 1) as f32 / n as f32));
            let m = (p + e) * 0.5 - Vec3::Y * 0.0018;
            k.rod(mat::BONE, p, m, 0.00028);
            k.rod(mat::BONE, m, e, 0.00028);
            if k.rng.chance(0.75) {
                let d = p.lerp(e, k.rng.f());
                let s = k.rng.range(0.0006, 0.0013);
                k.put(shape::ROCK, mat::BOTTLE, d, Quat::IDENTITY, v3(s, s, s)).p0 = 0.0;
            }
        }
    }
    // The garden spider waits head down at the hub.
    for (o, s) in [(v3(0.0, 0.006, 0.006), v3(0.0055, 0.0075, 0.0055)), (v3(0.0, -0.004, 0.005), v3(0.003, 0.0038, 0.003))] {
        k.put(shape::ROCK, mat::RUST, c + o, Quat::IDENTITY, s).p0 = 0.1;
    }
    for j in 0..8 {
        let s = if j < 4 { 1.0f32 } else { -1.0 };
        let an = (j % 4) as f32 * 0.62 - 0.95;
        let knee = c + v3(s * 0.009 * cos(an), 0.009 * sin(an), 0.011);
        k.rod(mat::RUST, c + v3(0.0, -0.001, 0.005), knee, 0.0005);
        k.rod(mat::RUST, knee, c + v3(s * 0.019 * cos(an), 0.019 * sin(an), 0.001), 0.0004);
    }
}
fn antler(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0) + 0.03;
    let mut a = v3(-0.12, g, 0.0);
    for (b, r) in [(v3(-0.03, g + 0.03, 0.02), 0.013f32), (v3(0.05, g + 0.045, 0.0), 0.011), (v3(0.13, g + 0.03, -0.03), 0.008)] {
        k.rod(mat::BONE, a, b, r);
        a = b;
    }
    k.rod(mat::BONE, v3(0.03, g + 0.04, 0.0), v3(0.06, g + 0.05, 0.08), 0.006);
    k.rod(mat::BONE, v3(0.07, g + 0.04, -0.01), v3(0.09, g + 0.09, -0.08), 0.006);
}
fn cones(k: &mut Kit, t: &Terrain) {
    let m = local(k, t);
    let g = gy(k, t, 0.0, 0.0);
    boulder(k, m, v3(0.0, g + 0.08, 0.0), v3(0.30, 0.17, 0.25));
    for i in 0..13 {
        let a = i as f32 * 2.4;
        let d = 0.10 + 0.03 * i as f32;
        let (x, z) = (cos(a) * d, sin(a) * d);
        let y = if d < 0.2 { g + 0.24 } else { gy(k, t, x, z) + 0.012 };
        let q = any(k, 1.3);
        k.put(shape::LATHE, mat::BARK, v3(x, y, z), q, v3(0.009, 0.026, 0.009)).p0 = 0.0;
        for _ in 0..5 {
            let c = v3(x + k.rng.signed() * 0.05, y - 0.006, z + k.rng.signed() * 0.05);
            let q = any(k, 0.5);
            k.put(shape::BOX, mat::BARK, c, q, v3(0.007, 0.0012, 0.005));
        }
    }
}
fn molehills(k: &mut Kit, t: &Terrain) {
    for _ in 0..6 {
        let (x, z) = (k.rng.signed() * 1.3, k.rng.signed() * 1.3);
        let s = k.rng.range(0.16, 0.30);
        let y = gy(k, t, x, z);
        k.put(shape::ROCK, mat::EARTH, v3(x, y + 0.02, z), Quat::IDENTITY, v3(s, s * 0.62, s * 0.95)).p0 = 0.50;
        for _ in 0..70 {
            let a = k.rng.f() * TAU;
            let d = s * k.rng.range(0.4, 1.3);
            let (cx, cz) = (x + cos(a) * d, z + sin(a) * d);
            let c = v3(cx, gy(k, t, cx, cz) + 0.008 + (s * 0.5 * (1.0 - d / s / 1.3)).max(0.0), cz);
            let r = k.rng.range(0.006, 0.020);
            k.put(shape::ROCK, mat::EARTH, c, Quat::IDENTITY, v3(r, r * 0.8, r)).p0 = 0.6;
        }
    }
}
fn field_stones(k: &mut Kit, t: &Terrain) {
    let m = local(k, t);
    for _ in 0..75 {
        let a = k.rng.f() * TAU;
        let d = 1.0 * k.rng.f().sqrt();
        let (x, z) = (cos(a) * d, sin(a) * d);
        let s = k.rng.range(0.07, 0.24);
        let y = gy(k, t, x, z) + 0.45 * (1.0 - d * d) * k.rng.f();
        boulder(k, m, v3(x, y, z), v3(s * 1.2, s * 0.65, s));
    }
}
fn split_boulder(k: &mut Kit, t: &Terrain) {
    let m = local(k, t);
    let g = gy(k, t, 0.0, 0.0);
    let h = k.rng.range(0.6, 1.0);
    boulder(k, m, v3(-0.52, g + 0.15, 0.0), v3(0.55, h, 0.85));
    boulder(k, m, v3(0.58, g + 0.10, 0.08), v3(0.50, h * 0.85, 0.80));
    rubble(k, t, 14, Vec2::ZERO, 1.5, (0.05, 0.16));
    k.solid(v3(-0.4, g, 0.0), v3(0.4, g, 0.0), 0.7, h);
}
fn menhir(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    let q = Quat::from_rotation_z(k.rng.signed() * 0.10) * Quat::from_rotation_x(k.rng.signed() * 0.08);
    let p = k.put(shape::ROCK, mat::LIMESTONE, v3(0.0, g + 0.75, 0.0), q, v3(0.42, 1.15, 0.24));
    p.p0 = 0.35;
    p.p1 = 0.7;
    k.solid(v3(0.0, g, 0.0), v3(0.0, g, 0.0), 0.4, 1.8);
}
fn dolmen(k: &mut Kit, t: &Terrain) {
    let g = gy(k, t, 0.0, 0.0);
    let slab = |k: &mut Kit, p: Vec3, q: Quat, h: Vec3| {
        let s = k.put(shape::ROCK, mat::LIMESTONE, p, q, h);
        s.p0 = 0.30;
        s.p1 = 0.85;
    };
    slab(k, v3(-0.68, g + 0.42, 0.0), Quat::from_rotation_z(-0.06), v3(0.17, 0.78, 1.25));
    slab(k, v3(0.72, g + 0.40, 0.1), Quat::from_rotation_z(0.05), v3(0.18, 0.78, 1.15));
    slab(k, v3(0.0, g + 0.35, -1.0), Quat::IDENTITY, v3(0.58, 0.68, 0.15));
    slab(k, v3(0.02, g + 1.28, 0.0), Quat::from_rotation_x(0.05), v3(1.35, 0.20, 1.65));
    rubble(k, t, 70, Vec2::ZERO, 2.6, (0.08, 0.28));
    k.solid(v3(-0.68, g, -1.0), v3(-0.68, g, 1.0), 0.2, 1.4);
    k.solid(v3(0.72, g, -1.0), v3(0.72, g, 1.0), 0.2, 1.4);
}

impl Kit<'_> {
    /// Small jitter around zero, for things laid by hand.
    fn rng_y(&mut self) -> f32 {
        self.rng.signed() * 0.02
    }
    fn rng_unit(&mut self) -> f32 {
        self.rng.f()
    }
    fn rng_len(&mut self) -> f32 {
        self.rng.range(0.15, 0.26)
    }
}

// ---- Placement ----

struct Site<'a> {
    t: &'a Terrain,
    maps: &'a Maps,
    centre: Vec2,
    lots: &'a [Lot],
}

impl Site<'_> {
    /// Everything this spot has to offer.
    fn offers(&self, p: Vec2, way: Option<Way>) -> u32 {
        let i = self.t.h.index(p);
        let mut o = 0;
        let d = p.distance(self.centre);
        // The wood does not exist yet when things are placed: read where it will be.
        let wild = self.maps.parcel[i][0] == land::WILD;
        let dry = self.t.lime.d[i] > 0.55 && self.t.depth.d[i] < 0.35;
        o |= if wild && !dry && d > 45.0 { WOOD } else { OPEN };
        if d < 75.0 {
            o |= YARD;
        }
        if d > 190.0 {
            o |= FAR;
        }
        if (0.8..7.0).contains(&self.t.water_dist.d[i]) || self.t.seep.d[i] > 0.4 {
            o |= WET;
        }
        o |= if self.t.lime.d[i] > 0.5 { LIME } else { ACID };
        if matches!(self.maps.parcel[i][0], land::PASTURE | land::HAY) {
            o |= FARM;
        }
        if self.t.h.slope(p) < 0.13 {
            o |= EVEN;
        }
        match way {
            Some(Way::Road | Way::Track) => o |= WIDE,
            Some(Way::Trail | Way::Sunken) => o |= FOOT,
            _ => {}
        }
        o
    }
    /// Room for a disc of radius `r` off the path, on ground that can hold it.
    fn room(&self, p: Vec2, r: f32, taken: &[(Vec2, f32)], gap: f32) -> bool {
        self.room_on(p, r, taken, gap, 0.62 - 0.05 * r)
    }
    fn room_on(&self, p: Vec2, r: f32, taken: &[(Vec2, f32)], gap: f32, steep: f32) -> bool {
        if p.abs().max_element() > crate::terrain::HALF - 12.0 {
            return false;
        }
        let ok = |q: Vec2| {
            let i = self.t.h.index(q);
            self.maps.path.d[i] > 0.05
                && self.t.water_dist.d[i] > 0.4
                && self.t.rock.d[i] < 0.45
                && self.t.h.slope(q) < steep.max(0.22)
        };
        (0..8).all(|k| {
            let a = k as f32 * FRAC_PI_4;
            ok(p + Vec2::new(cos(a), sin(a)) * r)
        }) && ok(p)
            && taken.iter().all(|(q, s)| q.distance(p) > r + s + gap)
            && self.lots.iter().all(|l| {
                let e = l.to_local(p).abs() - l.half;
                e.max(Vec2::ZERO).length() > r + 0.3
            })
    }
}

/// Things that are one rigid piece.
const LAID: &[&str] =
    &["water tank on wheels", "horse rake", "field roller", "rusty plough", "wooden rake", "shed antler", "kennel", "rabbit hutch", "broken sickle"];

/// Puts one thing of the catalogue at a place, facing `front`.
pub fn put(out: &mut Out, t: &Terrain, kind: usize, at: Vec2, front: Vec2, seed: u64) {
    let yaw = front.x.atan2(front.y);
    let mut o = v3(at.x, t.height(at), at.y);
    let mut r = Quat::from_rotation_y(yaw);
    if LAID.contains(&THINGS[kind].name) {
        // Built in one piece, it leans with the ground and settles into it a little.
        let e = 0.6;
        let d = |u: Vec2| (t.height(at + u * e) - t.height(at - u * e)) / (2.0 * e);
        let n = v3(-d(Vec2::X), 1.0, -d(Vec2::Y)).normalize();
        r = Quat::from_rotation_arc(Vec3::Y, n) * r;
        o.y -= 0.035;
    }
    let mut k = Kit { out, rng: Rng::new(seed, 1200 + kind as u64), o, r };
    (THINGS[kind].build)(&mut k, t);
}

/// Parts that hang in the air: tied to the ground neither directly nor through their neighbours.
pub fn loose(parts: &[Part], t: &Terrain) -> Vec<usize> {
    let boxes: Vec<(Vec3, Vec3)> = parts
        .iter()
        .map(|p| {
            let m = glam::Mat3::from_quat(Quat::from_array(p.rot.map(|x| x as f32 / 32767.0)).normalize());
            let e = (m.x_axis * p.half[0]).abs() + (m.y_axis * p.half[1]).abs() + (m.z_axis * p.half[2]).abs() + 0.012;
            let c = Vec3::from_array(p.pos);
            (c - e, c + e)
        })
        .collect();
    let mut held: Vec<bool> = boxes
        .iter()
        .map(|(a, b)| {
            let c = (*a + *b) * 0.5;
            [(c.x, c.z), (a.x, a.z), (a.x, b.z), (b.x, a.z), (b.x, b.z)].iter().any(|q| a.y < t.height(Vec2::new(q.0, q.1)))
        })
        .collect();
    let mut order: Vec<usize> = (0..parts.len()).collect();
    order.sort_by(|a, b| boxes[*a].0.x.total_cmp(&boxes[*b].0.x));
    let mut ties = vec![vec![]; parts.len()];
    for (n, &i) in order.iter().enumerate() {
        for &j in &order[n + 1..] {
            if boxes[j].0.x > boxes[i].1.x {
                break;
            }
            if boxes[i].0.cmple(boxes[j].1).all() && boxes[j].0.cmple(boxes[i].1).all() {
                ties[i].push(j);
                ties[j].push(i);
            }
        }
    }
    let mut next: Vec<usize> = (0..parts.len()).filter(|&i| held[i]).collect();
    while let Some(i) = next.pop() {
        for &j in &ties[i] {
            if !std::mem::replace(&mut held[j], true) {
                next.push(j);
            }
        }
    }
    (0..parts.len()).filter(|&i| !held[i]).collect()
}

/// Every kind of thing set down in this valley that has loose parts, with their share.
pub fn floating(found: &[Found], t: &Terrain) -> Vec<(&'static str, Vec2, usize, usize)> {
    found
        .iter()
        .filter_map(|f| {
            let mut out = Out::default();
            put(&mut out, t, f.kind, f.at, f.front, f.seed);
            let n = loose(&out.parts, t).len();
            (n > 0).then(|| (THINGS[f.kind].name, f.at, n, out.parts.len()))
        })
        .collect()
}

/// Where along the walk a thing shows best to somebody who looks ahead, if it does: large enough in
/// the picture, and not behind the lie of the land. `onekm loop` checks it on real images.
fn shows(parts: &[Part], at: Vec2, walk: &[Vec2], t: &Terrain, least: f32) -> Option<(usize, f32)> {
    const FRAME: f32 = 2.38; // what a lens 60 degrees high frames at one metre, m2
    let mut best = (least, None);
    for k in 0..walk.len().saturating_sub(5) {
        let d = walk[k].distance(at);
        if !(2.0..14.0).contains(&d) {
            continue;
        }
        let eye = v3(walk[k].x, t.height(walk[k]) + 1.62, walk[k].y);
        let ahead = (v3(walk[k + 5].x, t.height(walk[k + 5]) + 1.05, walk[k + 5].y) - eye).normalize_or(Vec3::X);
        let mut share = 0.0;
        for p in parts {
            let c = Vec3::from_array(p.pos);
            let to = c - eye;
            let far = to.length().max(1.0);
            if ahead.dot(to) < 0.75 * far {
                continue;
            }
            if (1..8).any(|i| { let q = eye + to * (i as f32 / 8.5); q.y < t.height(Vec2::new(q.x, q.z)) }) {
                continue;
            }
            let [x, y, z] = p.half;
            // The mean outline of a box is a quarter of its surface.
            share += 2.0 * (x * y + y * z + z * x) / (far * far * FRAME);
        }
        if share > best.0 {
            best = (share, Some(k));
        }
    }
    best.1.map(|k| (k, best.0))
}

/// Large on paper, but the eye passes over them.
const FAINT: &[&str] = &["spider's web", "plucked feathers", "chestnut basket", "axe head in a stump", "spent cartridges", "boar wallow", "badger sett", "hunting sign", "old bottles"];

/// Where along the walk each find shows, and the ruined tower.
pub fn shown(found: &[Found], along: &[Vec2], ruin: Vec2, t: &Terrain) -> Vec<usize> {
    let mut at: Vec<usize> = found
        .iter()
        .filter(|f| !FAINT.contains(&THINGS[f.kind].name))
        .filter_map(|f| {
            let mut own = Out::default();
            put(&mut own, t, f.kind, f.at, f.front, f.seed);
            shows(&own.parts, f.at, along, t, 0.003).map(|x| x.0)
        })
        .collect();
    at.extend((0..along.len()).filter(|k| along[*k].distance(ruin) < 13.0).take(1));
    at
}

/// Walks every path and sets down something worth stopping for, a new kind each time as
/// long as there are any left; then fills the yards and the fields.
pub fn furnish(seed: u64, plan: &Plan, t: &Terrain, maps: &Maps, out: &mut Out) -> Vec<Found> {
    let mut rng = Rng::new(seed, 170);
    let site = Site { t, maps, centre: plan.centre, lots: &plan.lots };
    let mut found: Vec<Found> = vec![];
    let mut taken: Vec<(Vec2, f32)> = vec![(plan.centre, plan.square), (plan.ruin, 8.0)];
    taken.extend(plan.bridges.iter().map(|b| ((b.a + b.b) * 0.5, b.a.distance(b.b) * 0.5)));
    taken.extend(plan.bounds.iter().map(|b| ((b.a + b.b) * 0.5, 1.4)));
    let mut used = vec![0u32; THINGS.len()];
    let by = |n: &str| THINGS.iter().position(|x| x.name == n).unwrap();
    let mut drop = |out: &mut Out, taken: &mut Vec<(Vec2, f32)>, used: &mut Vec<u32>, kind: usize, at: Vec2, front: Vec2, seed: u64| {
        // On ground too broken for it, part of a thing would hang in the air: leave the spot bare.
        let mut trial = Out::default();
        put(&mut trial, t, kind, at, front, seed);
        if !loose(&trial.parts, t).is_empty() {
            return false;
        }
        put(out, t, kind, at, front, seed);
        taken.push((at, THINGS[kind].r));
        used[kind] += 1;
        found.push(Found { kind, at, front, r: THINGS[kind].r, seed });
        true
    };
    let pick = |rng: &mut Rng, used: &[u32], offers: u32| -> Option<usize> {
        let w: Vec<f32> = THINGS
            .iter()
            .zip(used)
            .map(|(x, n)| {
                if x.site & !offers != 0 {
                    return 0.0;
                }
                // What asks for a rare site should get it when it comes.
                x.rate * (1.0 + 0.8 * x.site.count_ones() as f32) * pow(0.06, *n as f32)
            })
            .collect();
        let sum: f32 = w.iter().sum();
        if sum <= 0.0 {
            return None;
        }
        let mut x = rng.f() * sum;
        w.iter().position(|v| {
            x -= v;
            x <= 0.0 && *v > 0.0
        })
    };
    // The landing at the end of the track is where the timber waits.
    for (j, name) in ["timber stack", "timber stack", "brash pile"].into_iter().enumerate() {
        let kind = by(name);
        for a in 0..60 {
            let d = Vec2::new(cos(a as f32 * 2.4 + j as f32), sin(a as f32 * 2.4 + j as f32));
            let p = plan.landing + d * (5.0 + 0.25 * a as f32);
            if site.room(p, THINGS[kind].r * 0.9, &taken, 0.3) {
                if drop(out, &mut taken, &mut used, kind, p, d.perp(), rng.u32() as u64) {
                    break;
                }
            }
        }
    }
    let mut order: Vec<&Path> = plan.paths.iter().collect();
    order.sort_by_key(|p| !p.looped);
    for path in order {
        // The loop offers something every fifty metres or so; elsewhere surprises are rarer.
        let gap = match path.kind {
            _ if path.looped => (32.0, 48.0),
            Way::Lost => (28.0, 50.0),
            Way::Run => (70.0, 150.0),
            _ => (70.0, 130.0),
        };
        let mut left = rng.range(8.0, 25.0);
        let mut tried = 0;
        for k in 1..path.pts.len().saturating_sub(2) {
            left -= path.pts[k].distance(path.pts[k - 1]);
            if left > 0.0 {
                continue;
            }
            let dir = (path.pts[k + 1] - path.pts[k - 1]).normalize_or(Vec2::X);
            let p = path.pts[k];
            if taken.iter().any(|(q, r)| q.distance(p) < r + 12.0) && !path.looped {
                left = 10.0;
                continue;
            }
            let mut done = false;
            for _ in 0..24 {
                let side = dir.perp() * if rng.chance(0.5) { 1.0 } else { -1.0 };
                let near = p + side * (path.half + 1.5);
                let Some(kind) = pick(&mut rng, &used, site.offers(near, Some(path.kind))) else { continue };
                let r = THINGS[kind].r;
                // On a steep flank only small things stand, but the walk must not go silent.
                let flank = path.looped && tried > 1 && r < 0.8;
                let away = path.half + r + 0.25 + rng.range(0.0, 1.4) + if r > 2.0 { rng.range(0.0, 2.5) } else { 0.0 };
                let at = p + side * away;
                if site.room(at, r, &taken, 0.6) || flank && site.room_on(at, r, &taken, 0.4, 1.1) {
                    drop(out, &mut taken, &mut used, kind, at, -side, rng.u32() as u64);
                    done = true;
                    break;
                }
            }
            tried = if done { 0 } else { tried + 1 };
            left = if done { rng.range(gap.0, gap.1) } else { 4.0 };
        }
    }
    // Yards: each house keeps a few things close by.
    for l in &plan.lots {
        let n = if l.centre.distance(plan.centre) < 120.0 { 2 + rng.below(4) } else { 1 };
        for _ in 0..n * 10 {
            if used.iter().sum::<u32>() > 900 {
                break;
            }
            let a = rng.f() * TAU;
            let d = Vec2::new(cos(a), sin(a));
            let at = l.centre + d * (l.half.length() + rng.range(1.0, 7.0));
            let offers = (site.offers(at, None) | YARD) & !(WOOD | FAR | FOOT);
            let Some(kind) = pick(&mut rng, &used, offers) else { continue };
            if THINGS[kind].site & (YARD | FARM) == 0 && rng.chance(0.8) {
                continue;
            }
            if site.room(at, THINGS[kind].r, &taken, 0.5) && rng.chance(0.35) {
                let seed = rng.u32() as u64;
                if THINGS[kind].name == "heap of sand" && matches!(maps.parcel[t.h.index(at)][0], land::PASTURE | land::HAY) {
                    continue;
                }
                drop(out, &mut taken, &mut used, kind, at, d, seed);
            }
        }
    }
    // Fields.
    for _ in 0..900 {
        let p = Vec2::new(rng.range(-470.0, 470.0), rng.range(-470.0, 470.0));
        let i = t.h.index(p);
        if !matches!(maps.parcel[i][0], land::PASTURE | land::HAY) || rng.chance(0.86) {
            continue;
        }
        let Some(kind) = pick(&mut rng, &used, site.offers(p, None) & !(YARD | FOOT)) else { continue };
        if site.room(p, THINGS[kind].r, &taken, 6.0) {
            let a = rng.f() * TAU;
            let seed = rng.u32() as u64;
            // Building sand is tipped by a house, not in the middle of the hay.
            if THINGS[kind].name != "heap of sand" {
                drop(out, &mut taken, &mut used, kind, p, Vec2::new(cos(a), sin(a)), seed);
            }
        }
    }
    // Where the loop is still silent for long, because the ground is steep or because what was
    // meant to stand there would have hung in the air, something smaller finds its place.
    let mut rng2 = Rng::new(seed, 174);
    let walk: Vec<(&Path, usize)> = plan.paths.iter().filter(|p| p.looped).flat_map(|p| (0..p.pts.len()).map(move |k| (p, k))).collect();
    let mut gone = vec![0.0f32; walk.len()];
    for i in 1..walk.len() {
        gone[i] = gone[i - 1] + walk[i].0.pts[walk[i].1].distance(walk[i - 1].0.pts[walk[i - 1].1]);
    }
    // Where along the walk each thing shows.
    let along: Vec<Vec2> = walk.iter().map(|(p, k)| p.pts[*k]).collect();
    let mut heard = shown(&found, &along, plan.ruin, t);
    heard.extend([0, walk.len().saturating_sub(1)]);
    for _ in 0..4 {
        heard.sort_unstable();
        for w in heard.clone().windows(2) {
            let (a, b) = (gone[w[0]], gone[w[1]]);
            let n = ((b - a) / 34.0) as i32;
            for j in 1..=n {
                let goal = a + (b - a) * j as f32 / (n + 1) as f32;
                for tried in 0..420 {
                    let d = goal + rng2.signed() * (4.0 + 0.04 * tried as f32);
                    let (path, k) = walk[gone.partition_point(|g| *g < d).min(walk.len() - 1)];
                    if k == 0 || k + 1 >= path.pts.len() {
                        continue;
                    }
                    let side = (path.pts[k + 1] - path.pts[k - 1]).normalize_or(Vec2::X).perp() * if rng2.chance(0.5) { 1.0 } else { -1.0 };
                    let p = path.pts[k];
                    let Some(kind) = pick(&mut rng2, &used, site.offers(p + side * (path.half + 1.5), Some(path.kind))) else { continue };
                    let r = THINGS[kind].r;
                    let at = p + side * (path.half + r + 0.25 + rng2.range(0.0, 1.0 + 0.007 * tried as f32));
                    // A post or a marker is driven into the verge itself, however steep the bank behind it.
                    let post = r < 0.55 && tried > 150;
                    let at = if post { p + side * (path.half + 0.15 + 0.5 * r) } else { at };
                    let steep = if post { 3.0 } else if r < 0.55 { 0.9 + 0.004 * tried as f32 } else if r < 0.9 { 0.9 + 0.002 * tried as f32 } else { 0.62 - 0.05 * r };
                    let seed = rng2.u32() as u64;
                    if FAINT.contains(&THINGS[kind].name) || !site.room_on(at, r, &taken, 0.4, steep) {
                        continue;
                    }
                    let mut trial = Out::default();
                    put(&mut trial, t, kind, at, -side, seed);
                    let Some((from, _)) = shows(&trial.parts, at, &along, t, if tried < 250 { 0.010 } else { 0.005 }) else { continue };
                    if !loose(&trial.parts, t).is_empty() {
                        continue;
                    }
                    put(out, t, kind, at, -side, seed);
                    taken.push((at, r));
                    used[kind] += 1;
                    found.push(Found { kind, at, front: -side, r, seed });
                    heard.push(from);
                    break;
                }
            }
        }
    }
    // Between two banks nothing fits but a marker driven into the verge.
    let marks = ["waymark post", "milestone", "boundary stone"].map(by);
    let mut lost = vec![];
    for _ in 0..16 {
        heard.sort_unstable();
        let Some(w) = heard.windows(2).filter(|w| gone[w[1]] - gone[w[0]] > 42.0 && !lost.contains(&w[0])).max_by(|v, w| (gone[v[1]] - gone[v[0]]).total_cmp(&(gone[w[1]] - gone[w[0]]))) else { break };
        let (a, b) = (gone[w[0]], gone[w[1]]);
        let mut spots: Vec<usize> = (w[0] + 1..w[1]).filter(|&i| walk[i].1 > 0 && walk[i].1 + 1 < walk[i].0.pts.len()).collect();
        spots.sort_by(|i, j| (gone[*i] - (a + b) * 0.5).abs().total_cmp(&(gone[*j] - (a + b) * 0.5).abs()));
        let mut best: Option<(f32, usize, usize, Vec2, Vec2, u64)> = None;
        for &i in spots.iter().take(40) {
            let (path, k) = walk[i];
            for s in [-1.0, 1.0] {
                let side = (path.pts[k + 1] - path.pts[k - 1]).normalize_or(Vec2::X).perp() * s;
                let at = path.pts[k] + side * (path.half + 0.33);
                let seed = rng2.u32() as u64;
                if !site.room_on(at, 0.15, &taken, 0.1, 9.0) {
                    continue;
                }
                for kind in marks {
                    let mut trial = Out::default();
                    put(&mut trial, t, kind, at, -side, seed);
                    let Some((from, share)) = shows(&trial.parts, at, &along, t, 0.003) else { continue };
                    let worth = share / (1 + used[kind]) as f32;
                    if loose(&trial.parts, t).is_empty() && best.is_none_or(|b| worth > b.0) {
                        best = Some((worth, from, kind, at, -side, seed));
                    }
                }
            }
        }
        let Some((_, from, kind, at, front, seed)) = best else {
            lost.push(w[0]);
            continue;
        };
        put(out, t, kind, at, front, seed);
        taken.push((at, THINGS[kind].r));
        used[kind] += 1;
        found.push(Found { kind, at, front, r: THINGS[kind].r, seed });
        heard.push(from);
    }
    // Walls hold the banks of the old lanes, whole here, fallen there.
    for path in plan.paths.iter().filter(|p| matches!(p.kind, Way::Sunken | Way::Lost)) {
        let s = rng.u32();
        for side in [-1.0f32, 1.0] {
            let mut k = 2;
            while k + 5 < path.pts.len() {
                let (a, b) = (path.pts[k], path.pts[k + 3]);
                k += 3;
                let want = noise(s ^ side.to_bits(), a.x / 21.0, a.y / 21.0);
                let n = (b - a).normalize_or(Vec2::X).perp() * side * (path.half + 0.75);
                if want < -0.12 || !site.wall_ok(a + n, b + n, &taken) {
                    continue;
                }
                let keep = if path.kind == Way::Lost { 0.30 + 0.35 * sat(want) } else { 0.62 + 0.8 * sat(want) };
                let mid = (a + b) * 0.5;
                let mut kit = Kit { out, rng: Rng::new(rng.u32() as u64, 1300), o: v3(mid.x, t.height(mid), mid.y), r: Quat::IDENTITY };
                dry_wall(&mut kit, t, a + n - mid, b + n - mid, 0.85, 0.5, keep.min(1.0));
            }
        }
    }
    steps(seed, plan, t, out);
    found
}

/// Where a footpath climbs hard, logs and flat stones hold the ground; on tracks a slanting
/// log throws the rain out.
fn steps(seed: u64, plan: &Plan, t: &Terrain, out: &mut Out) {
    let mut rng = Rng::new(seed, 171);
    for path in plan.paths.iter().filter(|p| matches!(p.kind, Way::Trail | Way::Sunken | Way::Track)) {
        let s = rng.u32();
        let mut left = 0.0;
        for (k, w) in path.pts.windows(3).enumerate() {
            let (p, l) = (w[1], w[1].distance(w[0]));
            let grade = (t.height(w[2]) - t.height(w[0])) / w[2].distance(w[0]).max(0.1);
            left -= l;
            // Square to the way as people walk it, not to its last wiggle.
            let u = (path.pts[(k + 5).min(path.pts.len() - 1)] - path.pts[k.saturating_sub(3)]).normalize_or(Vec2::X);
            if left > 0.0 || p.abs().max_element() > crate::terrain::HALF - 8.0 || t.water_dist.d[t.h.index(p)] < 1.5 {
                continue;
            }
            let trail = path.kind == Way::Trail;
            if trail && (grade.abs() < 0.17 || noise(s, p.x / 28.0, p.y / 28.0) < -0.1) {
                continue;
            }
            if !trail && (grade.abs() < 0.10 || rng.chance(0.5)) {
                left = 25.0;
                continue;
            }
            let mut kit = Kit { out, rng: Rng::new(rng.u32() as u64, 1301), o: v3(p.x, t.height(p), p.y), r: Quat::IDENTITY };
            let k = &mut kit;
            let slant = if trail { k.rng.signed() * 0.09 } else { 0.55 };
            let d = u.perp().rotate(Vec2::new(cos(slant), sin(slant)));
            let half = path.half + 0.22;
            let (a, b) = (d * half, -d * half);
            let stone = trail && noise(s ^ 7, p.x / 45.0, p.y / 45.0) > 0.0;
            if stone {
                let m = local(k, t);
                let n = 2 + k.rng.below(2);
                for i in 0..n {
                    let c = a.lerp(b, (i as f32 + 0.5) / n as f32);
                    let y = gy(k, t, c.x, c.y);
                    let q = Quat::from_rotation_y((-d.y).atan2(d.x) + k.rng.signed() * 0.15) * Quat::from_rotation_x(k.rng.signed() * 0.05);
                    let h = k.rng.range(0.05, 0.09);
                    block(k, m, v3(c.x, y + 0.015, c.y), q, v3(half / n as f32 * 0.97, h, 0.17));
                }
            } else {
                let r = k.rng.range(0.045, 0.075);
                let (ya, yb) = (gy(k, t, a.x, a.y), gy(k, t, b.x, b.y));
                log_(k, v3(a.x, ya + r * 0.35, a.y), v3(b.x, yb + r * 0.35, b.y), r);
                if trail {
                    let low = -u * grade.signum() * (r + 0.025);
                    for e in [0.2f32, 0.8] {
                        let c = a.lerp(b, e) + low;
                        let y = gy(k, t, c.x, c.y);
                        k.beam(mat::OLD_WOOD, v3(c.x, y - 0.25, c.y), v3(c.x, y + r * 1.5, c.y), 0.04, 0.04);
                    }
                }
            }
            left = if trail { rng.range(0.7, 1.5) } else { 30.0 };
        }
    }
}

/// Roots laid bare where feet and water have worn the ground away beside a trunk: steps on
/// the footpaths, a lattice on the banks of the sunken lanes.
pub fn bare_roots(seed: u64, t: &Terrain, paths: &[Path], trees: &[crate::world::Tree], out: &mut Vec<Part>) {
    use crate::trees::Form;
    let mut rng = Rng::new(seed, 174);
    let grown = |tree: &crate::world::Tree| tree.alive() && tree.form != Form::Bush && tree.bole >= 0.13;
    let mut done = std::collections::HashSet::new();
    for path in paths.iter().filter(|p| matches!(p.kind, Way::Sunken | Way::Trail | Way::Lost)) {
        let reach = path.half + if path.kind == Way::Trail { 1.8 } else { 3.4 };
        for (id, tree) in trees.iter().enumerate() {
            if !grown(tree) {
                continue;
            }
            let c = Vec2::new(tree.pos.x, tree.pos.z);
            let Some(q) = path.pts.iter().min_by(|a, b| a.distance_squared(c).total_cmp(&b.distance_squared(c))) else { continue };
            if q.distance(c) > reach || !done.insert(id) {
                continue;
            }
            let toward = (*q - c).to_angle();
            for _ in 0..2 + rng.below(3) {
                let a = toward + 0.9 * rng.signed();
                root(t, &mut rng, tree, a, out);
            }
        }
    }
    // Where the litter does not hold, the slope wears down between the roots.
    for (id, tree) in trees.iter().enumerate() {
        let c = Vec2::new(tree.pos.x, tree.pos.z);
        if !grown(tree) || c.abs().max_element() > crate::terrain::HALF - 6.0 || done.contains(&id) {
            continue;
        }
        let g = t.h.gradient(c);
        let bare = 1.0 - crate::world::holds(g.length());
        for _ in 0..(5.0 * bare * rng.f() + 0.6 * bare) as usize {
            // Mostly across the slope and down it.
            let a = (-g).to_angle() + 1.9 * rng.signed();
            root(t, &mut rng, tree, a, out);
        }
    }
}

/// One root that leaves the foot of a tree toward `a`, half in the ground.
fn root(t: &Terrain, rng: &mut Rng, tree: &crate::world::Tree, mut a: f32, out: &mut Vec<Part>) {
    let c = Vec2::new(tree.pos.x, tree.pos.z);
    let mut r = (tree.bole * rng.range(0.14, 0.30)).min(rng.range(0.035, 0.075));
    let mut p = c + Vec2::from_angle(a) * tree.bole * 0.9;
    let (phase, wave) = (rng.f() * TAU, rng.range(3.0, 6.0));
    let long = rng.range(1.2, 3.6);
    let (mut gone, mut turn) = (0.0, 0.0);
    // Half sunk near the trunk, it dives and comes back up on the way.
    let at = |p: Vec2, r: f32, gone: f32| v3(p.x, t.height(p) + r * (0.15 + 0.55 * sin(phase + gone * wave * 0.6)), p.y);
    let mut last = at(p, r, 0.0);
    while gone < long && r > 0.006 {
        let step = 0.10 + 1.4 * r;
        turn = 0.6 * turn + 0.12 * rng.signed();
        a += turn;
        gone += step;
        p += Vec2::from_angle(a) * step;
        let thin = r * (1.0 - 0.9 * step / long.max(1.0));
        let next = at(p, thin, gone);
        let d = next - last;
        let part = Part::new(shape::CYL, mat::BARK, (last + next) * 0.5, Quat::from_rotation_arc(Vec3::Y, d.normalize()), v3(r, d.length() * 0.52, r), rng.u32());
        // The second number marks a root: its joints are bark, not sawn ends.
        out.push(part.p(thin / r, 0.001));
        (last, r) = (next, thin);
    }
}

/// Ground turned over by boar looking for acorns and grubs, a few beds along each game trail.
pub fn rootings(seed: u64, t: &Terrain, maps: &Maps, paths: &[Path], out: &mut Vec<Part>) -> usize {
    let mut rng = Rng::new(seed, 175);
    let mut n = 0;
    for path in paths.iter().filter(|p| p.kind == Way::Run) {
        let mut left = rng.range(15.0, 50.0);
        for w in path.pts.windows(2) {
            left -= w[0].distance(w[1]);
            let i = t.h.index(w[0]);
            if left > 0.0 || t.rock.d[i] > 0.3 || t.water_dist.d[i] < 2.0 {
                continue;
            }
            left = rng.range(45.0, 110.0);
            n += 1;
            let side = (w[1] - w[0]).normalize_or(Vec2::X).perp() * if rng.chance(0.5) { 1.0 } else { -1.0 };
            for _ in 0..1 + rng.below(4) {
                // One furrow of the snout: a trench, and what it threw to the sides.
                let from = w[0] + side * rng.range(0.6, 3.2) + side.perp() * 2.2 * rng.signed();
                let dir = Vec2::from_angle(rng.f() * TAU);
                let long = rng.range(0.4, 1.5);
                for _ in 0..(long * 34.0) as u32 {
                    let across = rng.signed();
                    let p = from + dir * long * rng.f() + dir.perp() * across.signum() * (0.10 + 0.24 * across.abs());
                    if maps.path.d[t.h.index(p)] < -0.2 {
                        continue;
                    }
                    let s = 0.018 + 0.075 * rng.f().powi(3);
                    let q = Quat::from_euler(glam::EulerRot::XYZ, rng.f() * TAU, rng.f() * TAU, 0.0);
                    let h = v3(s, s * rng.range(0.45, 0.9), s * rng.range(0.6, 1.0));
                    out.push(Part::new(shape::ROCK, mat::EARTH, v3(p.x, t.height(p) + 0.35 * s, p.y), q, h, rng.u32()).p(0.45, 0.0));
                }
            }
        }
    }
    n
}

/// Shelves of bracket fungus, tier on tier, on standing dead wood and old stumps.
pub fn brackets(seed: u64, paths: &[Path], trees: &[crate::world::Tree], out: &mut Vec<Part>) {
    use crate::trees::Form;
    let mut rng = Rng::new(seed, 173);
    for t in trees.iter().filter(|t| matches!(t.form, Form::Snag | Form::Stump | Form::Veteran) && t.bole > 0.08) {
        if t.pos.abs().max_element() > crate::terrain::HALF || !rng.chance(if t.form == Form::Veteran { 0.05 } else { 0.22 }) {
            continue;
        }
        let near = paths.iter().any(|p| p.pts.iter().step_by(8).any(|q| q.distance_squared(Vec2::new(t.pos.x, t.pos.z)) < 400.0));
        if !near && rng.chance(0.8) {
            continue;
        }
        let bole = crate::trees::bole(&t.spec());
        let side = rng.f() * TAU;
        let top = if t.form == Form::Stump { t.height * 0.9 } else { rng.range(0.8, 3.6) };
        let pale = rng.chance(0.4);
        for _ in 0..3 + rng.below(9) {
            let h = 0.10 + top * rng.f();
            let a = side + 0.8 * rng.signed();
            let Some((mid, r)) = t.on_bole(&bole, h) else { continue };
            let d = Vec3::new(cos(a), 0.0, sin(a));
            let s = rng.range(0.025, 0.105) * if pale { 0.7 } else { 1.0 };
            let c = mid + d * (r * 0.98 + s * 0.10);
            let q = Quat::from_rotation_y(-a) * Quat::from_rotation_z(0.10 * rng.signed() - 0.06);
            let m = if pale { mat::BONE } else { mat::OLD_WOOD };
            out.push(Part::new(shape::ROCK, m, c, q, Vec3::new(s, s * 0.30, s * 1.25), rng.u32()).p(0.22, 0.0).tint(rng.f()));
            out.push(Part::new(shape::ROCK, mat::BONE, c - Vec3::Y * s * 0.13, q, Vec3::new(s * 0.98, s * 0.17, s * 1.2), rng.u32()).p(0.1, 0.0));
        }
    }
}

/// White and red strokes on trunks beside the waymarked paths, always facing the walker.
pub fn blazes(seed: u64, paths: &[Path], trees: &[crate::world::Tree], out: &mut Vec<Part>) -> usize {
    use crate::trees::Form;
    let mut rng = Rng::new(seed, 172);
    let mut n = 0;
    for path in paths.iter().filter(|p| p.kind == Way::Trail || p.looped) {
        let near: Vec<&crate::world::Tree> = trees
            .iter()
            .filter(|t| t.alive() && matches!(t.form, Form::Forest | Form::Open | Form::Veteran) && t.bole > 0.09)
            .filter(|t| {
                let p = Vec2::new(t.pos.x, t.pos.z);
                path.pts.iter().step_by(4).any(|q| q.distance_squared(p) < 40.0)
            })
            .collect();
        let mut left = 12.0;
        for w in path.pts.windows(4) {
            left -= w[0].distance(w[1]);
            if left > 0.0 {
                continue;
            }
            let from = w[0];
            let u = (w[3] - w[0]).normalize_or(Vec2::X);
            let ahead = from + u * 6.0;
            let Some(t) = near.iter().filter(|t| Vec2::new(t.pos.x, t.pos.z).distance(ahead) < 3.6).min_by(|a, b| {
                Vec2::new(a.pos.x, a.pos.z).distance(ahead).total_cmp(&Vec2::new(b.pos.x, b.pos.z).distance(ahead))
            }) else {
                continue;
            };
            let h = 1.45 + 0.2 * rng.signed();
            let Some((c, r)) = t.on_bole(&crate::trees::bole(&t.spec()), h) else { continue };
            let to = from - Vec2::new(c.x, c.z);
            let yaw = to.x.atan2(to.y);
            for (dy, col) in [(0.0f32, WHITE), (-0.055, RED)] {
                for j in -2i32..=2 {
                    let a = yaw + j as f32 * (0.024 / r);
                    let q = Quat::from_rotation_y(a);
                    let p = c + q * Vec3::new(0.0, dy, r - 0.012) + Vec3::Y * 0.004 * rng.signed();
                    let hh = Vec3::new(0.0125, 0.024 + 0.002 * rng.signed(), 0.022);
                    out.push(Part::new(shape::BOX, mat::SIGNAL, p, q, hh, rng.u32()).tint((col as f32 + 0.5) / 8.0));
                }
            }
            n += 1;
            left = rng.range(45.0, 95.0);
        }
    }
    n
}

impl Site<'_> {
    fn wall_ok(&self, a: Vec2, b: Vec2, taken: &[(Vec2, f32)]) -> bool {
        [a, (a + b) * 0.5, b].iter().all(|q| {
            let i = self.t.h.index(*q);
            q.abs().max_element() < crate::terrain::HALF - 8.0
                && self.maps.path.d[i] > 0.2
                && self.t.water_dist.d[i] > 0.8
                && self.t.rock.d[i] < 0.5
                && taken.iter().all(|(p, r)| p.distance(*q) > r + 0.4)
                && self.lots.iter().all(|l| (l.to_local(*q).abs() - l.half).max(Vec2::ZERO).length() > 1.0)
        })
    }
}

crate::stored!(Found { kind, at, front, r, seed });
