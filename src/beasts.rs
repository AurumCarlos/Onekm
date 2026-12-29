//! The larger animals. Each body is a few capsules melted into one skin, coloured point by
//! point, and drawn by the pipeline of the trees so that it casts and receives shadows.
//! They hold still, as animals do when someone walks up.

use crate::terrain::{HALF, Terrain};
use crate::trees::{Form, Library, Variant, WoodVertex};
use crate::util::*;
use crate::ways::Path;
use crate::world::{Maps, Tree, land};
use glam::{Vec2, Vec3};
use std::f32::consts::TAU;
use rayon::prelude::*;

/// Species number of the first animal in the wood pipeline.
pub const FIRST: u32 = 40;

pub const NAMES: [&str; 13] = [
    "Roe deer", "Roe deer, grazing", "Wild boar", "Wild boar, rooting", "Red fox", "Red squirrel", "Jay",
    "Great spotted woodpecker", "Ewe", "Ewe, grazing", "Ewe, lying", "Aubrac cow", "Aubrac cow, grazing",
];

#[derive(Clone)]
pub struct Beast {
    pub kind: usize,
    pub pos: Vec3,
    pub yaw: f32,
    pub slope: Vec2,
    pub size: f32,
}

/// A capsule: two ends, two radii, tint.
struct Limb {
    a: Vec3,
    b: Vec3,
    ra: f32,
    rb: f32,
    col: [f32; 3],
}
#[derive(Default)]
struct Body {
    limbs: Vec<Limb>,
    /// Eyes, noses, hooves: hard shiny spots painted over the coat.
    spots: Vec<(Vec3, f32, [f32; 3], f32)>,
    melt: f32,
    cell: f32,
    /// Strength and grain of the unevenness of the coat.
    rough: (f32, f32),
}

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}
fn flip(p: Vec3) -> Vec3 {
    v(p.x, p.y, -p.z)
}

impl Body {
    fn new(cell: f32, melt: f32, rough: (f32, f32)) -> Self {
        Body { cell, melt, rough, ..Default::default() }
    }
    fn limb(&mut self, a: Vec3, ra: f32, b: Vec3, rb: f32, col: [f32; 3]) {
        self.limbs.push(Limb { a, b, ra, rb, col });
    }
    /// The same limb on both sides.
    fn pair(&mut self, a: Vec3, ra: f32, b: Vec3, rb: f32, col: [f32; 3]) {
        self.limb(a, ra, b, rb, col);
        self.limb(flip(a), ra, flip(b), rb, col);
    }
    /// A leg through its joints; the four of them are never quite in step.
    fn leg(&mut self, side: f32, pts: &[(f32, f32, f32)], z: f32, shift: f32, cols: [[f32; 3]; 2]) {
        for (k, w) in pts.windows(2).enumerate() {
            let at = |p: (f32, f32, f32)| {
                let top = pts[0].1;
                v(p.0 + shift * (1.0 - p.1 / top), p.1, side * z * (0.75 + 0.25 * p.1 / top))
            };
            self.limb(at(w[0]), w[0].2, at(w[1]), w[1].2, cols[(k > 0) as usize]);
        }
    }
    fn spot(&mut self, p: Vec3, r: f32, col: [f32; 3], gloss: f32) {
        self.spots.push((p, r, col, gloss));
        self.spots.push((flip(p), r, col, gloss));
    }

    fn dist(&self, p: Vec3) -> f32 {
        let mut s = 0.0;
        for l in &self.limbs {
            let ab = l.b - l.a;
            let t = ((p - l.a).dot(ab) / ab.length_squared().max(1e-9)).clamp(0.0, 1.0);
            let r = lerp(l.ra, l.rb, t);
            let d = p.distance(l.a + ab * t) - r;
            // Thin limbs melt over shorter distances than thick ones.
            if d < 6.0 * self.melt {
                s += exp(-d / self.melt);
            }
        }
        if s > 0.0 { -self.melt * ln(s) } else { 1.0 }
    }
    fn skin(&self, p: Vec3) -> f32 {
        let n = noise(3, p.x * self.rough.1 + p.y * 7.0, p.z * self.rough.1 + p.y * self.rough.1)
            + 0.5 * noise(4, (p.x - p.y) * self.rough.1 * 2.1, (p.z + p.x * 0.3) * self.rough.1 * 2.1);
        self.dist(p) - self.rough.0 * n
    }
    fn colour(&self, p: Vec3) -> ([f32; 3], f32) {
        let (mut c, mut w) = (Vec3::ZERO, 0.0);
        for l in &self.limbs {
            let ab = l.b - l.a;
            let t = ((p - l.a).dot(ab) / ab.length_squared().max(1e-9)).clamp(0.0, 1.0);
            let d = p.distance(l.a + ab * t) - lerp(l.ra, l.rb, t);
            let k = exp(-(d.max(-0.02)) / (self.melt * 0.7)).min(1e6);
            c += Vec3::from(l.col) * k;
            w += k;
        }
        let mut c = c / w.max(1e-12);
        let n = noise(9, p.x * 14.0 + p.y * 5.0, p.z * 14.0 - p.y * 11.0);
        c *= 1.0 + 0.16 * n;
        let mut gloss = 0.92;
        for (q, r, col, g) in &self.spots {
            let k = 1.0 - smooth(0.75, 1.1, p.distance(*q) / r);
            c = c.lerp(Vec3::from(*col), k);
            gloss = lerp(gloss, *g, k);
        }
        (c.to_array(), gloss)
    }

