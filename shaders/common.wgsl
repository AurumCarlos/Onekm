// Shared by every shader: globals, hashing, noise, terrain sampling.

struct Light { pos: vec3f, radius: f32, col: vec3f, kind: f32 }

struct Globals {
    vp: mat4x4f,        // camera-relative, jittered
    inv_vp: mat4x4f,
    vp_clean: mat4x4f,  // camera-relative, no jitter
    prev_vp: mat4x4f,   // previous frame, relative to the previous camera
    cam: vec3f, time: f32,
    prev_cam: vec3f, frame: f32,
    sun: vec3f, night: f32,
    sun_col: vec3f, damp: f32,
    sky_up: vec3f, wet: f32,
    sky_side: vec3f, wind: f32,
    sky_ground: vec3f, fog: f32,
    screen: vec4f,
    mill_pos: vec4f,  // axle point, angle
    mill_axis: vec4f,
    pix: f32, seed: u32, quality: u32, nlights: u32,
    cascade: array<mat4x4f, 4>,
    cascade_info: array<vec4f, 4>, // radius, texel size, depth range, enabled
    sky_map: array<mat4x4f, 2>,    // one direction of the sky, stills only
    sky_info: array<vec4f, 2>,
    sky_dir: vec4f,                // w: 1 when the maps are drawn
    lights: array<Light, 16>,
}

struct Part {
    px: f32, py: f32, pz: f32,
    shape_mat: u32,        // shape in the low byte, material in the next one
    q0: u32, q1: u32,      // quaternion, 4 x snorm16
    hx: f32, hy: f32, hz: f32,
    seed: u32,
    p0: f32, p1: f32,
}

struct Tree {
    x: f32, y: f32, z: f32, scale: f32,
    yaw: f32, seed: u32,
    variant: u32, // first leaf of the variant
    lod: f32,     // leaves kept
    grow: f32, sp: f32, tall: f32, reach: f32,
    wide: f32,    // horizontal scale; `scale` is the vertical one
    phase: f32,   // how far into autumn this one is, 0..1
    lean: vec2f, slope: vec2f,
    lying: f32, pad: f32,
}

@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var t_height: texture_2d<f32>;
// 0 rock, scree, moisture, alluvium
// 1 path distance, water distance, canopy, wear
// 2 limestone, gneiss, soil depth, exposure
// 3 path: offset from the axis, ruts, mud, stones
// 4 seep, grass between the wheels, sunken bed, height of the tree tops
@group(0) @binding(2) var t_maps: texture_2d_array<f32>;
@group(0) @binding(3) var t_litter: texture_2d<u32>;  // two species, two amounts
@group(0) @binding(4) var t_parcel: texture_2d<u32>;  // use, id, row angle, species mix
@group(0) @binding(5) var t_water: texture_2d<f32>;
@group(0) @binding(6) var t_macro: texture_2d<f32>;
@group(0) @binding(7) var t_indoor: texture_2d<f32>;  // roofed, roof height above datum
@group(0) @binding(8) var s_lin: sampler;
@group(0) @binding(9) var<storage, read> parts: array<Part>;
@group(0) @binding(10) var<storage, read> trees: array<Tree>;
@group(0) @binding(11) var<storage, read> leaves: array<vec4u>;

const PI = 3.14159265;
const HALF_KM = 500.0;
const TEXELS = 1024.0;
const TEXEL = 0.97751710; // 1000 / 1023

const K_NONE = 0u; const K_TERRAIN = 1u; const K_PART = 2u; const K_WOOD = 3u;
const K_LEAF = 4u; const K_BLADE = 5u; const K_PLANT = 6u; const K_PEBBLE = 7u; const K_FAR = 8u; const K_LITTER = 9u;

fn lum(c: vec3f) -> f32 { return dot(c, vec3f(0.2126, 0.7152, 0.0722)); }
fn sat(x: f32) -> f32 { return clamp(x, 0.0, 1.0); }

