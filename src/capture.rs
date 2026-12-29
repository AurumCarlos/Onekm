//! Rendering without a window: stills, random probes, benchmark, plan view.

use crate::gfx::{Camera, Env, Gpu, Renderer};
use crate::terrain::{HALF, N};
use crate::trees::{self, Library};
use crate::util::*;
use crate::world::{World, log};
use crate::{ViewArgs, quality};
use anyhow::{Context, Result, bail};
use glam::{UVec2, Vec2, Vec3};
use std::path::Path;
use std::time::Instant;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

struct Studio {
    gpu: Gpu,
    world: World,
    lib: Library,
    r: Renderer,
    size: UVec2,
    target: wgpu::Texture,
    env: Env,
}

pub fn parse_size(s: &str) -> Result<UVec2> {
    let (w, h) = s.split_once('x').context("size must look like 1920x1080")?;
    let v = UVec2::new(w.parse()?, h.parse()?);
    if v.min_element() < 64 || v.max_element() > 8192 {
        bail!("size must be between 64 and 8192");
    }
    Ok(v)
}

impl Studio {
    fn new(v: &ViewArgs, default_quality: &str) -> Result<Studio> {
        let size = parse_size(&v.size)?;
        let gpu = Gpu::new(Gpu::instance(None), None)?;
        log(&gpu.name());
        let t = Instant::now();
        let lib = trees::grow_library();
        log(&format!("tree library {:>6.2} s", t.elapsed().as_secs_f32()));
        let world = World::open(v.seed, &lib);
        Studio::with(v, default_quality, size, gpu, world, lib)
    }

    fn with(v: &ViewArgs, default_quality: &str, size: UVec2, gpu: Gpu, world: World, lib: Library) -> Result<Studio> {
        log(&format!("{} parts, {} trees, hash {}", world.parts.len(), world.trees.len(), world.hash));
        let mut q = quality(v.quality.as_deref().or(Some(default_quality)), gpu.integrated())?;
        if default_quality != "low" {
            q.scale = 1.0;
        }
        let r = Renderer::new(&gpu, &world, &lib, q, FORMAT);
        let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("target"),
            size: wgpu::Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let env = Env { hour: v.hour, wet: v.rain, wind: v.wind, time: 10.0, damp: v.damp };
        Ok(Studio { gpu, world, lib, r, size, target, env })
    }

    fn still(&mut self, cam: &Camera, frames: u32, out: &Path) -> Result<()> {
        let view = self.target.create_view(&Default::default());
        self.r.still = true;
        self.r.cut();
        let warm = if self.r.q.tiles > 1 { crate::gfx::WARM } else { 0 };
        for _ in 0..frames.max(1) + warm {
            self.r.draw(&self.world, &self.lib, cam, &self.env, &view, self.size, false);
            self.r.wait();
        }
        let row = (self.size.x * 4).next_multiple_of(256);
        let buf = self.gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: (row * self.size.y) as u64,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut e = self.gpu.device.create_command_encoder(&Default::default());
        e.copy_texture_to_buffer(
            self.target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buf,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None },
            },
            self.target.size(),
        );
        self.gpu.queue.submit([e.finish()]);
        buf.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        self.r.wait();
        let data = buf.slice(..).get_mapped_range().map_err(|e| anyhow::anyhow!("read back: {e:?}"))?;
        let mut img = image::RgbImage::new(self.size.x, self.size.y);
        for (x, y, p) in img.enumerate_pixels_mut() {
            let i = (y * row + x * 4) as usize;
            *p = image::Rgb([data[i], data[i + 1], data[i + 2]]);
        }
        if let Some(d) = out.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(d)?;
        }
        img.save(out).with_context(|| format!("write {}", out.display()))?;
        println!("{}", out.display());
        Ok(())
    }
}

/// A camera as `--at` takes it.
pub fn at(w: &World, c: &Camera) -> String {
    let h = c.pos.y - w.ground(Vec2::new(c.pos.x, c.pos.z));
    format!("{:.1},{h:.2},{:.1},{:.1},{:.1}", c.pos.x, c.pos.z, c.yaw.to_degrees(), c.pitch.to_degrees())
}

/// The twelve fixed cameras, from the whole kilometre to a hand's width.
pub fn cameras(w: &World) -> Vec<(&'static str, Camera)> {
    let g = |x: f32, z: f32| w.ground(Vec2::new(x, z));
    let mut v = vec![
        ("aerial", Camera::look(Vec3::new(-430.0, 330.0, 560.0), Vec3::new(20.0, 10.0, 20.0), 0.95)),
        ("valley", {
            let r = &w.terrain.streams[0];
            let a = r.pts.iter().copied().find(|p| p.abs().max_element() < 440.0).unwrap();
            let b = r.pts[r.pts.len() / 2];
            Camera::look(Vec3::new(a.x, g(a.x, a.y) + 38.0, a.y), Vec3::new(b.x, g(b.x, b.y) + 4.0, b.y), 0.95)
        }),
    ];
    for (n, p) in &w.places {
        let fov = if matches!(*n, "macro" | "lichen") { 0.6 } else { 1.05 };
        v.push((n, Camera::look(p.pos, p.look, fov)));
    }
    v
}

