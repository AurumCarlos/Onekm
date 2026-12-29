//! Template meshes shared by all parts, and the small plant templates.
//! Real sizes and irregularities are applied in the vertex shader.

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
        for (s, (v, mut i)) in all.into_iter().enumerate() {
            // These run around their axis the other way.
            if matches!(s, 1 | 3 | 4) {
                i.chunks_exact_mut(3).for_each(|t| t.swap(1, 2));
            }
            r[s][l] = add(&mut m, v, i);
        }
    }
    (m, r)
}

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::shape;
    use std::f32::consts::PI;

    /// Back faces are culled: a template wound the wrong way shows its inside, lit from behind.
    #[test]
    fn templates_face_outward() {
        let (m, r) = part_shapes();
        let mut wrong = vec![];
        for (s, lods) in r.iter().enumerate() {
            for (l, &(first, n, base)) in lods.iter().enumerate() {
                let at = |k: u32| {
                    let v = &m.v[(base + m.i[k as usize] as i32) as usize];
                    let (a, b) = (Vec3::from(v.a), Vec3::from(v.b));
                    match s as u32 {
                        shape::RING => {
                            let c = Vec3::new(a.x, 0.0, a.z);
                            let n = c * b.x + Vec3::Y * b.y;
                            (c + n * 0.3, n)
                        }
                        shape::TILE => {
                            let g = a.x * PI;
                            let up = Vec3::new(-g.cos(), g.sin(), 0.0);
                            let n = if b.z.abs() > 0.5 { Vec3::Z * b.z } else { up * (b.x * 2.0 - 1.0) };
                            (up * (1.0 - (1.0 - b.x) * 0.1) + Vec3::Z * a.z, n)
                        }
                        _ => (a, b),
                    }
                };
                let (mut good, mut bad) = (0, 0);
                for t in (first..first + n).step_by(3) {
                    let (a, b, c) = (at(t), at(t + 1), at(t + 2));
                    let f = (b.0 - a.0).cross(c.0 - a.0);
                    if f.length() > 1e-6 {
                        if f.dot(a.1 + b.1 + c.1) > 0.0 { good += 1 } else { bad += 1 }
                    }
                }
                if bad > 0 {
                    wrong.push(format!("shape {s} level {l}: {bad} of {} faces", good + bad));
                }
            }
        }
        assert!(wrong.is_empty(), "look inward: {wrong:#?}");
    }
}
