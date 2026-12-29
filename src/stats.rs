//! Counts of what the generator can make and of what stands in one world.

use crate::build::things::THINGS;
use crate::flora::WOODS;
use crate::trees::Form;
use crate::undergrowth::{Class, HERBS};
use crate::ways::Way;
use crate::world::World;
use glam::Vec2;

/// Things of the outside made by the older builders rather than by the catalogue.
const OLDER: [&str; 24] = [
    "dry-stone wall", "rail fence", "hedge", "barbed fence", "gate", "stone arch bridge", "plank footbridge",
    "clapper bridge", "stepping stones", "paved ford", "village fountain", "long bench", "cart", "straw bales",
    "leaning tools", "barrel", "wooden bucket", "stacked firewood", "flower pots", "lantern", "mill wheel",
    "ruined tower", "trail blaze", "log steps",
];
/// Ground materials blended by `soil_surface` and `leaf_floor`.
const GROUNDS: [&str; 22] = [
    "humus", "bare brown earth", "trodden schist path", "trodden limestone path", "mud", "puddled rut", "stony path",
    "river gravel", "schist scree", "limestone scree", "bedrock", "tilled earth", "paving", "moss carpet",
    "pasture turf", "dry causse turf", "hay stubble", "broadleaf litter, fresh", "broadleaf litter, old",
    "conifer needles", "wet litter in hollows", "thatch of dead grass",
];
const ROCKS: [&str; 5] = ["schist", "gneiss", "limestone", "river cobbles", "scree"];

fn row(what: &str, n: usize, goal: usize) {
    println!("{what:<34} {n:>7}   goal {goal:>4}   {}", if n >= goal { "ok" } else { "MISSING" });
}

/// What a walker can discover: the objects of the catalogue and the ruined tower.
pub fn loop_sites(w: &World) -> Vec<(glam::Vec2, f32, &'static str)> {
    let mut sites: Vec<_> = w.found.iter().map(|f| (f.at, f.r, THINGS[f.kind].name)).collect();
    sites.extend(w.places.get("ruin").map(|p| (glam::Vec2::new(p.look.x, p.look.z), 8.0, "ruined tower")));
    sites
}

/// Distances along the loop between one discovery and the next, by geometry alone: large enough
/// to be noticed and at most a few steps from the path. `onekm loop` measures what is truly seen.
pub fn loop_gaps(w: &World) -> Vec<f32> {
    let pts: Vec<glam::Vec2> = w.paths.iter().filter(|p| p.looped).flat_map(|p| p.pts.iter().copied()).collect();
    let mut sites = loop_sites(w);
    sites.retain(|s| s.1 >= crate::build::things::NOTICED);
    let mut seen = vec![false; sites.len()];
    let (mut gone, mut last, mut gaps) = (0.0, 0.0, vec![]);
    for k in 1..pts.len() {
        gone += pts[k].distance(pts[k - 1]);
        for ((at, r, _), s) in sites.iter().zip(&mut seen) {
            if !*s && at.distance(pts[k]) - r < crate::build::things::NEAR_PATH {
                *s = true;
                gaps.push(gone - last);
                last = gone;
            }
        }
    }
    gaps.push(gone - last);
    gaps
}

/// How steep the woods are over 2 m, what a foot feels, and over 20 m, the hillside itself; and how
/// far the ground stands from the mean of the ring 4 m around it, which is what reads as a bump.
/// Rock, banks and path sides are left out: their shape has a cause.
pub fn slopes(w: &World) {
    let t = &w.terrain;
    let wood: Vec<Vec2> = (0..t.h.d.len())
        .step_by(7)
        .filter(|&i| w.maps.canopy.d[i] > 0.35 && w.maps.path.d[i] > 4.0 && t.water_dist.d[i] > 6.0 && t.rock.d[i] < 0.2)
        .map(|i| t.h.pos(i))
        .filter(|p| p.abs().max_element() < crate::terrain::HALF - 12.0)
        .collect();
    let steep = |e: f32| -> Vec<f32> {
        wood.iter()
            .map(|p| {
                let d = |a: Vec2| t.height(*p + a * e) - t.height(*p - a * e);
                (Vec2::new(d(Vec2::X), d(Vec2::Y)).length() / (2.0 * e)).atan().to_degrees()
            })
            .collect()
    };
    let bump: Vec<f32> = wood
        .iter()
        .map(|p| {
            let ring = (0..12).map(|k| t.height(*p + Vec2::from_angle(k as f32 * 0.5236) * 4.0)).sum::<f32>() / 12.0;
            100.0 * (t.height(*p) - ring).abs()
        })
        .collect();
    println!("Ground of the woods, {} points        median    75 %    90 %    99 %", wood.len());
    for (name, mut v) in [("slope over 2 m, degrees", steep(1.0)), ("slope over 20 m, degrees", steep(10.0)), ("bump over 8 m, cm", bump)] {
        v.sort_by(f32::total_cmp);
        let q = |x: f32| v[((v.len() - 1) as f32 * x) as usize];
        println!("  {name:<32} {:>7.1} {:>7.1} {:>7.1} {:>7.1}", q(0.5), q(0.75), q(0.9), q(0.99));
    }
}

