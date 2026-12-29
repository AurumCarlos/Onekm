//! What a camera really sees: the identifiers and depths of its last image, read back and
//! gathered object by object. Used to name an odd thing in a picture, and to count finds.

use crate::flora::WOODS;
use crate::gfx::{Camera, NEAR, Renderer};
use crate::world::{World, mat};
use glam::{UVec2, Vec3, Vec3Swizzles};
use std::collections::BTreeMap;

pub const PART: u32 = 2;
pub const WOOD: u32 = 3;
pub const LEAF: u32 = 4;

pub struct Seen {
    pub size: UVec2,
    pub id: Vec<u32>,
    /// Distance along the view axis, infinite for the sky.
    pub depth: Vec<f32>,
}

/// The pixels of one object: how many, their box, their mean place.
#[derive(Clone, Copy)]
pub struct Patch {
    pub n: u32,
    pub min: UVec2,
    pub max: UVec2,
    pub at: Vec3,
}

impl Seen {
    pub fn read(r: &Renderer) -> Seen {
        let (size, id, depth) = r.read_ids();
        Seen { size, id, depth: depth.into_iter().map(|d| if d > 0.0 { NEAR / d } else { f32::INFINITY }).collect() }
    }

    /// Where a pixel lies in the world.
    pub fn place(&self, cam: &Camera, x: u32, y: u32) -> Vec3 {
        let f = cam.dir();
        let right = f.cross(Vec3::Y).normalize_or(Vec3::X);
        let up = right.cross(f);
        let (w, h) = (self.size.x as f32, self.size.y as f32);
        let t = (cam.fov * 0.5).tan();
        let (u, v) = ((2.0 * (x as f32 + 0.5) / w - 1.0) * t * w / h, (1.0 - 2.0 * (y as f32 + 0.5) / h) * t);
        cam.pos + (f + right * u + up * v) * self.depth[(y * self.size.x + x) as usize]
    }

    /// Gathers the pixels by a key; pixels without one are skipped.
    pub fn gather<K: Ord>(&self, cam: &Camera, key: impl Fn(u32) -> Option<K>) -> BTreeMap<K, Patch> {
        let mut out = BTreeMap::<K, Patch>::new();
        for y in 0..self.size.y {
            for x in 0..self.size.x {
                let i = (y * self.size.x + x) as usize;
                if !self.depth[i].is_finite() {
                    continue;
                }
                let Some(k) = key(self.id[i]) else { continue };
                let q = UVec2::new(x, y);
                let p = out.entry(k).or_insert(Patch { n: 0, min: q, max: q, at: Vec3::ZERO });
                p.n += 1;
                p.min = p.min.min(q);
                p.max = p.max.max(q);
                p.at += self.place(cam, x, y);
            }
        }
        out.values_mut().for_each(|p| p.at /= p.n as f32);
        out
    }

    /// Names what fills the image, the largest first, with its box in percent of the frame.
    pub fn print(&self, w: &World, cam: &Camera, most: usize) {
        // Parts, trunks and leaves one by one; ground, blades, plants, pebbles and litter as wholes.
        let all = self.gather(cam, |id| Some(if matches!(id >> 28, PART) { id } else { id & 0xfff0_0000 }));
        let mut v: Vec<_> = all.into_iter().collect();
        v.sort_by_key(|(_, p)| std::cmp::Reverse(p.n));
        let total = (self.size.x * self.size.y) as f32;
        for (id, p) in v.into_iter().take(most) {
            let name = match id >> 28 {
                PART => {
                    let q = &w.parts[(id & 0xfff_ffff) as usize];
                    let near = w.found.iter().find(|f| f.at.distance(p.at.xz()) < f.r + 1.0);
                    format!(
                        "part {} shape {} material {} half {:.2} {:.2} {:.2}{}",
                        id & 0xfff_ffff,
                        q.shape_mat & 0xff,
                        mat::NAMES.get((q.shape_mat >> 8 & 0xff) as usize).unwrap_or(&"?"),
                        q.half[0],
                        q.half[1],
                        q.half[2],
                        near.map(|f| format!(", {}", crate::build::things::THINGS[f.kind].name)).unwrap_or_default()
                    )
                }
                k @ (WOOD | LEAF) => {
                    let sp = (id >> 20 & 0xff) as usize;
                    format!("{} of {}", if k == WOOD { "wood" } else { "leaf" }, WOODS.get(sp).map_or("an animal or rootstock", |w| w.name))
                }
                k => ["sky", "ground", "", "", "", "grass", "plants", "pebbles", "far ground", "litter"].get(k as usize).unwrap_or(&"?").to_string(),
            };
            let pc = |q: UVec2| (100 * q.x / self.size.x, 100 * q.y / self.size.y);
            let (a, b) = (pc(p.min), pc(p.max));
            println!(
                "  {:>5.1} %  x {:>2}-{:<3} y {:>2}-{:<3} {:>6.1} m  at {:.1} {:.1} {:.1}  {name}",
                100.0 * p.n as f32 / total, a.0, b.0, a.1, b.1, p.at.distance(cam.pos), p.at.x, p.at.y, p.at.z
            );
        }
    }
}
