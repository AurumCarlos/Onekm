//! A small path tracer over boxes, cylinders and flat ground. It is slow, plain and right: the
//! clay scene of the studio is drawn by both, and the light of stills is judged against it.

use crate::atmosphere::{self, LUT_H, LUT_W};
use crate::gfx::{Camera, sun_dir};
use crate::util::*;
use crate::world::{Part, shape};
use glam::{Mat3, Quat, Vec3};
use rayon::prelude::*;
use std::f32::consts::{PI, TAU};

/// The one colour of the clay scene, in the shaders too.
pub const CLAY: f32 = 0.25;

struct Solid {
    c: Vec3,
    r: Mat3,
    h: Vec3,
    round: bool,
}
struct Node {
    lo: Vec3,
    hi: Vec3,
    /// Leaf: first solid and count. Branch: index of the right child, 0.
    a: u32,
    n: u32,
}
struct Scene {
    solids: Vec<Solid>,
    nodes: Vec<Node>,
    ground: f32,
}

fn reach(s: &Solid) -> Vec3 {
    let a = |i: usize| s.r.col(i).abs() * s.h[i];
    a(0) + a(1) + a(2)
}

fn build(s: &mut [Solid], first: u32, nodes: &mut Vec<Node>) {
    let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
    for x in s.iter() {
        lo = lo.min(x.c - reach(x));
        hi = hi.max(x.c + reach(x));
    }
    let me = nodes.len();
    nodes.push(Node { lo, hi, a: first, n: s.len() as u32 });
    if s.len() > 4 {
        let e = hi - lo;
        let k = if e.x > e.y && e.x > e.z { 0 } else if e.y > e.z { 1 } else { 2 };
        s.sort_by(|a, b| a.c[k].total_cmp(&b.c[k]));
        let m = s.len() / 2;
        let (l, r) = s.split_at_mut(m);
        build(l, first, nodes);
        nodes[me].n = 0;
        nodes[me].a = nodes.len() as u32;
        build(r, first + m as u32, nodes);
    }
}

impl Solid {
    fn hit(&self, o: Vec3, d: Vec3, far: f32) -> Option<(f32, Vec3)> {
        let t = self.r.transpose();
        let (o, d) = (t * (o - self.c), t * d);
        let slab = |k: usize| {
            let (a, b) = ((-self.h[k] - o[k]) / d[k], (self.h[k] - o[k]) / d[k]);
            (a.min(b), a.max(b))
        };
        let (mut near, mut out, mut n) = (f32::MIN, f32::MAX, Vec3::ZERO);
        let mut cut = |a: f32, b: f32, m: Vec3| {
            if a > near {
                (near, n) = (a, m);
            }
            out = out.min(b);
        };
        let axis = |k: usize| Vec3::AXES[k] * -d[k].signum();
        if self.round {
            let (a, b, c) = (d.x * d.x + d.z * d.z, o.x * d.x + o.z * d.z, o.x * o.x + o.z * o.z - self.h.x * self.h.x);
            let q = b * b - a * c;
            if q <= 0.0 {
                return None;
            }
            let (t0, t1) = ((-b - q.sqrt()) / a, (-b + q.sqrt()) / a);
            let p = o + d * t0;
            cut(t0, t1, Vec3::new(p.x, 0.0, p.z) / self.h.x);
            let (a, b) = slab(1);
            cut(a, b, axis(1));
        } else {
            for k in 0..3 {
                let (a, b) = slab(k);
                cut(a, b, axis(k));
            }
        }
        (near < out && near > 1e-4 && near < far).then(|| (near, self.r * n))
    }
}

impl Scene {
    fn hit(&self, o: Vec3, d: Vec3) -> Option<(f32, Vec3)> {
        let mut best = None;
        let mut far = 400.0;
        let g = (self.ground - o.y) / d.y;
        if g > 1e-4 && g < far {
            far = g;
            best = Some((g, Vec3::Y));
        }
        let inv = d.recip();
        let mut stack = [0u32; 48];
        let mut top = 1;
        while top > 0 {
            top -= 1;
            let k = stack[top];
            let n = &self.nodes[k as usize];
            let (a, b) = ((n.lo - o) * inv, (n.hi - o) * inv);
            if a.min(b).max_element().max(0.0) > a.max(b).min_element().min(far) {
                continue;
            }
            if n.n > 0 {
                for s in &self.solids[n.a as usize..(n.a + n.n) as usize] {
                    if let Some(h) = s.hit(o, d, far) {
                        far = h.0;
                        best = Some(h);
                    }
                }
            } else {
                stack[top] = k + 1;
                stack[top + 1] = n.a;
                top += 2;
            }
        }
        best
    }
}