fn hash_u(x: u32) -> u32 {
    var h = x ^ (x >> 16u);
    h *= 0x7feb352du; h ^= h >> 15u; h *= 0x846ca68bu;
    return h ^ (h >> 16u);
}
fn hash2(p: vec2i, s: u32) -> u32 {
    var h = s ^ (u32(p.x) * 0x9e3779b1u) ^ (u32(p.y) * 0x85ebca77u);
    h ^= h >> 15u; h *= 0x2c1b3c6du; h ^= h >> 12u; h *= 0x297a2d39u;
    return h ^ (h >> 15u);
}
fn hash3(p: vec3i, s: u32) -> u32 {
    return hash2(p.xy, s ^ (u32(p.z) * 0xc2b2ae3du));
}
fn u01(h: u32) -> f32 { return f32(h >> 8u) / 16777216.0; }
fn u01x2(h: u32) -> vec2f { return vec2f(f32(h & 0xffffu), f32(h >> 16u)) / 65536.0; }
fn u01x4(h: u32) -> vec4f { return unpack4x8unorm(h); }

// Gradient noise with its derivative: (value, d/dx, d/dy), value in about [-1, 1].
fn grad2(h: u32) -> vec2f {
    let v = u01x2(h) * 2.0 - 1.0;
    return v * 1.2;
}
fn noised(p: vec2f, s: u32) -> vec3f {
    let i = vec2i(floor(p)); let f = fract(p);
    let u = f*f*f*(f*(f*6.0-15.0)+10.0);
    let du = 30.0*f*f*(f*(f-2.0)+1.0);
    let ga = grad2(hash2(i, s)); let gb = grad2(hash2(i + vec2i(1,0), s));
    let gc = grad2(hash2(i + vec2i(0,1), s)); let gd = grad2(hash2(i + vec2i(1,1), s));
    let va = dot(ga, f); let vb = dot(gb, f - vec2f(1.0,0.0));
    let vc = dot(gc, f - vec2f(0.0,1.0)); let vd = dot(gd, f - vec2f(1.0,1.0));
    let k = va - vb - vc + vd;
    return vec3f(va + u.x*(vb-va) + u.y*(vc-va) + u.x*u.y*k,
        ga + u.x*(gb-ga) + u.y*(gc-ga) + u.x*u.y*(ga-gb-gc+gd)
        + du * (vec2f(u.y, u.x)*k + vec2f(vb, vc) - va));
}
fn noise2(p: vec2f, s: u32) -> f32 {
    let i = vec2i(floor(p)); let f = fract(p);
    let u = f*f*(3.0-2.0*f);
    let a = dot(grad2(hash2(i, s)), f); let b = dot(grad2(hash2(i + vec2i(1,0), s)), f - vec2f(1.0,0.0));
    let c = dot(grad2(hash2(i + vec2i(0,1), s)), f - vec2f(0.0,1.0));
    let d = dot(grad2(hash2(i + vec2i(1,1), s)), f - vec2f(1.0,1.0));
    return mix(mix(a,b,u.x), mix(c,d,u.x), u.y) * 1.3;
}
// Value noise in 3D with derivative: (dx, dy, dz, value), value in [-1, 1].
fn noise3d(p: vec3f, s: u32) -> vec4f {
    let i = vec3i(floor(p)); let f = fract(p);
    let u = f*f*(3.0-2.0*f); let du = 6.0*f*(1.0-f);
    // One hash per edge along x gives two corner values.
    let h00 = u01x2(hash3(i, s)); let h01 = u01x2(hash3(i + vec3i(0,0,1), s));
    let k00 = u01x2(hash3(i + vec3i(1,0,0), s)); let k01 = u01x2(hash3(i + vec3i(1,0,1), s));
    // The second component of the hash belongs to y + 1.
    let h10 = u01x2(hash3(i + vec3i(0,1,0), s)); let h11 = u01x2(hash3(i + vec3i(0,1,1), s));
    let k10 = u01x2(hash3(i + vec3i(1,1,0), s)); let k11 = u01x2(hash3(i + vec3i(1,1,1), s));
    let a = h00.x; let b = k00.x; let c = h10.x; let d = k10.x;
    let e = h01.x; let ff = k01.x; let gg = h11.x; let hh = k11.x;
    let k0 = a; let k1 = b-a; let k2 = c-a; let k3 = e-a;
    let k4 = a-b-c+d; let k5 = a-c-e+gg; let k6 = a-b-e+ff; let k7 = -a+b+c-d+e-ff-gg+hh;
    let v = k0 + k1*u.x + k2*u.y + k3*u.z + k4*u.x*u.y + k5*u.y*u.z + k6*u.z*u.x + k7*u.x*u.y*u.z;
    let dv = du * vec3f(k1 + k4*u.y + k6*u.z + k7*u.y*u.z,
                        k2 + k5*u.z + k4*u.x + k7*u.z*u.x,
                        k3 + k6*u.x + k5*u.y + k7*u.x*u.y);
    return vec4f(dv * 2.0, v * 2.0 - 1.0);
}