    /// Naive surface nets over the box of the body.
    fn mesh(&self, species: u32) -> (Vec<WoodVertex>, Vec<u32>) {
        let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for l in &self.limbs {
            for (p, r) in [(l.a, l.ra), (l.b, l.rb)] {
                lo = lo.min(p - Vec3::splat(r));
                hi = hi.max(p + Vec3::splat(r));
            }
        }
        let e = self.cell;
        lo -= Vec3::splat(self.melt + self.rough.0 + 2.0 * e);
        hi += Vec3::splat(self.melt + self.rough.0 + 2.0 * e);
        let n = ((hi - lo) / e).ceil().as_uvec3() + 1;
        let (nx, ny, nz) = (n.x as usize, n.y as usize, n.z as usize);
        let at = |x: usize, y: usize, z: usize| (z * ny + y) * nx + x;
        let pos = |x: usize, y: usize, z: usize| lo + v(x as f32, y as f32, z as f32) * e;
        let mut f = vec![0.0f32; nx * ny * nz];
        for z in 0..nz {
            for y in 0..ny {
                for x in 0..nx {
                    f[at(x, y, z)] = self.skin(pos(x, y, z));
                }
            }
        }
        let mut id = vec![u32::MAX; f.len()];
        let mut verts = vec![];
        for z in 0..nz - 1 {
            for y in 0..ny - 1 {
                for x in 0..nx - 1 {
                    let c: [f32; 8] = std::array::from_fn(|k| f[at(x + (k & 1), y + (k >> 1 & 1), z + (k >> 2))]);
                    let inside = c.iter().filter(|d| **d < 0.0).count();
                    if inside == 0 || inside == 8 {
                        continue;
                    }
                    let (mut p, mut m) = (Vec3::ZERO, 0.0);
                    for a in 0..8usize {
                        for bit in [1usize, 2, 4] {
                            let b = a | bit;
                            if b == a || (c[a] < 0.0) == (c[b] < 0.0) {
                                continue;
                            }
                            let t = c[a] / (c[a] - c[b]);
                            let corner = |k: usize| v((k & 1) as f32, (k >> 1 & 1) as f32, (k >> 2) as f32);
                            p += corner(a).lerp(corner(b), t);
                            m += 1.0;
                        }
                    }
                    let q = pos(x, y, z) + p / m * e;
                    let h = e * 0.6;
                    let g = v(
                        self.skin(q + Vec3::X * h) - self.skin(q - Vec3::X * h),
                        self.skin(q + Vec3::Y * h) - self.skin(q - Vec3::Y * h),
                        self.skin(q + Vec3::Z * h) - self.skin(q - Vec3::Z * h),
                    )
                    .normalize_or(Vec3::Y);
                    let (col, gloss) = self.colour(q);
                    let o = crate::shapes::oct(g);
                    id[at(x, y, z)] = verts.len() as u32;
                    verts.push(WoodVertex {
                        p: q.to_array(),
                        n: [(o.x * 32767.0) as i16, (o.y * 32767.0) as i16],
                        uv: [col[0], col[1], col[2], gloss],
                        sp: [species as u16, 0],
                    });
                }
            }
        }
        let mut idx = vec![];
        for z in 1..nz - 1 {
            for y in 1..ny - 1 {
                for x in 1..nx - 1 {
                    let here = f[at(x, y, z)] < 0.0;
                    let mut quad = |there: f32, q: [usize; 4]| {
                        if here == (there < 0.0) {
                            return;
                        }
                        let q = q.map(|k| id[k]);
                        if q.contains(&u32::MAX) {
                            return;
                        }
                        let [a, b, c, d] = if here { q } else { [q[3], q[2], q[1], q[0]] };
                        idx.extend([a, b, c, a, c, d]);
                    };
                    quad(f[at(x + 1, y, z)], [at(x, y - 1, z - 1), at(x, y, z - 1), at(x, y, z), at(x, y - 1, z)]);
                    quad(f[at(x, y + 1, z)], [at(x - 1, y, z - 1), at(x - 1, y, z), at(x, y, z), at(x, y, z - 1)]);
                    quad(f[at(x, y, z + 1)], [at(x - 1, y - 1, z), at(x, y - 1, z), at(x, y, z), at(x - 1, y, z)]);
                }
            }
        }
        (verts, idx)
    }
}

const BLACK: [f32; 3] = [0.012, 0.010, 0.009];