/// Radiance of every pixel, and what part of it is direct sun.
pub fn trace(parts: &[Part], ground: f32, cam: &Camera, hour: f32, size: (u32, u32), rays: u32) -> Vec<Vec3> {
    let mut solids: Vec<Solid> = parts
        .iter()
        .map(|p| {
            let q = p.rot.map(|x| x as f32 / 32767.0);
            let round = p.shape_mat & 0xff == shape::CYL;
            Solid { c: Vec3::from(p.pos), r: Mat3::from_quat(Quat::from_array(q).normalize()), h: Vec3::from(p.half), round }
        })
        .collect();
    let mut nodes = vec![];
    build(&mut solids, 0, &mut nodes);
    let s = Scene { solids, nodes, ground };
    let sun = sun_dir(hour, -0.09);
    let sky = atmosphere::compute(sun, false, 0.0);
    let dome = |d: Vec3| {
        let az = (d.z.atan2(d.x) + PI) / TAU * LUT_W as f32;
        let v = (0.5 + 0.5 * d.y.signum() * d.y.abs().sqrt()) * LUT_H as f32;
        let c = sky.lut[(v as usize).min(LUT_H - 1) * LUT_W + (az as usize).min(LUT_W - 1)];
        Vec3::new(c[0], c[1], c[2])
    };
    let f = cam.dir();
    let r = f.cross(Vec3::Y).normalize();
    let u = r.cross(f);
    let tan = (cam.fov * 0.5).tan();
    let (w, h) = size;
    (0..w * h)
        .into_par_iter()
        .map(|i| {
            let mut rng = Rng::new(i as u64, 4242);
            let mut sum = Vec3::ZERO;
            for _ in 0..rays {
                let x = ((i % w) as f32 + rng.f()) / w as f32 * 2.0 - 1.0;
                let y = 1.0 - ((i / w) as f32 + rng.f()) / h as f32 * 2.0;
                let mut d = (f + r * x * tan * w as f32 / h as f32 + u * y * tan).normalize();
                let mut o = cam.pos;
                let mut k = 1.0;
                for bounce in 0..7 {
                    let Some((t, n)) = s.hit(o, d) else {
                        sum += dome(d) * k;
                        break;
                    };
                    let n = if n.dot(d) > 0.0 { -n } else { n };
                    o += d * t + n * 4e-4;
                    k *= CLAY;
                    // The sun is half a degree wide.
                    let (a, q) = (rng.f() * TAU, 0.00465 * rng.f().sqrt());
                    let e = sun.any_orthonormal_vector();
                    let to = (sun + (e * a.cos() + sun.cross(e) * a.sin()) * q).normalize();
                    let c = n.dot(to);
                    if c > 0.0 && s.hit(o, to).is_none() {
                        sum += sky.sun * c / PI * k;
                    }
                    if bounce == 6 {
                        break;
                    }
                    let (a, z) = (rng.f() * TAU, 1.0 - 2.0 * rng.f());
                    let e = (1.0 - z * z).max(0.0).sqrt();
                    d = (n + Vec3::new(e * a.cos(), e * a.sin(), z) * 0.9999).normalize();
                }
            }
            sum / rays as f32
        })
        .collect()
}

/// The tone curve of `post.wgsl`, for a picture that can be laid beside a still.
pub fn develop(px: &[Vec3], size: (u32, u32)) -> image::RgbImage {
    let lum = |c: Vec3| c.dot(Vec3::new(0.2126, 0.7152, 0.0722));
    let (mut a, mut sq, mut wt) = (0.0, 0.0, 0.0);
    for (i, c) in px.iter().enumerate() {
        let q = Vec3::new((i as u32 % size.0) as f32 / size.0 as f32 - 0.5, (i as u32 / size.0) as f32 / size.1 as f32 - 0.5, 0.0);
        let k = (-3.0 * q.length_squared()).exp();
        a += k * lum(*c).max(1e-5).log2();
        sq += k * lum(*c).powi(2);
        wt += k;
    }
    let l = (a / wt).exp2();
    let e = 0.20 / (l + 0.0045) / ((sq / wt).sqrt() / (l + 1e-4)).powf(0.36).clamp(1.0, 1.40);
    let m = Mat3::from_cols_array(&[0.842479, 0.042328, 0.042376, 0.078434, 0.878469, 0.078434, 0.079224, 0.079166, 0.879143]);
    let o = Mat3::from_cols_array(&[1.196879, -0.052897, -0.052972, -0.098021, 1.151903, -0.098043, -0.09903, -0.098961, 1.151074]);
    image::RgbImage::from_fn(size.0, size.1, |x, y| {
        let q = Vec3::new(x as f32 / size.0 as f32 - 0.5, y as f32 / size.1 as f32 - 0.5, 0.0);
        let c = px[(y * size.0 + x) as usize] * e * (1.0 - 0.22 * q.length_squared()) * 0.92;
        let v = (m * c).max(Vec3::splat(1e-10)).map(|x| (x.log2().clamp(-12.47393, 4.026069) + 12.47393) / 16.5);
        let y = v.map(|x| 15.5 * x.powi(6) - 40.14 * x.powi(5) + 31.96 * x.powi(4) - 6.868 * x.powi(3) + 0.4298 * x * x + 0.1191 * x - 0.00232);
        let l = lum(y);
        let y = Vec3::splat(l) + 1.34 * (y.max(Vec3::ZERO).map(|x| x.powf(1.3)) * 1.07 - l);
        // The curve is already in display space: the target converts back with its own gamma.
        let c = (o * y).clamp(Vec3::ZERO, Vec3::ONE);
        image::Rgb([c.x, c.y, c.z].map(|v| (v * 255.0).round() as u8))
    })
}
