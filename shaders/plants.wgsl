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
    return gout(select(-v.n, v.n, ff), vec4f(v.uv.xy, select(1.0, 0.0, ff), v.uv.w), v.id);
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

// Fallen leaves: a dried sheet, folded along the midrib, rolled at the rims, twisted, with a
// wavy margin. Heights are in leaf lengths.
fn dried(u: f32, v: f32, hw: f32, r: vec4f, r2: vec4f) -> vec3f {
    let w = v - 0.5;
    let fold = 0.10 + 0.75 * r2.x * r2.x; let roll = (r.x - 0.35) * 2.1; let bow = (r.y - 0.42) * 1.6;
    let au = abs(u); let th = fold + roll * au;
    var p = vec3f(sign(u) * hw * au * cos(min(abs(th), 1.45)), hw * au * sin(clamp(th, -1.45, 1.45)), w * (1.0 - 0.18 * bow * bow));
    p.y += bow * w * w * 0.75 + (r.w - 0.5) * w * 0.55 + (r.z - 0.5) * p.x * 0.6;
    // One rim lifts more than the other, and the tip turns away.
    p.y += (r2.y - 0.5) * u * au * hw * 0.9; p.x += (r2.z - 0.5) * 0.35 * v * v;
    // Side veins stay taut while the blade between them shrinks.
    p.y += (0.030 * sin(v * 19.0 + r2.w * 6.0 + 1.5 * u) + 0.018 * sin(v * 41.0 + u * 5.0 + r2.z * 6.0)) * au * au * smoothstep(0.0, 0.2, v);
    return p;
}
@vertex fn vs_litter(@builtin(vertex_index) k: u32, @builtin(instance_index) ii: u32) -> VOut {
    let c = cover[ii];
    let nx = select(4u, 2u, g.quality == 0u); let ny = select(8u, 3u, g.quality == 0u);
    let quad = k / 6u; var corner = array<vec2f, 6>(vec2f(0.,0.), vec2f(1.,0.), vec2f(0.,1.), vec2f(0.,1.), vec2f(1.,0.), vec2f(1.,1.))[k % 6u];
    let u = (f32(quad % nx) + corner.x) / f32(nx) * 2.0 - 1.0;
    let v = (f32(quad / nx) + corner.y) / f32(ny);
    let ys = unpack2x16float(c.yaw_scale); let gr = unpack2x16float(c.normal);
    let r = u01x4(hash_u(c.seed)); let r2 = u01x4(hash_u(c.seed ^ 0x2c1bu));
    let sp = c.kind >> 8u; let form = W_LEAF[sp]; let needles = form.z == 6.0; let hw = select(form.y * 0.5, 0.32, needles);
    var p = dried(u, v, hw, r, r2); let e = 0.04;
    var n = normalize(cross(dried(u, v + e, hw, r, r2) - dried(u, v - e, hw, r, r2), dried(u + e, v, hw, r, r2) - dried(u - e, v, hw, r, r2)));
    if (needles) { p = vec3f(u * hw, 0.02, v - 0.5); n = vec3f(0.0, 1.0, 0.0); }
    p = rot_y(p, ys.x) * ys.y; n = rot_y(n, ys.x);
    p.y += 0.003 + 0.016 * r.w * r2.x;
    // Laid on the slope by turning it: shearing would stretch the blade along the fall line.
    let gl = gr * min(1.0, 1.1 / max(length(gr), 1e-3)); let up = normalize(vec3f(-gl.x, 1.0, -gl.y)); let ax = normalize(vec3f(1.0, gl.x, 0.0)); let az = cross(ax, up);
    p = ax * p.x + up * p.y + az * p.z; n = ax * n.x + up * n.y + az * n.z;
    let rel = vec3f(c.x, c.y, c.z) + p - g.cam;
    return VOut(view.vp * vec4f(rel, 1.0), normalize(n), vec4f(u, v, 0.0, ys.y), (K_LITTER << 28u) | ii);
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
    else {
        let d = leaf_sdf(u32(W_LEAF[sp].z), v.uv.x, v.uv.y, f32(c.seed & 1023u));
        // Torn margins and holes: some leaves are whole, some half eaten.
        let r = u01x4(hash_u(c.seed ^ 0x91u)); let q = v.uv.xy * vec2f(1.6, 4.0) + r.xy * 50.0;
        let gone = noise2(q, 147u) + 0.4 * noise2(q * 3.3, 148u);
        if (d + 0.55 * smoothstep(0.55, 1.0, r.z) * smoothstep(0.05, 0.5, gone) > 0.0 || gone > 0.78 - 0.30 * r.w) { discard; }
    }
    return gout(select(-v.n, v.n, ff), vec4f(v.uv.xy, select(1.0, 0.0, ff), v.uv.w), v.id);
}