pub fn shot(
    v: &ViewArgs,
    cam: &str,
    at: Option<&str>,
    out: &Path,
    frames: u32,
    fov: Option<f32>,
    profile: bool,
    what: bool,
) -> Result<()> {
    let mut s = Studio::new(v, "high")?;
    let mut list = vec![];
    if let Some(at) = at {
        let n: Vec<f32> =
            at.split(',').map(|x| x.trim().parse()).collect::<Result<_, _>>().context("--at takes five numbers")?;
        let [x, h, z, yaw, pitch] = n[..] else { bail!("--at takes x,height,z,yaw,pitch") };
        let pos = Vec3::new(x, s.world.ground(Vec2::new(x, z)) + h, z);
        list.push((
            if out.extension().is_none() { out.join("at.png") } else { out.to_path_buf() },
            Camera { pos, yaw: yaw.to_radians(), pitch: pitch.to_radians(), fov: 1.05 },
            None,
        ));
    } else {
        let all = cameras(&s.world);
        for item in cam.split(',') {
            // `name@hour` and `name@hour@rain` override the weather of one view.
            let mut it = item.split('@');
            let name = it.next().unwrap_or("");
            let set: Vec<f32> =
                it.map(|x| x.parse()).collect::<Result<_, _>>().context("camera@hour@rain takes numbers")?;
            let env =
                (!set.is_empty()).then(|| Env { hour: set[0], wet: set.get(1).copied().unwrap_or(v.rain), ..s.env });
            if name == "new" {
                let own = all.iter().filter(|(n, _)| crate::views::NAMES.contains(n));
                list.extend(own.map(|(n, c)| (out.join(format!("{n}.png")), *c, env)));
            } else if name == "all" {
                list.extend(all.iter().map(|(n, c)| (out.join(format!("{n}.png")), *c, env)));
            } else {
                let Some((_, c)) = all.iter().find(|(n, _)| *n == name) else {
                    bail!("unknown camera `{name}`: {}", all.iter().map(|c| c.0).collect::<Vec<_>>().join(", "));
                };
                list.push((
                    if cam.contains(',') || out.extension().is_none() {
                        out.join(format!("{}.png", item.replace('@', "_")))
                    } else {
                        out.to_path_buf()
                    },
                    *c,
                    env,
                ));
            }
        }
    }
    s.r.profile = profile;
    let env0 = s.env;
    for (path, mut c, env) in list {
        s.env = env.unwrap_or(env0);
        if let Some(f) = fov {
            c.fov = f.to_radians();
        }
        let t = Instant::now();
        s.still(&c, frames, &path)?;
        if what {
            crate::seen::Seen::read(&s.r).print(&s.world, &c, 24);
        }
        log(&format!("{:.0} ms per frame", t.elapsed().as_secs_f32() * 1000.0 / frames as f32));
        if profile {
            for p in s.r.pass_times() {
                println!("  {:<22} {:>8.2} ms", p.name, p.ms);
            }
        }
    }
    println!("GPU memory: {:.0} MB", s.r.vram() as f64 / 1e6);
    Ok(())
}

pub fn probe(v: &ViewArgs, count: u32, out: &Path, frames: u32, draw: u64) -> Result<()> {
    let mut s = Studio::new(v, "high")?;
    let mut rng = Rng::new(v.seed ^ draw.wrapping_mul(0x9e37), 777);
    for k in 0..count {
        // Any dry spot of the square counts; only water and roofs are redrawn.
        let p = loop {
            let p = Vec2::new(rng.range(-HALF + 5.0, HALF - 5.0), rng.range(-HALF + 5.0, HALF - 5.0));
            let i = s.world.terrain.h.index(p);
            if s.world.terrain.water_level.d[i] < s.world.terrain.h.d[i] - 0.05 {
                break p;
            }
        };
        let yaw = rng.f() * std::f32::consts::TAU;
        let g = s.world.terrain.h.gradient(p);
        // Look along the slope, slightly down.
        let pitch = (g.dot(Vec2::new(yaw.cos(), yaw.sin()))).atan() - 0.22;
        let cam = Camera { pos: Vec3::new(p.x, s.world.ground(p) + 0.20, p.y), yaw, pitch, fov: 1.05 };
        s.still(&cam, frames, &out.join(format!("{k:02}.png")))?;
    }
    Ok(())
}

/// Height of a walker's eyes, and of a camera held close to the ground.
const EYE: f32 = 1.65;
const LOW: f32 = 0.35;

