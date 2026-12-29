//! Renderer: resources, frame graph and CPU-side selection of what to draw.

use crate::atmosphere;
use crate::shapes::{self, LODS, SHAPES};
use crate::undergrowth;
use crate::terrain::{FAR_N, HALF, N, far_axis};
use crate::trees::{self, Form, Library, Variant, WoodVertex};
use crate::util::*;
use crate::world::{INDOOR_N, World, log};
use anyhow::{Context, Result, anyhow};
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, UVec2, Vec2, Vec3, Vec4};
use wgpu::util::DeviceExt;

pub const NEAR: f32 = 0.05;
const CASCADES: usize = 4;
/// Maps of one direction of the sky, drawn anew for every frame of a still.
const SKY_MAPS: usize = 2;
const VIEW_STRIDE: u64 = 256;
/// Buckets of grass, leaves and pebbles; those of the undergrowth follow.
const COVER_FIRST: usize = 5;
const MAX_RINGS: usize = 16;
/// Frames thrown away at the start of a tiled still.
pub const WARM: u32 = 3;

#[derive(Clone, Copy, Debug)]
pub struct Quality {
    pub name: &'static str,
    pub level: u32,
    pub shadow_res: u32,
    pub cascades: usize,
    /// Spacing multiplier of ground cover: 2 means a quarter of the plants.
    pub cover_step: f32,
    pub cover_reach: f32,
    pub trees: f32,
    /// Trees shorter than this many pixels are drawn as one card.
    pub card: f32,
    /// Leaves longer than this many pixels are drawn one by one.
    pub leaf_px: f32,
    /// Reach in metres and count of the trees grown one by one around the eye.
    pub unique: f32,
    pub unique_max: usize,
    pub min_px: f32,
    pub terrain: f32,
    pub scale: f32,
    /// Stills only: the image is sown, drawn and shaded in tiles x tiles pieces.
    pub tiles: u32,
}

#[rustfmt::skip]
pub const PRESETS: [Quality; 5] = [
    Quality { name: "low", level: 0, shadow_res: 1024, cascades: 2, cover_step: 3.0, cover_reach: 0.45, trees: 0.075, card: 140.0, leaf_px: 24.0, unique: 0.0, unique_max: 0, min_px: 4.0, terrain: 0.55, scale: 0.41, tiles: 1 },
    Quality { name: "medium", level: 1, shadow_res: 1536, cascades: 3, cover_step: 1.5, cover_reach: 0.8, trees: 0.45, card: 54.0, leaf_px: 9.0, unique: 10.0, unique_max: 8, min_px: 1.6, terrain: 0.8, scale: 0.85, tiles: 1 },
    Quality { name: "high", level: 2, shadow_res: 2048, cascades: 4, cover_step: 1.0, cover_reach: 1.0, trees: 1.6, card: 48.0, leaf_px: 6.0, unique: 18.0, unique_max: 18, min_px: 1.1, terrain: 1.0, scale: 1.0, tiles: 1 },
    Quality { name: "ultra", level: 3, shadow_res: 4096, cascades: 4, cover_step: 0.85, cover_reach: 1.3, trees: 3.0, card: 36.0, leaf_px: 4.5, unique: 26.0, unique_max: 36, min_px: 0.8, terrain: 1.4, scale: 1.0, tiles: 1 },
    // Off-screen judge of detail, minutes per image. Never meant to run in a window.
    Quality { name: "still", level: 4, shadow_res: 3072, cascades: 4, cover_step: 0.72, cover_reach: 1.8, trees: 8.0, card: 26.0, leaf_px: 3.0, unique: 30.0, unique_max: 48, min_px: 0.45, terrain: 1.8, scale: 1.0, tiles: 4 },
];

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub pos: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    /// Vertical field of view, radians.
    pub fov: f32,
}

impl Camera {
    pub fn look(pos: Vec3, at: Vec3, fov: f32) -> Self {
        let d = (at - pos).normalize_or(Vec3::X);
        Camera { pos, yaw: d.z.atan2(d.x), pitch: d.y.clamp(-0.9999, 0.9999).asin(), fov }
    }
    pub fn dir(&self) -> Vec3 {
        Vec3::new(self.yaw.cos() * self.pitch.cos(), self.pitch.sin(), self.yaw.sin() * self.pitch.cos())
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Env {
    pub hour: f32,
    pub wet: f32,
    pub wind: f32,
    pub time: f32,
    /// Water left on the ground by the last days, 0 to 1. Rain adds to it.
    pub damp: f32,
}

impl Default for Env {
    fn default() -> Self {
        Env { hour: 10.2, wet: 0.0, wind: 0.35, time: 10.0, damp: 0.6 }
    }
}

pub fn sun_dir(hour: f32, decl: f32) -> Vec3 {
    // Western Aveyron, 44.3 degrees north. North is -z, east is +x.
    let (lat, h) = (0.773f32, (hour - 12.0) / 24.0 * std::f32::consts::TAU);
    let up = lat.sin() * decl.sin() + lat.cos() * decl.cos() * h.cos();
    let east = -decl.cos() * h.sin();
    let north = decl.sin() * lat.cos() - decl.cos() * h.cos() * lat.sin();
    Vec3::new(east, up, -north).normalize()
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuLight {
    pos: [f32; 3],
    radius: f32,
    col: [f32; 3],
    kind: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Globals {
    vp: [[f32; 4]; 4],
    inv_vp: [[f32; 4]; 4],
    vp_clean: [[f32; 4]; 4],
    prev_vp: [[f32; 4]; 4],
    cam: [f32; 4],
    prev_cam: [f32; 4],
    sun: [f32; 4],
    sun_col: [f32; 4],
    sky_up: [f32; 4],
    sky_side: [f32; 4],
    sky_ground: [f32; 4],
    screen: [f32; 4],
    mill_pos: [f32; 4],
    mill_axis: [f32; 4],
    pix: f32,
    seed: u32,
    quality: u32,
    nlights: u32,
    cascade: [[[f32; 4]; 4]; CASCADES],
    cascade_info: [[f32; 4]; CASCADES],
    sky_map: [[[f32; 4]; 4]; SKY_MAPS],
    /// texel size, unused
    sky_info: [[f32; 4]; SKY_MAPS],
    /// Direction, 1 when the maps are drawn.
    sky_dir: [f32; 4],
    lights: [GpuLight; 16],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ViewU {
    vp: [[f32; 4]; 4],
    planes: [[f32; 4]; 6],
    px: f32,
    shadow: f32,
    min_px: f32,
    ortho: f32,
    pad: [f32; 20],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct RingU {
    cell: f32,
    r_in: f32,
    r_out: f32,
    layer: u32,
    n: u32,
    width: f32,
    bucket: u32,
    salt: u32,
    planes: [[f32; 4]; 6],
    pad: [f32; 32],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuTree {
    pos: [f32; 3],
    scale: f32,
    yaw: f32,
    seed: u32,
    variant: u32,
    lod: f32,
    grow: f32,
    species: f32,
    height: f32,
    radius: f32,
    wide: f32,
    phase: f32,
    lean: [f32; 2],
    slope: [f32; 2],
    lying: f32,
    bend: f32,
}

pub struct Gpu {
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}

impl Gpu {
    pub fn instance(display: Option<winit::event_loop::OwnedDisplayHandle>) -> wgpu::Instance {
        let mut d = match display {
            Some(h) => wgpu::InstanceDescriptor::new_with_display_handle(Box::new(h)),
            None => wgpu::InstanceDescriptor::new_without_display_handle(),
        };
        d.backends = if cfg!(windows) { wgpu::Backends::VULKAN | wgpu::Backends::DX12 } else { wgpu::Backends::VULKAN };
        // Indirect-call validation costs a compute pass per draw; our arguments are our own.
        d.flags = if std::env::var_os("ONEKM_VALIDATE").is_some() {
            wgpu::InstanceFlags::debugging()
        } else {
            wgpu::InstanceFlags::empty()
        };
        wgpu::Instance::new(d)
    }

    pub fn new(instance: wgpu::Instance, surface: Option<&wgpu::Surface<'_>>) -> Result<Gpu> {
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: false,
            compatible_surface: surface,
            apply_limit_buckets: false,
        }))
        .map_err(|e| anyhow!("no Vulkan or DX12 adapter: {e}"))?;
        let want = wgpu::Features::TIMESTAMP_QUERY;
        let need = wgpu::Features::INDIRECT_FIRST_INSTANCE;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("onekm"),
            required_features: need | (want & adapter.features()),
            required_limits: adapter.limits(),
            ..Default::default()
        }))
        .context("the GPU refused the device")?;
        device.on_uncaptured_error(std::sync::Arc::new(|e: wgpu::Error| {
            eprintln!("GPU error: {e}");
            std::process::exit(3);
        }));
        Ok(Gpu { adapter, device, queue })
    }
    pub fn name(&self) -> String {
        let i = self.adapter.get_info();
        format!("{} ({:?}, {})", i.name, i.backend, i.driver_info)
    }
    pub fn integrated(&self) -> bool {
        self.adapter.get_info().device_type != wgpu::DeviceType::DiscreteGpu
    }
}

struct Targets {
    size: UVec2,
    id_t: wgpu::Texture,
    depth_t: wgpu::Texture,
    n: wgpu::TextureView,
    aux: wgpu::TextureView,
    id: wgpu::TextureView,
    depth: wgpu::TextureView,
    ao: wgpu::TextureView,
    hdr_t: wgpu::Texture,
    hdr: wgpu::TextureView,
    copy_t: wgpu::Texture,
    hist: [wgpu::TextureView; 2],
    glow: [wgpu::TextureView; 2],
    b_ao: [wgpu::BindGroup; 2],
    b_resolve: wgpu::BindGroup,
    b_water: wgpu::BindGroup,
    b_expo: wgpu::BindGroup,
    b_taa: [wgpu::BindGroup; 2],
    b_down: [wgpu::BindGroup; 2],
    b_blur: [wgpu::BindGroup; 2],
    b_final: [wgpu::BindGroup; 2],
}

struct Pipes {
    terrain: wgpu::RenderPipeline,
    far: wgpu::RenderPipeline,
    parts: wgpu::RenderPipeline,
    pebble: wgpu::RenderPipeline,
    wood: wgpu::RenderPipeline,
    /// By detail: cards, flat leaves, modelled leaves.
    shoots: [wgpu::RenderPipeline; 3],
    card: wgpu::RenderPipeline,
    s_card: wgpu::RenderPipeline,
    blade_near: wgpu::RenderPipeline,
    blade_far: wgpu::RenderPipeline,
    plant: wgpu::RenderPipeline,
    litter: wgpu::RenderPipeline,
    fauna: wgpu::RenderPipeline,
    s_parts: wgpu::RenderPipeline,
    s_wood: wgpu::RenderPipeline,
    s_shoots: [wgpu::RenderPipeline; 3],
    s_blade: wgpu::RenderPipeline,
    s_plant: wgpu::RenderPipeline,
    ao: wgpu::RenderPipeline,
    resolve: [wgpu::RenderPipeline; 3],
    water: wgpu::RenderPipeline,
    taa: wgpu::RenderPipeline,
    down: wgpu::RenderPipeline,
    blur_h: wgpu::RenderPipeline,
    blur_v: wgpu::RenderPipeline,
    fin: wgpu::RenderPipeline,
    cull: wgpu::ComputePipeline,
    scatter: wgpu::ComputePipeline,
    expo: wgpu::ComputePipeline,
}

struct Layouts {
    g0: wgpu::BindGroupLayout,
    view: wgpu::BindGroupLayout,
    draw: wgpu::BindGroupLayout,
    cull: wgpu::BindGroupLayout,
    scatter: wgpu::BindGroupLayout,
    ao: wgpu::BindGroupLayout,
    resolve: wgpu::BindGroupLayout,
    water: wgpu::BindGroupLayout,
    post: wgpu::BindGroupLayout,
    expo: wgpu::BindGroupLayout,
}

/// Everything one camera or cascade needs to draw parts.
struct PartView {
    groups: wgpu::Buffer,
    args: wgpu::Buffer,
    b_cull: wgpu::BindGroup,
    b_draw: wgpu::BindGroup,
    count: u32,
}

#[derive(Clone, Copy)]
struct TreeDraw {
    base_vertex: i32,
    first_index: u32,
    first_leaf: u32,
    leaf_count: u32,
    index_count: u32,
    /// 2 modelled leaves, 1 flat leaves, 0 one card per shoot.
    detail: u32,
    first: u32,
    n: u32,
}

/// Height bounds over 8 m cells and their parents.
struct Bounds {
    levels: Vec<Vec<(f32, f32, bool)>>,
}

impl Bounds {
    fn new(w: &World) -> Self {
        let n = 128;
        let t = &w.terrain;
        let mut base = vec![(f32::MAX, f32::MIN, false); n * n];
        for (y, row) in base.chunks_mut(n).enumerate() {
            for (x, b) in row.iter_mut().enumerate() {
                // Cells tile -512..512, a little more than the terrain.
                let o = Vec2::new(x as f32, y as f32) * 8.0 - 512.0;
                for j in 0..=9 {
                    for i in 0..=9 {
                        let k = t.h.index(o + Vec2::new(i as f32, j as f32) * 0.95);
                        b.0 = b.0.min(t.h.d[k] - 0.3);
                        b.1 = b.1.max(t.h.d[k] + 0.3);
                        if t.water_level.d[k] > t.h.d[k] - 0.15 {
                            b.2 = true;
                            b.1 = b.1.max(t.water_level.d[k]);
                        }
                    }
                }
            }
        }
        let mut levels = vec![base];
        let mut m = n;
        while m > 1 {
            let p = levels.last().unwrap();
            let q = m / 2;
            let up = (0..q * q)
                .map(|k| {
                    let (x, y) = (k % q * 2, k / q * 2);
                    [p[y * m + x], p[y * m + x + 1], p[(y + 1) * m + x], p[(y + 1) * m + x + 1]]
                        .into_iter()
                        .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1), a.2 || b.2))
                        .unwrap()
                })
                .collect();
            levels.push(up);
            m = q;
        }
        Bounds { levels }
    }
    fn get(&self, x: f32, z: f32, size: f32) -> (f32, f32, bool) {
        let l = if size <= 8.0 { 0 } else { ((size / 8.0).log2().round() as usize).min(self.levels.len() - 1) };
        let n = 128usize >> l;
        let s = 8.0 * (1 << l) as f32;
        let i = |v: f32| (((v + 512.0) / s) as usize).min(n - 1);
        self.levels[l][i(z) * n + i(x)]
    }
}

