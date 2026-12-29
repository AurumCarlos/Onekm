//! What must hold for every valley.
use crate::plan::{self, Plan};
use crate::terrain::{self, Terrain};
use crate::trees::grow_library;
use crate::ways::{self, Way};
use crate::world::{Maps, World};
use glam::Vec2;

fn valley(seed: u64) -> (Terrain, Maps, Plan) {
    let mut t = terrain::generate(seed);
    let mut m = Maps::new(&t.h);
    let p = plan::make(seed, &mut t, &mut m);
    (t, m, p)
}

fn check_valley(seed: u64) {
    let (t, maps, p) = valley(seed);
    assert!(t.h.d.iter().all(|h| h.is_finite()), "seed {seed}: broken relief");
    for s in &t.streams {
        assert!(s.level.windows(2).all(|w| w[1] <= w[0] + 1e-3), "seed {seed}: water flows uphill");
    }
    let n = p.lots.len();
    assert!((12..=20).contains(&n), "seed {seed}: {n} buildings");
    let open = p.lots.iter().filter(|l| l.open).count();
    assert!(open >= 5, "seed {seed}: {open} open interiors");
    assert!(!p.bridges.is_empty(), "seed {seed}: no bridge");
    // Paths: enough of them, a two-kilometre walk, and no dead end that leads nowhere.
    let kept = |w: &ways::Path| !matches!(w.kind, Way::Lost | Way::Run);
    let total: f32 = p.paths.iter().filter(|w| kept(w)).map(|w| w.length()).sum();
    assert!(total >= 6000.0, "seed {seed}: only {total:.0} m of paths");
    let walk: f32 = p.paths.iter().filter(|w| w.looped).map(|w| w.length()).sum();
    assert!((1700.0..=2300.0).contains(&walk), "seed {seed}: the loop is {walk:.0} m long");
    for (i, w) in p.paths.iter().enumerate().filter(|(_, w)| kept(w)) {
        for e in [w.pts[0], *w.pts.last().unwrap()] {
            let on = |q: &Vec2| q.distance(e) < 9.0;
            let joins = p.paths.iter().enumerate().any(|(k, o)| k != i && kept(o) && o.pts.iter().any(on));
            let edge = e.abs().max_element() > terrain::HALF - 9.0;
            let site = p.lots.iter().any(|l| l.centre.distance(e) < 22.0) || p.ruin.distance(e) < 22.0 || p.landing.distance(e) < 9.0;
            let field = maps.parcel[t.h.index(e)][0] != 0;
            assert!(joins || edge || site || field, "seed {seed}: path {i} ({:?}) ends nowhere at {e}", w.kind);
        }
    }
    for (i, a) in p.lots.iter().enumerate() {
        assert!(
            a.kind == plan::Kind::Mill || t.water_dist.d[t.h.index(a.centre)] > 0.0,
            "seed {seed}: building {i} stands in the water"
        );
        for b in &p.lots[..i] {
            assert!(a.to_local(b.centre).abs().cmpgt(a.half).any(), "seed {seed}: two buildings on one spot");
        }
        // Every house is within reach of a street.
        let d = p.paths.iter().flat_map(|q| &q.pts).map(|q| q.distance(a.centre)).fold(f32::MAX, f32::min);
        assert!(d < 40.0, "seed {seed}: building {i} is {d:.0} m from any path");
    }
}

#[test]
fn valleys_1_to_2_are_sound() {
    (1..=2).for_each(check_valley);
}

#[test]
fn valleys_3_to_4_are_sound() {
    (3..=4).for_each(check_valley);
}

#[test]
fn valleys_5_to_6_are_sound() {
    (5..=6).for_each(check_valley);
}

#[test]
fn valleys_7_to_8_are_sound() {
    (7..=8).for_each(check_valley);
}

#[test]
fn seeds_give_different_valleys() {
    let (a, b) = (terrain::generate(1), terrain::generate(2));
    let d = a.h.d.iter().zip(&b.h.d).map(|(x, y)| (x - y).abs()).sum::<f32>() / a.h.d.len() as f32;
    assert!(d > 5.0, "mean difference {d} m");
}