fn deer(low: bool) -> Body {
    let coat = [0.150, 0.098, 0.060];
    let (pale, dark) = ([0.46, 0.41, 0.33], [0.085, 0.060, 0.042]);
    let mut b = Body::new(0.0105, 0.016, (0.0016, 38.0));
    b.limb(v(0.27, 0.56, 0.0), 0.125, v(-0.05, 0.545, 0.0), 0.125, coat);
    b.limb(v(-0.05, 0.545, 0.0), 0.120, v(-0.31, 0.59, 0.0), 0.128, coat);
    b.limb(v(0.12, 0.47, 0.0), 0.075, v(-0.16, 0.48, 0.0), 0.060, [0.20, 0.145, 0.095]);
    b.limb(v(-0.405, 0.60, 0.0), 0.052, v(-0.39, 0.54, 0.0), 0.050, pale);
    let (n0, n1, h1) = if low {
        (v(0.36, 0.60, 0.0), v(0.60, 0.33, 0.02), v(0.70, 0.155, 0.03))
    } else {
        (v(0.35, 0.64, 0.0), v(0.47, 0.93, 0.0), v(0.625, 0.885, 0.0))
    };
    b.limb(n0, 0.088, n1, 0.047, coat);
    let f = (h1 - n1).normalize();
    let up = if low { v(0.85, 0.5, 0.0) } else { v(0.25, 1.0, 0.0) }.normalize();
    let up = (up - f * up.dot(f)).normalize();
    b.limb(n1 + f * 0.01, 0.056, n1 + f * 0.09, 0.042, coat);
    b.limb(n1 + f * 0.09, 0.038, h1, 0.022, dark);
    b.limb(h1 - f * 0.02 - up * 0.013, 0.016, h1 - up * 0.013, 0.014, pale);
    for s in [-1.0f32, 1.0] {
        let e = n1 + up * 0.045 + Vec3::Z * s * 0.034;
        let tip = e + up * 0.105 - f * 0.035 + Vec3::Z * s * 0.062;
        b.limb(e, 0.010, e.lerp(tip, 0.5) + Vec3::Z * s * 0.008, 0.021, coat);
        b.limb(e.lerp(tip, 0.5) + Vec3::Z * s * 0.008, 0.021, tip, 0.005, dark);
        b.limb(e.lerp(tip, 0.3) + f * 0.014, 0.010, e.lerp(tip, 0.75) + f * 0.012, 0.007, pale);
        let k = if s > 0.0 { 0.05 } else { -0.03 };
        b.leg(s, &[(0.27, 0.50, 0.062), (0.255, 0.33, 0.027), (0.275, 0.30, 0.023), (0.268, 0.09, 0.0125), (0.285, 0.055, 0.016), (0.300, 0.018, 0.017)], 0.072, k, [coat, coat]);
        b.leg(s, &[(-0.30, 0.55, 0.095), (-0.245, 0.38, 0.045), (-0.375, 0.295, 0.021), (-0.345, 0.10, 0.0135), (-0.330, 0.055, 0.016), (-0.312, 0.018, 0.017)], 0.076, -k, [coat, coat]);
        b.spots.push((v(0.300 + k, 0.012, s * 0.054), 0.030, BLACK, 0.5));
        b.spots.push((v(-0.312 - k, 0.012, s * 0.057), 0.030, BLACK, 0.5));
    }
    b.spot(n1 + f * 0.058 + up * 0.016 + Vec3::Z * 0.044, 0.013, BLACK, 0.12);
    b.spots.push((h1 + f * 0.020 + up * 0.004, 0.017, BLACK, 0.25));
    b
}

fn boar(low: bool) -> Body {
    let (coat, grey) = ([0.052, 0.041, 0.032], [0.100, 0.084, 0.066]);
    let mut b = Body::new(0.014, 0.024, (0.0050, 34.0));
    b.limb(v(0.26, 0.56, 0.0), 0.215, v(-0.12, 0.52, 0.0), 0.200, coat);
    b.limb(v(-0.12, 0.52, 0.0), 0.200, v(-0.42, 0.51, 0.0), 0.160, coat);
    b.limb(v(0.30, 0.76, 0.0), 0.035, v(-0.25, 0.70, 0.0), 0.020, grey);
    let (n1, h1) = if low { (v(0.52, 0.42, 0.0), v(0.80, 0.085, 0.03)) } else { (v(0.55, 0.56, 0.0), v(0.90, 0.40, 0.03)) };
    b.limb(v(0.34, 0.56, 0.0), 0.190, n1, 0.130, coat);
    let f = (h1 - n1).normalize();
    let up = (Vec3::Y - f * f.y).normalize();
    b.limb(n1, 0.128, n1 + f * 0.17, 0.082, coat);
    b.limb(n1 + f * 0.17, 0.076, h1, 0.040, grey);
    b.limb(h1, 0.040, h1 + f * 0.018, 0.038, [0.085, 0.055, 0.045]);
    b.limb(v(-0.56, 0.56, 0.0), 0.016, v(-0.62, 0.34, 0.03), 0.011, coat);
    for s in [-1.0f32, 1.0] {
        let e = n1 + up * 0.10 + Vec3::Z * s * 0.07;
        b.limb(e, 0.032, e + up * 0.075 - f * 0.01 + Vec3::Z * s * 0.035, 0.026, coat);
        b.limb(e + up * 0.075 - f * 0.01 + Vec3::Z * s * 0.035, 0.026, e + up * 0.14 + Vec3::Z * s * 0.045, 0.006, grey);
        let k = if s > 0.0 { 0.06 } else { -0.05 };
        b.leg(s, &[(0.27, 0.42, 0.090), (0.255, 0.24, 0.045), (0.27, 0.07, 0.026), (0.30, 0.02, 0.028)], 0.115, k, [coat, coat]);
        b.leg(s, &[(-0.36, 0.44, 0.115), (-0.31, 0.27, 0.055), (-0.42, 0.20, 0.032), (-0.385, 0.06, 0.024), (-0.36, 0.02, 0.026)], 0.110, -k, [coat, coat]);
        b.limb(h1 - f * 0.085 + Vec3::Z * s * 0.040, 0.007, h1 - f * 0.055 + up * 0.045 + Vec3::Z * s * 0.052, 0.003, [0.55, 0.50, 0.40]);
    }
    b.spot(n1 + f * 0.125 + up * 0.052 + Vec3::Z * 0.070, 0.013, BLACK, 0.12);
    b
}

