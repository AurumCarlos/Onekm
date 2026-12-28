//! Clear-sky radiance by single scattering with a multiple-scattering estimate. It is
//! evaluated on the CPU into a small table that the shaders sample.

use glam::Vec3;
use rayon::prelude::*;

pub const LUT_W: usize = 128;
pub const LUT_H: usize = 96;

const RG: f32 = 6_360_000.0;
const RT: f32 = 6_460_000.0;
const BR: Vec3 = Vec3::new(5.802e-6, 13.558e-6, 33.1e-6);
const BM: f32 = 4.4e-6;
const BO: Vec3 = Vec3::new(0.65e-6, 1.881e-6, 0.085e-6);
/// Sun radiance scale in scene units.
const SUN: f32 = 16.0;

pub struct Sky {
    pub lut: Vec<[f32; 4]>,
    pub sun: Vec3,
    pub up: Vec3,
    pub side: Vec3,
    pub ground: Vec3,
}

fn ray_exit(h: f32, mu: f32, r: f32) -> Option<f32> {
    let b = h * mu;
    let d = b * b - h * h + r * r;
    if d < 0.0 { None } else { Some(-b + d.sqrt()) }
}

fn hits_ground(h: f32, mu: f32) -> bool {
    mu < 0.0 && h * h * (1.0 - mu * mu) < RG * RG
}

fn density(alt: f32) -> (f32, f32, f32) {
    ((-alt / 8000.0).exp(), (-alt / 1200.0).exp(), (1.0 - (alt - 25_000.0).abs() / 15_000.0).max(0.0))
}

fn transmittance(h: f32, mu: f32) -> Vec3 {
    if hits_ground(h, mu) {
        return Vec3::ZERO;
    }
    let len = ray_exit(h, mu, RT).unwrap_or(0.0);
    let n = 14;
    let mut tau = Vec3::ZERO;
    for i in 0..n {
        // Denser samples near the ground.
        let (a, b) = ((i as f32 / n as f32).powi(2), ((i + 1) as f32 / n as f32).powi(2));
        let t = len * 0.5 * (a + b);
        let r = (h * h + t * t + 2.0 * h * mu * t).sqrt();
        let (dr, dm, d_o) = density(r - RG);
        tau += (BR * dr + Vec3::splat(BM * 1.11 * dm) + BO * d_o) * len * (b - a);
    }
    (-tau).exp()
}

fn radiance(dir: Vec3, sun: Vec3) -> Vec3 {
    let h = RG + 400.0;
    let ground = hits_ground(h, dir.y);
    let len = ray_exit(h, dir.y, if ground { RG } else { RT })
        .map(|far| if ground { -h * dir.y - (h * h * dir.y * dir.y - h * h + RG * RG).max(0.0).sqrt() } else { far })
        .unwrap_or(0.0);
    let mu = dir.dot(sun);
    let pr = 3.0 / (16.0 * std::f32::consts::PI) * (1.0 + mu * mu);
    let g: f32 = 0.76;
    let pm = 3.0 / (8.0 * std::f32::consts::PI) * (1.0 - g * g) * (1.0 + mu * mu)
        / ((2.0 + g * g) * (1.0 + g * g - 2.0 * g * mu).powf(1.5));
    let n = 20;
    let (mut tau, mut l) = (Vec3::ZERO, Vec3::ZERO);
    for i in 0..n {
        let (a, b) = ((i as f32 / n as f32).powi(2), ((i + 1) as f32 / n as f32).powi(2));
        let (t, dt) = (len * 0.5 * (a + b), len * (b - a));
        let p = Vec3::new(0.0, h, 0.0) + dir * t;
        let r = p.length();
        let (dr, dm, d_o) = density(r - RG);
        let ext = BR * dr + Vec3::splat(BM * 1.11 * dm) + BO * d_o;
        let step = ext * dt;
        let tr = (-(tau + step * 0.5)).exp();
        let mu_s = p.dot(sun) / r;
        let ts = transmittance(r.max(RG + 1.0), mu_s);
        let single = (BR * dr * pr + Vec3::splat(BM * dm * pm)) * ts;
        // Light bounced more than once, taken as isotropic.
        let ms = (BR * dr + Vec3::splat(BM * dm))
            * 0.045
            * crate::util::smooth(-0.12, 0.35, mu_s)
            * (Vec3::splat(0.35) + 0.65 * ts);
        l += (single + ms) * tr * dt;
        tau += step;
    }
    let mut c = l * SUN;
    if ground {
        let ts = transmittance(RG + 1.0, sun.y);
        c += (-tau).exp() * ts * sun.y.max(0.0) * Vec3::new(0.10, 0.12, 0.06) / std::f32::consts::PI * SUN;
    }
    c
}