/// Random dry places a walker can stand on, seven out of ten in the woods, and which way they look:
/// x, height, z, yaw and pitch in degrees, as `--at` takes them.
fn draw_places(w: &World, count: u32, series: &str, rng: &mut Rng) -> Result<Vec<[f32; 5]>> {
    if !matches!(series, "eye" | "ground" | "mixed") {
        bail!("unknown series `{series}`: eye, ground or mixed");
    }
    let mut v = vec![];
    for k in 0..count {
        let wood = k % 10 < 7;
        let p = loop {
            let p = Vec2::new(rng.range(-HALF + 8.0, HALF - 8.0), rng.range(-HALF + 8.0, HALF - 8.0));
            let (t, i) = (&w.terrain, w.terrain.h.index(p));
            let free = w.trees.iter().all(|t| {
                // Nobody stops with their face in a bush.
                let d = Vec2::new(t.pos.x, t.pos.z).distance(p);
                d > 0.9 && (t.base > 1.9 || d > 0.9 * t.radius + 0.3)
            });
            let built = w.indoor(p)[0] > 0.3;
            if t.water_level.d[i] < t.h.d[i] - 0.05
                && (w.maps.canopy.d[i] > 0.55) == wood
                && t.h.slope(p) < 0.9
                && free
                && !built
            {
                break p;
            }
        };
        let yaw = rng.f() * std::f32::consts::TAU;
        let along = w.terrain.h.gradient(p).dot(Vec2::new(yaw.cos(), yaw.sin()));
        let tilt = rng.f();
        let low = series == "ground" || series == "mixed" && tilt < 0.3;
        // A walker looks ahead, give or take a few degrees, and follows the slope only a little.
        let pitch = match series {
            "eye" => 0.35 * along.atan() - 0.12 + 0.16 * tilt,
            _ => (0.7 * along).atan() - if low { 0.30 } else { 0.10 },
        };
        let pitch = if series == "ground" { pitch + 0.12 } else { pitch };
        v.push([p.x, if low { LOW } else { EYE }, p.y, yaw.to_degrees(), pitch.to_degrees()]);
    }
    Ok(v)
}

/// The camera of such a place in this world. Whoever would stand in a wall or a trunk steps out of it.
fn stand(w: &World, [x, h, z, yaw, pitch]: [f32; 5]) -> Camera {
    let p = Vec2::new(x, z);
    let p = w.collide(p, w.ground(p));
    let pos = Vec3::new(p.x, w.ground(p) + h, p.y);
    Camera { pos, yaw: yaw.to_radians(), pitch: pitch.to_radians(), fov: 1.05 }
}

fn draw_rng(seed: u64, draw: u64, series: &str) -> Rng {
    let own = match series { "eye" => 1, "ground" => 2, _ => 0 };
    Rng::new(seed ^ draw.wrapping_mul(0x51_7c), 778 + own)
}

/// Stills at random places.
pub fn random(v: &ViewArgs, count: u32, from: u32, out: &Path, frames: u32, draw: u64, series: &str) -> Result<()> {
    let mut s = Studio::new(v, "still")?;
    let all = draw_places(&s.world, count, series, &mut draw_rng(v.seed, draw, series))?;
    for (k, place) in all.into_iter().enumerate().skip(from as usize) {
        let cam = stand(&s.world, place);
        println!("{k:02}  --at {}", at(&s.world, &cam));
        let t = Instant::now();
        s.still(&cam, frames, &out.join(format!("{k:02}.png")))?;
        log(&format!("{:.0} s", t.elapsed().as_secs_f32()));
    }
    Ok(())
}

/// Draws places and adds them to a file without showing them to anyone.
pub fn hide(v: &ViewArgs, count: u32, series: &str, draw: u64, to: &Path) -> Result<()> {
    use std::io::Write;
    let w = World::open(v.seed, &trees::grow_library());
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(to)?;
    for p in draw_places(&w, count, series, &mut draw_rng(v.seed, draw, series))? {
        writeln!(f, "{} {series} {}", v.seed, p.map(|x| format!("{x:.2}")).join(","))?;
    }
    println!("{count} places of seed {} added to {}, not shown", v.seed, to.display());
    Ok(())
}

/// Renders the places of a file that belong to this seed, numbered by their line.
pub fn places(v: &ViewArgs, file: &Path, out: &Path, frames: u32) -> Result<()> {
    let text = std::fs::read_to_string(file).with_context(|| format!("read {}", file.display()))?;
    let mut s = Studio::new(v, "still")?;
    for (k, l) in text.lines().enumerate() {
        let w: Vec<&str> = l.split_whitespace().collect();
        let [seed, series, at] = w[..] else { bail!("line {}: seed, series, position", k + 1) };
        if seed.parse() != Ok(v.seed) {
            continue;
        }
        let n: Vec<f32> = at.split(',').map(str::parse).collect::<Result<_, _>>()?;
        let place: [f32; 5] = n.try_into().map_err(|_| anyhow::anyhow!("line {}: five numbers", k + 1))?;
        s.still(&stand(&s.world, place), frames, &out.join(format!("{k:02}_{series}.png")))?;
    }
    Ok(())
}

