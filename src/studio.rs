//! One element on plain ground, once in the sun and once under trees. Nothing here is a special
//! version: walls, rocks, trees and water come from the functions that build the valley.

use crate::flora::{self, WOODS};
use crate::gfx::Camera;
use crate::plan::{Boundary, Fence};
use crate::terrain::{Stream, Terrain};
use crate::trees::{self, Form, Library};
use crate::util::*;
use crate::world::{Maps, Part, Tree, World, mat, shape};
use anyhow::{Result, bail};
use glam::{Quat, Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, TAU};

/// The two stands: open ground, and the middle of a grove.
pub const SUN: Vec2 = Vec2::new(-60.0, 0.0);
pub const SHADE: Vec2 = Vec2::new(60.0, 0.0);

pub const HELP: &str = "wall_schist, wall_lime, cliff, stream, pond, floor, tree:<species>[:<form>], trunk:<species>, \
branch:<species>, moss, plants (one of each, on a grid), stones, slope:<degrees>, clay (with its path traced twin), row (forest edge from afar). Species and forms by the start of their name, e.g. tree:oak:open";

fn species(name: &str) -> Result<usize> {
    let n = name.to_lowercase();
    WOODS
        .iter()
        .position(|w| w.name.to_lowercase().split(' ').any(|p| p.starts_with(&n)))
        .ok_or_else(|| anyhow::anyhow!("unknown species `{name}`"))
}
fn form(name: &str) -> Result<Form> {
    use Form::*;
    [Forest, Open, Coppice, Veteran, Sapling, Snag, Fallen, Stump, Bush]
        .into_iter()
        .find(|f| format!("{f:?}").to_lowercase().starts_with(&name.to_lowercase()))
        .ok_or_else(|| anyhow::anyhow!("unknown form `{name}`"))
}