pub struct PassTime {
    pub name: &'static str,
    pub ms: f32,
}

pub struct Renderer {
    pub q: Quality,
    /// Accumulate instead of clamping history: used for still captures.
    pub still: bool,
    /// Everything in one dull colour and no plants: the scene the path tracer draws.
    pub clay: bool,
    /// Studio only: plants stand one of each on a grid, this many cells apart.
    board: u32,
    picks: wgpu::Buffer,
    /// Trees grown one by one, by index in the world, and the pool that holds them:
    /// vertices, indices, shoots.
    grown: std::collections::BTreeMap<u32, Variant>,
    grown_at: Option<Vec3>,
    pool_start: [u64; 3],
    pool_used: [u64; 3],
    pool_end: [u64; 3],
    pool_reset: bool,
    pub profile: bool,
    pub frame: u32,
    device: wgpu::Device,
    queue: wgpu::Queue,
    lay: Layouts,
    pipes: Pipes,
    globals: wgpu::Buffer,
    views: wgpu::Buffer,
    b_view: wgpu::BindGroup,
    b0: wgpu::BindGroup,
    s_cmp: wgpu::Sampler,
    t_sky: wgpu::Texture,
    v_sky: wgpu::TextureView,
    sky_key: Option<(i32, i32)>,
    sky: atmosphere::Sky,
    shadow_layers: Vec<wgpu::TextureView>,
    shadow_all: wgpu::TextureView,
    trees_buf: wgpu::Buffer,
    shape_v: wgpu::Buffer,
    shape_i: wgpu::Buffer,
    plant_v: wgpu::Buffer,
    plant_i: wgpu::Buffer,
    wood_v: wgpu::Buffer,
    wood_i: wgpu::Buffer,
    leaves: wgpu::Buffer,
    part_args_tpl: wgpu::Buffer,
    part_views: Vec<PartView>,
    cover: wgpu::Buffer,
    cover_args: wgpu::Buffer,
    cover_args_tpl: wgpu::Buffer,
    buckets: usize,
    rings_buf: wgpu::Buffer,
    rings: Vec<RingU>,
    b_scatter: wgpu::BindGroup,
    b_cover_draw: wgpu::BindGroup,
    grid_i: wgpu::Buffer,
    grid_n: u32,
    far_i: wgpu::Buffer,
    far_n: u32,
    patches: wgpu::Buffer,
    expo: wgpu::Buffer,
    expo_u: wgpu::Buffer,
    taa_u: wgpu::Buffer,
    fin_u: wgpu::Buffer,
    t_text: wgpu::Texture,
    targets: Option<Targets>,
    prev: Option<(Mat4, Vec3)>,
    /// Last matrix, eye, view direction and sun each cascade was drawn with.
    kept: Vec<Option<(Mat4, Vec3, Vec3, Vec3)>>,
    /// Eye, direction and frame the ground cover was last scattered for.
    sown: Option<(Vec3, Vec3, u32)>,
    bounds: Bounds,
    queries: Option<(wgpu::QuerySet, wgpu::Buffer, wgpu::Buffer)>,
    names: Vec<&'static str>,
}

const TEXT_W: u32 = 360;
const TEXT_H: u32 = 9;
const PASSES: u32 = 256;

/// Every shader module and the files it is joined from.
const MODULES: [(&str, &[&str]); 12] = [
    ("terrain", &["common", "view", "gout", "terrain"]),
    ("parts", &["common", "view", "gout", "cover", "parts"]),
    ("trees", &["common", "view", "gout", "lens", "leafshape", "trees"]),
    ("plants", &["common", "view", "gout", "lens", "cover", "leafshape", "litter", "plants"]),
    ("ao", &["common", "ao"]),
    ("resolve", &["common", "cover", "groundcover", "sky", "materials", "leafshape", "litter", "resolve"]),
    ("water", &["common", "view", "sky", "materials", "leafshape", "water"]),
    ("post", &["common", "post"]),
    ("cull", &["common", "view", "cull"]),
    ("scatter", &["common", "cover", "groundcover", "leafshape", "litter", "scatter"]),
    ("exposure", &["common", "exposure"]),
    ("fauna", &["common", "view", "gout", "leafshape", "fauna"]),
];

/// One shader module, joined from its files.
fn shader_source(files: &[&str]) -> String {
    // Shaders are compiled in. ONEKM_SHADERS points at a folder to iterate without rebuilding.
    let dir = std::env::var_os("ONEKM_SHADERS").map(std::path::PathBuf::from);
    let tables = std::iter::once(crate::flora::wgsl() + &undergrowth::wgsl());
    macro_rules! embed {
        ($($f:literal),*) => { |f: &str| match f { $($f => include_str!(concat!("../shaders/", $f, ".wgsl")),)* _ => panic!("unknown shader {f}") } };
    }
    let built_in = embed!(
        "common",
        "lens",
        "view",
        "gout",
        "terrain",
        "parts",
        "cover",
        "leafshape",
        "litter",
        "trees",
        "plants",
        "cull",
        "groundcover",
        "scatter",
        "sky",
        "ao",
        "materials",
        "resolve",
        "water",
        "post",
        "exposure",
        "fauna"
    );
    let files = files.iter().map(|f| match &dir {
        Some(d) => std::fs::read_to_string(d.join(format!("{f}.wgsl"))).expect("shader file"),
        None => built_in(f).to_string(),
    });
    tables
        .chain(files)
        .collect::<Vec<_>>()
        .join("\n")
}

fn shader(device: &wgpu::Device, name: &'static str, files: &[&str]) -> wgpu::ShaderModule {
    let src = shader_source(files);
    let desc = wgpu::ShaderModuleDescriptor { label: Some(name), source: wgpu::ShaderSource::Wgsl(src.into()) };
    if std::env::var_os("ONEKM_VALIDATE").is_some() {
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let m = device.create_shader_module(desc);
        drop(pollster::block_on(scope.pop()));
        for e in pollster::block_on(m.get_compilation_info()).messages {
            eprintln!("{name}: {} {:?}", e.message, e.location);
        }
        return m;
    }
    // SAFETY: every index is clamped or comes from buffers this program filled, and every
    // loop has a constant bound.
    unsafe { device.create_shader_module_trusted(desc, wgpu::ShaderRuntimeChecks::unchecked()) }
}

fn planes(vp: Mat4) -> [Vec4; 6] {
    let r = [vp.row(0), vp.row(1), vp.row(2), vp.row(3)];
    let norm = |p: Vec4| {
        let l = p.truncate().length();
        if l < 1e-6 { Vec4::new(0.0, 0.0, 0.0, 1e9) } else { p / l }
    };
    [norm(r[3] + r[0]), norm(r[3] - r[0]), norm(r[3] + r[1]), norm(r[3] - r[1]), norm(r[3] - r[2]), norm(r[2])]
}
/// Planes of the part of a view between two abscissas and two ordinates, in clip units.
fn tile_planes(vp: Mat4, x: [f32; 2], y: [f32; 2]) -> [Vec4; 6] {
    let (sx, sy) = (2.0 / (x[1] - x[0]), 2.0 / (y[1] - y[0]));
    let crop = Mat4::from_cols(
        Vec4::new(sx, 0.0, 0.0, 0.0),
        Vec4::new(0.0, sy, 0.0, 0.0),
        Vec4::Z,
        Vec4::new(-(x[0] + x[1]) * 0.5 * sx, -(y[0] + y[1]) * 0.5 * sy, 0.0, 1.0),
    );
    // The offset multiplies w, which is what the last column of a clip-space matrix does.
    planes(crop * vp)
}
/// World to view rotation, camera looking down -z.
fn look_to(f: Vec3, up: Vec3) -> Mat4 {
    let s = f.cross(up).normalize();
    let u = s.cross(f);
    Mat4::from_cols(
        Vec4::new(s.x, u.x, -f.x, 0.0),
        Vec4::new(s.y, u.y, -f.y, 0.0),
        Vec4::new(s.z, u.z, -f.z, 0.0),
        Vec4::W,
    )
}
fn seen(p: &[Vec4; 6], c: Vec3, r: f32) -> bool {
    p.iter().all(|q| q.dot(c.extend(1.0)) > -r)
}