fn fox() -> Body {
    let (red, white, sock) = ([0.270, 0.112, 0.042], [0.52, 0.48, 0.42], [0.030, 0.022, 0.018]);
    let mut b = Body::new(0.0075, 0.012, (0.0022, 60.0));
    b.limb(v(0.17, 0.335, 0.0), 0.078, v(-0.20, 0.345, 0.0), 0.070, red);
    b.limb(v(0.20, 0.300, 0.0), 0.050, v(0.05, 0.275, 0.0), 0.030, white);
    b.limb(v(0.21, 0.37, 0.0), 0.062, v(0.32, 0.44, 0.005), 0.047, red);
    b.limb(v(0.32, 0.445, 0.005), 0.052, v(0.365, 0.437, 0.01), 0.042, red);
    b.limb(v(0.365, 0.430, 0.01), 0.030, v(0.45, 0.405, 0.02), 0.012, red);
    b.limb(v(0.355, 0.408, 0.01), 0.025, v(0.44, 0.394, 0.02), 0.009, white);
    b.limb(v(-0.25, 0.345, 0.0), 0.030, v(-0.42, 0.25, 0.01), 0.055, red);
    b.limb(v(-0.42, 0.25, 0.01), 0.056, v(-0.58, 0.185, 0.02), 0.045, red);
    b.limb(v(-0.60, 0.18, 0.02), 0.034, v(-0.665, 0.165, 0.025), 0.012, white);
    for s in [-1.0f32, 1.0] {
        b.limb(v(0.315, 0.485, s * 0.030), 0.018, v(0.310, 0.545, s * 0.044), 0.004, sock);
        let k = if s > 0.0 { 0.07 } else { -0.06 };
        b.leg(s, &[(0.18, 0.30, 0.038), (0.17, 0.18, 0.019), (0.18, 0.03, 0.012), (0.20, 0.012, 0.014)], 0.045, k, [red, sock]);
        b.leg(s, &[(-0.20, 0.32, 0.052), (-0.16, 0.21, 0.026), (-0.245, 0.14, 0.014), (-0.215, 0.03, 0.012), (-0.195, 0.012, 0.014)], 0.045, -k, [red, sock]);
    }
    b.spot(v(0.372, 0.450, 0.036), 0.008, BLACK, 0.12);
    b.spots.push((v(0.460, 0.405, 0.020), 0.011, BLACK, 0.25));
    b
}

fn squirrel() -> Body {
    let (red, white) = ([0.200, 0.075, 0.032], [0.55, 0.50, 0.43]);
    let mut b = Body::new(0.0034, 0.006, (0.0012, 110.0));
    b.limb(v(-0.005, 0.045, 0.0), 0.036, v(0.022, 0.115, 0.0), 0.027, red);
    b.limb(v(0.022, 0.055, 0.0), 0.024, v(0.040, 0.112, 0.0), 0.016, white);
    b.limb(v(0.036, 0.148, 0.0), 0.021, v(0.060, 0.146, 0.0), 0.014, red);
    b.limb(v(0.060, 0.144, 0.0), 0.011, v(0.072, 0.140, 0.0), 0.006, red);
    for (a, ra, c, rc) in [
        (v(-0.020, 0.024, 0.0), 0.018, v(-0.050, 0.036, 0.0), 0.021),
        (v(-0.050, 0.036, 0.0), 0.021, v(-0.056, 0.085, 0.0), 0.027),
        (v(-0.056, 0.085, 0.0), 0.027, v(-0.034, 0.140, 0.0), 0.027),
        (v(-0.034, 0.140, 0.0), 0.027, v(-0.044, 0.180, 0.0), 0.022),
        (v(-0.044, 0.180, 0.0), 0.022, v(-0.078, 0.190, 0.0), 0.010),
    ] {
        b.limb(a, ra, c, rc, red);
    }
    b.pair(v(0.030, 0.164, 0.013), 0.007, v(0.022, 0.198, 0.019), 0.002, red);
    b.pair(v(0.005, 0.035, 0.028), 0.022, v(0.035, 0.010, 0.032), 0.008, red);
    b.pair(v(0.032, 0.105, 0.018), 0.009, v(0.062, 0.100, 0.010), 0.005, red);
    // The hazelnut it holds.
    b.limb(v(0.068, 0.106, 0.0), 0.008, v(0.070, 0.110, 0.0), 0.007, [0.24, 0.13, 0.055]);
    b.spot(v(0.050, 0.153, 0.016), 0.0052, BLACK, 0.10);
    b
}

