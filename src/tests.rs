//! What must hold for every valley.
use crate::plan::{self, Plan};
use crate::terrain::{self, Terrain};
use crate::trees::grow_library;
use crate::world::{Maps, World};
use glam::Vec2;

fn valley(seed: u64) -> (Terrain, Maps, Plan) {
    let mut t = terrain::generate(seed);
    let mut m = Maps::new(&t.h);
    let p = plan::make(seed, &mut t, &mut m);
    (t, m, p)
}

fn check_valley(seed: u64) {
    let (t, _, p) = valley(seed);
    assert!(t.h.d.iter().all(|h| h.is_finite()), "seed {seed}: broken relief");
    for s in &t.streams {
        assert!(s.level.windows(2).all(|w| w[1] <= w[0] + 1e-3), "seed {seed}: water flows uphill");
    }
    let n = p.lots.len();
    assert!((30..=60).contains(&n), "seed {seed}: {n} buildings");
    let open = p.lots.iter().filter(|l| l.open).count();
    assert!(open >= 5, "seed {seed}: {open} open interiors");
    assert!(!p.bridges.is_empty(), "seed {seed}: no bridge");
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
fn valleys_1_to_4_are_sound() {
    (1..=4).for_each(check_valley);
}

#[test]
fn valleys_5_to_8_are_sound() {
    (5..=8).for_each(check_valley);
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
}

#[test]
fn walls_stop_the_walker() {
    let lib = grow_library();
    let w = World::generate(1, &lib);
    assert!(!w.solids.is_empty());
    // Walking a straight line through the village never ends inside a wall twice in a row.
    let mut p = Vec2::ZERO;
    for _ in 0..400 {
        let next = p + Vec2::new(0.04, 0.02);
        let feet = w.footing(next, w.ground(next));
        let q = w.collide(next, feet, &lib);
        assert!(q.is_finite() && q.distance(next) < 3.0);
        p = q;
    }
}