/// One view of each object asked for, from where a passer-by would stop.
pub fn things(v: &ViewArgs, names: &str, out: &Path, frames: u32) -> Result<()> {
    use crate::build::things::THINGS;
    let mut s = Studio::new(v, "still")?;
    let want: Vec<&str> = names.split(',').map(str::trim).collect();
    for (k, name) in crate::beasts::NAMES.iter().enumerate() {
        if !want.contains(name) && !want.contains(&"beasts") {
            continue;
        }
        let Some(b) = s.world.beasts.iter().find(|b| b.kind == k).cloned() else {
            println!("no {name} in this world");
            continue;
        };
        let v = &s.lib.variants[s.lib.beasts + k];
        let far = 0.35 + 2.0 * v.radius.max(v.height);
        let d = Vec2::from_angle(b.yaw + 0.8);
        let look = b.pos + Vec3::Y * v.height * 0.5;
        let cam = Camera::look(look + Vec3::new(d.x * far, 0.35 * v.height + 0.05, d.y * far), look, 0.9);
        s.still(&cam, frames, &out.join(format!("{}.png", name.replace([' ', ','], "_"))))?;
    }
    // A trunk of every species at arm's length, to judge bark.
    if want.contains(&"trunks") {
        for sp in 0..crate::flora::IVY {
            let fit = |t: &&crate::world::Tree| {
                t.species as usize == sp && t.alive() && t.pos.x.abs().max(t.pos.z.abs()) < 420.0
            };
            let size = |t: &crate::world::Tree| (t.bole - 0.17).abs();
            let Some(t) = s.world.trees.iter().filter(fit).min_by(|a, b| size(a).total_cmp(&size(b))).cloned() else { continue };
            // From the sunny side.
            let d = Vec3::new(0.75, 0.0, 0.66) * (1.0 + 2.2 * t.bole);
            let look = t.pos + Vec3::Y * 1.25;
            let cam = Camera::look(look + d + Vec3::Y * 0.2, look, 0.9);
            println!("{sp:02}  --at {}", at(&s.world, &cam));
            s.still(&cam, frames, &out.join(format!("trunk_{sp:02}.png")))?;
        }
    }
    // Two things that grow on trees rather than stand on their own.
    let trees = &s.world.trees;
    let shows = [
        ("ivy", trees.iter().position(|t| t.bole > 0.16 && t.pos.y > 0.0 && crate::trees::ivied(&t.spec()))),
        ("brackets", trees.iter().position(|t| t.form == crate::trees::Form::Snag && t.bole > 0.2)),
    ];
    for (name, k) in shows {
        if let (true, Some(k)) = (want.contains(&name), k) {
            let at = s.world.trees[k].pos;
            let cam = Camera::look(at + Vec3::new(2.4, 1.7, 1.6), at + Vec3::Y * 1.5, 1.0);
            s.still(&cam, frames, &out.join(format!("{name}.png")))?;
        }
    }
    for (k, x) in THINGS.iter().enumerate() {
        if !want.contains(&x.name) && names != "all" {
            continue;
        }
        let Some(f) = s.world.found.iter().find(|f| f.kind == k).cloned() else {
            println!("no {} in this world", x.name);
            continue;
        };
        let far = 1.0 + 1.55 * x.r;
        let p = f.at + (f.front + f.front.perp() * 0.35).normalize() * far;
        let h = if x.r < 0.8 { 0.9 } else { 1.6 };
        let look = Vec3::new(f.at.x, s.world.ground(f.at) + (0.22 * x.r).max(0.12), f.at.y);
        let cam = Camera::look(Vec3::new(p.x, s.world.ground(p) + h, p.y), look, 1.0);
        s.still(&cam, frames, &out.join(format!("{}.png", x.name.replace([' ', '\''], "_"))))?;
    }
    Ok(())
}

/// Along the loop at eye level, one image every `step` metres.
pub fn walk(v: &ViewArgs, how: &str, out: &Path, frames: u32) -> Result<()> {
    let mut s = Studio::new(v, "still")?;
    let n: Vec<f32> = how.split(',').map(str::parse).collect::<Result<_, _>>().context("--walk takes step,from,to")?;
    let (step, from, to) = (n[0], n.get(1).copied().unwrap_or(0.0), n.get(2).copied().unwrap_or(f32::MAX));
    let pts: Vec<Vec2> = s.world.paths.iter().filter(|p| p.looped).flat_map(|p| p.pts.iter().copied()).collect();
    let (mut gone, mut next) = (0.0, from);
    let mut feet = pts.first().map_or(0.0, |p| s.world.ground(*p));
    for k in 1..pts.len().saturating_sub(6) {
        // Over a bridge the walker is on the deck, not in the river bed.
        feet = s.world.footing(pts[k], feet.max(s.world.ground(pts[k])) + 0.4);
        gone += pts[k].distance(pts[k - 1]);
        if gone < next || gone > to {
            continue;
        }
        next += step;
        let (p, q) = (pts[k], pts[k + 5]);
        let look = Vec3::new(q.x, s.world.footing(q, feet + 1.0) + 1.05, q.y);
        let cam = Camera::look(Vec3::new(p.x, feet + 1.62, p.y), look, 1.05);
        println!("{gone:04.0}  --at {}", at(&s.world, &cam));
        s.still(&cam, frames, &out.join(format!("{gone:04.0}.png")))?;
    }
    Ok(())
}