fn jay() -> Body {
    let (pink, black, white, blue) = ([0.300, 0.190, 0.145], BLACK, [0.62, 0.60, 0.56], [0.050, 0.170, 0.400]);
    let mut b = Body::new(0.0040, 0.006, (0.0005, 90.0));
    b.limb(v(0.030, 0.110, 0.0), 0.042, v(-0.055, 0.095, 0.0), 0.031, pink);
    b.limb(v(0.052, 0.140, 0.0), 0.028, v(0.068, 0.158, 0.0), 0.025, pink);
    b.limb(v(0.088, 0.154, 0.0), 0.010, v(0.120, 0.148, 0.0), 0.003, black);
    b.limb(v(-0.080, 0.095, 0.0), 0.020, v(-0.100, 0.088, 0.0), 0.017, white);
    b.limb(v(-0.110, 0.084, 0.0), 0.014, v(-0.210, 0.062, 0.0), 0.012, black);
    b.pair(v(0.020, 0.112, 0.036), 0.013, v(-0.040, 0.098, 0.034), 0.011, black);
    b.pair(v(0.024, 0.122, 0.040), 0.007, v(-0.004, 0.110, 0.042), 0.006, blue);
    b.pair(v(-0.040, 0.100, 0.034), 0.010, v(-0.110, 0.088, 0.014), 0.006, black);
    b.pair(v(-0.005, 0.075, 0.018), 0.011, v(0.004, 0.012, 0.020), 0.004, [0.17, 0.11, 0.085]);
    b.pair(v(0.004, 0.008, 0.020), 0.004, v(0.030, 0.005, 0.024), 0.003, [0.17, 0.11, 0.085]);
    b.spot(v(0.086, 0.146, 0.018), 0.011, black, 0.8);
    b.spot(v(0.080, 0.163, 0.021), 0.0055, BLACK, 0.10);
    b
}

/// Clings upright; the trunk is at x = 0 and the bird stands off toward +x.
fn woodpecker() -> Body {
    let (black, white, red) = (BLACK, [0.58, 0.55, 0.49], [0.36, 0.040, 0.025]);
    let mut b = Body::new(0.0036, 0.006, (0.0005, 90.0));
    b.limb(v(0.052, 0.000, 0.0), 0.028, v(0.058, 0.075, 0.0), 0.030, black);
    b.limb(v(0.038, 0.010, 0.0), 0.023, v(0.042, 0.075, 0.0), 0.024, white);
    b.limb(v(0.040, -0.025, 0.0), 0.018, v(0.036, -0.040, 0.0), 0.014, red);
    b.limb(v(0.050, 0.118, 0.0), 0.022, v(0.042, 0.128, 0.0), 0.020, black);
    b.limb(v(0.071, 0.112, 0.0), 0.005, v(0.071, 0.119, 0.0), 0.004, red);
    b.limb(v(0.026, 0.128, 0.0), 0.007, v(-0.006, 0.132, 0.0), 0.0022, [0.06, 0.055, 0.05]);
    b.limb(v(0.046, -0.040, 0.0), 0.012, v(0.006, -0.105, 0.0), 0.005, black);
    b.pair(v(0.074, 0.062, 0.022), 0.009, v(0.068, 0.020, 0.024), 0.007, white);
    b.pair(v(0.030, 0.010, 0.014), 0.007, v(0.002, 0.020, 0.018), 0.003, [0.10, 0.09, 0.08]);
    b.spot(v(0.034, 0.120, 0.017), 0.010, white, 0.85);
    b.spot(v(0.036, 0.133, 0.0185), 0.0045, BLACK, 0.10);
    b
}

fn ewe(pose: usize) -> Body {
    let (wool, skin, dirty) = ([0.50, 0.44, 0.335], [0.50, 0.425, 0.34], [0.33, 0.27, 0.185]);
    let mut b = Body::new(0.0125, 0.022, (0.0048, 30.0));
    let y = if pose == 2 { -0.32 } else { 0.0 };
    b.limb(v(0.26, 0.60 + y, 0.0), 0.205, v(-0.28, 0.61 + y, 0.0), 0.220, wool);
    b.limb(v(0.15, 0.52 + y, 0.0), 0.190, v(-0.18, 0.51 + y, 0.0), 0.200, dirty);
    b.limb(v(-0.47, 0.60 + y, 0.0), 0.035, v(-0.53, 0.36 + y.max(-0.12), 0.0), 0.022, dirty);
    let (n1, h1) = match pose {
        1 => (v(0.62, 0.34, 0.05), v(0.77, 0.10, 0.09)),
        2 => (v(0.50, 0.66, 0.05), v(0.68, 0.58, 0.12)),
        _ => (v(0.53, 0.82, 0.03), v(0.72, 0.71, 0.08)),
    };
    b.limb(v(0.33, 0.64 + y, 0.0), 0.165, n1, 0.082, wool);
    let f = (h1 - n1).normalize();
    let up = (if pose == 1 { v(0.9, 0.45, 0.0) } else { Vec3::Y } - f * f.y).normalize();
    b.limb(n1, 0.075, n1 + f * 0.10, 0.056, skin);
    b.limb(n1 + f * 0.10, 0.054, h1, 0.034, skin);
    for s in [-1.0f32, 1.0] {
        let e = n1 + up * 0.030 + Vec3::Z * s * 0.055;
        b.limb(e, 0.016, e + Vec3::Z * s * 0.115 - up * 0.030, 0.012, skin);
        if pose == 2 {
            b.limb(v(0.30, 0.10, s * 0.15), 0.055, v(0.42, 0.05, s * 0.17), 0.030, skin);
            b.limb(v(-0.30, 0.12, s * 0.17), 0.085, v(-0.10, 0.05, s * 0.23), 0.032, dirty);
            continue;
        }
        let k = if s > 0.0 { 0.05 } else { -0.05 };
        b.leg(s, &[(0.27, 0.48, 0.070), (0.26, 0.27, 0.033), (0.265, 0.07, 0.020), (0.285, 0.022, 0.024)], 0.105, k, [dirty, skin]);
        b.leg(s, &[(-0.30, 0.50, 0.095), (-0.27, 0.32, 0.044), (-0.35, 0.25, 0.026), (-0.33, 0.07, 0.020), (-0.31, 0.022, 0.024)], 0.110, -k, [dirty, skin]);
    }
    b.spot(n1 + f * 0.075 + up * 0.024 + Vec3::Z * 0.053, 0.013, BLACK, 0.15);
    b.spots.push((h1 + f * 0.030, 0.024, [0.30, 0.20, 0.16], 0.45));
    b
}