impl Renderer {
    pub fn new(gpu: &Gpu, w: &World, lib: &Library, q: Quality, out_format: wgpu::TextureFormat) -> Renderer {
        use wgpu::BufferUsages as U;
        let (device, queue) = (gpu.device.clone(), gpu.queue.clone());
        let d = &device;
        let buf = |label: &str, data: &[u8], usage: U| {
            d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents: if data.is_empty() { &[0; 64] } else { data },
                usage: usage | U::COPY_DST,
            })
        };
        let empty = |label: &str, size: u64, usage: U| {
            d.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: size.max(64),
                usage: usage | U::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let tex = |label: &str, n: u32, h: u32, format: wgpu::TextureFormat, bytes: &[u8]| {
            d.create_texture_with_data(
                &queue,
                &wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d { width: n, height: h, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                },
                wgpu::util::TextureDataOrder::LayerMajor,
                bytes,
            )
        };
        let view = |t: &wgpu::Texture| t.create_view(&Default::default());
        let b8 = |x: f32| (sat(x) * 255.0 + 0.5) as u8;
        let t = &w.terrain;
        let nn = N as u32;
        use wgpu::TextureFormat as F;
        let height = tex("height", nn, nn, F::R32Float, bytemuck::cast_slice(&t.h.d));
        let layers: [&(dyn Fn(usize) -> [u8; 4] + Sync); 5] = [
            &|i| [b8(t.rock.d[i]), b8(t.scree.d[i]), b8(t.moisture.d[i]), b8(t.alluvium.d[i])],
            &|i| {
                [
                    b8((w.maps.path.d[i] + 2.0) / 10.0),
                    b8((t.water_dist.d[i] + 8.0) / 24.0),
                    b8(w.maps.canopy.d[i]),
                    b8(w.maps.wear.d[i]),
                ]
            },
            &|i| [b8(t.lime.d[i]), b8(t.gneiss.d[i]), b8(t.depth.d[i]), b8(t.warm.d[i])],
            &|i| w.maps.way[i],
            &|i| [b8(t.seep.d[i]), w.maps.way2[i][0], w.maps.way2[i][1], b8(w.maps.top.d[i] / 40.0)],
        ];
        let maps: Vec<u8> = layers.iter().flat_map(|f| (0..N * N).flat_map(f)).collect();
        let c: Vec<[u8; 4]> = (0..N * N)
            .map(|i| {
                let p = w.maps.parcel[i];
                [p[0], p[1], p[2], b8(w.maps.conifer.d[i])]
            })
            .collect();
        let maps = d.create_texture_with_data(
            &queue,
            &wgpu::TextureDescriptor {
                label: Some("maps"),
                size: wgpu::Extent3d { width: nn, height: nn, depth_or_array_layers: layers.len() as u32 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: F::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
                texture_binding_view_dimension: None,
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &maps,
        );
        let litter = tex("litter", nn, nn, F::Rgba8Uint, w.maps.litter.as_flattened());
        let map_c = tex("parcels", nn, nn, F::Rgba8Uint, bytemuck::cast_slice(&c));
        let water = tex("water", nn, nn, F::R32Float, bytemuck::cast_slice(&t.water_level.d));
        let mac = tex("far relief", FAR_N as u32, FAR_N as u32, F::R32Float, bytemuck::cast_slice(&t.far));
        let ind: Vec<u32> = w.maps.indoor.iter().map(|v| shapes::half2(v[0], v[1])).collect();
        let indoor = tex("indoor", INDOOR_N as u32, INDOOR_N as u32, F::Rg16Float, bytemuck::cast_slice(&ind));

        let sampler = d.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let s_cmp = d.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::GreaterEqual),
            ..Default::default()
        });
        let globals = empty("globals", size_of::<Globals>() as u64, U::UNIFORM);
        let views = empty("views", VIEW_STRIDE * (1 + CASCADES + SKY_MAPS) as u64, U::UNIFORM);
        let parts = buf("parts", bytemuck::cast_slice(&w.parts), U::STORAGE);
        let trees_buf = empty("trees", (w.trees.len() + w.beasts.len() + 16) as u64 * 7 * size_of::<GpuTree>() as u64, U::STORAGE);
        // The library, then room for the trees grown one by one.
        let pool_start = [lib.verts.len() as u64, lib.idx.len() as u64, lib.leaves.len() as u64];
        let room = q.unique_max as u64;
        let pool_end =
            [pool_start[0] + room * 52_000, pool_start[1] + room * 260_000, pool_start[2] + room * 21_000];
        let wood_v = empty("wood v", pool_end[0] * size_of::<WoodVertex>() as u64, U::VERTEX);
        let wood_i = empty("wood i", pool_end[1] * 4, U::INDEX);
        let leaves = empty("leaves", pool_end[2] * 16, U::STORAGE);
        queue.write_buffer(&wood_v, 0, bytemuck::cast_slice(&lib.verts));
        queue.write_buffer(&wood_i, 0, bytemuck::cast_slice(&lib.idx));
        queue.write_buffer(&leaves, 0, bytemuck::cast_slice(lib.leaves.as_flattened()));

        let lay = Layouts::new(d);
        let b0 = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("scene"),
            layout: &lay.g0,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: globals.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&view(&height)) },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&maps.create_view(&wgpu::TextureViewDescriptor {
                        dimension: Some(wgpu::TextureViewDimension::D2Array),
                        ..Default::default()
                    })),
                },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&view(&litter)) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(&view(&map_c)) },
                wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(&view(&water)) },
                wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(&view(&mac)) },
                wgpu::BindGroupEntry { binding: 7, resource: wgpu::BindingResource::TextureView(&view(&indoor)) },
                wgpu::BindGroupEntry { binding: 8, resource: wgpu::BindingResource::Sampler(&sampler) },
                wgpu::BindGroupEntry { binding: 9, resource: parts.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 10, resource: trees_buf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 11, resource: leaves.as_entire_binding() },
            ],
        });
        let b_view = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("view"),
            layout: &lay.view,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &views,
                    offset: 0,
                    size: std::num::NonZeroU64::new(VIEW_STRIDE),
                }),
            }],
        });

        // Part templates and per-view culling buffers.
        let (sm, ranges) = shapes::part_shapes();
        let shape_v = buf("shape v", bytemuck::cast_slice(&sm.v), U::VERTEX);
        let shape_i = buf("shape i", bytemuck::cast_slice(&sm.i), U::INDEX);
        let mut per = [0u32; SHAPES];
        for p in &w.parts {
            per[(p.shape_mat & 0xff) as usize] += 1;
        }
        let (mut tpl, mut caps, mut base) = (vec![], vec![], 0u32);
        for s in 0..SHAPES {
            for r in &ranges[s] {
                tpl.extend([r.1, 0, r.0, r.2 as u32, base]);
                caps.push(per[s]);
                base += per[s];
            }
        }
        let part_args_tpl = buf("part args tpl", bytemuck::cast_slice(&tpl), U::COPY_SRC);
        let caps = buf("caps", bytemuck::cast_slice(&caps), U::STORAGE);

        // Ground cover buckets.
        let dens = 1.0 / (q.cover_step * q.cover_step);
        let cap = |n: f32| (n * dens.min(1.0) * q.cover_reach.powi(2).max(1.0)) as u32 + 4096;
        let (pm, plants) = undergrowth::templates();
        let (herbs, picks) = undergrowth::table(COVER_FIRST);
        let buckets = COVER_FIRST + plants.len();
        let plant_v = buf("plant v", bytemuck::cast_slice(&pm.v), U::VERTEX);
        let plant_i = buf("plant i", bytemuck::cast_slice(&pm.i), U::INDEX);
        let mut region: Vec<[u32; 2]> = vec![];
        let mut cargs: Vec<[u32; 5]> = vec![];
        let mut at = 0;
        for k in 0..buckets {
            let c = match k {
                0 => cap(260_000.0),
                1 => cap(520_000.0),
                2 => cap(90_000.0),
                3 => cap(60_000.0),
                4 => cap(160_000.0),
                _ => (undergrowth::expected(k - COVER_FIRST) * dens * q.cover_reach.powi(2)) as u32 + 256,
            };
            region.push([at, c]);
            cargs.push(match k {
                0 => [11, 0, 0, at, 0],
                1 => [5, 0, 0, at, 0],
                2 => [if q.level == 0 { 36 } else { 192 }, 0, 0, at, 0],
                3 | 4 => {
                    let r = ranges[2][k - 2];
                    [r.1, 0, r.0, r.2 as u32, at]
                }
                _ => {
                    let r = plants[k - COVER_FIRST];
                    [r.1, 0, r.0, r.2 as u32, at]
                }
            });
            at += c;
        }
        let cover = empty("cover", at as u64 * 32, U::STORAGE);
        let cover_args = empty("cover args", buckets as u64 * 20, U::STORAGE | U::INDIRECT);
        let cover_args_tpl = buf("cover args tpl", bytemuck::cast_slice(cargs.as_flattened()), U::COPY_SRC);
        let region = buf("cover region", bytemuck::cast_slice(region.as_flattened()), U::STORAGE);
        let herbs = buf("herbs", bytemuck::cast_slice(&herbs), U::STORAGE);
        let picks = buf("picks", bytemuck::cast_slice(&picks), U::STORAGE | U::COPY_DST);
        let rings_buf = empty("rings", 256 * MAX_RINGS as u64, U::UNIFORM);
        let b_scatter = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("scatter"),
            layout: &lay.scatter,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &rings_buf,
                        offset: 0,
                        size: std::num::NonZeroU64::new(256),
                    }),
                },
                wgpu::BindGroupEntry { binding: 1, resource: cover_args.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: cover.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 3, resource: region.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 4, resource: herbs.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 5, resource: picks.as_entire_binding() },
            ],
        });
        let sky_maps = if q.tiles > 1 { SKY_MAPS } else { 0 };
        let part_views: Vec<PartView> = (0..1 + q.cascades + sky_maps)
            .map(|_| {
                let groups = empty("groups", w.groups.len() as u64 * 8, U::STORAGE);
                let args = empty("part args", (SHAPES * LODS * 20) as u64, U::STORAGE | U::INDIRECT);
                let visible = empty("visible", base as u64 * 4, U::STORAGE);
                let b_cull = d.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("cull"),
                    layout: &lay.cull,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: groups.as_entire_binding() },
                        wgpu::BindGroupEntry { binding: 1, resource: args.as_entire_binding() },
                        wgpu::BindGroupEntry { binding: 2, resource: visible.as_entire_binding() },
                        wgpu::BindGroupEntry { binding: 3, resource: caps.as_entire_binding() },
                    ],
                });
                let b_draw = d.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("draw"),
                    layout: &lay.draw,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: visible.as_entire_binding() },
                        wgpu::BindGroupEntry { binding: 1, resource: cover.as_entire_binding() },
                    ],
                });
                PartView { groups, args, b_cull, b_draw, count: 0 }
            })
            .collect();
        let b_cover_draw = part_views[0].b_draw.clone();

        // Grids.
        let mut gi: Vec<u32> = vec![];
        for y in 0..32u32 {
            for x in 0..32u32 {
                let k = y * 33 + x;
                gi.extend([k, k + 33, k + 1, k + 1, k + 33, k + 34]);
            }
        }
        let mut fi: Vec<u32> = vec![];
        for y in 0..320u32 {
            for x in 0..320u32 {
                let far = |i: u32| far_axis(i as usize).abs().max(far_axis(i as usize + 1).abs());
                if far(x).max(far(y)) < HALF - 1.0 {
                    continue;
                }
                let k = y * 321 + x;
                fi.extend([k, k + 321, k + 1, k + 1, k + 321, k + 322]);
            }
        }
        let shadow = d.create_texture(&wgpu::TextureDescriptor {
            label: Some("shadow"),
            size: wgpu::Extent3d {
                width: q.shadow_res,
                height: q.shadow_res,
                depth_or_array_layers: (q.cascades + sky_maps) as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: F::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let shadow_layers = (0..(q.cascades + sky_maps) as u32)
            .map(|i| {
                shadow.create_view(&wgpu::TextureViewDescriptor {
                    dimension: Some(wgpu::TextureViewDimension::D2),
                    base_array_layer: i,
                    array_layer_count: Some(1),
                    ..Default::default()
                })
            })
            .collect();
        let shadow_all = shadow.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let t_sky = tex(
            "sky",
            atmosphere::LUT_W as u32,
            atmosphere::LUT_H as u32,
            F::Rgba16Float,
            &vec![0; atmosphere::LUT_W * atmosphere::LUT_H * 8],
        );
        let t_text = tex("overlay", TEXT_W, TEXT_H, F::R8Unorm, &vec![0; (TEXT_W * TEXT_H) as usize]);
        let queries = (d.features().contains(wgpu::Features::TIMESTAMP_QUERY)).then(|| {
            let bytes = PASSES as u64 * 16;
            (
                d.create_query_set(&wgpu::QuerySetDescriptor {
                    label: None,
                    ty: wgpu::QueryType::Timestamp,
                    count: PASSES * 2,
                }),
                empty("query", bytes, U::QUERY_RESOLVE | U::COPY_SRC),
                d.create_buffer(&wgpu::BufferDescriptor {
                    label: None,
                    size: bytes,
                    usage: U::MAP_READ | U::COPY_DST,
                    mapped_at_creation: false,
                }),
            )
        });
        let pipes = Pipes::new(d, &lay, out_format);
        Renderer {
            q,
            still: false,
            clay: false,
            board: 0,
            picks,
            grown: Default::default(),
            grown_at: None,
            pool_start,
            pool_used: pool_start,
            pool_end,
            pool_reset: false,
            profile: false,
            frame: 0,
            pipes,
            v_sky: view(&t_sky),
            t_sky,
            sky_key: None,
            sky: atmosphere::Sky { lut: vec![], sun: Vec3::ZERO, up: Vec3::ZERO, side: Vec3::ZERO, ground: Vec3::ZERO },
            shadow_layers,
            shadow_all,
            trees_buf,
            shape_v,
            shape_i,
            plant_v,
            plant_i,
            wood_v,
            wood_i,
            leaves,
            part_args_tpl,
            part_views,
            cover,
            cover_args,
            cover_args_tpl,
            buckets,
            rings_buf,
            rings: rings(&q),
            b_scatter,
            b_cover_draw,
            grid_n: gi.len() as u32,
            grid_i: buf("grid", bytemuck::cast_slice(&gi), U::INDEX),
            far_n: fi.len() as u32,
            far_i: buf("far", bytemuck::cast_slice(&fi), U::INDEX),
            patches: empty("patches", 4096 * 16, U::VERTEX),
            expo: empty("exposure", 16, U::STORAGE),
            expo_u: empty("exposure u", 16, U::UNIFORM),
            taa_u: empty("taa u", 16, U::UNIFORM),
            fin_u: empty("final u", 16, U::UNIFORM),
            t_text,
            targets: None,
            prev: None,
            kept: vec![None; q.cascades],
            sown: None,
            bounds: Bounds::new(w),
            queries,
            names: vec![],
            globals,
            views,
            b_view,
            b0,
            s_cmp,
            lay,
            device,
            queue,
        }
    }

    pub fn render_size(&self, out: UVec2) -> UVec2 {
        (out.as_vec2() * self.q.scale).as_uvec2().max(UVec2::splat(16))
    }

    /// Bytes held by the wgpu allocator.
    pub fn vram(&self) -> u64 {
        self.device.generate_allocator_report().map_or(0, |r| r.total_allocated_bytes)
    }

    /// Forget history after a cut.
    pub fn cut(&mut self) {
        self.frame = 0;
        self.prev = None;
        self.kept.fill(None);
        self.sown = None;
        self.queue.write_buffer(&self.expo, 0, &[0; 16]);
    }

    pub fn set_text(&self, s: &str) {
        let mut px = vec![0u8; (TEXT_W * TEXT_H) as usize];
        for (k, ch) in s.chars().enumerate() {
            let g = glyph(ch);
            for (y, row) in g.iter().enumerate() {
                for x in 0..5 {
                    let (px_x, px_y) = (k * 6 + x + 1, y + 1);
                    if row & (16 >> x) != 0 && px_x < TEXT_W as usize {
                        px[px_y * TEXT_W as usize + px_x] = 255;
                    }
                }
            }
        }
        self.queue.write_texture(
            self.t_text.as_image_copy(),
            &px,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(TEXT_W), rows_per_image: None },
            wgpu::Extent3d { width: TEXT_W, height: TEXT_H, depth_or_array_layers: 1 },
        );
    }

    fn update_sky(&mut self, env: &Env) -> (Vec3, f32) {
        // Early October: the sun has just crossed the equator.
        let sun = sun_dir(env.hour, -0.09);
        let moon = sun_dir(env.hour + 11.2, 0.05);
        let night = smooth(0.02, -0.14, sun.y);
        let by_moon = sun.y < -0.10;
        let key = ((env.hour * 60.0) as i32, (env.wet * 50.0) as i32);
        if self.sky_key != Some(key) {
            self.sky_key = Some(key);
            let mut s = atmosphere::compute(sun, false, env.wet);
            if by_moon {
                let m = atmosphere::compute(moon, true, env.wet);
                for (a, b) in s.lut.iter_mut().zip(&m.lut) {
                    for k in 0..3 {
                        a[k] += b[k];
                    }
                }
                s.up += m.up;
                s.side += m.side;
                s.ground += m.ground;
                s.sun = m.sun;
            }
            let data: Vec<u32> =
                s.lut.iter().flat_map(|c| [shapes::half2(c[0], c[1]), shapes::half2(c[2], 1.0)]).collect();
            self.queue.write_texture(
                self.t_sky.as_image_copy(),
                bytemuck::cast_slice(&data),
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(atmosphere::LUT_W as u32 * 8),
                    rows_per_image: None,
                },
                wgpu::Extent3d {
                    width: atmosphere::LUT_W as u32,
                    height: atmosphere::LUT_H as u32,
                    depth_or_array_layers: 1,
                },
            );
            self.sky = s;
        }
        (if by_moon { moon } else { sun }, night)
    }

    /// Chooses the shoots and twigs each visible tree keeps, and batches equal choices.
    #[allow(clippy::too_many_arguments)]
    fn select_trees(
        &self,
        w: &World,
        lib: &Library,
        cam: Vec3,
        pl: &[Vec4; 6],
        px: f32,
        ortho: f32,
        gain: f32,
        data: &mut Vec<GpuTree>,
    ) -> (Vec<TreeDraw>, std::ops::Range<u32>) {
        // Below this height in pixels a tree is a single card; just above, both overlap.
        let low = self.q.level == 0;
        let card = if ortho > 0.0 { if low { 240.0 } else { 46.0 } } else { self.q.card };
        let gain = if low && ortho > 0.0 { gain * 0.35 } else { gain };
        let mut cards = vec![];
        let mut keyed: Vec<(u64, GpuTree)> = vec![];
        for (k, t) in w.trees.iter().enumerate() {
            let own = self.grown.get(&(k as u32));
            let v = own.unwrap_or(&lib.variants[t.variant as usize]);
            let rel = t.pos - cam;
            let (tall, reach) = (t.height, t.radius);
            let hh = tall * 0.5;
            let lying = t.form == Form::Fallen;
            let r = if lying { tall } else { (hh * hh + reach * reach).sqrt() } * 1.12;
            let mid = rel + Vec3::Y * if lying { 1.0 } else { hh };
            if !seen(pl, mid, r) {
                continue;
            }
            let dist = mid.length() - reach * 0.7;
            let pix = if ortho > 0.0 { 1.0 / ortho } else { px / dist.max(0.4) };
            let size = tall.max(1.3 * reach) * pix;
            let bare = v.leaf_count == 0;
            let mut gt = GpuTree {
                pos: t.pos.to_array(),
                scale: if own.is_some() { 1.0 } else { t.scale },
                yaw: if own.is_some() && !lying { 0.0 } else { t.yaw },
                seed: t.seed,
                variant: v.first_leaf,
                lod: 0.0,
                grow: 1.0,
                species: v.species as f32,
                height: tall,
                radius: reach,
                wide: if own.is_some() { 1.0 } else { t.wide },
                phase: t.phase,
                lean: t.lean.to_array(),
                slope: t.slope.to_array(),
                lying: lying as u8 as f32,
                bend: own.is_none() as u8 as f32,
            };
            let card = if bare { 6.0 } else { card };
            let card_grow = if bare { 0.0 } else { 1.0 - smooth(card * 1.05, card * 1.45, size) };
            if card_grow > 0.0 {
                cards.push(GpuTree { grow: card_grow, variant: 0, ..gt });
            }
            if size <= card {
                continue;
            }
            let full = v.leaf_count as f32;
            // A shoot stays useful down to a few pixels; under that, fewer and larger ones do.
            let wood = &crate::flora::WOODS[v.species as usize];
            let shoot = wood.shoot() * pix;
            // Never so few that each one has to be drawn as big as a bush.
            let least = if low { 30.0 } else { (0.16 * full).clamp(60.0, 700.0) };
            let keep = (full * sat(gain * pow(shoot / 7.0, 1.5))).clamp(least.min(full), full);
            // Batch by powers of 1.4 and let the shader fade inside a batch.
            let step = if bare { 0 } else { ((full / keep).ln() / 0.3365).floor().max(0.0) as u32 };
            // Twigs thinner than a fraction of a pixel are left out.
            let thin = if !low { 0.10 } else if ortho > 0.0 { 0.9 } else { 0.35 } / (pix * gt.wide);
            let cut = v.cuts.iter().position(|c| c.0 <= thin).unwrap_or(v.cuts.len() - 1);
            let leaf = wood.leaf * pix;
            let detail = if ortho > 0.0 {
                (leaf > 5.0) as u32
            } else {
                (leaf > self.q.leaf_px) as u32 + (leaf > self.q.leaf_px * 4.5) as u32
            };
            gt.lod = keep;
            gt.grow = if bare { 1.0 } else { pow(full / keep, 0.5) * smooth(card, card * 1.25, size) };
            let id = if own.is_some() { 1 << 31 | k as u64 } else { t.variant as u64 };
            let key = id << 16 | (step.min(63) as u64) << 8 | (cut as u64) << 3 | detail as u64;
            keyed.push((key, gt));
        }
        // Animals travel with the trees: no leaves, one level of detail, laid along the slope.
        for b in &w.beasts {
            let id = lib.beasts + b.kind;
            let v = &lib.variants[id];
            let rel = b.pos - cam + Vec3::Y * v.height * 0.5 * b.size;
            let r = (v.height + v.radius) * b.size;
            let size = r * if ortho > 0.0 { 1.0 / ortho } else { px / rel.length().max(0.4) };
            if !seen(pl, rel, r) || size < 1.5 {
                continue;
            }
            let gt = GpuTree {
                pos: b.pos.to_array(),
                scale: b.size,
                yaw: -b.yaw,
                seed: b.kind as u32,
                variant: 0,
                lod: 0.0,
                grow: 1.0,
                species: v.species as f32,
                height: v.height * b.size,
                radius: v.radius * b.size,
                wide: b.size,
                phase: 0.0,
                lean: [0.0; 2],
                slope: b.slope.to_array(),
                lying: 1.0,
                bend: 0.0,
            };
            keyed.push(((id as u64) << 16, gt));
        }
        keyed.sort_by_key(|k| k.0);
        let mut out: Vec<TreeDraw> = vec![];
        let mut last = u64::MAX;
        for (key, t) in keyed {
            if key != last {
                last = key;
                let id = key >> 16;
                let v = if id >> 31 == 1 {
                    &self.grown[&((id & 0x7fff_ffff) as u32)]
                } else {
                    &lib.variants[id as usize]
                };
                let step = (key >> 8) & 63;
                let batch = ((v.leaf_count as f32 * exp(-(step as f32) * 0.3365)).ceil() as u32).min(v.leaf_count);
                out.push(TreeDraw {
                    base_vertex: v.base_vertex,
                    first_index: v.first_index,
                    first_leaf: v.first_leaf,
                    leaf_count: batch,
                    index_count: v.cuts[((key >> 3) & 31) as usize].1,
                    detail: key as u32 & 7,
                    first: data.len() as u32,
                    n: 0,
                });
            }
            out.last_mut().unwrap().n += 1;
            data.push(t);
        }
        let first = data.len() as u32;
        data.extend(cards);
        (out, first..data.len() as u32)
    }

    /// Grows a tree of its own for every individual within reach of the eye, and forgets
    /// those left behind when the pool is full.
    fn grow_near(&mut self, w: &World, cam: Vec3) {
        if self.q.unique <= 0.0 || self.grown_at.is_some_and(|p| p.distance(cam) < 2.0) {
            return;
        }
        self.grown_at = Some(cam);
        let mut near: Vec<(f32, u32)> = w
            .trees
            .iter()
            .enumerate()
            .map(|(k, t)| (t.pos.distance(cam) - 0.6 * t.height.min(12.0), k as u32))
            .filter(|x| x.0 < self.q.unique)
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        near.truncate(self.q.unique_max);
        let mut todo: Vec<u32> = near.iter().map(|x| x.1).filter(|k| !self.grown.contains_key(k)).collect();
        if todo.is_empty() {
            return;
        }
        if !self.still {
            // In motion, a few at a time: the shared library stands in meanwhile.
            todo.truncate(2);
            self.grown_at = None;
        }
        use rayon::prelude::*;
        let made: Vec<(u32, trees::Mesh)> = todo.par_iter().map(|k| {
            let s = w.trees[*k as usize].spec();
            (*k, crate::cache::tree(&s, || trees::grow(&s)))
        }).collect();
        for (k, m) in made {
            let need = [m.verts.len() as u64, m.idx.len() as u64, m.leaves.len() as u64];
            if (0..3).any(|i| self.pool_used[i] + need[i] > self.pool_end[i]) {
                if self.pool_reset {
                    // One view asks for more than the pool: the farthest keep the library.
                    break;
                }
                self.grown.clear();
                self.pool_used = self.pool_start;
                self.pool_reset = true;
                self.grown_at = None;
                return self.grow_near(w, cam);
            }
            let [v0, i0, l0] = self.pool_used;
            self.queue.write_buffer(&self.wood_v, v0 * size_of::<WoodVertex>() as u64, bytemuck::cast_slice(&m.verts));
            self.queue.write_buffer(&self.wood_i, i0 * 4, bytemuck::cast_slice(&m.idx));
            self.queue.write_buffer(&self.leaves, l0 * 16, bytemuck::cast_slice(m.leaves.as_flattened()));
            let mut var = m.var;
            var.base_vertex = v0 as i32;
            var.first_index = i0 as u32;
            var.first_leaf = l0 as u32;
            for i in 0..3 {
                self.pool_used[i] += need[i];
            }
            self.grown.insert(k, var);
        }
        self.pool_reset = false;
    }

    fn select_terrain(&self, cam: Vec3, pl: &[Vec4; 6]) -> (Vec<[f32; 4]>, Vec<[f32; 4]>) {
        let (mut land, mut water) = (vec![], vec![]);
        let r0 = 2.6 * self.q.terrain;
        let mut stack = vec![(-512.0f32, -512.0f32, 1024.0f32)];
        while let Some((x, z, s)) = stack.pop() {
            if x >= HALF || z >= HALF || x + s <= -HALF || z + s <= -HALF {
                continue;
            }
            let (lo, hi, wet) = self.bounds.get(x + s * 0.5, z + s * 0.5, s);
            let (a, b) = (Vec3::new(x, lo, z) - cam, Vec3::new(x + s, hi, z + s) - cam);
            let c = (a + b) * 0.5;
            if !seen(pl, c, (b - a).length() * 0.5 + 0.2) {
                continue;
            }
            let near = Vec3::ZERO.clamp(a, b).length();
            let range = r0 * s / 0.5;
            if s > 0.6 && near < range * 0.5 {
                let h = s * 0.5;
                stack.extend([(x, z, h), (x + h, z, h), (x, z + h, h), (x + h, z + h, h)]);
            } else {
                land.push([x, z, s, range]);
                if wet {
                    water.push([x, z, s, range]);
                }
            }
        }
        land.truncate(3000);
        water.truncate(1000);
        (land, water)
    }

    fn cascades(&self, cam: &Camera, sun: Vec3, sky: bool) -> Vec<(Mat4, f32, f32)> {
        let radii: &[f32] = match self.q.cascades {
            _ if sky => &[11.0, 75.0],
            2 => &[14.0, 90.0],
            3 => &[9.0, 42.0, 210.0],
            _ => &[6.0, 26.0, 105.0, 420.0],
        };
        let up = if sun.y.abs() > 0.98 { Vec3::X } else { Vec3::Y };
        radii
            .iter()
            .map(|&r| {
                let depth = r + 260.0;
                let look = look_to(-sun, up);
                let texel = 2.0 * r / self.q.shadow_res as f32;
                // Snap in light space so that the map does not swim.
                let ahead = if r < 20.0 {
                    0.72
                } else if r < 60.0 {
                    0.62
                } else {
                    0.45
                };
                let c = look.transform_point3(cam.pos + cam.dir() * r * ahead);
                let snapped = Vec3::new((c.x / texel).round() * texel, (c.y / texel).round() * texel, c.z);
                let shift = snapped - look.transform_point3(cam.pos);
                // Reversed depth: 1 at the sun side.
                let proj = Mat4::from_cols(
                    Vec4::new(1.0 / r, 0.0, 0.0, 0.0),
                    Vec4::new(0.0, 1.0 / r, 0.0, 0.0),
                    Vec4::new(0.0, 0.0, 0.5 / depth, 0.0),
                    Vec4::new(-shift.x / r, -shift.y / r, 0.5 - shift.z * 0.5 / depth, 1.0),
                );
                (proj * look, r, texel)
            })
            .collect()
    }

    fn ensure_targets(&mut self, size: UVec2) {
        if self.targets.as_ref().is_some_and(|t| t.size == size) {
            return;
        }
        self.targets = Some(Targets::new(self, size));
        self.cut();
    }

    /// Records and submits one frame into `out`, which is `out_size` pixels.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        w: &World,
        lib: &Library,
        cam: &Camera,
        env: &Env,
        out: &wgpu::TextureView,
        out_size: UVec2,
        overlay: bool,
    ) {
        let size = self.render_size(out_size);
        self.ensure_targets(size);
        self.grow_near(w, cam.pos);
        let (mut sun, night) = self.update_sky(env);
        let still_n = self.frame.saturating_sub(WARM);
        let dev = self.device.clone();

        // Camera, relative to its own position.
        let aspect = size.x as f32 / size.y as f32;
        let f = 1.0 / (cam.fov * 0.5).tan();
        let proj = Mat4::from_cols(
            Vec4::new(f / aspect, 0.0, 0.0, 0.0),
            Vec4::new(0.0, f, 0.0, 0.0),
            Vec4::new(0.0, 0.0, 0.0, -1.0),
            Vec4::new(0.0, 0.0, NEAR, 0.0),
        );
        let look = look_to(cam.dir(), Vec3::Y);
        let clean = proj * look;
        let hal = |mut i: u32, b: u32| {
            let (mut f, mut r) = (1.0, 0.0);
            while i > 0 {
                f /= b as f32;
                r += f * (i % b) as f32;
                i /= b;
            }
            r
        };
        if self.still {
            // The sun is half a degree wide: each frame looks at one point of its disc, and the
            // sum has the penumbra of the real thing.
            let (r, a) = (0.00465 * hal(self.frame + 1, 5).sqrt(), hal(self.frame + 1, 7) * std::f32::consts::TAU);
            let u = sun.any_orthonormal_vector();
            sun = (sun + (u * a.cos() + sun.cross(u) * a.sin()) * r).normalize();
        }
        // One direction of the sky per frame, even in solid angle.
        let sky_dir = {
            let up = 0.03 + 0.97 * hal(still_n + 1, 2);
            let a = hal(still_n + 1, 3) * std::f32::consts::TAU;
            let r = (1.0 - up * up).sqrt();
            Vec3::new(r * a.cos(), up, r * a.sin())
        };
        let k = self.frame % if self.still { 256 } else { 16 } + 1;
        let j = Vec2::new(hal(k, 2) - 0.5, hal(k, 3) - 0.5) * 2.0 / size.as_vec2();
        let vp = Mat4::from_cols_array(&std::array::from_fn(|i| {
            // Translation after projection: scale the offset by w.
            let (c, r) = (i / 4, i % 4);
            let m = clean.col(c);
            match r {
                0 => m.x + j.x * m.w,
                1 => m.y + j.y * m.w,
                2 => m.z,
                _ => m.w,
            }
        }));
        let pix = 2.0 * (cam.fov * 0.5).tan() / size.y as f32;
        // Wide cascades change slowly: they are redrawn in turn, or as soon as the view has
        // moved enough to need them. In between, the kept map is shifted to the new eye.
        let mut casc = self.cascades(cam, sun, false);
        let skies = if self.q.tiles > 1 { self.cascades(cam, sky_dir, true) } else { vec![] };
        let mut fresh = vec![true; casc.len() + skies.len()];
        let tiled = self.still && self.q.tiles > 1;
        if tiled && self.frame > 0 && self.frame <= WARM {
            // The direction of the sky has not moved yet.
            fresh[casc.len()..].fill(false);
        }
        let lit = self.sky.sun.max_element() > 1e-5;
        for (i, c) in casc.iter_mut().enumerate() {
            let period = if self.q.level == 0 { [3u32, 6, 8, 8][i] } else { [1u32, 2, 4, 8][i] };
            // A still redraws the wide maps now and then only: their texels are wider than what the
            // disc of the sun adds. Its first frames, thrown away, share one set of maps.
            let idle = self.frame > 0
                && (self.frame < WARM || (self.frame - WARM) % [1u32, 1, 2, 4][i] != [0u32, 0, 0, 1][i] % [1u32, 1, 2, 4][i]);
            if self.still {
                if let (true, true, Some((m, ..))) = (tiled, idle, self.kept[i]) {
                    c.0 = m;
                    fresh[i] = false;
                } else {
                    self.kept[i] = Some((c.0, cam.pos, cam.dir(), sun));
                }
                continue;
            }
            if let Some((m, eye, dir, s)) = self.kept[i]
                && self.frame % period != period / 2
                && eye.distance(cam.pos) < c.1 * if self.q.level == 0 { 0.2 } else { 0.12 }
                && dir.dot(cam.dir()) > if self.q.level == 0 { 0.96 } else { [0.999, 0.97, 0.90, 0.80][i] }
                && s.dot(sun) > 0.99999
            {
                c.0 = m * Mat4::from_translation(cam.pos - eye);
                fresh[i] = false;
            } else {
                self.kept[i] = Some((c.0, cam.pos, cam.dir(), sun));
            }
        }
        let (prev_vp, prev_cam) = self.prev.unwrap_or((clean, cam.pos));
        self.prev = Some((clean, cam.pos));

        // Lights: nearest first, flames before openings at equal distance.
        let mut near: Vec<(f32, usize)> = w
            .lamps
            .iter()
            .enumerate()
            .filter(|(_, l)| !l.night_only || night > 0.05)
            .map(|(i, l)| (l.pos.distance(cam.pos) - l.radius, i))
            .filter(|x| x.0 < 70.0)
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        let nl = [6, 10, 16, 16, 16][self.q.level as usize].min(near.len());
        let mut lights = [GpuLight::zeroed(); 16];
        for (slot, (_, i)) in lights.iter_mut().zip(near.iter().take(nl)) {
            let l = &w.lamps[*i];
            let col = if l.portal > 0.5 {
                (self.sky.up * 0.55 + self.sky.side * 0.45 + self.sky.sun * sun.y.max(0.0) * 0.05) * l.col
            } else {
                let fl = 1.0 + 0.10 * (env.time * 9.0 + *i as f32).sin() * (env.time * 5.3 + *i as f32 * 2.0).sin();
                l.col * fl * if l.night_only { night } else { 1.0 }
            };
            *slot =
                GpuLight { pos: (l.pos - cam.pos).to_array(), radius: l.radius, col: col.to_array(), kind: if l.portal <= 0.5 && !l.night_only { -1.0 } else { l.portal } };
        }
        let mist = smooth(4.0, 5.8, env.hour) * (1.0 - smooth(6.6, 9.2, env.hour));
        let mut g = Globals {
            vp: vp.to_cols_array_2d(),
            inv_vp: vp.inverse().to_cols_array_2d(),
            vp_clean: clean.to_cols_array_2d(),
            prev_vp: prev_vp.to_cols_array_2d(),
            cam: cam.pos.extend(env.time).to_array(),
            prev_cam: prev_cam.extend(self.frame as f32).to_array(),
            sun: sun.extend(night).to_array(),
            sun_col: self.sky.sun.extend(sat(env.damp + env.wet)).to_array(),
            sky_up: self.sky.up.extend(env.wet).to_array(),
            sky_side: self.sky.side.extend(env.wind).to_array(),
            sky_ground: self.sky.ground.extend(0.00035 + 0.0045 * mist + 0.0012 * env.wet).to_array(),
            screen: [size.x as f32, size.y as f32, 1.0 / size.x as f32, 1.0 / size.y as f32],
            mill_pos: w.mill.0.extend(env.time * 0.55).to_array(),
            mill_axis: w.mill.1.extend(self.board as f32).to_array(),
            pix,
            seed: mix64(w.seed) as u32,
            quality: self.q.level,
            nlights: nl as u32,
            cascade: [[[0.0; 4]; 4]; CASCADES],
            cascade_info: [[0.0; 4]; CASCADES],
            sky_map: [[[0.0; 4]; 4]; SKY_MAPS],
            sky_info: [[0.0; 4]; SKY_MAPS],
            sky_dir: sky_dir.extend(!skies.is_empty() as u8 as f32 * if self.clay { 2.0 } else { 1.0 }).to_array(),
            lights,
        };
        for (i, (m, r, texel)) in casc.iter().enumerate() {
            g.cascade[i] = m.to_cols_array_2d();
            g.cascade_info[i] = [*r, *texel, 0.0, 1.0];
        }
        for (i, (m, r, texel)) in skies.iter().enumerate() {
            g.sky_map[i] = m.to_cols_array_2d();
            g.sky_info[i] = [*r, *texel, 0.0, 1.0];
        }
        let suns = casc.len();
        casc.extend(skies);
        self.queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(&g));

        // Views, part groups and trees for the camera and each cascade.
        let mut view_data = vec![];
        let mut tree_data = vec![];
        let mut tree_draws = vec![];
        let main_planes = planes(clean);
        for v in 0..1 + casc.len() {
            let (m, pl, px, ortho, min_px) = if v == 0 {
                (vp, main_planes, 1.0 / pix, 0.0, self.q.min_px)
            } else {
                let c = &casc[v - 1];
                (c.0, planes(c.0), 0.0, c.2, 0.9)
            };
            view_data.push(ViewU {
                vp: m.to_cols_array_2d(),
                planes: pl.map(|p| p.to_array()),
                px,
                shadow: (v > 0) as u8 as f32,
                min_px,
                ortho,
                pad: [0.0; 20],
            });
            if v > 0 && !(fresh[v - 1] && (lit || v > suns)) {
                self.part_views[v].count = 0;
                tree_draws.push((vec![], 0..0));
                continue;
            }
            let mut list: Vec<[u32; 2]> = vec![];
            for gr in &w.groups {
                let rel = gr.centre - cam.pos;
                if !seen(&pl, rel, gr.radius) {
                    continue;
                }
                let big = if ortho > 0.0 {
                    gr.biggest / ortho
                } else {
                    gr.biggest * px / (rel.length() - gr.radius).max(0.05)
                };
                if big > min_px {
                    list.push([gr.first, gr.count]);
                }
            }
            self.part_views[v].count = list.len() as u32;
            self.queue.write_buffer(&self.part_views[v].groups, 0, bytemuck::cast_slice(list.as_flattened()));
            let gain = self.q.trees * [1.0, 0.55, 0.45, 0.30, 0.13, 0.35, 0.25][v];
            tree_draws.push(self.select_trees(w, lib, cam.pos, &pl, px, ortho, gain, &mut tree_data));
        }
        self.queue.write_buffer(&self.views, 0, bytemuck::cast_slice(&view_data));
        self.queue.write_buffer(&self.trees_buf, 0, bytemuck::cast_slice(&tree_data));
        let (land, wet) = self.select_terrain(cam.pos, &main_planes);
        let (nland, nwet) = (land.len() as u32, wet.len() as u32);
        let mut patches = land;
        patches.extend(wet);
        self.queue.write_buffer(&self.patches, 0, bytemuck::cast_slice(patches.as_flattened()));
        for r in &mut self.rings {
            r.planes = main_planes.map(|p| p.to_array());
        }
        self.queue.write_buffer(&self.rings_buf, 0, bytemuck::cast_slice(&self.rings));
        let out_blend =
            [out_size.x as f32, out_size.y as f32, if overlay { (out_size.y / 540).max(1) as f32 } else { 0.0 }, 0.0];
        self.queue.write_buffer(&self.fin_u, 0, bytemuck::cast_slice(&out_blend));
        // Tiles look at their neighbours for occlusion, which only exist from the second frame on,
        // and exposure needs a few frames to settle: the first ones of a still are thrown away.
        let warm = if self.q.tiles > 1 { WARM } else { 0 };
        let blend = if self.still { 1.0 / (self.frame.saturating_sub(warm) as f32 + 1.0) } else { 0.10 };
        self.queue.write_buffer(
            &self.taa_u,
            0,
            bytemuck::cast_slice(&[blend, (!self.still) as u8 as f32, 0.0, self.frame as f32]),
        );
        let outside = 1.0 - w.indoor(Vec2::new(cam.pos.x, cam.pos.z))[0];
        self.queue.write_buffer(
            &self.expo_u,
            0,
            bytemuck::cast_slice(&[if self.still { 0.35f32 } else { 0.04 }, outside, 0.0, 0.0]),
        );

        // Plants are locked to the world, so they are sown again only when the view has moved.
        // The margin around the frustum covers what the low preset skips every other frame.
        let (step, turn, wait) = if self.q.level == 0 { (0.30, 0.99994, 2) } else { (0.02, 0.9999985, u32::MAX) };
        let sow = self.still
            || self.sown.is_none_or(|(eye, dir, f)| {
                eye.distance(cam.pos) > step || dir.dot(cam.dir()) < turn || self.frame.wrapping_sub(f) >= wait
            });
        if sow {
            self.sown = Some((cam.pos, cam.dir(), self.frame));
        }

        // Commands.
        self.names.clear();
        let mut names = vec![];
        let t = self.targets.as_ref().unwrap();
        let p = &self.pipes;
        // Long submissions are reset by the driver of small GPUs: stills are cut in many short ones.
        let flush = |enc: &mut wgpu::CommandEncoder| {
            let done = std::mem::replace(enc, dev.create_command_encoder(&Default::default()));
            self.queue.submit([done.finish()]);
            self.wait();
        };
        let qs = if self.profile { self.queries.as_ref().map(|q| &q.0) } else { None };
        let mut enc = dev.create_command_encoder(&Default::default());
        let stamp = |names: &mut Vec<&'static str>, n: &'static str| {
            let i = names.len() as u32;
            names.push(n);
            qs.map(|q| (q, i * 2, i * 2 + 1))
        };
        if sow {
            enc.copy_buffer_to_buffer(&self.cover_args_tpl, 0, &self.cover_args, 0, Some(self.buckets as u64 * 20));
        }
        for v in &self.part_views {
            enc.copy_buffer_to_buffer(&self.part_args_tpl, 0, &v.args, 0, Some((SHAPES * LODS * 20) as u64));
        }
        {
            let ts = stamp(&mut names, "cull and scatter");
            let mut c = enc.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("cull"),
                timestamp_writes: ts.map(|(q, a, b)| wgpu::ComputePassTimestampWrites {
                    query_set: q,
                    beginning_of_pass_write_index: Some(a),
                    end_of_pass_write_index: Some(b),
                }),
            });
            c.set_bind_group(0, &self.b0, &[]);
            c.set_pipeline(&p.cull);
            for (i, v) in self.part_views.iter().enumerate() {
                if v.count > 0 {
                    c.set_bind_group(1, &v.b_cull, &[]);
                    c.set_bind_group(2, &self.b_view, &[i as u32 * VIEW_STRIDE as u32]);
                    c.dispatch_workgroups(v.count.min(32768), v.count.div_ceil(32768), 1);
                }
            }
            c.set_pipeline(&p.scatter);
            for (i, r) in self.rings.iter().enumerate().filter(|_| sow && !tiled) {
                c.set_bind_group(1, &self.b_scatter, &[i as u32 * 256]);
                c.dispatch_workgroups(r.n / 8, r.n / 8, 1);
            }
        }
        let depth_att = |v, load| wgpu::RenderPassDepthStencilAttachment {
            view: v,
            depth_ops: Some(wgpu::Operations { load, store: wgpu::StoreOp::Store }),
            stencil_ops: None,
        };
        let draw_trees = |r: &mut wgpu::RenderPass<'_>,
                          list: &[TreeDraw],
                          wood: &wgpu::RenderPipeline,
                          shoots: &[wgpu::RenderPipeline; 3]| {
            r.set_pipeline(wood);
            r.set_vertex_buffer(0, self.wood_v.slice(..));
            r.set_index_buffer(self.wood_i.slice(..), wgpu::IndexFormat::Uint32);
            for d in list.iter().filter(|d| d.index_count > 0) {
                r.draw_indexed(d.first_index..d.first_index + d.index_count, d.base_vertex, d.first..d.first + d.n);
            }
            // Vertices per shoot, as in `shoot_vertex`.
            for (k, per) in [6, 54, 300].into_iter().enumerate() {
                r.set_pipeline(&shoots[k]);
                for d in list.iter().filter(|d| d.detail == k as u32 && d.leaf_count > 0) {
                    r.draw(d.first_leaf * per..(d.first_leaf + d.leaf_count) * per, d.first..d.first + d.n);
                }
            }
        };
        let draw_parts = |r: &mut wgpu::RenderPass<'_>, v: usize, pipe: &wgpu::RenderPipeline| {
            r.set_pipeline(pipe);
            r.set_bind_group(1, &self.part_views[v].b_draw, &[]);
            r.set_vertex_buffer(0, self.shape_v.slice(..));
            r.set_index_buffer(self.shape_i.slice(..), wgpu::IndexFormat::Uint32);
            for k in 0..SHAPES * LODS {
                r.draw_indexed_indirect(&self.part_views[v].args, k as u64 * 20);
            }
        };
        let draw_plants = |r: &mut wgpu::RenderPass<'_>, blade: &wgpu::RenderPipeline, plant: &wgpu::RenderPipeline| {
            if self.clay {
                return;
            }
            r.set_bind_group(1, &self.b_cover_draw, &[]);
            r.set_pipeline(blade);
            r.draw_indirect(&self.cover_args, 0);
            r.set_pipeline(plant);
            r.set_vertex_buffer(0, self.plant_v.slice(..));
            r.set_index_buffer(self.plant_i.slice(..), wgpu::IndexFormat::Uint32);
            for k in 0..self.buckets - COVER_FIRST {
                r.draw_indexed_indirect(&self.cover_args, (COVER_FIRST + k) as u64 * 20);
            }
        };
        for c in 0..casc.len() {
            if !fresh[c] {
                continue;
            }
            let ts = stamp(&mut names, ["shadow 0", "shadow 1", "shadow 2", "shadow 3", "sky 0", "sky 1"][c]);
            let mut r = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shadow"),
                color_attachments: &[],
                depth_stencil_attachment: Some(depth_att(&self.shadow_layers[c], wgpu::LoadOp::Clear(0.0))),
                timestamp_writes: ts.map(|(q, a, b)| wgpu::RenderPassTimestampWrites {
                    query_set: q,
                    beginning_of_pass_write_index: Some(a),
                    end_of_pass_write_index: Some(b),
                }),
                ..Default::default()
            });
            if !lit && c < suns {
                continue;
            }
            r.set_bind_group(0, &self.b0, &[]);
            r.set_bind_group(2, &self.b_view, &[(c as u32 + 1) * VIEW_STRIDE as u32]);
            draw_parts(&mut r, c + 1, &p.s_parts);
            draw_trees(&mut r, &tree_draws[c + 1].0, &p.s_wood, &p.s_shoots);
            r.set_pipeline(&p.s_card);
            r.draw(0..6, tree_draws[c + 1].1.clone());
            if c == 0 && self.q.level >= 2 && !tiled {
                draw_plants(&mut r, &p.s_blade, &p.s_plant);
            }
            drop(r);
            if tiled {
                flush(&mut enc);
            }
        }
        // What a G-buffer pass draws.
        const FIXED: u32 = 1;
        const TREES: u32 = 2;
        const COVER: u32 = 4;
        let gbuffer = |enc: &mut wgpu::CommandEncoder,
                       names: &mut Vec<&'static str>,
                       what: u32,
                       first: bool,
                       scissor: Option<[u32; 4]>| {
            let ts = stamp(names, "g-buffer");
            let att = |view| {
                Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: if first { wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT) } else { wgpu::LoadOp::Load },
                        store: wgpu::StoreOp::Store,
                    },
                })
            };
            let mut r = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("g-buffer"),
                color_attachments: &[att(&t.n), att(&t.aux), att(&t.id)],
                depth_stencil_attachment: Some(depth_att(
                    &t.depth,
                    if first { wgpu::LoadOp::Clear(0.0) } else { wgpu::LoadOp::Load },
                )),
                timestamp_writes: ts.map(|(q, a, b)| wgpu::RenderPassTimestampWrites {
                    query_set: q,
                    beginning_of_pass_write_index: Some(a),
                    end_of_pass_write_index: Some(b),
                }),
                ..Default::default()
            });
            if let Some([x, y, w, h]) = scissor {
                r.set_scissor_rect(x, y, w, h);
            }
            r.set_bind_group(0, &self.b0, &[]);
            r.set_bind_group(1, &self.b_cover_draw, &[]);
            r.set_bind_group(2, &self.b_view, &[0]);
            if what & FIXED != 0 {
                draw_parts(&mut r, 0, &p.parts);
                r.set_pipeline(&p.terrain);
                r.set_vertex_buffer(0, self.patches.slice(..));
                r.set_index_buffer(self.grid_i.slice(..), wgpu::IndexFormat::Uint32);
                r.draw_indexed(0..self.grid_n, 0, 0..nland);
            }
            if what & TREES != 0 {
                draw_trees(&mut r, &tree_draws[0].0, &p.wood, &p.shoots);
                r.set_pipeline(&p.card);
                r.draw(0..6, tree_draws[0].1.clone());
            }
            if what & COVER != 0 && !self.clay {
                draw_plants(&mut r, &p.blade_near, &p.plant);
                r.set_pipeline(&p.blade_far);
                r.draw_indirect(&self.cover_args, 20);
                r.set_pipeline(&p.litter);
                r.draw_indirect(&self.cover_args, 40);
                r.set_pipeline(&p.pebble);
                r.set_vertex_buffer(0, self.shape_v.slice(..));
                r.set_index_buffer(self.shape_i.slice(..), wgpu::IndexFormat::Uint32);
                r.draw_indexed_indirect(&self.cover_args, 60);
                r.draw_indexed_indirect(&self.cover_args, 80);
            }
            if what & FIXED != 0 {
                r.set_bind_group(1, &self.b_cover_draw, &[]);
                r.set_pipeline(&p.fauna);
                r.draw(0..192, 0..FAUNA);
                r.set_pipeline(&p.far);
                r.set_index_buffer(self.far_i.slice(..), wgpu::IndexFormat::Uint32);
                r.draw_indexed(0..self.far_n, 0, 0..1);
            }
        };
        let full = |enc: &mut wgpu::CommandEncoder,
                    names: &mut Vec<&'static str>,
                    name: &'static str,
                    pipe: &[&wgpu::RenderPipeline],
                    b1: &wgpu::BindGroup,
                    dst: &wgpu::TextureView,
                    scissor: Option<[u32; 4]>| {
            let ts = stamp(names, name);
            let load = if scissor.is_some_and(|s| s[0] + s[1] > 0 || tiled) {
                wgpu::LoadOp::Load
            } else {
                wgpu::LoadOp::Clear(wgpu::Color::BLACK)
            };
            let mut r = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(name),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: dst,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
                })],
                timestamp_writes: ts.map(|(q, a, b)| wgpu::RenderPassTimestampWrites {
                    query_set: q,
                    beginning_of_pass_write_index: Some(a),
                    end_of_pass_write_index: Some(b),
                }),
                ..Default::default()
            });
            r.set_bind_group(0, &self.b0, &[]);
            r.set_bind_group(1, b1, &[]);
            if let Some([x, y, w, h]) = scissor {
                r.set_scissor_rect(x, y, w, h);
            }
            for p in pipe {
                r.set_pipeline(p);
                r.draw(0..3, 0..1);
            }
        };
        let res: Vec<&wgpu::RenderPipeline> = p.resolve.iter().collect();
        if tiled {
            flush(&mut enc);
            gbuffer(&mut enc, &mut names, FIXED, true, None);
            flush(&mut enc);
            gbuffer(&mut enc, &mut names, TREES, false, None);
            flush(&mut enc);
            let n = self.q.tiles;
            let sow_tile = |enc: &mut wgpu::CommandEncoder, k: u32, margin: u32| -> [u32; 4] {
                let (i, j) = (k % n, k / n);
                let (x0, x1) = (size.x * i / n, size.x * (i + 1) / n);
                let (y0, y1) = (size.y * j / n, size.y * (j + 1) / n);
                let (a, b) = (x0.saturating_sub(margin), (x1 + margin).min(size.x));
                let (c, d) = (y0.saturating_sub(margin), (y1 + margin).min(size.y));
                let mut rings = self.rings.clone();
                let s = size.as_vec2();
                let pl = tile_planes(
                    clean,
                    [a as f32 / s.x * 2.0 - 1.0, b as f32 / s.x * 2.0 - 1.0],
                    [1.0 - d as f32 / s.y * 2.0, 1.0 - c as f32 / s.y * 2.0],
                );
                for r in &mut rings {
                    r.planes = pl.map(|p| p.to_array());
                }
                self.queue.write_buffer(&self.rings_buf, 0, bytemuck::cast_slice(&rings));
                enc.copy_buffer_to_buffer(
                    &self.cover_args_tpl,
                    0,
                    &self.cover_args,
                    0,
                    Some(self.buckets as u64 * 20),
                );
                let mut c_ = enc.begin_compute_pass(&Default::default());
                c_.set_bind_group(0, &self.b0, &[]);
                c_.set_pipeline(&p.scatter);
                for (i, r) in self.rings.iter().enumerate() {
                    c_.set_bind_group(1, &self.b_scatter, &[i as u32 * 256]);
                    c_.dispatch_workgroups(r.n / 8, r.n / 8, 1);
                }
                [a, c, b - a, d - c]
            };
            {
                // Plants of every tile cast shadows before any tile is shaded.
                for k in (0..n * n).filter(|_| fresh[0] || fresh[suns]) {
                    sow_tile(&mut enc, k, 0);
                    for c in [0, suns] {
                        if !fresh[c] || c == 0 && !lit {
                            continue;
                        }
                        let mut r = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                            label: Some("shadow of plants"),
                            color_attachments: &[],
                            depth_stencil_attachment: Some(depth_att(&self.shadow_layers[c], wgpu::LoadOp::Load)),
                            ..Default::default()
                        });
                        r.set_bind_group(0, &self.b0, &[]);
                        r.set_bind_group(2, &self.b_view, &[(c as u32 + 1) * VIEW_STRIDE as u32]);
                        draw_plants(&mut r, &p.s_blade, &p.s_plant);
                    }
                    flush(&mut enc);
                }
            }
            for k in 0..n * n {
                let wide = sow_tile(&mut enc, k, 96);
                gbuffer(&mut enc, &mut names, COVER, false, Some(wide));
                flush(&mut enc);
                let (i, j) = (k % n, k / n);
                let (x0, x1) = (size.x * i / n, size.x * (i + 1) / n);
                let (y0, y1) = (size.y * j / n, size.y * (j + 1) / n);
                let near = [x0, y0, x1 - x0, y1 - y0];
                let half = [x0 / 2, y0 / 2, x1.div_ceil(2) - x0 / 2, y1.div_ceil(2) - y0 / 2];
                full(&mut enc, &mut names, "ambient occlusion", &[&p.ao], &t.b_ao[(self.frame & 1) as usize], &t.ao, Some(half));
                full(&mut enc, &mut names, "materials and light", &res[..], &t.b_resolve, &t.hdr, Some(near));
                flush(&mut enc);
            }
        } else if self.still {
            gbuffer(&mut enc, &mut names, FIXED | TREES | COVER, true, None);
            full(&mut enc, &mut names, "ambient occlusion", &[&p.ao], &t.b_ao[(self.frame & 1) as usize], &t.ao, None);
            flush(&mut enc);
            let bands = 6;
            for b in 0..bands {
                let (y0, y1) = (size.y * b / bands, size.y * (b + 1) / bands);
                let band = Some([0, y0, size.x, y1 - y0]);
                full(&mut enc, &mut names, "materials and light", &res[..], &t.b_resolve, &t.hdr, band);
                flush(&mut enc);
            }
        } else {
            gbuffer(&mut enc, &mut names, FIXED | TREES | COVER, true, None);
            full(&mut enc, &mut names, "ambient occlusion", &[&p.ao], &t.b_ao[(self.frame & 1) as usize], &t.ao, None);
            full(&mut enc, &mut names, "materials and light", &res[..], &t.b_resolve, &t.hdr, None);
        }
        if nwet > 0 {
            enc.copy_texture_to_texture(
                t.hdr_t.as_image_copy(),
                t.copy_t.as_image_copy(),
                wgpu::Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 },
            );
            let ts = stamp(&mut names, "water");
            let mut r = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("water"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &t.hdr,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &t.depth,
                    depth_ops: None,
                    stencil_ops: None,
                }),
                timestamp_writes: ts.map(|(q, a, b)| wgpu::RenderPassTimestampWrites {
                    query_set: q,
                    beginning_of_pass_write_index: Some(a),
                    end_of_pass_write_index: Some(b),
                }),
                ..Default::default()
            });
            r.set_pipeline(&p.water);
            r.set_bind_group(0, &self.b0, &[]);
            r.set_bind_group(1, &t.b_water, &[]);
            r.set_bind_group(2, &self.b_view, &[0]);
            r.set_vertex_buffer(0, self.patches.slice(..));
            r.set_index_buffer(self.grid_i.slice(..), wgpu::IndexFormat::Uint32);
            r.draw_indexed(0..self.grid_n, 0, nland..nland + nwet);
        }
        {
            let ts = stamp(&mut names, "exposure");
            let mut c = enc.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("exposure"),
                timestamp_writes: ts.map(|(q, a, b)| wgpu::ComputePassTimestampWrites {
                    query_set: q,
                    beginning_of_pass_write_index: Some(a),
                    end_of_pass_write_index: Some(b),
                }),
            });
            c.set_pipeline(&p.expo);
            c.set_bind_group(0, &self.b0, &[]);
            c.set_bind_group(1, &t.b_expo, &[]);
            c.dispatch_workgroups(1, 1, 1);
        }
        let i = (self.frame & 1) as usize;
        full(&mut enc, &mut names, "temporal", &[&p.taa], &t.b_taa[i], &t.hist[i], None);
        full(&mut enc, &mut names, "glow", &[&p.down], &t.b_down[i], &t.glow[0], None);
        full(&mut enc, &mut names, "glow", &[&p.blur_h], &t.b_blur[0], &t.glow[1], None);
        full(&mut enc, &mut names, "glow", &[&p.blur_v], &t.b_blur[1], &t.glow[0], None);
        full(&mut enc, &mut names, "tone mapping", &[&p.fin], &t.b_final[i], out, None);
        if self.profile
            && let Some((q, a, b)) = &self.queries
        {
            let n = names.len() as u32 * 2;
            enc.resolve_query_set(q, 0..n, a, 0);
            enc.copy_buffer_to_buffer(a, 0, b, 0, Some(n as u64 * 8));
        }
        self.queue.submit([enc.finish()]);
        self.names = names;
        self.frame += 1;
    }

    /// Lays the given entries of the herb table out on a grid, twelve to a row, instead of sowing.
    pub fn lay_out(&mut self, herbs: &[u32], apart: u32) {
        let mut all = [999u32; 512];
        all[..herbs.len()].copy_from_slice(herbs);
        self.board = apart;
        self.queue.write_buffer(&self.picks, 0, bytemuck::cast_slice(&all));
    }

    /// Identifiers and depths of the last image drawn, row by row.
    pub fn read_ids(&self) -> (UVec2, Vec<u32>, Vec<f32>) {
        let t = self.targets.as_ref().expect("an image was drawn");
        let row = (t.size.x * 4).next_multiple_of(256);
        let read = |tex: &wgpu::Texture| -> Vec<[u8; 4]> {
            let buf = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: (row * t.size.y) as u64,
                usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let mut e = self.device.create_command_encoder(&Default::default());
            e.copy_texture_to_buffer(
                tex.as_image_copy(),
                wgpu::TexelCopyBufferInfo {
                    buffer: &buf,
                    layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None },
                },
                tex.size(),
            );
            self.queue.submit([e.finish()]);
            buf.slice(..).map_async(wgpu::MapMode::Read, |_| {});
            self.wait();
            let data = buf.slice(..).get_mapped_range().expect("mapped");
            (0..t.size.y)
                .flat_map(|y| (0..t.size.x).map(move |x| (y * row + x * 4) as usize))
                .map(|i| [data[i], data[i + 1], data[i + 2], data[i + 3]])
                .collect()
        };
        let id = read(&t.id_t).into_iter().map(u32::from_le_bytes).collect();
        (t.size, id, read(&t.depth_t).into_iter().map(f32::from_le_bytes).collect())
    }

    pub fn wait(&self) {
        let _ = self.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None });
    }

    /// GPU time of each pass of the last profiled frame.
    pub fn pass_times(&self) -> Vec<PassTime> {
        let Some((_, _, b)) = &self.queries else { return vec![] };
        let n = self.names.len() as u64 * 16;
        b.slice(..n).map_async(wgpu::MapMode::Read, |_| {});
        self.wait();
        let period = self.queue.get_timestamp_period();
        let out = {
            let Ok(d) = b.slice(..n).get_mapped_range() else { return vec![] };
            let t: Vec<u64> = bytemuck::pod_collect_to_vec(&d[..]);
            {
                let mut v: Vec<PassTime> = vec![];
                for (i, name) in self.names.iter().enumerate() {
                    let ms = t[i * 2 + 1].saturating_sub(t[i * 2]) as f32 * period * 1e-6;
                    match v.iter_mut().find(|p| p.name == *name) {
                        Some(p) => p.ms += ms,
                        None => v.push(PassTime { name, ms }),
                    }
                }
                v
            }
        };
        b.unmap();
        out
    }
}