fn quat_rot(q: vec4f, v: vec3f) -> vec3f { return v + 2.0 * cross(q.xyz, cross(q.xyz, v) + q.w * v); }
fn quat_inv_rot(q: vec4f, v: vec3f) -> vec3f { return quat_rot(vec4f(-q.xyz, q.w), v); }
fn quat_mul(a: vec4f, b: vec4f) -> vec4f { return vec4f(a.w * b.xyz + b.w * a.xyz + cross(a.xyz, b.xyz), a.w * b.w - dot(a.xyz, b.xyz)); }
struct Pose { c: vec3f, q: vec4f }
// Parts flagged as spinning turn around the axle of the mill.
fn part_pose(p: Part) -> Pose {
    let q = normalize(vec4f(unpack2x16snorm(p.q0), unpack2x16snorm(p.q1))); let c = vec3f(p.px, p.py, p.pz);
    if ((p.shape_mat & 0x1000000u) == 0u) { return Pose(c, q); }
    let h = g.mill_pos.w * 0.5; let r = vec4f(g.mill_axis.xyz * sin(h), cos(h));
    return Pose(g.mill_pos.xyz + quat_rot(r, c - g.mill_pos.xyz), quat_mul(r, q));
}
fn rot_y(v: vec3f, a: f32) -> vec3f {
    let c = cos(a); let s = sin(a);
    return vec3f(c*v.x + s*v.z, v.y, -s*v.x + c*v.z);
}

fn world_uv(p: vec2f) -> vec2f { return ((p + HALF_KM) / TEXEL + 0.5) / TEXELS; }

fn load_h(c: vec2i) -> f32 { return textureLoad(t_height, clamp(c, vec2i(0), vec2i(1023)), 0).x; }

