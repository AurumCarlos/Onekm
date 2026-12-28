//! Template meshes shared by all parts, and the small plant templates.
//! Real sizes and irregularities are applied in the vertex shader.

use crate::util::*;
use glam::{Vec2, Vec3};

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ShapeVertex {
    pub a: [f32; 3],
    pub b: [f32; 3],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct PlantVertex {
    pub p: [f32; 3],
    pub n: [f32; 3],
    pub uv: [f32; 4],
}

pub struct Mesh<V> {
    pub v: Vec<V>,
    pub i: Vec<u32>,
}

/// first index, index count, base vertex
pub type Range = (u32, u32, i32);

pub const SHAPES: usize = 6;
pub const LODS: usize = 3;

fn add(out: &mut Mesh<ShapeVertex>, v: Vec<ShapeVertex>, i: Vec<u32>) -> Range {
    let r = (out.i.len() as u32, i.len() as u32, out.v.len() as i32);
    out.v.extend(v);
    out.i.extend(i);
    r
}

fn grid(nu: usize, nv: usize, f: impl Fn(usize, usize) -> (Vec3, Vec3)) -> (Vec<ShapeVertex>, Vec<u32>) {
    let mut v = vec![];
    let mut i = vec![];
    for y in 0..=nv {
        for x in 0..=nu {
            let (a, b) = f(x, y);
            v.push(ShapeVertex { a: a.to_array(), b: b.to_array() });
        }
    }
    let w = (nu + 1) as u32;
    for y in 0..nv as u32 {
        for x in 0..nu as u32 {
            let k = y * w + x;
            i.extend([k, k + w, k + 1, k + 1, k + w, k + w + 1]);
        }
    }
    (v, i)
}

fn join(m: &mut (Vec<ShapeVertex>, Vec<u32>), o: (Vec<ShapeVertex>, Vec<u32>)) {
    let b = m.0.len() as u32;
    m.0.extend(o.0);
    m.1.extend(o.1.iter().map(|i| i + b));
}

fn boxy(lod: usize) -> (Vec<ShapeVertex>, Vec<u32>) {
    let mut m = (vec![], vec![]);
    // Grid lines across a face: bevel edge, flat part, bevel edge.
    let line: Vec<(f32, f32)> = match lod {
        0 => {
            vec![(-1.0, -1.0), (-1.0, -0.4), (-1.0, 0.0), (-0.33, 0.0), (0.33, 0.0), (1.0, 0.0), (1.0, 0.4), (1.0, 1.0)]
        }
        1 => vec![(-1.0, -1.0), (-1.0, 0.0), (1.0, 0.0), (1.0, 1.0)],
        _ => vec![(-1.0, -1.0), (1.0, 1.0)],
    };
    for f in 0..6 {
        let s = if f % 2 == 0 { 1.0 } else { -1.0 };
        let n = [Vec3::X, Vec3::Y, Vec3::Z][f / 2] * s;
        let u = [Vec3::Y, Vec3::Z, Vec3::X][f / 2];
        let v = n.cross(u);
        let k = line.len() - 1;
        let g = grid(k, k, |x, y| {
            let (a, b) = (line[x], line[y]);
            let core = n + u * b.0 + v * a.0;
            // The plain box has no bevel: a normal of length two says so.
            (core, if lod == 2 { n * 2.0 } else { (n + u * b.1 + v * a.1).normalize() })
        });
        join(&mut m, g);
    }
    m
}

fn tube(seg: usize, taper_caps: bool) -> (Vec<ShapeVertex>, Vec<u32>) {
    let ring = |x: usize| {
        let a = x as f32 / seg as f32 * std::f32::consts::TAU;
        Vec3::new(a.cos(), 0.0, -a.sin())
    };
    let rows = if seg > 12 { 4 } else { 1 };
    let mut m = grid(seg, rows, |x, y| {
        let d = ring(x);
        (d + Vec3::Y * (y as f32 / rows as f32 * 2.0 - 1.0), d)
    });
    if taper_caps {
        for s in [1.0f32, -1.0] {
            join(
                &mut m,
                grid(seg, 1, |x, y| {
                    let d = ring(if s > 0.0 { x } else { seg - x });
                    (d * (1.0 - y as f32) + Vec3::Y * s, Vec3::Y * s)
                }),
            );
        }
    }
    m
}

fn sphere(sub: usize) -> (Vec<ShapeVertex>, Vec<u32>) {
    let t = (1.0 + 5f32.sqrt()) / 2.0;
    let mut v: Vec<Vec3> = [
        (-1.0, t, 0.0),
        (1.0, t, 0.0),
        (-1.0, -t, 0.0),
        (1.0, -t, 0.0),
        (0.0, -1.0, t),
        (0.0, 1.0, t),
        (0.0, -1.0, -t),
        (0.0, 1.0, -t),
        (t, 0.0, -1.0),
        (t, 0.0, 1.0),
        (-t, 0.0, -1.0),
        (-t, 0.0, 1.0),
    ]
    .iter()
    .map(|p| Vec3::new(p.0, p.1, p.2).normalize())
    .collect();
    let mut f: Vec<[u32; 3]> = vec![
        [0, 11, 5],
        [0, 5, 1],
        [0, 1, 7],
        [0, 7, 10],
        [0, 10, 11],
        [1, 5, 9],
        [5, 11, 4],
        [11, 10, 2],
        [10, 7, 6],
        [7, 1, 8],
        [3, 9, 4],
        [3, 4, 2],
        [3, 2, 6],
        [3, 6, 8],
        [3, 8, 9],
        [4, 9, 5],
        [2, 4, 11],
        [6, 2, 10],
        [8, 6, 7],
        [9, 8, 1],
    ];
    for _ in 0..sub {
        let mut mid = std::collections::BTreeMap::new();
        let mut g = vec![];
        for t in &f {
            let mut m = [0u32; 3];
            for k in 0..3 {
                let (a, b) = (t[k].min(t[(k + 1) % 3]), t[k].max(t[(k + 1) % 3]));
                m[k] = *mid.entry((a, b)).or_insert_with(|| {
                    v.push(((v[a as usize] + v[b as usize]) * 0.5).normalize());
                    v.len() as u32 - 1
                });
            }
            g.extend([[t[0], m[0], m[2]], [t[1], m[1], m[0]], [t[2], m[2], m[1]], [m[0], m[1], m[2]]]);
        }
        f = g;
    }
    (v.iter().map(|p| ShapeVertex { a: p.to_array(), b: p.to_array() }).collect(), f.concat())
}

fn lathe(seg: usize, rows: usize) -> (Vec<ShapeVertex>, Vec<u32>) {
    let dir = |x: usize| {
        let a = x as f32 / seg as f32 * std::f32::consts::TAU;
        Vec3::new(a.cos(), 0.0, -a.sin())
    };
    let mut m = grid(seg, rows, |x, y| (dir(x) + Vec3::Y * (y as f32 / rows as f32), dir(x)));
    for (s, t) in [(1.0f32, 1.0f32), (-1.0, 0.0)] {
        join(
            &mut m,
            grid(seg, 3, |x, y| {
                let d = dir(if s > 0.0 { x } else { seg - x });
                (d * [1.0, 0.86, 0.80, 0.0][y] + Vec3::Y * t, Vec3::Y * s)
            }),
        );
    }
    m
}

fn tile(seg: usize) -> (Vec<ShapeVertex>, Vec<u32>) {
    let mut m = grid(seg, 1, |x, y| (Vec3::new(1.0 - x as f32 / seg as f32, 0.0, y as f32 * 2.0 - 1.0), Vec3::X));
    if seg > 3 {
        join(&mut m, grid(seg, 1, |x, y| (Vec3::new(x as f32 / seg as f32, 0.0, y as f32 * 2.0 - 1.0), Vec3::ZERO)));
        // The lower lip shows the thickness of the clay.
        for s in [1.0f32, -1.0] {
            join(
                &mut m,
                grid(seg, 1, |x, y| {
                    let t = x as f32 / seg as f32;
                    (Vec3::new(if s > 0.0 { 1.0 - t } else { t }, 0.0, s), Vec3::new(1.0 - y as f32, 0.0, s))
                }),
            );
        }
    }
    m
}

fn ring(seg: usize, tube: usize) -> (Vec<ShapeVertex>, Vec<u32>) {
    grid(seg, tube, |x, y| {
        let a = x as f32 / seg as f32 * std::f32::consts::TAU;
        let b = y as f32 / tube as f32 * std::f32::consts::TAU;
        (Vec3::new(a.cos(), 0.0, a.sin()), Vec3::new(b.cos(), b.sin(), 0.0))
    })
}

pub fn part_shapes() -> (Mesh<ShapeVertex>, [[Range; LODS]; SHAPES]) {
    let mut m = Mesh { v: vec![], i: vec![] };
    let mut r = [[(0, 0, 0); LODS]; SHAPES];
    for l in 0..LODS {
        let all = [
            boxy(l),
            tube([24, 12, 6][l], true),
            sphere([3, 2, 1][l]),
            lathe([28, 16, 10][l], [18, 10, 7][l]),
            tile([9, 5, 3][l]),
            ring([32, 16, 10][l], [10, 6, 4][l]),
        ];
        for (s, (v, i)) in all.into_iter().enumerate() {
            r[s][l] = add(&mut m, v, i);
        }
    }
    (m, r)
}

pub const PLANTS: usize = 10;

struct Pb {
    m: Mesh<PlantVertex>,
}

impl Pb {
    fn quad_strip(&mut self, pts: &[(Vec3, Vec3, f32)], n: Vec3, organ: f32) {
        // Points along the axis, side vector, position 0..1.
        let b = self.m.v.len() as u32;
        for (p, s, t) in pts {
            for u in [-1.0f32, 0.0, 1.0] {
                let nn = (n + s.normalize_or_zero() * u * 0.35).normalize();
                self.m.v.push(PlantVertex {
                    p: (*p + *s * u + n * u.abs() * s.length() * 0.25).to_array(),
                    n: nn.to_array(),
                    uv: [u, *t, organ, 0.0],
                });
            }
        }
        for k in 0..pts.len() as u32 - 1 {
            for c in 0..2 {
                let q = b + k * 3 + c;
                self.m.i.extend([q, q + 1, q + 3, q + 1, q + 4, q + 3]);
            }
        }
    }
    /// Leaf or petal: starts at `p`, runs along `d`, arches toward `n`.
    #[allow(clippy::too_many_arguments)]
    fn leaf(&mut self, p: Vec3, d: Vec3, n: Vec3, len: f32, width: f32, droop: f32, organ: f32) {
        let side = d.cross(n).normalize() * width * 0.5;
        let k = 6;
        let pts: Vec<_> = (0..=k)
            .map(|i| {
                let t = i as f32 / k as f32;
                (p + d * len * t - n * droop * len * t * t, side, t)
            })
            .collect();
        self.quad_strip(&pts, n, organ);
    }
    fn stem(&mut self, p: &[Vec3], r0: f32, r1: f32, organ: f32) {
        let b = self.m.v.len() as u32;
        let seg = 5u32;
        for (k, q) in p.iter().enumerate() {
            let t = k as f32 / (p.len() - 1) as f32;
            for s in 0..seg {
                let a = s as f32 / seg as f32 * std::f32::consts::TAU;
                let d = Vec3::new(a.cos(), 0.0, a.sin());
                self.m.v.push(PlantVertex {
                    p: (*q + d * lerp(r0, r1, t)).to_array(),
                    n: d.to_array(),
                    uv: [a / std::f32::consts::TAU, t, organ, 0.0],
                });
            }
        }
        for k in 0..p.len() as u32 - 1 {
            for s in 0..seg {
                let (a, c) = (b + k * seg + s, b + k * seg + (s + 1) % seg);
                self.m.i.extend([a, a + seg, c, c, a + seg, c + seg]);
            }
        }
    }
    fn dome(&mut self, c: Vec3, r: f32, h: f32, organ: f32, seg: u32, rows: u32) {
        let b = self.m.v.len() as u32;
        for y in 0..=rows {
            let t = y as f32 / rows as f32 * std::f32::consts::FRAC_PI_2;
            for s in 0..=seg {
                let a = s as f32 / seg as f32 * std::f32::consts::TAU;
                let d = Vec3::new(a.cos() * t.cos(), t.sin(), a.sin() * t.cos());
                self.m.v.push(PlantVertex {
                    p: (c + d * Vec3::new(r, h, r)).to_array(),
                    n: d.to_array(),
                    uv: [d.x, d.z, organ, 0.0],
                });
            }
        }
        let w = seg + 1;
        for y in 0..rows {
            for s in 0..seg {
                let k = b + y * w + s;
                self.m.i.extend([k, k + w, k + 1, k + 1, k + w, k + w + 1]);
            }
        }
    }
}

fn polar(a: f32, up: f32) -> Vec3 {
    Vec3::new(a.cos(), up, a.sin()).normalize()
}

/// Unit-height plants: daisy, buttercup, knapweed, poppy, fern, broad herb, wheat ear,
/// cabbage, leek, mushroom.
pub fn plants() -> (Mesh<PlantVertex>, [Range; PLANTS]) {
    let mut pb = Pb { m: Mesh { v: vec![], i: vec![] } };
    let mut out = [(0, 0, 0); PLANTS];
    let mut rng = Rng::new(0x71a2, 9);
    for (s, slot) in out.iter_mut().enumerate() {
        let first = pb.m.i.len() as u32;
        match s {
            0..=3 => {
                let heads = [1, 3, 2, 1][s];
                for h in 0..heads {
                    let a = h as f32 * 2.3 + 0.4;
                    let hh = 1.0 - 0.17 * h as f32;
                    let lean = 0.05 + 0.12 * h as f32;
                    let pts: Vec<Vec3> = (0..=5)
                        .map(|k| {
                            let t = k as f32 / 5.0;
                            Vec3::new(a.cos() * lean * t * t, t * hh, a.sin() * lean * t * t)
                        })
                        .collect();
                    pb.stem(&pts, 0.0060, 0.0040, 0.0);
                    let top = *pts.last().unwrap();
                    let (np, len, wid, up) = [
                        (17, 0.052, 0.018, 0.12),
                        (5, 0.040, 0.040, 0.75),
                        (22, 0.045, 0.012, 0.7),
                        (5, 0.088, 0.105, 0.55),
                    ][s];
                    for k in 0..np {
                        let b = k as f32 / np as f32 * std::f32::consts::TAU + rng.f() * 0.15;
                        let d = polar(b, up + 0.12 * rng.signed());
                        let n = (Vec3::Y - d * d.y).normalize();
                        pb.leaf(
                            top + d * 0.008,
                            d,
                            n,
                            len * rng.range(0.88, 1.1),
                            wid,
                            if s == 0 { 0.15 } else { -0.25 },
                            2.0,
                        );
                    }
                    let (r, h) = [(0.019, 0.013), (0.011, 0.012), (0.018, 0.022), (0.016, 0.022)][s];
                    pb.dome(top - Vec3::Y * 0.002, r, h, 3.0, 9, 4);
                    if s == 2 {
                        pb.dome(top - Vec3::Y * 0.030, 0.019, 0.034, 0.0, 8, 3);
                    }
                }
                for k in 0..[7, 8, 7, 9][s] {
                    let b = k as f32 * 2.4;
                    let y = if k < 4 { 0.02 } else { 0.08 * k as f32 };
                    let d = polar(b, 0.55);
                    let n = (Vec3::Y - d * d.y).normalize();
                    pb.leaf(Vec3::Y * y, d, n, rng.range(0.13, 0.24), rng.range(0.035, 0.06), 0.45, 1.0);
                }
            }
            4 => {
                for f in 0..9 {
                    let a = f as f32 / 9.0 * std::f32::consts::TAU + rng.f() * 0.4;
                    let d = Vec3::new(a.cos(), 0.0, a.sin());
                    let len = rng.range(0.8, 1.05);
                    let at = |t: f32| d * (0.85 * t.powf(1.25)) * len + Vec3::Y * (0.95 * t - 0.52 * t * t * t) * len;
                    pb.stem(&(0..=7).map(|k| at(k as f32 / 7.0)).collect::<Vec<_>>(), 0.007, 0.002, 0.0);
                    for k in 2..25 {
                        let t = k as f32 / 25.0;
                        let p = at(t);
                        let along = (at((t + 0.02).min(1.0)) - at(t - 0.02)).normalize();
                        let side = along.cross(Vec3::Y).normalize();
                        let n = side.cross(along).normalize();
                        let l = 0.20 * (1.0 - t).powf(0.6) * smooth(0.0, 0.22, t) + 0.012;
                        for s in [-1.0f32, 1.0] {
                            pb.leaf(p, (side * s + along * 0.35).normalize(), n, l, l * 0.24 + 0.006, 0.22, 1.0);
                        }
                    }
                }
            }
            5 => {
                for k in 0..9 {
                    let a = k as f32 * 2.4 + rng.f() * 0.4;
                    let up = 0.25 + 0.07 * k as f32;
                    let d = polar(a, up);
                    let n = (Vec3::Y - d * d.y).normalize();
                    pb.leaf(Vec3::ZERO, d, n, rng.range(0.8, 1.15), rng.range(0.34, 0.46), 0.30, 1.0);
                }
            }
            6 => {
                pb.stem(&[Vec3::ZERO, Vec3::new(0.01, 0.5, 0.0), Vec3::new(0.04, 0.92, 0.01)], 0.003, 0.002, 4.0);
                let ear = |t: f32| Vec3::new(0.04 + 0.05 * t * t, 0.90 + 0.10 * t, 0.01);
                for k in 0..11 {
                    let t = k as f32 / 11.0;
                    for s in [-1.0f32, 1.0] {
                        let a = s * 0.9 + k as f32 * 0.25;
                        let d = Vec3::new(a.sin() * 0.45, 1.0, a.cos() * 0.45 * s).normalize();
                        let n = Vec3::new(a.sin(), 0.3, a.cos() * s).normalize();
                        pb.leaf(ear(t), d, n, 0.020, 0.0085, -0.2, 4.0);
                        pb.leaf(ear(t) + d * 0.014, (d + Vec3::Y * 0.6).normalize(), n, 0.065, 0.0011, -0.15, 4.0);
                    }
                }
                for k in 0..2 {
                    let a = k as f32 * 2.7 + 0.5;
                    pb.leaf(
                        Vec3::new(0.005, 0.3 + 0.22 * k as f32, 0.0),
                        polar(a, 1.0),
                        polar(a, -0.8) * -1.0,
                        0.26,
                        0.012,
                        0.7,
                        4.0,
                    );
                }
            }
            7 => {
                pb.dome(Vec3::Y * 0.35, 0.42, 0.45, 1.0, 16, 7);
                for k in 0..15 {
                    let a = k as f32 * 2.4;
                    let up = 0.15 + 1.4 * (k as f32 / 15.0);
                    let d = polar(a, up);
                    let n = (Vec3::Y - d * d.y).normalize();
                    pb.leaf(Vec3::Y * 0.08, d, n, rng.range(0.85, 1.1), 0.72, if k < 8 { 0.05 } else { -0.35 }, 1.0);
                }
            }
            8 => {
                pb.stem(&[Vec3::ZERO, Vec3::Y * 0.4], 0.06, 0.055, 6.0);
                for k in 0..9 {
                    let a = (k % 2) as f32 * 3.1 + rng.signed() * 0.35;
                    let d = polar(a, 1.6 - 0.1 * k as f32);
                    let n = (Vec3::Y - d * d.y).normalize();
                    pb.leaf(Vec3::Y * (0.30 + 0.02 * k as f32), d, n, rng.range(1.0, 1.4), 0.14, 0.35, 1.0);
                }
            }
            _ => {
                for k in 0..3 {
                    let a = k as f32 * 2.2;
                    let r = if k == 0 { 0.0 } else { 0.55 };
                    let s = [1.0, 0.6, 0.42][k];
                    let c = Vec3::new(a.cos() * r, 0.0, a.sin() * r);
                    pb.stem(&[c, c + Vec3::Y * 0.4 * s, c + Vec3::new(0.02, 0.74 * s, 0.0)], 0.13 * s, 0.09 * s, 6.0);
                    pb.dome(c + Vec3::new(0.02, 0.66 * s, 0.0), 0.44 * s, 0.32 * s, 5.0, 18, 7);
                    pb.dome(c + Vec3::new(0.02, 0.67 * s, 0.0), 0.43 * s, -0.05 * s, 6.0, 18, 2);
                }
            }
        }
        *slot = (first, pb.m.i.len() as u32 - first, 0);
    }
    (pb.m, out)
}

/// Octahedral encoding used by the tree meshes.
pub fn oct(n: Vec3) -> Vec2 {
    let s = n.x.abs() + n.y.abs() + n.z.abs();
    let p = Vec2::new(n.x, n.y) / s.max(1e-9);
    if n.z >= 0.0 {
        p
    } else {
        Vec2::new(
            (1.0 - p.y.abs()) * if p.x >= 0.0 { 1.0 } else { -1.0 },
            (1.0 - p.x.abs()) * if p.y >= 0.0 { 1.0 } else { -1.0 },
        )
    }
}
pub fn oct16(n: Vec3) -> u32 {
    let o = oct(n);
    let q = |x: f32| (x.clamp(-1.0, 1.0) * 32767.0).round() as i16 as u16 as u32;
    q(o.x) | q(o.y) << 16
}
/// IEEE half float, enough range for local coordinates and sizes.
pub fn half(x: f32) -> u32 {
    let b = x.to_bits();
    let s = (b >> 16) & 0x8000;
    let e = ((b >> 23) & 0xff) as i32 - 112;
    if e <= 0 {
        s
    } else if e >= 31 {
        s | 0x7bff
    } else {
        let m = (b & 0x7f_ffff) + 0x1000;
        let (e, m) = if m & 0x80_0000 != 0 { (e + 1, 0) } else { (e, m) };
        s | ((e as u32) << 10) | (m >> 13)
    }
}
pub fn half2(a: f32, b: f32) -> u32 {
    half(a) | half(b) << 16
}