fn cow(low: bool) -> Body {
    let (fawn, dark, pale) = ([0.290, 0.182, 0.092], [0.120, 0.072, 0.042], [0.52, 0.45, 0.34]);
    let mut b = Body::new(0.0215, 0.034, (0.0030, 14.0));
    b.limb(v(0.52, 0.93, 0.0), 0.300, v(0.0, 0.91, 0.0), 0.330, fawn);
    b.limb(v(0.0, 0.91, 0.0), 0.330, v(-0.60, 0.97, 0.0), 0.270, fawn);
    b.limb(v(0.30, 0.80, 0.0), 0.270, v(-0.28, 0.77, 0.0), 0.270, fawn);
    b.limb(v(0.62, 1.20, 0.0), 0.070, v(-0.72, 1.20, 0.0), 0.060, fawn);
    b.limb(v(-0.70, 1.16, 0.16), 0.060, v(-0.70, 1.16, -0.16), 0.060, fawn);
    b.limb(v(-0.42, 0.60, 0.0), 0.105, v(-0.52, 0.56, 0.0), 0.095, pale);
    b.limb(v(-0.90, 1.16, 0.0), 0.026, v(-0.93, 0.56, 0.03), 0.014, fawn);
    b.limb(v(-0.93, 0.56, 0.03), 0.030, v(-0.92, 0.40, 0.03), 0.034, dark);
    let (n1, h1) = if low { (v(1.10, 0.62, 0.04), v(1.34, 0.17, 0.08)) } else { (v(1.08, 1.27, 0.05), v(1.47, 1.02, 0.14)) };
    b.limb(v(0.66, 1.02, 0.0), 0.235, n1, 0.140, dark);
    b.limb(v(0.68, 0.76, 0.0), 0.080, n1.lerp(v(0.68, 0.76, 0.0), 0.45), 0.055, fawn);
    let f = (h1 - n1).normalize();
    let up = (if low { v(1.0, 0.5, 0.0) } else { Vec3::Y } - f * f.dot(if low { v(1.0, 0.5, 0.0) } else { Vec3::Y })).normalize();
    b.limb(n1, 0.135, n1 + f * 0.17, 0.105, fawn);
    b.limb(n1 + f * 0.17, 0.095, h1, 0.066, fawn);
    b.limb(h1 - f * 0.055, 0.074, h1 - f * 0.030, 0.072, pale);
    for s in [-1.0f32, 1.0] {
        let e = n1 + up * 0.070 + Vec3::Z * s * 0.115;
        b.limb(e, 0.030, e + Vec3::Z * s * 0.095 - up * 0.02, 0.046, fawn);
        b.limb(e + Vec3::Z * s * 0.095 - up * 0.02, 0.046, e + Vec3::Z * s * 0.19 - up * 0.045, 0.016, dark);
        // Lyre horns, pale with black tips.
        let h = n1 + up * 0.125 + Vec3::Z * s * 0.070;
        let (h2, h3) = (h + Vec3::Z * s * 0.17 + up * 0.03 + f * 0.05, h + Vec3::Z * s * 0.27 + up * 0.17 + f * 0.08);
        b.limb(h, 0.036, h2, 0.027, pale);
        b.limb(h2, 0.027, h3, 0.019, pale);
        b.limb(h3, 0.018, h3 + up * 0.13 + Vec3::Z * s * 0.045 - f * 0.03, 0.007, BLACK);
        let k = if s > 0.0 { 0.10 } else { -0.08 };
        b.leg(s, &[(0.52, 0.74, 0.130), (0.50, 0.44, 0.068), (0.51, 0.38, 0.056), (0.505, 0.14, 0.036), (0.53, 0.05, 0.054)], 0.180, k, [fawn, dark]);
        b.leg(s, &[(-0.62, 0.86, 0.185), (-0.55, 0.58, 0.090), (-0.71, 0.44, 0.050), (-0.67, 0.15, 0.037), (-0.64, 0.05, 0.054)], 0.180, -k, [fawn, dark]);
        b.spots.push((v(0.53 + k * 0.94, 0.03, s * 0.137), 0.075, BLACK, 0.55));
        b.spots.push((v(-0.64 - k * 0.94, 0.03, s * 0.137), 0.075, BLACK, 0.55));
    }
    // Eyes ringed with black, as if made up.
    b.spot(n1 + f * 0.135 + up * 0.050 + Vec3::Z * 0.105, 0.044, BLACK, 0.8);
    b.spot(n1 + f * 0.135 + up * 0.050 + Vec3::Z * 0.112, 0.020, BLACK, 0.10);
    b.spots.push((h1 + f * 0.060, 0.052, BLACK, 0.30));
    b
}