/// The element alone in its world, and the cameras that look at it.
pub fn scene(seed: u64, what: &str, lib: &Library) -> Result<(World, Vec<(String, Camera)>)> {
    let mut it = what.split(':');
    let kind = it.next().unwrap_or("");
    let args: Vec<&str> = it.collect();
    let s = mix64(seed) as u32;
    let mut rng = Rng::new(seed, 900);
    let file = what.replace(':', "_");
    let lime = matches!(kind, "wall_lime" | "cliff");
    let bump = move |p: Vec2| 0.10 * noise(s, p.x / 6.0, p.y / 6.0) + 0.25 * noise(s ^ 1, p.x / 23.0, p.y / 23.0);
    let mut streams = vec![];
    if matches!(kind, "stream" | "pond") {
        for at in [SUN, SHADE] {
            let bend = |x: f32| if kind == "stream" { 1.2 * sin(x / 4.0) } else { 0.0 };
            let pts: Vec<Vec2> = (0..40).map(|k| k as f32 - 20.0).map(|x| at + Vec2::new(x, bend(x))).collect();
            let level = (0..40).map(|k| if kind == "stream" { -0.35 - 0.03 * k as f32 } else { -0.6 }).collect();
            let half = (0..40).map(|k| if kind == "stream" { 0.8 } else { 0.6 + 3.0 * smooth(16.0, 4.0, (k as f32 - 20.0).abs()) }).collect();
            streams.push(Stream { pts, level, half });
        }
    }
    let flat = |_: Vec2| 0.0;
    // `slope:<degrees>`: the same litter on a plane that dips along z.
    let dip = if kind == "slope" { args.first().and_then(|a| a.parse::<f32>().ok()).unwrap_or(30.0).to_radians() } else { 0.0 };
    let tilted = move |p: Vec2| -p.y * sin(dip) / cos(dip) * smooth(30.0, 14.0, p.y.abs());
    let bump: &dyn Fn(Vec2) -> f32 = if kind == "clay" { &flat } else if kind == "slope" { &tilted } else { &bump };
    let t = if kind == "cliff" { Terrain::ledge(s) } else { Terrain::plain(s, lime, streams, bump) };
    let mut maps = Maps::new(&t.h);
    let mut parts = vec![];
    let mut trees: Vec<Tree> = vec![];
    let mut cams = vec![];
    let at = |p: Vec2, h: f32| Vec3::new(p.x, t.height(p) + h, p.y);
    let plant = |trees: &mut Vec<Tree>, rng: &mut Rng, sp: usize, f: Form, p: Vec2| {
        let mut o = Tree::new(&trees::typical(sp, f, rng), at(p, -0.03), lib);
        o.phase = sat(0.5 + 0.35 * rng.signed());
        o.lean = Vec2::new(rng.signed(), rng.signed()) * 0.03;
        trees.push(o);
        o
    };
    // The grove: tall trees all around, none in front of the lens.
    let mut clear = 3.2f32;
    let mut view = |name: &str, p: Vec2, from: Vec3, look: Vec3, fov: f32| {
        let c = at(p, 0.0);
        cams.push((format!("{file}_{name}"), Camera::look(c + from, c + look, fov)));
    };
    for (name, p) in [("sun", SUN), ("shade", SHADE)] {
        match kind {
            "wall_schist" | "wall_lime" => {
                let mut out = Default::default();
                let b = Boundary { a: p - Vec2::X * 6.0, b: p + Vec2::X * 6.0, kind: Fence::DryWall };
                crate::build::boundary(&mut out, &t, &b, seed ^ 3);
                parts.extend(out.parts);
                view(name, p, Vec3::new(1.6, 1.45, 2.3), Vec3::new(-0.7, 0.35, 0.0), 0.95);
                view(&format!("{name}_close"), p, Vec3::new(0.5, 0.8, 1.3), Vec3::new(0.1, 0.5, 0.0), 0.9);
            }
            "cliff" => {
                let z = if name == "sun" { 1.0 } else { -1.0 };
                view(name, p, Vec3::new(9.0, 2.2, 19.0 * z), Vec3::new(-2.0, 4.0, 0.0), 0.95);
                view(&format!("{name}_close"), p, Vec3::new(3.0, 1.6, 9.0 * z), Vec3::new(-1.0, 2.5, 0.0), 0.95);
            }
            "stream" | "pond" => {
                clear = 4.6;
                view(name, p, Vec3::new(5.5, 1.75, 1.6), Vec3::new(-1.5, -0.6, 0.0), 1.0);
                view(&format!("{name}_close"), p, Vec3::new(1.2, 0.9, 1.9), Vec3::new(-0.2, -0.45, 0.0), 0.95);
            }
            "floor" => {
                view(name, p, Vec3::new(2.0, 1.6, 1.5), Vec3::new(-1.5, -0.1, 0.0), 1.0);
                view(&format!("{name}_close"), p, Vec3::new(0.3, 0.35, 0.3), Vec3::new(-0.4, 0.0, -0.2), 0.9);
            }
            "tree" | "trunk" | "branch" => {
                let Some(sp) = args.first() else { bail!("{kind} needs a species: {HELP}") };
                let sp = species(sp)?;
                let f = match args.get(1) {
                    Some(f) => form(f)?,
                    None if kind == "branch" && WOODS[sp].kind != flora::Kind::Shrub => Form::Open,
                    None if WOODS[sp].kind == flora::Kind::Shrub => Form::Bush,
                    None => Form::Forest,
                };
                let o = plant(&mut trees, &mut rng, sp, f, p);
                match kind {
                    "tree" => {
                        clear = 1.25 * o.radius + 3.0;
                        let d = 1.15 * o.height.max(1.6 * o.radius);
                        view(name, p, Vec3::new(0.70 * d, 1.7, 0.75 * d), Vec3::Y * 0.46 * o.height, 0.95);
                    }
                    "trunk" => view(name, p, Vec3::new(1.1, 1.5, 1.2) + 2.0 * o.bole, Vec3::Y * 1.0, 0.95),
                    _ => {
                        let r = 0.80 * o.radius;
                        let h = (o.base + 0.25 * (o.height - o.base)).min(2.4);
                        let to = Vec3::new(0.62 * r, h, 0.68 * r);
                        view(name, p, to + Vec3::new(0.55, -0.15, 0.6), to, 0.8);
                    }
                }
            }
            // One square metre seen square on, then as a walker sees it, whatever the angle.
            "slope" => {
                let (n, down) = (Vec3::new(0.0, cos(dip), sin(dip)), Vec3::new(0.0, -sin(dip), cos(dip)));
                view(&format!("{name}_square"), p, n * 1.25 + down * 0.02, Vec3::ZERO, 0.80);
                view(&format!("{name}_walker"), p, n * 0.75 + down * 1.0, Vec3::ZERO, 0.80);
            }
            "stones" => view(name, p, Vec3::new(2.4, 2.1, 5.2), Vec3::new(0.4, 0.0, 0.0), 0.85),
            "moss" => {
                let o = plant(&mut trees, &mut rng, flora::OAK, Form::Veteran, p);
                let r = o.bole;
                view(name, p, Vec3::new(0.7, 0.55, 0.8) + 1.4 * r, Vec3::new(r * 0.5, 0.35, r * 0.5), 0.9);
            }
            "clay" => {
                clay(&mut parts, &mut rng, c3(&t, p), name == "shade");
                view(name, p, Vec3::new(3.2, 1.5, 3.4), Vec3::new(-1.6, 0.5, -1.0), 0.95);
                if name == "shade" {
                    for i in 0..maps.canopy.d.len() {
                        let d = maps.canopy.pos(i).distance(p);
                        maps.canopy.d[i] = 0.8 * smooth(15.0, 11.0, d);
                        maps.top.d[i] = 13.0 * smooth(16.0, 14.0, d);
                    }
                }
            }
            "row" => {}
            "plants" => clear = 7.0,
            _ => bail!("unknown element `{what}`: {HELP}"),
        }
    }
    let mix = [flora::CHESTNUT, flora::CHESTNUT, flora::OAK, flora::BEECH, flora::CHESTNUT];
    if kind == "row" {
        for k in 0..260 {
            let p = Vec2::new(rng.range(-75.0, 75.0), rng.range(-75.0, 0.0));
            if trees.iter().all(|q| Vec2::new(q.pos.x, q.pos.z).distance(p) > 3.6) {
                let f = if p.y > -6.0 { Form::Open } else { Form::Forest };
                plant(&mut trees, &mut rng, mix[k % 5], f, p);
            }
        }
        for d in [40.0, 110.0, 260.0] {
            cams.push((format!("{file}_{d}"), Camera::look(at(Vec2::new(0.2 * d, d), 0.06 * d + 1.7), at(Vec2::new(0.0, -20.0), 6.0), 0.8)));
        }
    } else if !matches!(kind, "cliff" | "clay") {
        for k in 0..60 {
            let a = k as f32 * 2.399_963;
            let r = clear + 14.0 * ((k as f32 + 0.5) / 60.0).sqrt();
            let p = SHADE + Vec2::new(cos(a), sin(a)) * r;
            // Leave the lens alone.
            let near = cams.iter().any(|(_, c): &(String, Camera)| Vec2::new(c.pos.x, c.pos.z).distance(p) < 1.5)
                || (p - SHADE).normalize().dot(Vec2::new(0.68, 0.73)) > 0.90 && r < 1.7 * clear + 3.0;
            if !near && trees.iter().all(|q| Vec2::new(q.pos.x, q.pos.z).distance(p) > 2.6) {
                plant(&mut trees, &mut rng, mix[k % 5], Form::Forest, p);
            }
        }
    }
    if kind == "stones" {
        // Every kind of loose stone and outcrop, small to large, left to right.
        for (z, m) in [mat::ROCK, mat::SCHIST, mat::LIMESTONE, mat::CLIFF].into_iter().enumerate() {
            for (x, size) in [0.08f32, 0.16, 0.30, 0.50, 0.75].into_iter().enumerate() {
                for (k, o) in [SUN, SHADE].into_iter().enumerate() {
                    let p = o + Vec2::new(-2.2 + 0.25 * (x * x) as f32 + 0.45 * x as f32, 1.6 * z as f32 - 2.4);
                    let i = t.h.index(p);
                    maps.canopy.d[i] = maps.canopy.d[i].max(k as f32 * 0.7);
                    parts.push(crate::world::boulder(m, at(p, 0.0), Quat::from_rotation_y(rng.f() * TAU), size, [rng.f(), rng.f(), rng.f()], rng.u32()));
                }
            }
        }
    }
    if kind != "clay" {
        crate::world::shade(&trees, &mut maps);
    }
    if matches!(kind, "cliff" | "stream" | "pond") {
        crate::world::scatter_rocks(seed, &t, &maps, &mut parts);
    }
    Ok((World::assemble(seed, t, maps, parts, trees), cams))
}