// Bicubic B-spline height and gradient, the same filter as `Grid::cubic`.
fn terrain_hg(p: vec2f) -> vec3f {
    let q = (p + HALF_KM) / TEXEL;
    let f = floor(q); let t = q - f; let c = vec2i(f);
    let s = 1.0 - t; let t2 = t*t; let s2 = s*s;
    let w0 = s2*s/6.0; let w1 = (3.0*t2*t - 6.0*t2 + 4.0)/6.0; let w2 = (3.0*s2*s - 6.0*s2 + 4.0)/6.0; let w3 = t2*t/6.0;
    let d0 = -0.5*s2; let d1 = 1.5*t2 - 2.0*t; let d2 = -1.5*s2 + 2.0*s; let d3 = 0.5*t2;
    var wx = array<f32,4>(w0.x,w1.x,w2.x,w3.x); var wy = array<f32,4>(w0.y,w1.y,w2.y,w3.y);
    var dx = array<f32,4>(d0.x,d1.x,d2.x,d3.x); var dy = array<f32,4>(d0.y,d1.y,d2.y,d3.y);
    var r = vec3f(0.0);
    for (var j = 0; j < 4; j++) {
        var row = 0.0; var drow = 0.0;
        for (var i = 0; i < 4; i++) {
            let h = load_h(c + vec2i(i-1, j-1));
            row += wx[i]*h; drow += dx[i]*h;
        }
        r += vec3f(row*wy[j], drow*wy[j], row*dy[j]);
    }
    return vec3f(r.x, r.yz / TEXEL);
}
fn terrain_h_fast(p: vec2f) -> f32 {
    let q = (p + HALF_KM) / TEXEL; let f = floor(q); let t = q - f; let c = vec2i(f);
    return mix(mix(load_h(c), load_h(c+vec2i(1,0)), t.x), mix(load_h(c+vec2i(0,1)), load_h(c+vec2i(1,1)), t.x), t.y);
}
// The surroundings grid widens with distance; same mapping as `far_axis`.
fn far_axis(i: f32) -> f32 {
    let u = (i - 160.0) / 160.0; let t = max(abs(u) - 0.5, 0.0);
    return sign(u) * (min(abs(u), 0.5) * 1000.0 + 1600.0 * t + 38000.0 * t * t);
}
fn far_index(x: f32) -> f32 {
    let a = abs(x); let o = max(a - 500.0, 0.0);
    let t = (-1600.0 + sqrt(1600.0 * 1600.0 + 4.0 * 38000.0 * o)) / 76000.0;
    return 160.0 + sign(x) * 160.0 * (min(a, 500.0) / 1000.0 + t);
}
fn far_load(c: vec2i) -> f32 { return textureLoad(t_macro, clamp(c, vec2i(0), vec2i(320)), 0).x; }
fn macro_h(p: vec2f) -> f32 {
    let q = vec2f(far_index(p.x), far_index(p.y)); let f = floor(q); let t = q - f; let c = vec2i(f);
    return mix(mix(far_load(c), far_load(c+vec2i(1,0)), t.x), mix(far_load(c+vec2i(0,1)), far_load(c+vec2i(1,1)), t.x), t.y);
}

// What the ground is made of at a point. Weights are blended with noise so that the
// one-metre maps never show as squares.
struct Ground {
    rock: f32, scree: f32, alluv: f32, moist: f32,
    path: f32,      // distance to the path edge in metres, negative on it
    water: f32,     // distance to the water edge in metres, negative in it
    canopy: f32, wear: f32,
    use_: u32, id: u32, row: f32, conifer: f32,
    lime: f32, gneiss: f32, depth: f32, warm: f32,
    lat: f32,       // metres from the axis of the path, signed
    rut: f32, mud: f32, stony: f32,
    seep: f32, crown: f32, hollow: f32, top: f32,
    leaf: vec4u,    // two species, two amounts
}
fn map_at(p: vec2f, layer: u32) -> vec4f { return textureSampleLevel(t_maps, s_lin, world_uv(p), layer, 0.0); }
fn ground_at(p: vec2f) -> Ground {
    let j = vec2f(noise2(p * 1.1, g.seed), noise2(p * 1.1, g.seed ^ 91u)) * 0.7
          + vec2f(noise2(p * 4.7, g.seed ^ 5u), noise2(p * 4.7, g.seed ^ 7u)) * 0.22;
    let uv = world_uv(p + j);
    let a = map_at(p + j, 0u);
    let b = map_at(p + j * 0.35, 1u); let d = map_at(p + j, 2u); let e = map_at(p + j * 0.12, 3u); let f = map_at(p + j * 0.35, 4u);
    let c = textureLoad(t_parcel, clamp(vec2i(uv * TEXELS), vec2i(0), vec2i(1023)), 0);
    var r: Ground;
    r.rock = a.x; r.scree = a.y; r.moist = sat(a.z + 0.1 * noise2(p * 2.3, g.seed ^ 13u) + (g.damp - 0.3) * 0.3); r.alluv = a.w;
    r.path = b.x * 10.0 - 2.0; r.water = b.y * 24.0 - 8.0; r.canopy = b.z; r.wear = b.w;
    r.use_ = c.x; r.id = c.y; r.row = f32(c.z) / 256.0 * PI; r.conifer = f32(c.w) / 255.0;
    r.lime = d.x; r.gneiss = d.y; r.depth = d.z; r.warm = d.w;
    r.lat = (e.x * 255.0 - 128.0) / 30.0; r.rut = e.y; r.mud = e.z; r.stony = e.w;
    r.seep = f.x; r.crown = f.y; r.hollow = f.z; r.top = f.w * 40.0;
    r.leaf = textureLoad(t_litter, clamp(vec2i((uv + j * 1.4 / 1001.0) * TEXELS), vec2i(0), vec2i(1023)), 0);
    return r;
}