/// Adds the meshes to the library and returns the index of the first one.
pub fn stock(lib: &mut Library) {
    let bodies = [
        deer(false), deer(true), boar(false), boar(true), fox(), squirrel(), jay(), woodpecker(), ewe(0), ewe(1), ewe(2),
        cow(false), cow(true),
    ];
    let made: Vec<_> = bodies.par_iter().enumerate().map(|(k, b)| b.mesh(FIRST + k as u32)).collect();
    lib.beasts = lib.variants.len();
    for (k, (verts, idx)) in made.into_iter().enumerate() {
        let reach = |f: &dyn Fn(&WoodVertex) -> f32| verts.iter().map(f).fold(0.0f32, f32::max);
        lib.variants.push(Variant {
            species: FIRST + k as u32,
            form: Form::Bush as u8,
            height: reach(&|v| v.p[1]),
            radius: reach(&|v| Vec2::new(v.p[0], v.p[2]).length()),
            base_vertex: lib.verts.len() as i32,
            first_index: lib.idx.len() as u32,
            cuts: vec![(0.0, idx.len() as u32)],
            first_leaf: 0,
            leaf_count: 0,
        });
        lib.verts.extend(verts);
        lib.idx.extend(idx);
    }
}

/// Puts the animals where they would be on an October morning.
pub fn settle(seed: u64, t: &Terrain, maps: &Maps, trees: &[Tree], paths: &[Path], taken: &[(Vec2, f32)]) -> Vec<Beast> {
    let mut rng = Rng::new(seed, 811);
    let mut out: Vec<Beast> = vec![];
    // Trunks, by cells of 4 m.
    let side = (2.0 * HALF / 4.0) as usize + 1;
    let cell = |p: Vec2| {
        let q = ((p + HALF) / 4.0).clamp(Vec2::ZERO, Vec2::splat(side as f32 - 1.0));
        (q.x as usize, q.y as usize)
    };
    let mut bins = vec![vec![]; side * side];
    for t in trees {
        let (x, y) = cell(Vec2::new(t.pos.x, t.pos.z));
        bins[y * side + x].push((Vec2::new(t.pos.x, t.pos.z), t.bole.max(if t.form == Form::Bush { 0.5 * t.radius } else { 0.0 })));
    }
    let free = |p: Vec2, r: f32| {
        let (x, y) = cell(p);
        p.abs().max_element() < HALF - 12.0
            && (y.saturating_sub(1)..=(y + 1).min(side - 1))
                .all(|j| (x.saturating_sub(1)..=(x + 1).min(side - 1)).all(|i| bins[j * side + i].iter().all(|(q, b)| q.distance(p) > r + b)))
            && taken.iter().all(|(q, d)| q.distance(p) > r + d)
            && t.water_dist.d[t.h.index(p)] > 0.6
    };
    let stand = |out: &mut Vec<Beast>, kind: usize, p: Vec2, yaw: f32, size: f32, r: f32| {
        if free(p, r) && out.iter().all(|b| Vec2::new(b.pos.x, b.pos.z).distance(p) > 1.4 * r) {
            // Hooves sink a little into the grass.
            out.push(Beast { kind, pos: Vec3::new(p.x, t.height(p) - 0.008 * size, p.y), yaw, slope: t.h.gradient(p), size });
            return true;
        }
        false
    };
    // Points the walker passes within sight of: far enough to surprise nobody.
    let along: Vec<Vec2> =
        paths.iter().filter(|p| p.looped).flat_map(|p| p.pts.iter().copied().step_by(3)).collect();
    let near = |rng: &mut Rng, lo: f32, hi: f32, ok: &dyn Fn(usize) -> bool| -> Option<(Vec2, Vec2)> {
        for _ in 0..4000 {
            let q = along[rng.below(along.len())];
            let p = q + Vec2::from_angle(rng.f() * TAU) * rng.range(lo, hi);
            if p.abs().max_element() < HALF - 15.0 && ok(t.h.index(p)) && t.h.slope(p) < 0.55 {
                return Some((p, q));
            }
        }
        None
    };
    let wood = |i: usize| maps.canopy.d[i] > 0.5 && maps.path.d[i] > 3.0;
    let grass = |i: usize| matches!(maps.parcel[i][0], land::PASTURE | land::HAY) && maps.canopy.d[i] < 0.25 && maps.path.d[i] > 3.0;
    // Yaw turns +x toward -z in the shader's `rot_y`.
    let face = |from: Vec2, to: Vec2| {
        let d = to - from;
        atan2(d.y, d.x)
    };
    for _ in 0..3 {
        if let Some((p, q)) = near(&mut rng, 14.0, 26.0, &|i| maps.canopy.d[i] > 0.15 && maps.canopy.d[i] < 0.75 && maps.path.d[i] > 6.0) {
            stand(&mut out, 0, p, face(p, q) + 0.5 * rng.signed(), rng.range(0.95, 1.05), 0.7);
            let b = p + Vec2::from_angle(rng.f() * TAU) * rng.range(2.5, 5.0);
            stand(&mut out, 1, b, rng.f() * TAU, rng.range(0.85, 0.98), 0.7);
        }
    }
    for _ in 0..2 {
        if let Some((p, _)) = near(&mut rng, 13.0, 24.0, &wood) {
            let way = rng.f() * TAU;
            for k in 0..3 + rng.below(4) {
                let b = p + Vec2::new(rng.signed(), rng.signed()) * 4.0;
                let size = if k == 0 { 1.08 } else { rng.range(0.45, 0.95) };
                stand(&mut out, if k == 0 { 2 } else { 3 }, b, way + 0.9 * rng.signed(), size, 0.8 * size);
            }
        }
    }
    for _ in 0..2 {
        if let Some((p, q)) = near(&mut rng, 10.0, 20.0, &|i| maps.path.d[i] > 2.0) {
            stand(&mut out, 4, p, face(p, q) + 1.2, 1.0, 0.5);
        }
    }
    for _ in 0..9 {
        if let Some((p, _)) = near(&mut rng, 3.0, 9.0, &|i| maps.canopy.d[i] > 0.5) {
            stand(&mut out, 5, p, rng.f() * TAU, rng.range(0.95, 1.08), 0.15);
        }
        if let Some((p, _)) = near(&mut rng, 4.0, 12.0, &|i| maps.canopy.d[i] > 0.35) {
            stand(&mut out, 6, p, rng.f() * TAU, 1.0, 0.15);
        }
    }
    // Woodpeckers want an old or a dead trunk.
    let old: Vec<&Tree> = trees
        .iter()
        .filter(|t| t.bole > 0.13 && matches!(t.form, Form::Snag | Form::Veteran | Form::Forest) && t.height > 6.0)
        .filter(|t| along.iter().step_by(4).any(|q| q.distance_squared(Vec2::new(t.pos.x, t.pos.z)) < 81.0))
        .collect();
    for _ in 0..6.min(old.len()) {
        let tree = old[rng.below(old.len())];
        let h = rng.range(2.4, 4.6);
        let p = Vec2::new(tree.pos.x, tree.pos.z);
        let q = along.iter().copied().min_by(|a, b| a.distance(p).total_cmp(&b.distance(p))).unwrap();
        let a = face(p, q) + 0.9 * rng.signed();
        let c = p + tree.axis(h) + Vec2::new(cos(a), sin(a)) * tree.bole * 0.93;
        out.push(Beast { kind: 7, pos: Vec3::new(c.x, tree.pos.y + h, c.y), yaw: a, slope: Vec2::ZERO, size: 1.0 });
    }
    // One flock and one small herd, each in its own meadow.
    for (first, count, room, r) in [(8usize, 22usize, 13.0f32, 0.75f32), (11, 8, 17.0, 1.5)] {
        let mut best = (f32::MIN, Vec2::ZERO);
        for _ in 0..600 {
            let p = Vec2::new(rng.signed(), rng.signed()) * (HALF - 60.0);
            let i = t.h.index(p);
            if !grass(i) || out.iter().any(|b| b.kind >= 8 && Vec2::new(b.pos.x, b.pos.z).distance(p) < 90.0) {
                continue;
            }
            let ring = (0..12).filter(|k| grass(t.h.index(p + Vec2::from_angle(*k as f32 * (TAU / 12.0)) * room))).count() as f32;
            let seen = along.iter().step_by(5).map(|q| q.distance(p)).fold(f32::MAX, f32::min);
            let s = ring - 0.05 * (seen - 25.0).abs();
            if s > best.0 {
                best = (s, p);
            }
        }
        if best.0 == f32::MIN {
            continue;
        }
        let way = rng.f() * TAU;
        let field = maps.parcel[t.h.index(best.1)];
        let mut n = 0;
        for _ in 0..count * 12 {
            let p = best.1 + Vec2::new(rng.signed() + rng.signed(), rng.signed() + rng.signed()) * room * 0.55;
            if n >= count || p.abs().max_element() > HALF - 15.0 || maps.parcel[t.h.index(p)] != field || !grass(t.h.index(p)) {
                continue;
            }
            let k = rng.f();
            let kind = if first == 8 { 8 + if k < 0.18 { 0 } else if k < 0.78 { 1 } else { 2 } } else { 11 + (k > 0.35) as usize };
            n += stand(&mut out, kind, p, way + 0.8 * rng.signed(), rng.range(0.92, 1.06), r) as usize;
        }
    }
    out
}

crate::stored!(Beast { kind, pos, yaw, slope, size });