/// Ground cover rings: dense and thin near the eye, sparse and wide far away.
fn rings(q: &Quality) -> Vec<RingU> {
    let mut v = vec![];
    let mut add = |layer: u32, bucket: u32, cell: f32, r_in: f32, r_out: f32, width: f32, salt: u32| {
        let (cell, r_in, r_out) = (cell * q.cover_step, r_in * q.cover_reach, r_out * q.cover_reach);
        let n = ((2.0 * r_out / cell / 16.0).ceil() as u32 + 1) * 16;
        let width = if layer == 0 { width * q.cover_step.sqrt() } else { width };
        v.push(RingU { cell, r_in, r_out, layer, n, width, bucket, salt, planes: [[0.0; 4]; 6], pad: [0.0; 32] });
    };
    add(0, 0, 0.018, 0.0, 4.0, 0.0027, 11);
    add(0, 0, 0.041, 4.0, 13.0, 0.0056, 12);
    add(0, 1, 0.105, 13.0, 42.0, 0.014, 13);
    add(0, 1, 0.27, 42.0, 135.0, 0.036, 14);
    // The cubes of `litter.wgsl` are the same at every quality.
    add(1, 2, 0.15 / q.cover_step, 0.0, 10.0, 1.0, 21);
    add(2, 3, 0.030, 0.0, 3.0, 0.0070, 31);
    add(2, 3, 0.070, 0.0, 9.0, 0.018, 32);
    add(2, 4, 0.19, 0.0, 34.0, 0.046, 33);
    for (layer, near, far) in undergrowth::RINGS {
        for (k, (cell, r_in, r_out)) in [near, far].into_iter().enumerate() {
            if r_out > 0.0 {
                add(3 + layer, 0, cell, r_in, r_out, 1.0 + 0.15 * k as f32, 41 + 2 * layer + k as u32);
            }
        }
    }
    v
}