/// What a walker sees of the finds along the loop. Every `step` metres the image a walker has
/// ahead is drawn as identifiers; a find counts when it covers at least `SEEN_SHARE` of it, no
/// farther than `SEEN_FAR`: whatever stands in front has already hidden its share. Each find is
/// then put where it is seen largest, and the stretches between them are what the walk lacks.
pub fn loop_seen(v: &ViewArgs, how: &str) -> Result<()> {
    let n: Vec<f32> = how.split(',').map(str::parse).collect::<Result<_, _>>().context("--step takes step,from,to")?;
    let (step, from, to) = (n[0], n.get(1).copied().unwrap_or(0.0), n.get(2).copied().unwrap_or(f32::MAX));
    const SEEN_SHARE: f32 = 0.0008; // 41 pixels square of a 1080p image
    const SEEN_FAR: f32 = 25.0;
    let mut s = Studio::new(&ViewArgs { size: "640x360".into(), ..v.clone() }, "high")?;
    // Trees of the library hide as much as trees grown one by one, and take no time.
    s.r.q.unique = 0.0;
    // Nobody looks at the light of these images.
    s.r.q.cascades = 1;
    let sites = crate::stats::loop_sites(&s.world);
    let mut owner = std::collections::HashMap::new();
    for (i, p) in s.world.parts.iter().enumerate() {
        let c = Vec2::new(p.pos[0], p.pos[2]);
        if let Some(k) = sites.iter().position(|(at, r, _)| at.distance(c) < r + 0.3) {
            owner.insert(i as u32, k);
        }
    }
    let pts: Vec<Vec2> = s.world.paths.iter().filter(|p| p.looped).flat_map(|p| p.pts.iter().copied()).collect();
    let view = s.target.create_view(&Default::default());
    let (mut gone, mut next) = (0.0, from);
    let mut feet = pts.first().map_or(0.0, |p| s.world.ground(*p));
    let mut best: std::collections::BTreeMap<usize, (f32, f32)> = std::collections::BTreeMap::new();
    let (mut blind, mut since) = (vec![], None::<f32>);
    for k in 1..pts.len().saturating_sub(6) {
        feet = s.world.footing(pts[k], feet.max(s.world.ground(pts[k])) + 0.4);
        gone += pts[k].distance(pts[k - 1]);
        if gone < next || gone > to {
            continue;
        }
        next += step;
        let (p, q) = (pts[k], pts[k + 5]);
        let look = Vec3::new(q.x, s.world.footing(q, feet + 1.0) + 1.05, q.y);
        let cam = Camera::look(Vec3::new(p.x, feet + 1.62, p.y), look, 1.05);
        s.r.cut();
        for _ in 0..2 {
            s.r.draw(&s.world, &s.lib, &cam, &s.env, &view, s.size, false);
            s.r.wait();
        }
        let all = (s.size.x * s.size.y) as f32;
        let seen = crate::seen::Seen::read(&s.r);
        let found = seen.gather(&cam, |id| (id >> 28 == crate::seen::PART).then(|| owner.get(&(id & 0xfff_ffff)).copied()).flatten());
        let mut any = false;
        for (f, p) in found {
            let share = p.n as f32 / all;
            if share >= SEEN_SHARE && p.at.distance(cam.pos) < SEEN_FAR {
                any = true;
                let b = best.entry(f).or_insert((0.0, gone));
                if share > b.0 {
                    *b = (share, gone);
                }
            }
        }
        match (any, since) {
            (false, None) => since = Some(gone),
            (true, Some(a)) => {
                blind.push((a, gone));
                since = None;
            }
            _ => {}
        }
    }
    blind.extend(since.map(|a| (a, gone)));
    let mut at: Vec<(f32, f32, usize)> = best.iter().map(|(f, (share, d))| (*d, *share, *f)).collect();
    at.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (d, share, f) in &at {
        println!("{d:>6.0} m  {:>5.2} %  {}", share * 100.0, sites[*f].2);
    }
    let marks: Vec<f32> = [0.0].into_iter().chain(at.iter().map(|a| a.0)).chain([gone]).collect();
    let gaps: Vec<(f32, f32)> = marks.windows(2).map(|w| (w[0], w[1])).filter(|w| w.1 - w.0 > 50.0).collect();
    let widest = marks.windows(2).map(|w| w[1] - w[0]).fold(0.0, f32::max);
    println!("seed {}: {} finds seen over {gone:.0} m, widest gap {widest:.0} m, gaps over 50 m: {gaps:.0?}", s.world.seed, at.len());
    // Finds beside the path that never show: behind a bank, a wall or a thicket, or too small.
    let mut along = 0.0;
    let mut told: Vec<usize> = best.keys().copied().collect();
    for k in 1..pts.len() {
        along += pts[k].distance(pts[k - 1]);
        for (i, (at, r, name)) in sites.iter().enumerate() {
            if at.distance(pts[k]) - r < crate::build::things::NEAR_PATH && (from..to).contains(&along) && !told.contains(&i) {
                told.push(i);
                println!("  not seen: {along:>5.0} m  r {r:.2}  {name}");
            }
        }
    }
    let longest = blind.iter().map(|b| b.1 - b.0).fold(0.0, f32::max);
    println!("longest stretch with none in sight {longest:.0} m");
    Ok(())
}