pub fn print(w: &World) {
    let count = |f: &dyn Fn(Class) -> bool| HERBS.iter().filter(|h| f(h.class)).count();
    println!("What the generator knows");
    row("woody species", WOODS.len() - 1, 18);
    row("low plants", count(&|c| matches!(c, Class::Fern | Class::Shrub | Class::Herb | Class::Grass)), 50);
    row("  of which ferns", count(&|c| c == Class::Fern), 5);
    row("fungi, mosses and lichens", count(&|c| matches!(c, Class::Fungus | Class::Moss | Class::Lichen)), 25);
    row("grounds and litters", GROUNDS.len(), 20);
    row("rocks", ROCKS.len(), 5);
    row("outdoor objects", THINGS.len() + OLDER.len(), 100);

    println!("\nWorld of seed {}", w.seed);
    let km = |f: &dyn Fn(&crate::ways::Path) -> bool| {
        w.paths.iter().filter(|p| f(p)).map(|p| p.length()).sum::<f32>() / 1000.0
    };
    println!("{:<34} {:>7.2} km", "paths in use", km(&|p| !matches!(p.kind, Way::Lost | Way::Run)));
    for k in [Way::Road, Way::Track, Way::Sunken, Way::Trail, Way::Lost, Way::Run] {
        println!("  {:<32} {:>7.2} km", format!("{k:?}").to_lowercase(), km(&|p| p.kind == k));
    }
    println!("  {:<32} {:>7.2} km", "loop", km(&|p| p.looped));
    let gaps = loop_gaps(w);
    println!(
        "  {:<32} {:>7}      one every {:.0} m, widest gap {:.0} m",
        "finds along the loop",
        gaps.len() - 1,
        gaps.iter().sum::<f32>() / (gaps.len() - 1).max(1) as f32,
        gaps.iter().copied().fold(0.0, f32::max)
    );
    let loose = crate::build::things::floating(&w.found, &w.terrain);
    println!("  {:<32} {:>7}", "objects with loose parts", loose.len());
    for (name, at, n, all) in &loose {
        println!("    {name} at {:.0} {:.0}: {n} of {all} parts", at.x, at.y);
    }
    slopes(w);
    let n = w.maps.parcel.len();
    let share = |f: &dyn Fn(usize) -> bool| 100.0 * (0..n).filter(|&i| f(i)).count() as f32 / n as f32;
    use crate::world::land;
    let man = |i: usize| w.maps.parcel[i][0] == land::VILLAGE || w.maps.path.d[i] < 0.6 || w.terrain.water_dist.d[i] < 0.0;
    let farm = |i: usize| !man(i) && w.maps.parcel[i][0] != land::WILD;
    println!("{:<34} {:>7.1} %", "under trees", share(&|i| !man(i) && !farm(i) && w.maps.canopy.d[i] > 0.35));
    println!("{:<34} {:>7.1} %", "glades, heath, rock", share(&|i| !man(i) && !farm(i) && w.maps.canopy.d[i] <= 0.35));
    println!("{:<34} {:>7.1} %", "meadows, orchards, gardens", share(&farm));
    println!("{:<34} {:>7.1} %", "hamlet, paths, water", share(&man));

    let big = w.trees.iter().filter(|t| t.scale > 2.2).count();
    println!("\nTrees standing: {}, of which {big} are drawn from a model less than half their size", w.trees.len());
    if big > 0 {
        let mut n = std::collections::BTreeMap::new();
        for t in w.trees.iter().filter(|t| t.scale > 2.2) {
            *n.entry((t.species, format!("{:?}", t.form))).or_insert(0) += 1;
        }
        println!("  {n:?}");
    }
    for (k, s) in WOODS.iter().enumerate().take(crate::flora::IVY) {
        let of = |f: &dyn Fn(Form) -> bool| w.trees.iter().filter(|t| t.species as usize == k && f(t.form)).count();
        println!(
            "  {:<20} {:<24} {:>7}  coppice {:>5}  veteran {:>4}  dead {:>5}",
            s.name,
            s.latin,
            of(&|_| true),
            of(&|f| f == Form::Coppice),
            of(&|f| f == Form::Veteran),
            of(&|f| matches!(f, Form::Snag | Form::Fallen | Form::Stump)),
        );
    }
    println!("\nLow plants, fungi and debris: {} kinds in {} stages", HERBS.len(), crate::undergrowth::buckets());
    for h in HERBS {
        println!("  {:<8} {}", format!("{:?}", h.class).to_lowercase(), h.name);
    }
    println!("\nObjects set down: {}", w.found.len());
    for (k, x) in THINGS.iter().enumerate() {
        println!("  {:<30} {:>3}", x.name, w.found.iter().filter(|f| f.kind == k).count());
    }
}