impl Layouts {
    fn new(d: &wgpu::Device) -> Self {
        use wgpu::{
            BindingType as B, BufferBindingType as Bt, ShaderStages as S, TextureSampleType as St,
            TextureViewDimension as D,
        };
        let mk = |label: &str, e: &[(u32, S, B)]| {
            let entries: Vec<_> = e
                .iter()
                .map(|(b, v, ty)| wgpu::BindGroupLayoutEntry { binding: *b, visibility: *v, ty: *ty, count: None })
                .collect();
            d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some(label), entries: &entries })
        };
        let all = S::VERTEX_FRAGMENT | S::COMPUTE;
        let uni = |dynamic| B::Buffer { ty: Bt::Uniform, has_dynamic_offset: dynamic, min_binding_size: None };
        let ro = B::Buffer { ty: Bt::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None };
        let rw = B::Buffer { ty: Bt::Storage { read_only: false }, has_dynamic_offset: false, min_binding_size: None };
        let tex = |s| B::Texture { sample_type: s, view_dimension: D::D2, multisampled: false };
        let (fl, uf, ui, dp) = (St::Float { filterable: true }, St::Float { filterable: false }, St::Uint, St::Depth);
        Layouts {
            g0: mk(
                "scene",
                &[
                    (0, all, uni(false)),
                    (1, all, tex(uf)),
                    (2, all, B::Texture { sample_type: fl, view_dimension: D::D2Array, multisampled: false }),
                    (3, all, tex(ui)),
                    (4, all, tex(ui)),
                    (5, all, tex(uf)),
                    (6, all, tex(uf)),
                    (7, all, tex(fl)),
                    (8, all, B::Sampler(wgpu::SamplerBindingType::Filtering)),
                    (9, all, ro),
                    (10, all, ro),
                    (11, all, ro),
                ],
            ),
            view: mk("view", &[(0, all, uni(true))]),
            draw: mk("draw", &[(0, S::VERTEX, ro), (1, S::VERTEX_FRAGMENT, ro)]),
            cull: mk("cull", &[(0, S::COMPUTE, ro), (1, S::COMPUTE, rw), (2, S::COMPUTE, rw), (3, S::COMPUTE, ro)]),
            scatter: mk(
                "scatter",
                &[
                    (0, S::COMPUTE, uni(true)),
                    (1, S::COMPUTE, rw),
                    (2, S::COMPUTE, rw),
                    (3, S::COMPUTE, ro),
                    (4, S::COMPUTE, ro),
                    (5, S::COMPUTE, ro),
                ],
            ),
            ao: mk("ao", &[(0, S::FRAGMENT, tex(dp)), (1, S::FRAGMENT, tex(uf)), (2, S::FRAGMENT, tex(uf))]),
            resolve: mk(
                "resolve",
                &[
                    (0, S::FRAGMENT, tex(fl)),
                    (1, S::FRAGMENT, tex(dp)),
                    (2, S::FRAGMENT, tex(uf)),
                    (3, S::FRAGMENT, tex(uf)),
                    (4, S::FRAGMENT, tex(ui)),
                    (5, S::FRAGMENT, tex(uf)),
                    (6, S::FRAGMENT, B::Texture { sample_type: dp, view_dimension: D::D2Array, multisampled: false }),
                    (7, S::FRAGMENT, B::Sampler(wgpu::SamplerBindingType::Comparison)),
                    (8, S::FRAGMENT, ro),
                ],
            ),
            water: mk("water", &[(0, S::FRAGMENT, tex(fl)), (1, S::FRAGMENT, tex(dp)), (2, S::FRAGMENT, tex(fl))]),
            post: mk(
                "post",
                &[
                    (0, S::FRAGMENT, tex(fl)),
                    (1, S::FRAGMENT, tex(fl)),
                    (2, S::FRAGMENT, tex(dp)),
                    (3, S::FRAGMENT, uni(false)),
                    (4, S::FRAGMENT, ro),
                    (5, S::FRAGMENT, tex(uf)),
                ],
            ),
            expo: mk("exposure", &[(0, S::COMPUTE, tex(uf)), (1, S::COMPUTE, rw), (2, S::COMPUTE, uni(false))]),
        }
    }
}