fn c3(t: &Terrain, p: Vec2) -> Vec3 {
    Vec3::new(p.x, t.height(p), p.y)
}
/// Trunks, stones, a log and scattered cards, under a roof of cards or in the open.
fn clay(parts: &mut Vec<Part>, rng: &mut Rng, c: Vec3, roof: bool) {
    let any = |rng: &mut Rng, a: f32| Quat::from_euler(glam::EulerRot::XYZ, rng.signed() * a, rng.f() * TAU, rng.signed() * a);
    let on = |rng: &mut Rng, r: f32| {
        let (a, d) = (rng.f() * TAU, r * rng.f().sqrt());
        c + Vec3::new(cos(a) * d, 0.0, sin(a) * d)
    };
    let mut put = |s: u32, p: Vec3, q: Quat, h: Vec3| {
        let p0 = if s == shape::CYL { 1.0 } else { 0.0 };
        parts.push(Part::new(s, mat::EARTH, p, q, h, 1).p(p0, 0.0));
    };
    for k in 0..26 {
        let p = on(rng, 13.0);
        let r = rng.range(0.08, 0.32);
        if k > 2 && (p - c - Vec3::new(3.2, 0.0, 3.4)).length() > 1.8 {
            put(shape::CYL, p + Vec3::Y * 6.0, Quat::from_rotation_x(0.05 * rng.signed()), Vec3::new(r, 6.5, r));
        }
    }
    put(shape::CYL, c + Vec3::new(-0.6, 0.16, 0.3), Quat::from_rotation_y(0.5) * Quat::from_rotation_z(FRAC_PI_2), Vec3::new(0.17, 2.1, 0.17));
    for _ in 0..60 {
        let h = Vec3::new(rng.range(0.05, 0.30), rng.range(0.04, 0.18), rng.range(0.05, 0.22));
        let (p, q) = (on(rng, 4.5), any(rng, 0.25));
        put(shape::BOX, p + Vec3::Y * h.y * 0.8, q, h);
    }
    for _ in 0..1800 {
        let (p, q) = (on(rng, 4.0), any(rng, 0.5));
        put(shape::BOX, p + Vec3::Y * rng.range(0.012, 0.03), q, Vec3::new(0.06, 0.002, 0.035));
    }
    for _ in 0..if roof { 5200 } else { 0 } {
        let (p, q) = (on(rng, 15.0), any(rng, 0.9));
        put(shape::BOX, p + Vec3::Y * rng.range(7.0, 13.0), q, Vec3::new(0.36, 0.006, 0.26));
    }
}