// Centimetre relief added to the one-metre heightfield. Returns height and gradient.
// `fp` is the size of the smallest feature worth evaluating.
fn ground_relief(p: vec2f, m: Ground, fp: f32) -> vec3f {
    var r = vec3f(0.0);
    // Clods and tussocks.
    let soft = (1.0 - m.rock);
    var amp = 0.075 * soft * mix(1.0, 0.35, m.wear) + 0.16 * m.rock;
    var f = 1.7;
    for (var i = 0u; i < 6u; i++) {
        let w = 1.0 - smoothstep(0.25, 0.6, f * fp);
        if (w <= 0.0) { break; }
        let n = noised(p * f, g.seed + i * 17u);
        r += w * amp * vec3f(n.x, n.yz * f);
        amp *= 0.47; f *= 2.13;
    }
    if (m.use_ == 3u || m.use_ == 2u || m.use_ == 5u) {
        // Furrows follow the parcel.
        let d = vec2f(cos(m.row), sin(m.row));
        let period = select(0.42, 0.75, m.use_ == 5u);
        let k = 2.0 * PI / period;
        let a = select(0.045, 0.058, m.use_ == 3u) * (0.75 + 0.5 * noise2(p * 1.9, 12u)) * (1.0 - smoothstep(0.2, 0.6, fp / period)) * smoothstep(0.3, 1.2, m.path);
        let x = dot(p, d) + 0.03 * noise2(p * 2.0, 3u);
        r += vec3f(a * sin(x * k), d * a * k * cos(x * k));
    }
    if (m.path < 1.2) { r = bed_relief(r, p, m, fp); }
    return r;
}
// Unit vector across the path, from the signed distance map.
fn across(p: vec2f) -> vec2f {
    let e = 0.9; let a = map_at(p + vec2f(e, 0.0), 3u).x - map_at(p - vec2f(e, 0.0), 3u).x; let b = map_at(p + vec2f(0.0, e), 3u).x - map_at(p - vec2f(0.0, e), 3u).x;
    return normalize(vec2f(a, b) + vec2f(1e-5, 0.0));
}
// What wheels, boots and hooves have pressed into the bed. Ruts are deep where it stays wet.
fn bed_relief(r0: vec3f, p: vec2f, m: Ground, fp: f32) -> vec3f {
    let on = 1.0 - smoothstep(-0.2, 0.7, m.path);
    var r = r0 * mix(1.0, 0.50, on); r.x -= 0.03 * on;
    if (on <= 0.01) { return r; }
    let side = across(p); let ahead = vec2f(-side.y, side.x);
    let far_ = noise2(p * 0.23, g.seed ^ 311u); let mid_ = noise2(p * 0.9, g.seed ^ 312u);
    if (m.rut > 0.02) {
        let deep = m.rut * on * (0.022 + 0.13 * m.mud * sat(0.65 + 0.8 * far_ + 0.25 * mid_));
        let x = abs(m.lat + 0.07 * far_ + 0.03 * mid_) - 0.74; let w = 0.15 + 0.05 * mid_;
        // Flat floor, steep sides, and the mud squeezed out into a lip.
        let q = abs(x) / w; let f = 1.0 - smoothstep(0.62, 1.25, q); let t = sat((q - 0.62) / 0.63); let df = -6.0 * t * (1.0 - t) / 0.63 / w * sign(x) * sign(m.lat);
        let lq = (abs(x) - 0.27) / 0.10; let lip = 0.30 * m.mud * exp(-lq * lq); let dl = lip * -2.0 * lq / 0.10 * sign(x) * sign(m.lat);
        r.x += deep * (lip - f); let k = deep * (dl - df); r.y += side.x * k; r.z += side.y * k;
        // Lugs of the tyres, kept only where the mud was soft.
        let lug = smoothstep(0.42, 0.62, m.mud + 0.35 * mid_) * f * (1.0 - smoothstep(0.012, 0.04, fp));
        if (lug > 0.01) {
            let c = floor(p / 0.55) * 0.55; let o = p - c; let u = dot(o, ahead) + 0.9 * abs(x) * 0.8; let ph = u * 2.0 * PI / 0.125; let s0 = sin(ph); let h = smoothstep(-0.25, 0.35, s0);
            let a = 0.020 * lug; r.x -= a * h; let dh = cos(ph) * 2.0 * PI / 0.125 * a * step(abs(s0 - 0.05), 0.3) * 1.6; r.y -= ahead.x * dh; r.z -= ahead.y * dh;
        }
    }
    // Soles and hooves, each a print pressed at its own depth.
    let soft_ = smoothstep(0.30, 0.65, m.mud + 0.25 * mid_) * on * (1.0 - smoothstep(0.012, 0.035, fp));
    if (soft_ > 0.01) {
        for (var i = 0u; i < 2u; i++) {
            let sz = select(0.36, 0.17, i == 1u); let q = p / sz + f32(i) * 7.7; let b = floor(q);
            for (var y = -1; y <= 1; y++) { for (var x2 = -1; x2 <= 1; x2++) {
                let ci = vec2i(b) + vec2i(x2, y); let h = u01x4(hash2(ci, 821u + i)); if (h.w > 0.55) { continue; }
                let o = (q - vec2f(ci) - h.xy) * sz; let a = (h.z - 0.5) * 0.9 + select(0.0, PI, fract(h.w * 37.0) > 0.5); let ax = ahead * cos(a) + side * sin(a);
                let l = dot(o, ax); let c = dot(o, vec2f(-ax.y, ax.x)); var d: f32; var lug2 = 0.0;
                if (i == 0u) { // boot: sole and heel, with cleats
                    d = min(length(vec2f((l - 0.05) / 0.092, c / 0.048)), length(vec2f((l + 0.095) / 0.042, c / 0.036))); lug2 = 0.35 * step(0.5, fract(l * 55.0));
                } else { // cloven hoof
                    let cc = abs(c) - 0.0135; d = length(vec2f((l + 0.25 * cc) / 0.036, cc / 0.0125));
                }
                let k = soft_ * (1.0 - smoothstep(0.80, 1.06, d)); let rim = soft_ * exp(-pow((d - 1.18) / 0.16, 2.0));
                r.x += select(0.022, 0.026, i == 0u) * (0.35 * rim - k * (0.75 + lug2));
            } }
        }
    }
    return r;
}

// Where moss sits on a stem, 0..1: a sleeve at the foot, higher on the damp side, some trees more
// than others. The vertex stage thickens the bark by it and the colour follows the same map.
fn moss_on(p: vec3f, n: vec3f, above: f32, id: u32) -> f32 {
    let own = f32((id >> 3u) & 255u) / 255.0; let north = sat(0.5 - 0.6 * n.z);
    let v = 1.05 * exp(-above * (1.9 - 1.3 * own)) + 0.40 * north + 0.35 * (own - 0.5) + 0.30 * sat(n.y) - 0.10 * above
          + 0.60 * noise3d(p * vec3f(2.4, 1.2, 2.4), 231u).w + 0.35 * noise3d(p * 7.0, 232u).w - 0.62;
    return smoothstep(0.0, 0.26, v);
}