/// Butterflies, bees, crawling insects, birds and falling leaves, in the order fauna.wgsl expects.
const FAUNA: u32 = 1088 + 288 + 576;
const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

impl Pipes {
    fn new(d: &wgpu::Device, l: &Layouts, out: wgpu::TextureFormat) -> Pipes {
        use wgpu::{PrimitiveTopology as T, TextureFormat as F, VertexFormat as V};
        let t0 = std::time::Instant::now();
        let gb = [Some(F::Rgb10a2Unorm.into()), Some(F::Rgba16Float.into()), Some(F::R32Uint.into())];
        let layout = |b: &[&wgpu::BindGroupLayout]| {
            let v: Vec<_> = b.iter().map(|x| Some(*x)).collect();
            d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: &v,
                immediate_size: 0,
            })
        };
        let geo = layout(&[&l.g0, &l.draw, &l.view]);
        let depth = |write: bool| wgpu::DepthStencilState {
            format: F::Depth32Float,
            depth_write_enabled: Some(write),
            depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
            stencil: Default::default(),
            bias: Default::default(),
        };
        // Every module is parsed on its own thread, then every pipeline is compiled on its own.
        let mods: Vec<wgpu::ShaderModule> = std::thread::scope(|sc| {
            let h: Vec<_> = MODULES.iter().map(|(n, f)| sc.spawn(move || shader(d, n, f))).collect();
            h.into_iter().map(|h| h.join().expect("shader thread")).collect()
        });
        let [
            m_terrain,
            m_parts,
            m_trees,
            m_plants,
            m_ao,
            m_resolve,
            m_water,
            m_post,
            m_cull,
            m_scatter,
            m_expo,
            m_fauna,
        ] = &mods[..]
        else {
            unreachable!()
        };

        let a_patch = wgpu::vertex_attr_array![0 => Float32x4];
        let a_shape = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3];
        let a_plant = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x4];
        let a_wood = [
            wgpu::VertexAttribute { format: V::Float32x3, offset: 0, shader_location: 0 },
            wgpu::VertexAttribute { format: V::Snorm16x2, offset: 12, shader_location: 1 },
            wgpu::VertexAttribute { format: V::Float32x4, offset: 16, shader_location: 2 },
            wgpu::VertexAttribute { format: V::Uint16x2, offset: 32, shader_location: 3 },
        ];
        let vb = |stride: usize, inst: bool, a| {
            Some(wgpu::VertexBufferLayout {
                array_stride: stride as u64,
                step_mode: if inst { wgpu::VertexStepMode::Instance } else { wgpu::VertexStepMode::Vertex },
                attributes: a,
            })
        };
        let patch = [vb(16, true, &a_patch)];
        let shp = [vb(24, false, &a_shape)];
        let plt = [vb(40, false, &a_plant)];
        let wod = [vb(size_of::<WoodVertex>(), false, &a_wood)];
        #[allow(clippy::too_many_arguments)]
        let mk = |m: &wgpu::ShaderModule,
                  lay: &wgpu::PipelineLayout,
                  vs: &str,
                  fs: Option<&str>,
                  buffers: &[Option<wgpu::VertexBufferLayout<'_>>],
                  topo: T,
                  ds: Option<wgpu::DepthStencilState>,
                  targets: &[Option<wgpu::ColorTargetState>],
                  cull: bool| {
            d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(vs),
                layout: Some(lay),
                vertex: wgpu::VertexState {
                    module: m,
                    entry_point: Some(vs),
                    compilation_options: Default::default(),
                    buffers,
                },
                primitive: wgpu::PrimitiveState {
                    topology: topo,
                    cull_mode: cull.then_some(wgpu::Face::Back),
                    ..Default::default()
                },
                depth_stencil: ds,
                multisample: Default::default(),
                fragment: fs.map(|fs| wgpu::FragmentState {
                    module: m,
                    entry_point: Some(fs),
                    compilation_options: Default::default(),
                    targets,
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let (tl, ts) = (T::TriangleList, T::TriangleStrip);
        let g = |m, vs, fs, b: &[_], topo, cull| mk(m, &geo, vs, Some(fs), b, topo, Some(depth(true)), &gb, cull);
        let s = |m, vs, fs: Option<&str>, b: &[_], topo| mk(m, &geo, vs, fs, b, topo, Some(depth(true)), &[], false);
        let (l_ao, l_res, l_water, l_post) = (
            layout(&[&l.g0, &l.ao]),
            layout(&[&l.g0, &l.resolve]),
            layout(&[&l.g0, &l.water, &l.view]),
            layout(&[&l.g0, &l.post]),
        );
        let hdr = [Some(HDR.into())];
        let post =
            |fs, f: &[Option<wgpu::ColorTargetState>]| mk(m_post, &l_post, "vs", Some(fs), &[], tl, None, f, false);
        let comp = |m: &wgpu::ShaderModule, b: &[&wgpu::BindGroupLayout]| {
            d.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: None,
                layout: Some(&layout(b)),
                module: m,
                entry_point: Some("cs"),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        let p = std::thread::scope(|sc| {
            let terrain = sc.spawn(|| g(m_terrain, "vs", "fs", &patch, tl, false));
            let far = sc.spawn(|| g(m_terrain, "vs_far", "fs_far", &[], tl, false));
            let parts = sc.spawn(|| g(m_parts, "vs", "fs", &shp, tl, true));
            let pebble = sc.spawn(|| g(m_parts, "vs_pebble", "fs_pebble", &shp, tl, true));
            let wood = sc.spawn(|| g(m_trees, "vs_wood", "fs_wood", &wod, tl, false));
            let leaf_near = sc.spawn(|| g(m_trees, "vs_shoot_near", "fs_leaf", &[], tl, false));
            let leaf_mid = sc.spawn(|| g(m_trees, "vs_shoot_mid", "fs_leaf", &[], tl, false));
            let leaf_far = sc.spawn(|| g(m_trees, "vs_shoot_far", "fs_shoot", &[], tl, false));
            let blade_near = sc.spawn(|| g(m_plants, "vs_blade_near", "fs_blade", &[], ts, false));
            let blade_far = sc.spawn(|| g(m_plants, "vs_blade_far", "fs_blade", &[], ts, false));
            let plant = sc.spawn(|| g(m_plants, "vs_plant", "fs_plant", &plt, tl, false));
            let litter = sc.spawn(|| g(m_plants, "vs_litter", "fs_litter", &[], tl, false));
            let fauna = sc.spawn(|| g(m_fauna, "vs", "fs", &[], tl, false));
            let s_parts = sc.spawn(|| s(m_parts, "vs", None, &shp, tl));
            let s_wood = sc.spawn(|| s(m_trees, "vs_wood", None, &wod, tl));
            let card = sc.spawn(|| g(m_trees, "vs_card", "fs_card", &[], tl, false));
            let s_card = sc.spawn(|| s(m_trees, "vs_card", Some("fs_card_shadow"), &[], tl));
            let s_near = sc.spawn(|| s(m_trees, "vs_shoot_near", Some("fs_leaf_shadow"), &[], tl));
            let s_mid = sc.spawn(|| s(m_trees, "vs_shoot_mid", Some("fs_leaf_shadow"), &[], tl));
            let s_far = sc.spawn(|| s(m_trees, "vs_shoot_far", Some("fs_shoot_shadow"), &[], tl));
            let s_blade = sc.spawn(|| s(m_plants, "vs_blade_near", None, &[], ts));
            let s_plant = sc.spawn(|| s(m_plants, "vs_plant", None, &plt, tl));
            let ao = sc.spawn(|| mk(m_ao, &l_ao, "vs", Some("fs"), &[], tl, None, &[Some(F::Rgba16Float.into())], false));
            let resolve = [0.0, 1.0, 2.0].map(|k| {
                let (l_res, hdr) = (&l_res, &hdr);
                sc.spawn(move || {
                    d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                        label: Some("resolve"),
                        layout: Some(l_res),
                        vertex: wgpu::VertexState {
                            module: m_resolve,
                            entry_point: Some("vs"),
                            compilation_options: Default::default(),
                            buffers: &[],
                        },
                        primitive: Default::default(),
                        depth_stencil: None,
                        multisample: Default::default(),
                        fragment: Some(wgpu::FragmentState {
                            module: m_resolve,
                            entry_point: Some("fs"),
                            compilation_options: wgpu::PipelineCompilationOptions {
                                constants: &[("GROUP", k)],
                                ..Default::default()
                            },
                            targets: hdr,
                        }),
                        multiview_mask: None,
                        cache: None,
                    })
                })
            });
            let water =
                sc.spawn(|| mk(m_water, &l_water, "vs", Some("fs"), &patch, tl, Some(depth(false)), &hdr, false));
            let taa = sc.spawn(|| post("fs_taa", &hdr));
            let down = sc.spawn(|| post("fs_down", &hdr));
            let blur_h = sc.spawn(|| post("fs_blur_h", &hdr));
            let blur_v = sc.spawn(|| post("fs_blur_v", &hdr));
            let fin = sc.spawn(|| post("fs_final", &[Some(out.into())]));
            let cull = sc.spawn(|| comp(m_cull, &[&l.g0, &l.cull, &l.view]));
            let scatter = sc.spawn(|| comp(m_scatter, &[&l.g0, &l.scatter]));
            let expo = sc.spawn(|| comp(m_expo, &[&l.g0, &l.expo]));
            Pipes {
                terrain: terrain.join().expect("pipeline thread"),
                far: far.join().expect("pipeline thread"),
                parts: parts.join().expect("pipeline thread"),
                pebble: pebble.join().expect("pipeline thread"),
                wood: wood.join().expect("pipeline thread"),
                shoots: [leaf_far, leaf_mid, leaf_near].map(|p| p.join().expect("pipeline thread")),
                card: card.join().expect("pipeline thread"),
                s_card: s_card.join().expect("pipeline thread"),
                blade_near: blade_near.join().expect("pipeline thread"),
                blade_far: blade_far.join().expect("pipeline thread"),
                plant: plant.join().expect("pipeline thread"),
                litter: litter.join().expect("pipeline thread"),
                fauna: fauna.join().expect("pipeline thread"),
                s_parts: s_parts.join().expect("pipeline thread"),
                s_wood: s_wood.join().expect("pipeline thread"),
                s_shoots: [s_far, s_mid, s_near].map(|p| p.join().expect("pipeline thread")),
                s_blade: s_blade.join().expect("pipeline thread"),
                s_plant: s_plant.join().expect("pipeline thread"),
                ao: ao.join().expect("pipeline thread"),
                resolve: resolve.map(|r| r.join().expect("pipeline thread")),
                water: water.join().expect("pipeline thread"),
                taa: taa.join().expect("pipeline thread"),
                down: down.join().expect("pipeline thread"),
                blur_h: blur_h.join().expect("pipeline thread"),
                blur_v: blur_v.join().expect("pipeline thread"),
                fin: fin.join().expect("pipeline thread"),
                cull: cull.join().expect("pipeline thread"),
                scatter: scatter.join().expect("pipeline thread"),
                expo: expo.join().expect("pipeline thread"),
            }
        });
        log(&format!("shaders      {:>6.2} s", t0.elapsed().as_secs_f32()));
        p
    }
}

impl Targets {
    fn new(r: &Renderer, size: UVec2) -> Targets {
        use wgpu::{TextureFormat as F, TextureUsages as U};
        let d = &r.device;
        let mk = |label: &str, s: UVec2, f: F, extra: U| {
            d.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width: s.x.max(1), height: s.y.max(1), depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: f,
                usage: U::RENDER_ATTACHMENT | U::TEXTURE_BINDING | extra,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        };
        let v = |t: &wgpu::Texture| t.create_view(&Default::default());
        let none = U::empty();
        let n = v(&mk("normal", size, F::Rgb10a2Unorm, none));
        let aux = v(&mk("aux", size, F::Rgba16Float, none));
        let id_t = mk("id", size, F::R32Uint, U::COPY_SRC);
        let depth_t = mk("depth", size, F::Depth32Float, U::COPY_SRC);
        let (id, depth) = (v(&id_t), v(&depth_t));
        let ao = v(&mk("ao", size.map(|x| x.div_ceil(2)), F::Rgba16Float, none));
        let hdr_t = mk("hdr", size, HDR, U::COPY_SRC);
        let copy_t = mk("hdr copy", size, HDR, U::COPY_DST);
        let (hdr, copy) = (v(&hdr_t), v(&copy_t));
        let hist = [0, 1].map(|_| v(&mk("history", size, HDR, none)));
        let glow = [0, 1].map(|_| v(&mk("glow", size / 4, HDR, none)));
        let text = v(&r.t_text);
        fn tv(v: &wgpu::TextureView) -> wgpu::BindingResource<'_> {
            wgpu::BindingResource::TextureView(v)
        }
        let group = |l: &wgpu::BindGroupLayout, e: Vec<wgpu::BindingResource<'_>>| {
            let entries: Vec<_> = e
                .into_iter()
                .enumerate()
                .map(|(i, resource)| wgpu::BindGroupEntry { binding: i as u32, resource })
                .collect();
            d.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: l, entries: &entries })
        };
        let post = |a: &wgpu::TextureView, b: &wgpu::TextureView, u: &wgpu::Buffer| {
            group(
                &r.lay.post,
                vec![tv(a), tv(b), tv(&depth), u.as_entire_binding(), r.expo.as_entire_binding(), tv(&text)],
            )
        };
        Targets {
            size,
            id_t,
            depth_t,
            b_ao: [1, 0].map(|k| group(&r.lay.ao, vec![tv(&depth), tv(&n), tv(&hist[k])])),
            b_resolve: group(
                &r.lay.resolve,
                vec![
                    tv(&r.v_sky),
                    tv(&depth),
                    tv(&n),
                    tv(&aux),
                    tv(&id),
                    tv(&ao),
                    tv(&r.shadow_all),
                    wgpu::BindingResource::Sampler(&r.s_cmp),
                    r.cover.as_entire_binding(),
                ],
            ),
            b_water: group(&r.lay.water, vec![tv(&r.v_sky), tv(&depth), tv(&copy)]),
            b_expo: group(&r.lay.expo, vec![tv(&hdr), r.expo.as_entire_binding(), r.expo_u.as_entire_binding()]),
            b_taa: [post(&hdr, &hist[1], &r.taa_u), post(&hdr, &hist[0], &r.taa_u)],
            b_down: [post(&hist[0], &copy, &r.taa_u), post(&hist[1], &copy, &r.taa_u)],
            b_blur: [post(&glow[0], &copy, &r.taa_u), post(&glow[1], &copy, &r.taa_u)],
            b_final: [post(&hist[0], &glow[0], &r.fin_u), post(&hist[1], &glow[0], &r.fin_u)],
            n,
            aux,
            id,
            depth,
            ao,
            hdr_t,
            hdr,
            copy_t,
            hist,
            glow,
        }
    }
}