/// Views frozen for the length of a version: name, seed, then x, height, z, yaw, pitch. The first
/// six are the worst of the last sheet of v0.2.0.
#[rustfmt::skip]
const VIEWS: [(&str, u64, [f32; 5]); 12] = [
    ("cliff", 1, [273.5, 1.62, 50.0, 25.6, 1.4]),
    ("log", 2, [-159.3, 0.35, -150.8, 290.5, -11.1]),
    ("bracken", 2, [-8.8, 1.62, -484.9, 319.9, -14.2]),
    ("gully", 1, [-207.4, 1.62, 417.8, 162.2, -6.9]),
    ("frond", 1, [-261.1, 0.35, 143.2, 9.8, -38.1]),
    ("sapling", 1, [-369.1, 1.62, -84.2, 184.1, -5.2]),
    ("lane", 1, [-101.4, 1.62, -55.2, 111.2, 9.6]),
    ("terrace", 1, [-6.6, 1.62, -152.1, 160.0, -0.3]),
    ("stream", 1, [-102.2, 1.25, 157.7, -146.8, -6.5]),
    ("wood", 1, [-99.2, 1.62, 133.4, -67.5, 31.7]),
    ("causse", 1, [300.2, 1.80, 0.0, 180.0, -15.1]),
    ("village", 1, [123.1, 34.0, -159.5, 151.3, -23.1]),
];

pub fn views(v: &ViewArgs, only: &str, out: &Path, frames: u32) -> Result<()> {
    let want: Vec<&str> = only.split(',').map(str::trim).filter(|s| !s.is_empty()).collect();
    if let Some(n) = want.iter().find(|n| !VIEWS.iter().any(|x| x.0 == **n)) {
        bail!("unknown view `{n}`: {}", VIEWS.map(|x| x.0).join(", "));
    }
    for seed in 1..=3 {
        let mine: Vec<_> = VIEWS.iter().filter(|x| x.1 == seed && (want.is_empty() || want.contains(&x.0))).collect();
        if mine.is_empty() {
            continue;
        }
        let mut s = Studio::new(&ViewArgs { seed, ..v.clone() }, "still")?;
        for (name, _, [x, h, z, yaw, pitch]) in mine {
            let pos = Vec3::new(*x, s.world.ground(Vec2::new(*x, *z)) + h, *z);
            let cam = Camera { pos, yaw: yaw.to_radians(), pitch: pitch.to_radians(), fov: 1.05 };
            s.still(&cam, frames, &out.join(format!("{name}.png")))?;
        }
    }
    Ok(())
}

pub fn studio(v: &ViewArgs, what: &str, only: &str, out: &Path, frames: u32) -> Result<()> {
    for one in what.split(',').map(str::trim) {
        let lib = trees::grow_library();
        let (world, cams) = crate::studio::scene(v.seed, one, &lib)?;
        let gpu = Gpu::new(Gpu::instance(None), None)?;
        let mut s = Studio::with(v, "still", parse_size(&v.size)?, gpu, world, lib)?;
        s.r.clay = one == "clay";
        if one == "plants" {
            plants(&mut s, only, out, frames)?;
        }
        for (name, cam) in cams.iter().filter(|c| c.0.contains(only)) {
            s.still(cam, frames, &out.join(format!("{name}.png")))?;
            let truth = out.join(format!("{name}_traced.png"));
            if s.r.clay && !truth.exists() {
                let size = (s.size.x / 2, s.size.y / 2);
                let ground = s.world.ground(Vec2::new(cam.pos.x, cam.pos.z));
                let px = crate::trace::trace(&s.world.parts, ground, cam, v.hour, size, 160);
                crate::trace::develop(&px, size).save(&truth)?;
                println!("{}", truth.display());
            }
        }
    }
    Ok(())
}

/// Every low plant, fungus and scrap of the table, twelve to an image, in the sun and in the shade.
fn plants(s: &mut Studio, only: &str, out: &Path, frames: u32) -> Result<()> {
    use crate::undergrowth::HERBS;
    // Tall ones 1.2 m apart, the others 40 cm.
    let cell = crate::undergrowth::RINGS[0].1.0 * s.r.q.cover_step;
    for (group, wide) in [("tall", 1.2f32), ("small", 0.4)] {
        let apart = (wide / cell).round().max(1.0) as u32;
        let list: Vec<u32> = (0..HERBS.len() as u32).filter(|&k| (HERBS[k as usize].layer == 0) == (group == "tall")).collect();
        s.r.lay_out(&list, apart);
        let step = cell * apart as f32;
        for (light, at) in [("sun", crate::studio::SUN), ("shade", crate::studio::SHADE)] {
            for page in 0..list.len().div_ceil(36) * 3 {
                // A page is four by three: three pages to a band of three rows.
                let (bx, bz) = (page % 3, page / 3);
                let name = format!("plants_{light}_{group}_{page}");
                if !name.contains(only) {
                    continue;
                }
                let at = (at / cell).round() * cell;
                let c = at + Vec2::new(bx as f32 * 4.0 - 6.0 + 1.5, bz as f32 * 3.0 - 4.0 + 1.0) * step + 0.5 * cell;
                let g = s.world.ground(c);
                let look = Vec3::new(c.x, g + 0.12 * step, c.y);
                let cam = Camera::look(look + Vec3::new(0.0, 2.3, 2.5) * step, look, 0.86);
                s.still(&cam, frames, &out.join(format!("{name}.png")))?;
                if light == "sun" {
                    for row in 0..3 {
                        let names: Vec<&str> = (0..4).filter_map(|x| list.get((bz * 3 + row) * 12 + bx * 4 + x)).map(|k| HERBS[*k as usize].name).collect();
                        println!("  {}", names.join(" | "));
                    }
                }
            }
        }
    }
    Ok(())
}

