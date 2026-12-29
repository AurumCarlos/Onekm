//! Generated worlds and grown trees kept on disk. The key is the seed and a hash of the sources
//! that generate them, so a change in the generator can never meet an old file.
//!
//! `ONEKM_CACHE=off` turns it off, `ONEKM_CACHE=<dir>` moves it. A damaged file is generated anew.

use crate::util::Grid;
use crate::world::log;
use glam::{Quat, Vec2, Vec3};
use std::path::PathBuf;

/// Everything that decides what is generated.
const SOURCES: &[&str] = &[
    include_str!("beasts.rs"),
    include_str!("build.rs"),
    include_str!("cache.rs"),
    include_str!("flora.rs"),
    include_str!("history.rs"),
    include_str!("cliff.rs"),
    include_str!("masonry.rs"),
    include_str!("plan.rs"),
    include_str!("shapes.rs"),
    include_str!("terrain.rs"),
    include_str!("things.rs"),
    include_str!("trees.rs"),
    include_str!("undergrowth.rs"),
    include_str!("util.rs"),
    include_str!("views.rs"),
    include_str!("ways.rs"),
    include_str!("world.rs"),
];
/// What a single grown tree depends on.
const GROWTH: &[&str] =
    &[include_str!("trees.rs"), include_str!("flora.rs"), include_str!("shapes.rs"), include_str!("util.rs"), include_str!("cache.rs")];
/// Disk space the cache may take; the oldest files go first.
const LIMIT: u64 = 3_000_000_000;

pub trait Store: Sized {
    fn put(&self, out: &mut Vec<u8>);
    fn get(b: &mut &[u8]) -> Option<Self>;
}

fn take<'a>(b: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
    let (a, rest) = b.split_at_checked(n)?;
    *b = rest;
    Some(a)
}

macro_rules! plain {
    ($($t:ty),*) => {$(
        impl Store for $t {
            fn put(&self, out: &mut Vec<u8>) { out.extend_from_slice(bytemuck::bytes_of(self)) }
            fn get(b: &mut &[u8]) -> Option<Self> { take(b, size_of::<$t>()).map(bytemuck::pod_read_unaligned) }
        }
    )*};
}
plain!(u8, u32, i32, u64, f32, [u8; 2], [u8; 3], [u8; 4], [u32; 4], [f32; 2], [f32; 8], Vec2, Vec3, Quat);
plain!(crate::world::Part, crate::trees::WoodVertex);

impl Store for usize {
    fn put(&self, out: &mut Vec<u8>) {
        (*self as u64).put(out)
    }
    fn get(b: &mut &[u8]) -> Option<Self> {
        u64::get(b).map(|x| x as usize)
    }
}
impl Store for bool {
    fn put(&self, out: &mut Vec<u8>) {
        out.push(*self as u8)
    }
    fn get(b: &mut &[u8]) -> Option<Self> {
        u8::get(b).map(|x| x != 0)
    }
}
impl Store for String {
    fn put(&self, out: &mut Vec<u8>) {
        self.as_bytes().to_vec().put(out)
    }
    fn get(b: &mut &[u8]) -> Option<Self> {
        String::from_utf8(Vec::get(b)?).ok()
    }
}
impl<T: Store> Store for Vec<T> {
    fn put(&self, out: &mut Vec<u8>) {
        self.len().put(out);
        out.reserve(self.len() * size_of::<T>());
        self.iter().for_each(|x| x.put(out));
    }
    fn get(b: &mut &[u8]) -> Option<Self> {
        let n = usize::get(b)?;
        let mut v = Vec::with_capacity(n.min(b.len()));
        for _ in 0..n {
            v.push(T::get(b)?);
        }
        Some(v)
    }
}
impl<A: Store, B: Store> Store for (A, B) {
    fn put(&self, out: &mut Vec<u8>) {
        self.0.put(out);
        self.1.put(out);
    }
    fn get(b: &mut &[u8]) -> Option<Self> {
        Some((A::get(b)?, B::get(b)?))
    }
}

/// Field by field, in the order given.
#[macro_export]
macro_rules! stored {
    ($t:ty { $($f:ident),* $(,)? }) => {
        impl $crate::cache::Store for $t {
            fn put(&self, out: &mut Vec<u8>) { $($crate::cache::Store::put(&self.$f, out);)* }
            fn get(b: &mut &[u8]) -> Option<Self> { $(let $f = $crate::cache::Store::get(b)?;)* Some(Self { $($f),* }) }
        }
    };
}
stored!(Grid { n, origin, step, d });

