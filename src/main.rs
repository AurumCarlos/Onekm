#![allow(dead_code)]
mod terrain;
mod util;
use glam::Vec2;

fn main() {
    let seed: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(1);
    let t0 = std::time::Instant::now();
    let t = terrain::generate(seed);
    eprintln!("terrain {:?}", t0.elapsed());
    let n = terrain::N as u32;
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for v in &t.h.d { lo = lo.min(*v); hi = hi.max(*v); }
    eprintln!("h {lo} {hi} streams {:?}", t.streams.iter().map(|s| (s.pts.len(), s.level[0], *s.level.last().unwrap())).collect::<Vec<_>>());
    let mut img = image::RgbImage::new(n, n);
    for (x, y, p) in img.enumerate_pixels_mut() {
        let i = (y * n + x) as usize;
        let q: Vec2 = t.h.pos(i);
        let g = t.h.gradient(q);
        let nn = glam::Vec3::new(-g.x, 1.0, -g.y).normalize();
        let l = nn.dot(glam::Vec3::new(-0.6, 0.6, -0.5).normalize()).max(0.0) * 0.9 + 0.15;
        let mut c = glam::Vec3::new(0.35, 0.5, 0.25);
        c = c.lerp(glam::Vec3::new(0.6, 0.55, 0.5), t.rock.d[i]);
        c = c.lerp(glam::Vec3::new(0.75, 0.68, 0.5), t.scree.d[i]);
        c = c.lerp(glam::Vec3::new(0.7, 0.7, 0.6), t.alluvium.d[i]);
        c *= 1.0 - 0.4 * t.moisture.d[i];
        if t.water_level.d[i] > t.h.d[i] { c = glam::Vec3::new(0.1, 0.3, 0.8); }
        let c = (c * l * 255.0 * 1.3).clamp(glam::Vec3::ZERO, glam::Vec3::splat(255.0));
        *p = image::Rgb([c.x as u8, c.y as u8, c.z as u8]);
    }
    std::fs::create_dir_all("out").unwrap();
    img.save(format!("out/map{seed}.png")).unwrap();
}