/// Straight fall from 600 m to 20 cm over the edge of the village. Each height is drawn twice,
/// 1.5 % apart: a level of detail that pops shows as a jump in the difference of a pair.
pub fn descent(v: &ViewArgs, steps: u32, out: &Path, frames: u32) -> Result<()> {
    let mut s = Studio::new(v, "high")?;
    let m = s.world.places["meadow"];
    let p = Vec2::new(m.pos.x, m.pos.z);
    let ground = s.world.ground(p);
    let yaw = (m.look.z - m.pos.z).atan2(m.look.x - m.pos.x);
    println!("height m   mean difference of a pair (0..255)");
    for k in 0..steps {
        let h = 600.0 * (0.2f32 / 600.0).powf(k as f32 / (steps - 1).max(1) as f32);
        let mut pair = vec![];
        for (n, h) in [("a", h), ("b", h * 0.985)] {
            let pitch = -1.35 + 1.15 * (1.0 - smooth(-0.7, 1.7, h.log10()));
            let cam = Camera { pos: Vec3::new(p.x, ground + h, p.y), yaw, pitch, fov: 1.05 };
            let path = out.join(format!("{k:02}{n}.png"));
            s.still(&cam, frames, &path)?;
            pair.push(image::open(&path)?.to_rgb8());
        }
        let d: u64 = pair[0].as_raw().iter().zip(pair[1].as_raw()).map(|(a, b)| a.abs_diff(*b) as u64).sum();
        println!("{h:>8.2}   {:.2}", d as f64 / pair[0].as_raw().len() as f64);
    }
    Ok(())
}

/// Path of the benchmark: down the valley from the air, then along the ground.
pub fn flight(w: &World, t: f32) -> Camera {
    let r = &w.terrain.streams[0];
    let pts: Vec<Vec2> = r.pts.iter().copied().filter(|p| p.abs().max_element() < 430.0).collect();
    let at = |s: f32| {
        let x = sat(s) * (pts.len() - 1) as f32;
        let i = (x as usize).min(pts.len() - 2);
        pts[i].lerp(pts[i + 1], x - i as f32)
    };
    let p = at(0.04 + 0.80 * t);
    let q = at(0.10 + 0.80 * t);
    let side = (q - p).normalize_or(Vec2::X).perp() * 13.0;
    let h = 1.6 + 118.0 * (1.0 - smooth(0.0, 0.45, t));
    let pos = p + side;
    let look = q + side * 0.8;
    Camera::look(Vec3::new(pos.x, w.ground(pos) + h, pos.y), Vec3::new(look.x, w.ground(look) + 1.2, look.y), 1.05)
}