/// Names of places come from the code, and only a few dozen exist.
impl Store for std::collections::BTreeMap<&'static str, crate::world::Place> {
    fn put(&self, out: &mut Vec<u8>) {
        self.len().put(out);
        for (k, p) in self {
            k.to_string().put(out);
            p.pos.put(out);
            p.look.put(out);
        }
    }
    fn get(b: &mut &[u8]) -> Option<Self> {
        let n = usize::get(b)?;
        (0..n)
            .map(|_| {
                let k: &'static str = String::get(b)?.leak();
                Some((k, crate::world::Place { pos: Vec3::get(b)?, look: Vec3::get(b)? }))
            })
            .collect()
    }
}

fn root() -> Option<PathBuf> {
    match std::env::var("ONEKM_CACHE") {
        Ok(s) if s == "off" => return None,
        Ok(s) if !s.is_empty() => return Some(s.into()),
        _ => {}
    }
    let base = std::env::var_os("XDG_CACHE_HOME").or_else(|| std::env::var_os("LOCALAPPDATA")).map(PathBuf::from);
    Some(base.or_else(|| std::env::home_dir().map(|h| h.join(".cache")))?.join("onekm"))
}

fn version(of: &[&str]) -> String {
    let mut h = blake3::Hasher::new();
    of.iter().for_each(|s| {
        h.update(s.as_bytes());
    });
    h.finalize().to_hex()[..12].to_string()
}

/// The file that keeps the world of `seed`.
fn world_file(seed: u64) -> Option<PathBuf> {
    Some(root()?.join(format!("world-{seed}-{}.bin", version(SOURCES))))
}
/// The file that keeps one tree, by everything its growth depends on.
fn tree_file(s: &crate::trees::Spec) -> Option<PathBuf> {
    static V: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let mut key = vec![];
    s.put(&mut key);
    let id = blake3::hash(&key).to_hex()[..24].to_string();
    Some(root()?.join(format!("tree-{}-{id}.bin", V.get_or_init(|| version(GROWTH)))))
}

fn read<T: Store>(path: &PathBuf) -> Option<T> {
    let data = std::fs::read(path).ok()?;
    let (sum, mut body) = data.split_at_checked(32)?;
    if blake3::hash(body).as_bytes() != sum {
        return None;
    }
    T::get(&mut body)
}

fn write<T: Store>(path: &PathBuf, x: &T) {
    let mut data = vec![0; 32];
    x.put(&mut data);
    let sum = *blake3::hash(&data[32..]).as_bytes();
    data[..32].copy_from_slice(&sum);
    // Written aside then renamed: a reader never sees half a file.
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    let done = std::fs::create_dir_all(path.parent().unwrap())
        .and_then(|_| std::fs::write(&tmp, data))
        .and_then(|_| std::fs::rename(&tmp, path));
    if let Err(e) = done {
        log(&format!("cache not written: {e}"));
    }
}

/// Keeps the folder under `LIMIT`. Only files this module names are touched.
fn prune() {
    let Some(dir) = root().and_then(|d| std::fs::read_dir(d).ok()) else { return };
    let ours = |n: &str| n.ends_with(".bin") && (n.starts_with("world-") || n.starts_with("tree-"));
    let mut files: Vec<_> = dir
        .flatten()
        .filter(|f| f.file_name().to_str().is_some_and(ours))
        .filter_map(|f| f.metadata().ok().and_then(|m| Some((m.modified().ok()?, m.len(), f.path()))))
        .collect();
    files.sort();
    let mut sum: u64 = files.iter().map(|f| f.1).sum();
    for (_, n, path) in files {
        if sum <= LIMIT {
            break;
        }
        sum -= n;
        let _ = std::fs::remove_file(path);
    }
}

pub fn world(seed: u64, make: impl FnOnce() -> crate::world::World) -> crate::world::World {
    let Some(path) = world_file(seed) else { return make() };
    let t = std::time::Instant::now();
    if let Some(w) = read(&path) {
        log(&format!("world from the cache {:>6.2} s", t.elapsed().as_secs_f32()));
        return w;
    }
    let w = make();
    write(&path, &w);
    prune();
    w
}

pub fn tree(s: &crate::trees::Spec, make: impl FnOnce() -> crate::trees::Mesh) -> crate::trees::Mesh {
    let Some(path) = tree_file(s) else { return make() };
    if let Some(m) = read(&path) {
        return m;
    }
    let m = make();
    write(&path, &m);
    m
}