/// Same seed, same world, whatever the number of threads.
#[test]
fn generation_is_deterministic() {
    let lib = grow_library();
    let a = World::generate(1, &lib);
    let pool = rayon::ThreadPoolBuilder::new().num_threads(2).build().unwrap();
    let b = pool.install(|| World::generate(1, &grow_library()));
    assert_eq!(a.hash, b.hash);
    assert_eq!(a.parts.len(), b.parts.len());
    // The two-kilometre walk never goes silent for long.
    let gaps = crate::stats::loop_gaps(&a);
    assert!(gaps.len() > 35 && gaps.iter().all(|g| *g < 70.0), "finds along the loop: {gaps:.0?}");
}

#[test]
fn walls_stop_the_walker() {
    let lib = grow_library();
    let w = World::generate(1, &lib);
    assert!(!w.solids.is_empty());
    // Nothing hangs in the air: every part is tied to the ground, if only through others.
    let loose = crate::build::things::floating(&w.found, &w.terrain);
    assert!(loose.is_empty(), "{loose:?}");
    // Walking a straight line through the village never ends inside a wall twice in a row.
    let mut p = Vec2::ZERO;
    for _ in 0..400 {
        let next = p + Vec2::new(0.04, 0.02);
        let feet = w.footing(next, w.ground(next));
        let q = w.collide(next, feet);
        assert!(q.is_finite() && q.distance(next) < 3.0);
        p = q;
    }
}

/// What comes back from the disk is what was generated, down to the last byte.
#[test]
fn the_cache_changes_nothing() {
    use crate::cache::Store;
    let lib = grow_library();
    let w = World::generate(4, &lib);
    let (mut a, mut b) = (vec![], vec![]);
    w.put(&mut a);
    let back = World::get(&mut &a[..]).expect("readable");
    back.put(&mut b);
    assert!(a == b && back.digest() == w.hash, "the cached world differs");
    assert!(World::get(&mut &a[..a.len() / 2]).is_none(), "half a file was accepted");
    let s = w.trees[1000].spec();
    let (mut a, mut b) = (vec![], vec![]);
    let m = crate::trees::grow(&s);
    m.put(&mut a);
    crate::trees::Mesh::get(&mut &a[..]).unwrap().put(&mut b);
    assert!(a == b && m.verts.len() > 10);
}

/// What the first metres must keep: litter gone from steep ground and gathered below it, no dead
/// tree on its own in a meadow, stone roofs.
#[test]
fn litter_dead_wood_and_roofs_make_sense() {
    use crate::world::{holds, land, mat};
    let w = World::generate(2, &grow_library());
    let t = &w.terrain;
    let (mut steep, mut gentle) = ((0.0, 0), (0.0, 0));
    for (i, l) in w.maps.litter.iter().enumerate() {
        let p = t.h.pos(i);
        if w.maps.canopy.d[i] < 0.5 || w.maps.parcel[i][0] != land::WILD || p.abs().max_element() > terrain::HALF - 4.0 {
            continue;
        }
        let s = t.h.gradient(p).length();
        let to = if s > 0.95 { &mut steep } else if s < 0.5 { &mut gentle } else { continue };
        to.0 += l[2] as f32 + l[3] as f32;
        to.1 += 1;
    }
    let (steep, gentle) = (steep.0 / steep.1.max(1) as f32, gentle.0 / gentle.1.max(1) as f32);
    assert!(steep < 0.35 * gentle, "litter on steep ground {steep:.0}, on gentle ground {gentle:.0}");
    assert!(holds(0.5) == 1.0 && holds(0.95) == 0.0);

    let dead = w.trees.iter().filter(|t| !t.alive()).count();
    let alone = crate::world::lonely_dead(&w.trees).iter().filter(|x| **x).count();
    assert!(alone * 200 < dead, "{alone} of {dead} dead trees stand or lie alone");

    let of = |m: u32| w.parts.iter().filter(|p| p.shape_mat >> 8 & 0xff == m).count();
    let (clay, stone) = (of(mat::TERRACOTTA), of(mat::SLATE));
    assert!(clay * 4 < stone, "{clay} clay tiles for {stone} stone ones");
}