/// `sun` is the direction to the light that casts shadows. At night the moon takes over.
pub fn compute(sun: Vec3, moon: bool, wet: f32) -> Sky {
    let gain = if moon { 0.0085 } else { 1.0 };
    let tint = if moon { Vec3::new(0.72, 0.85, 1.15) } else { Vec3::ONE };
    let grey = crate::util::sat(wet);
    let mut lut: Vec<[f32; 4]> = (0..LUT_W * LUT_H)
        .into_par_iter()
        .map(|i| {
            let az = ((i % LUT_W) as f32 + 0.5) / LUT_W as f32 * std::f32::consts::TAU - std::f32::consts::PI;
            let v = ((i / LUT_W) as f32 + 0.5) / LUT_H as f32 * 2.0 - 1.0;
            let y = v * v.abs();
            let r = (1.0 - y * y).max(0.0).sqrt();
            let c = radiance(Vec3::new(r * az.cos(), y, r * az.sin()), sun) * gain * tint;
            c.extend(1.0).to_array()
        })
        .collect();
    let dir_of = |i: usize| {
        let az = ((i % LUT_W) as f32 + 0.5) / LUT_W as f32 * std::f32::consts::TAU;
        let v = ((i / LUT_W) as f32 + 0.5) / LUT_H as f32 * 2.0 - 1.0;
        // d(y) = 2|v| dv gives the solid angle of a row.
        (az, v * v.abs(), 2.0 * v.abs())
    };
    let (mut up, mut side, mut wu, mut ws) = (Vec3::ZERO, Vec3::ZERO, 0.0, 0.0);
    for (i, c) in lut.iter().enumerate() {
        let (_, y, w) = dir_of(i);
        if y > 0.0 {
            let c = Vec3::new(c[0], c[1], c[2]);
            up += c * w * y;
            wu += w * y;
            let k = w * (1.0 - y * y).sqrt();
            side += c * k;
            ws += k;
        }
    }
    up /= wu;
    side /= ws;
    let mut sun_col = transmittance(RG + 400.0, sun.y) * SUN * gain * tint * crate::util::smooth(-0.02, 0.06, sun.y);
    if grey > 0.0 {
        // Overcast: the sun goes, the dome turns even and grey.
        let l = up.dot(Vec3::new(0.3, 0.6, 0.1)) * 0.9 + sun_col.y * sun.y.max(0.0) * 0.06;
        let dome = Vec3::new(0.93, 0.98, 1.06) * l;
        for (i, c) in lut.iter_mut().enumerate() {
            let (_, y, _) = dir_of(i);
            let t = dome * (0.75 + 0.5 * y.max(0.0));
            for k in 0..3 {
                c[k] += (t[k] - c[k]) * grey * 0.9;
            }
        }
        up = up.lerp(dome * 1.15, grey);
        side = side.lerp(dome * 0.85, grey);
        sun_col *= 1.0 - 0.93 * grey;
    }
    // Airglow and starlight, so a moonless hollow is not pure black.
    let floor = Vec3::new(0.0016, 0.0021, 0.0032);
    up += floor;
    side += floor * 0.8;
    let ground = (sun_col * sun.y.max(0.0) * 0.30 + up * 0.55) * Vec3::new(0.108, 0.106, 0.092);
    // Clouds and neighbouring slopes wash out part of the blue.
    let wash = |c: Vec3, k: f32| c.lerp(Vec3::splat(c.dot(Vec3::new(0.25, 0.60, 0.15))), k);
    let (up, side) = (wash(up, 0.60), wash(side, 0.50));
    Sky { lut, sun: sun_col, up, side, ground }
}