/// 5 x 7 bitmap letters for the overlay, one byte per row.
#[rustfmt::skip]
fn glyph(c: char) -> [u8; 7] {
    match c.to_ascii_uppercase() {
        '0' => [14,17,19,21,25,17,14], '1' => [4,12,4,4,4,4,14], '2' => [14,17,1,2,4,8,31], '3' => [31,2,4,2,1,17,14], '4' => [2,6,10,18,31,2,2],
        '5' => [31,16,30,1,1,17,14], '6' => [6,8,16,30,17,17,14], '7' => [31,1,2,4,8,8,8], '8' => [14,17,17,14,17,17,14], '9' => [14,17,17,15,1,2,12],
        'A' => [14,17,17,31,17,17,17], 'B' => [30,17,17,30,17,17,30], 'C' => [14,17,16,16,16,17,14], 'D' => [28,18,17,17,17,18,28], 'E' => [31,16,16,30,16,16,31],
        'F' => [31,16,16,30,16,16,16], 'G' => [14,17,16,23,17,17,15], 'H' => [17,17,17,31,17,17,17], 'I' => [14,4,4,4,4,4,14], 'J' => [7,2,2,2,2,18,12],
        'K' => [17,18,20,24,20,18,17], 'L' => [16,16,16,16,16,16,31], 'M' => [17,27,21,21,17,17,17], 'N' => [17,17,25,21,19,17,17], 'O' => [14,17,17,17,17,17,14],
        'P' => [30,17,17,30,16,16,16], 'Q' => [14,17,17,17,21,18,13], 'R' => [30,17,17,30,20,18,17], 'S' => [15,16,16,14,1,1,30], 'T' => [31,4,4,4,4,4,4],
        'U' => [17,17,17,17,17,17,14], 'V' => [17,17,17,17,17,10,4], 'W' => [17,17,17,21,21,21,10], 'X' => [17,17,10,4,10,17,17], 'Y' => [17,17,17,10,4,4,4], 'Z' => [31,1,2,4,8,16,31],
        '.' => [0,0,0,0,0,12,12], ':' => [0,12,12,0,12,12,0], '-' => [0,0,0,31,0,0,0], '/' => [1,1,2,4,8,16,16], ',' => [0,0,0,0,12,4,8],
        _ => [0; 7],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wgpu::naga;

    /// Runs without a GPU, so CI catches a broken shader too.
    #[test]
    fn shaders_are_valid() {
        for (name, files) in MODULES {
            let src = shader_source(files);
            let m = naga::front::wgsl::parse_str(&src).unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(&src)));
            let mut v =
                naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all());
            v.validate(&m).unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(&src)));
        }
    }
}
