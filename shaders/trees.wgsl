struct VOut {
    @builtin(position) pos: vec4f,
    @location(0) n: vec3f,
    @location(1) uv: vec4f,
    @location(2) @interpolate(flat) id: u32,
}

// Slow bending of the whole tree plus a faster flutter near the tips.
fn sway(p: vec3f, h: f32, seed: f32, flex: f32) -> vec3f {
    let t = g.time;
    let gust = 0.55 + 0.45 * sin(t * 0.31 + p.x * 0.021 + p.z * 0.017);
    let a = g.wind * gust;
    let k = h * h * 0.00055 * a;
    let main = vec2f(sin(t * 0.9 + seed * 6.0), 0.6 * sin(t * 0.73 + seed * 9.0)) + vec2f(0.9, 0.35);
    let f = flex * a * 0.035;
    return vec3f(main.x * k + f * sin(t * 3.1 + p.x * 2.3 + p.y * 1.7),
                 f * 0.6 * sin(t * 3.7 + p.z * 2.9 + p.x),
                 main.y * k + f * sin(t * 2.7 + p.z * 2.1 + p.y * 2.2));
}
fn tree_point(t: Tree, p: vec3f) -> vec3f {
    // Each individual gets its own proportions and lean.
    let r = u01x4(hash_u(t.seed)) * 2.0 - 1.0;
    let s = t.scale * vec3f(1.0 + 0.12 * r.x, 1.0 + 0.14 * r.y, 1.0 - 0.12 * r.x);
    var q = p * s;
    let k = 0.0022 * q.y * q.y;
    q += vec3f(r.z * k, 0.0, r.w * k);
    q += 0.05 * q.y * vec3f(sin(q.y * 0.55 + r.z * 9.0), 0.0, sin(q.y * 0.47 + r.w * 9.0)) * 0.35;
    return rot_y(q, t.yaw);
}

@vertex fn vs_wood(@builtin(instance_index) ii: u32, @location(0) p: vec3f, @location(1) n: vec2f,
                   @location(2) uvrw: vec4f, @location(3) sp: vec2u) -> VOut {
    let t = trees[ii];
    let nn = oct_dec(n);
    let radius = uvrw.z;
    let base = vec3f(t.x, t.y, t.z) - g.cam;
    // Twigs thinner than a fraction of a pixel fold onto their axis.
    let px = size_px(radius * t.scale, base + vec3f(0.0, p.y, 0.0));
    let keep = select(1.0, smoothstep(0.10, 0.22, px), radius < 0.05);
    let fat = max(1.0, 0.35 / max(px, 0.02)) ;
    var q = tree_point(t, p + nn * radius * (keep * min(fat, 2.5) - 1.0));
    q += sway(vec3f(t.x, t.y, t.z) + q, q.y, f32(t.seed & 255u) / 255.0, uvrw.w);
    let rel = base + q;
    let id = (K_WOOD << 28u) | (sp.x << 20u) | (t.seed & 0xfffffu);
    return VOut(view.vp * vec4f(rel, 1.0), rot_y(nn, t.yaw), vec4f(uvrw.xy, radius, p.y), id);
}
@fragment fn fs_wood(v: VOut) -> GOut { return gout(v.n, v.uv, v.id); }

fn oct_dec(e: vec2f) -> vec3f {
    var v = vec3f(e.xy, 1.0 - abs(e.x) - abs(e.y));
    if (v.z < 0.0) { v = vec3f((1.0 - abs(v.yx)) * select(vec2f(-1.0), vec2f(1.0), v.xy >= vec2f(0.0)), v.z); }
    return normalize(v);
}

const CORNERS = array<vec2f, 6>(vec2f(0.,0.), vec2f(1.,0.), vec2f(0.,1.), vec2f(0.,1.), vec2f(1.,0.), vec2f(1.,1.));

