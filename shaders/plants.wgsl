@group(1) @binding(1) var<storage, read> cover: array<Cover>;

struct VOut {
    @builtin(position) pos: vec4f,
    @location(0) n: vec3f,
    @location(1) uv: vec4f,
    @location(2) @interpolate(flat) id: u32,
}
fn breeze(p: vec3f, k: f32) -> vec3f {
    let t = g.time;
    let wave = noise2(p.xz * 0.35 - vec2f(t * 0.9, t * 0.3) * (0.4 + g.wind), 3u);
    let a = g.wind * (0.35 + 0.65 * sat(wave + 0.5)) * k;
    return vec3f(a * (0.8 + 0.35 * sin(t * 4.1 + p.x * 7.0 + p.z * 5.0)), -a * a * 0.6, a * 0.4 * sin(t * 3.3 + p.z * 9.0));
}

// A blade is a tapering strip bent by its own weight.
fn blade(vi: u32, ii: u32, last: u32) -> VOut {
    let c = cover[ii];
    let ys = unpack2x16float(c.yaw_scale);
    let r = u01x4(hash_u(c.seed)); let tint = unpack4x8unorm(c.tint);
    let t = f32(vi / 2u) / f32(last / 2u);
    let side = select(-1.0, 1.0, (vi & 1u) == 1u) * select(1.0, 0.0, vi == last);
    let h = ys.y * (0.65 + 0.5 * r.x);
    let width = f32(c.kind >> 8u) * 0.0001 * (0.7 + 0.6 * r.y);
    let dir = vec3f(cos(ys.x), 0.0, sin(ys.x));
    let sd = vec3f(-dir.z, 0.0, dir.x);
    let bend = 0.15 + 0.75 * r.z * r.z + 0.3 * tint.x;
    let up = t * h * (1.0 - 0.32 * bend * t * t);
    var p = dir * (h * bend * t * t * 0.75) + vec3f(0.0, up, 0.0);
    let w = width * (1.0 - t * t * 0.85) * (0.7 + 0.6 * smoothstep(0.0, 0.25, t));
    p += sd * side * w * 0.5;
    let base = vec3f(c.x, c.y, c.z);
    p += breeze(base, t * t * h * 0.35);
    let tangent = normalize(vec3f(dir.x * bend * t * 1.5, 1.0 - bend * t * t, dir.z * bend * t * 1.5));
    var n = normalize(cross(sd, tangent) + sd * side * 0.45);
    let rel = base + p - g.cam;
    return VOut(view.vp * vec4f(rel, 1.0), n, vec4f(side, t, h, 0.0), (K_BLADE << 28u) | ii);
}
@vertex fn vs_blade_near(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> VOut { return blade(vi, ii, 10u); }
@vertex fn vs_blade_far(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> VOut { return blade(vi, ii, 4u); }
@fragment fn fs_blade(v: VOut, @builtin(front_facing) ff: bool) -> GOut {
    return gout(select(-v.n, v.n, ff), v.uv, v.id);
}

// Undergrowth: templates grown on the CPU at real size, one draw per stage of each entry.
// uv.z packs the organ in its low four bits and the outline of the blade above them.
@vertex fn vs_plant(@builtin(instance_index) ii: u32, @location(0) p: vec3f, @location(1) n: vec3f, @location(2) uv: vec4f) -> VOut {
    let c = cover[ii];
    let ys = unpack2x16float(c.yaw_scale); let gr = unpack2x16float(c.normal);
    let r = u01x4(hash_u(c.seed)) - 0.5;
    var q = p; q.y *= 1.0 + 0.35 * r.x;
    q += vec3f(r.y, 0.0, r.z) * p.y * 0.30 + vec3f(sin(p.y * 7.0 + r.w * 9.0), 0.0, cos(p.y * 6.0 + r.x * 9.0)) * 0.02 * min(p.y, 0.5);
    let base = vec3f(c.x, c.y, c.z);
    // Foliage parts around the lens instead of wrapping it.
    q = rot_y(q, ys.x) * ys.y * mix(1.0, smoothstep(0.10, 0.42, length(base + vec3f(0.0, 0.16, 0.0) - g.cam)), step(0.05, p.y));
    // What lies on the ground follows its slope; what stands does not.
    q.y += dot(gr, q.xz) * exp(-max(p.y, 0.0) * 9.0);
    q += breeze(base, min(p.y * p.y, p.y * 0.6) * ys.y * 0.5);
    let rel = base + q - g.cam;
    return VOut(view.vp * vec4f(rel, 1.0), rot_y(n, ys.x), vec4f(uv.xyz, uv.w * ys.y), (K_PLANT << 28u) | ii);
}
@fragment fn fs_plant(v: VOut, @builtin(front_facing) ff: bool) -> GOut {
    let k = u32(v.uv.z + 0.5); let organ = k & 15u;
    if (organ == 1u || organ == 7u || organ == 9u || organ == 11u || organ == 12u || organ == 14u) {
        if (k >= 16u && leaf_sdf(k >> 4u, v.uv.x, v.uv.y, f32(v.id & 15u)) > 0.0) { discard; }
    } else if (organ == 2u && k < 16u) {
        let w = pow(sat(v.uv.y + 0.02), 0.55) * sqrt(sat(1.0 - pow(v.uv.y, 6.0)));
        if (abs(v.uv.x) > w && v.uv.x < 0.0) { discard; }
        if (abs(v.uv.x) > w && abs(v.uv.y - 0.5) < 0.5) { discard; }
    }
    return gout(select(-v.n, v.n, ff), vec4f(v.uv.xy, f32(organ), v.uv.w), v.id);
}

// Fallen leaves: a curled 2 x 3 sheet lying on the ground.
@vertex fn vs_litter(@builtin(vertex_index) k: u32, @builtin(instance_index) ii: u32) -> VOut {
    let c = cover[ii];
    let quad = k / 6u; var corner = array<vec2f, 6>(vec2f(0.,0.), vec2f(1.,0.), vec2f(0.,1.), vec2f(0.,1.), vec2f(1.,0.), vec2f(1.,1.))[k % 6u];
    let u = f32(quad % 2u) + corner.x - 1.0;
    let v = (f32(quad / 2u) + corner.y) / 3.0;
    let ys = unpack2x16float(c.yaw_scale); let gr = unpack2x16float(c.normal);
    let r = u01x4(hash_u(c.seed));
    let cu = r.x * 1.3; let cv = r.y * 1.5 - 0.5;
    let sp = c.kind >> 8u; let form = W_LEAF[sp]; let hw = select(form.y * 0.5, 0.32, form.z == 6.0);
    var p = vec3f(u * hw * cos(u * cu), hw * abs(u) * sin(abs(u) * cu) * 0.8 + (v - 0.5) * (v - 0.5) * cv * 0.7, v - 0.5);
    p.y += (r.z - 0.5) * u * 0.25 + (r.w - 0.5) * (v - 0.5) * 0.5;
    p = rot_y(p, ys.x) * ys.y;
    p.y += dot(gr, p.xz) + 0.004 + 0.012 * r.w;
    let rel = vec3f(c.x, c.y, c.z) + p - g.cam;
    let n = normalize(vec3f(-gr.x, 1.0, -gr.y) + rot_y(vec3f(-u * cu * 0.7, 0.0, -(v - 0.5) * cv * 1.4), ys.x));
    return VOut(view.vp * vec4f(rel, 1.0), n, vec4f(u, v, 0.0, ys.y), (K_LITTER << 28u) | ii);
}
@fragment fn fs_litter(v: VOut, @builtin(front_facing) ff: bool) -> GOut {
    let c = cover[v.id & 0xfffffffu];
    let sp = c.kind >> 8u;
    if (W_LEAF[sp].z == 6.0) {
        // A pinch of fallen needles, crossed at random.
        let q = vec2f(v.uv.x * 0.32, v.uv.y - 0.5); var d = 1.0;
        for (var i = 0u; i < 5u; i++) {
            let r = u01x4(hash_u(c.seed + i * 91u)); let a = r.x * 3.14; let e = vec2f(cos(a), sin(a)); let o = q - (r.yz - 0.5) * vec2f(0.34, 0.6);
            d = min(d, max(abs(dot(o, vec2f(-e.y, e.x))) - 0.0075, abs(dot(o, e)) - 0.17 - 0.12 * r.w));
        }
        if (d > 0.35 * fwidth(v.uv.y)) { discard; }
    }
    else if (leaf_sdf(u32(W_LEAF[sp].z), v.uv.x, v.uv.y, f32(c.seed & 1023u)) > 0.0) { discard; }
    return gout(select(-v.n, v.n, ff), v.uv, v.id);
}