pub fn bench(v: &ViewArgs, seconds: f32) -> Result<()> {
    let start = Instant::now();
    let mut s = Studio::new(v, "low")?;
    if v.quality.is_none() && !s.gpu.integrated() {
        let q = quality(Some("high"), false)?;
        s.r = Renderer::new(&s.gpu, &s.world, &s.lib, q, FORMAT);
    }
    let view = s.target.create_view(&Default::default());
    let cam0 = flight(&s.world, 0.0);
    s.r.draw(&s.world, &s.lib, &cam0, &s.env, &view, s.size, false);
    s.r.wait();
    let startup = start.elapsed().as_secs_f32();
    for _ in 0..4 {
        s.r.draw(&s.world, &s.lib, &cam0, &s.env, &view, s.size, false);
    }
    s.r.wait();
    let mut times = vec![];
    let mut cpu = 0.0;
    let begin = Instant::now();
    let mut pending: std::collections::VecDeque<std::sync::Arc<std::sync::atomic::AtomicBool>> = Default::default();
    let mut last = Instant::now();
    loop {
        let t = begin.elapsed().as_secs_f32() / seconds;
        if t >= 1.0 {
            break;
        }
        s.env.time = 10.0 + t * seconds;
        let cam = flight(&s.world, t);
        let c0 = Instant::now();
        s.r.draw(&s.world, &s.lib, &cam, &s.env, &view, s.size, false);
        cpu += c0.elapsed().as_secs_f32();
        // Two frames in flight, as with a swapchain.
        let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let d = done.clone();
        s.gpu.queue.on_submitted_work_done(move || d.store(true, std::sync::atomic::Ordering::Release));
        pending.push_back(done);
        while pending.len() > 2 {
            if pending[0].load(std::sync::atomic::Ordering::Acquire) {
                pending.pop_front();
            } else {
                let _ = s.gpu.device.poll(wgpu::PollType::Poll);
                std::thread::sleep(std::time::Duration::from_micros(100));
            }
        }
        times.push(last.elapsed().as_secs_f32());
        last = Instant::now();
    }
    s.r.wait();
    times.sort_by(f32::total_cmp);
    let avg = times.len() as f32 / times.iter().sum::<f32>();
    let worst = &times[times.len() - (times.len() / 100).max(1)..];
    let low = worst.len() as f32 / worst.iter().sum::<f32>();
    let rs = s.r.render_size(s.size);
    println!("GPU          {}", s.gpu.name());
    println!("preset       {} at {}x{} (rendered at {}x{})", s.r.q.name, s.size.x, s.size.y, rs.x, rs.y);
    println!("average      {avg:.1} fps");
    println!("1% low       {low:.1} fps");
    println!("CPU          {:.1} ms per frame", cpu / times.len() as f32 * 1000.0);
    println!("GPU memory   {:.0} MB", s.r.vram() as f64 / 1e6);
    println!("first frame  {startup:.1} s after launch");
    s.r.profile = true;
    // Mean over the flight at the pace it was flown, passes that are skipped counting for zero.
    let n = 120;
    let mut sums: Vec<(String, f32)> = vec![];
    for k in 0..n {
        let first = (k / 30) as f32 / 4.0 + 0.06;
        let cam = flight(&s.world, first + (k % 30) as f32 / (avg * seconds));
        s.r.draw(&s.world, &s.lib, &cam, &s.env, &view, s.size, false);
        s.r.wait();
        for p in s.r.pass_times() {
            match sums.iter_mut().find(|x| x.0 == p.name) {
                Some(x) => x.1 += p.ms as f32,
                None => sums.push((p.name.to_string(), p.ms as f32)),
            }
        }
    }
    println!("GPU passes, mean over the flight");
    for (name, ms) in sums {
        println!("  {name:<22} {:>8.2} ms", ms / n as f32);
    }
    Ok(())
}

pub fn map(w: &World, out: &Path) -> Result<()> {
    let n = N as u32;
    let t = &w.terrain;
    let mut img = image::RgbImage::new(n, n);
    for (x, y, p) in img.enumerate_pixels_mut() {
        let i = (y * n + x) as usize;
        let g = t.h.gradient(t.h.pos(i));
        let l = Vec3::new(-g.x, 1.0, -g.y).normalize().dot(Vec3::new(-0.6, 0.6, -0.5).normalize()).max(0.0) * 0.9 + 0.2;
        let c3 = |r, g, b| Vec3::new(r, g, b);
        let mut c = match w.maps.parcel[i][0] {
            1 => c3(0.45, 0.60, 0.30),
            2 => c3(0.85, 0.72, 0.35),
            3 => c3(0.45, 0.32, 0.22),
            4 => c3(0.40, 0.62, 0.40),
            5 => c3(0.35, 0.50, 0.20),
            6 => c3(0.65, 0.68, 0.35),
            7 => c3(0.60, 0.56, 0.48),
            _ => c3(0.40, 0.54, 0.28),
        };
        c = c
            .lerp(c3(0.80, 0.78, 0.66), 0.45 * t.lime.d[i])
            .lerp(c3(0.25, 0.45, 0.60), 0.6 * t.seep.d[i])
            .lerp(c3(0.6, 0.55, 0.5), t.rock.d[i])
            .lerp(c3(0.75, 0.68, 0.5), t.scree.d[i])
            .lerp(c3(0.7, 0.7, 0.6), t.alluvium.d[i]);
        c = c.lerp(c3(0.10, 0.24, 0.10).lerp(c3(0.05, 0.16, 0.12), w.maps.conifer.d[i]), 0.85 * w.maps.canopy.d[i]);
        c = c.lerp(c3(0.85, 0.75, 0.6), 1.0 - smooth(-0.2, 0.8, w.maps.path.d[i]));
        if t.water_level.d[i] > t.h.d[i] {
            c = c3(0.1, 0.3, 0.8);
        }
        let c = (c * l * 330.0).clamp(Vec3::ZERO, Vec3::splat(255.0));
        *p = image::Rgb([c.x as u8, c.y as u8, c.z as u8]);
    }
    for p in w.parts.iter().filter(|p| p.max_half() > 1.5 || (p.shape_mat >> 8 & 0xff) == 6) {
        let q = (Vec2::new(p.pos[0], p.pos[2]) + HALF) / crate::terrain::STEP;
        if q.min_element() >= 0.0 && q.max_element() < n as f32 {
            img.put_pixel(q.x as u32, q.y as u32, image::Rgb([190, 80, 50]));
        }
    }
    if let Some(d) = out.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(d)?;
    }
    img.save(out)?;
    println!("{}", out.display());
    Ok(())
}