fn leaf_vertex(vi: u32, ii: u32, cols: u32, rows: u32) -> VOut {
    let per = cols * rows * 6u;
    let li = vi / per; let k = vi % per;
    let quad = k / 6u; let c = CORNERS[k % 6u];
    let u = (f32(quad % cols) + c.x) / f32(cols) * 2.0 - 1.0;
    let v = (f32(quad / cols) + c.y) / f32(rows);
    let t = trees[ii];
    let d = leaves[li];
    let a = unpack2x16float(d.x); let b = unpack2x16float(d.y);
    let axis = oct_dec(unpack2x16snorm(d.z)); let nrm = oct_dec(unpack2x16snorm(d.w));
    let local = li - t.variant;           // rank of this leaf inside its variant
    let rank = u01(hash_u(li * 3u + 1u)); // stored order is already random
    // `lod` is the number of leaves kept; the last tenth fades out.
    let fade = 1.0 - smoothstep(0.86, 1.0, f32(local) / max(t.lod, 1.0));
    let sp = u32(t.a);
    let size = b.y * fade * t.scale * t.grow;
    let needle = sp == 6u || sp == 7u;
    let side = cross(axis, nrm);
    let curl = (rank - 0.35) * 0.5;
    let wid = select(leaf_aspect(sp), 0.30, needle);
    var o = axis * v + side * u * wid * 0.5;
    o += nrm * (abs(u) * 0.13 * select(1.0, 0.0, needle) - curl * v * v * 0.35 + 0.05 * sin(v * 9.0 + rank * 20.0) * abs(u));
    let centre = tree_point(t, vec3f(a, b.x));
    var q = centre + rot_y(o * size, t.yaw);
    q += sway(vec3f(t.x, t.y, t.z) + centre, centre.y, f32(t.seed & 255u) / 255.0, 1.0 + v);
    let rel = vec3f(t.x, t.y, t.z) - g.cam + q;
    let n2 = normalize(nrm + side * u * -0.25 + axis * curl * v * 0.6);
    let id = (K_LEAF << 28u) | (sp << 20u) | (hash_u(li ^ t.seed) & 0xfffffu);
    // Depth inside the crown drives occlusion of light from the sky.
    let crown = sat(length(vec2f(a.x, b.x)) / 3.5) ;
    return VOut(view.vp * vec4f(rel, 1.0), rot_y(n2, t.yaw), vec4f(u, v, crown, size), id);
}
fn leaf_aspect(sp: u32) -> f32 {
    switch sp { case 0u: { return 0.62; } case 1u: { return 0.62; } case 2u: { return 0.75; } case 3u: { return 0.88; }
        case 4u: { return 0.20; } case 5u: { return 0.60; } case 8u: { return 0.85; } default: { return 0.6; } }
}
@vertex fn vs_leaf_near(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> VOut { return leaf_vertex(vi, ii, 2u, 3u); }
@vertex fn vs_leaf_far(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> VOut { return leaf_vertex(vi, ii, 1u, 1u); }

fn leaf_cut(v: VOut) -> bool {
    let sp = (v.id >> 20u) & 0xffu; let r = f32(v.id & 1023u);
    if (sp == 6u || sp == 7u) {
        // Needles below a pixel merge into fewer, broader ones instead of sparkling.
        let fw = fwidth(v.uv.y) * 26.0;
        let n = max(26.0 * exp2(-max(ceil(log2(fw / 0.45)), 0.0)), 5.0);
        return sprig_sdf(v.uv.x, v.uv.y, r, n) > 0.0;
    }
    return leaf_sdf(sp, v.uv.x, v.uv.y, r) > 0.0;
}
@fragment fn fs_leaf(v: VOut, @builtin(front_facing) ff: bool) -> GOut {
    if (leaf_cut(v)) { discard; }
    var o = gout(select(-v.n, v.n, ff), v.uv, v.id);
    return o;
}
@fragment fn fs_leaf_shadow(v: VOut) { if (leaf_cut(v)) { discard; } }
