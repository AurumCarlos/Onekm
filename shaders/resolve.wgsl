@group(1) @binding(1) var t_depth: texture_depth_2d;
@group(1) @binding(2) var t_n: texture_2d<f32>;
@group(1) @binding(3) var t_aux: texture_2d<f32>;
@group(1) @binding(4) var t_id: texture_2d<u32>;
@group(1) @binding(5) var t_ao: texture_2d<f32>;
@group(1) @binding(6) var t_shadow: texture_depth_2d_array;
@group(1) @binding(7) var s_cmp: sampler_comparison;
@group(1) @binding(8) var<storage, read> cover: array<Cover>;

@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return vec4f(f32((i << 1u) & 2u) * 2.0 - 1.0, f32(i & 2u) * 2.0 - 1.0, 0.0, 1.0);
}
fn unproject(px: vec2f, z: f32) -> vec3f {
    let w = g.inv_vp * vec4f(px.x * g.screen.z * 2.0 - 1.0, 1.0 - px.y * g.screen.w * 2.0, z, 1.0);
    return w.xyz / w.w;
}

fn shadow_at(rel: vec3f, n: vec3f, px: vec2f) -> f32 {
    let h = hash2(vec2i(px), u32(g.frame) * 13u + 5u); let a = u01(h) * 6.2832;
    let rot = mat2x2f(cos(a), sin(a), -sin(a), cos(a));
    for (var i = 0; i < 4; i++) {
        let inf = g.cascade_info[i];
        if (inf.w < 0.5) { continue; }
        let q = rel + n * inf.y * (1.2 + 1.6 * (1.0 - sat(dot(n, g.sun))));
        let c = g.cascade[i] * vec4f(q, 1.0);
        let edge = 0.985 - 0.06 * u01(hash_u(h));
        if (max(abs(c.x), abs(c.y)) > edge || c.z < 0.0 || c.z > 1.0) { continue; }
        let uv = c.xy * vec2f(0.5, -0.5) + 0.5;
        let ts = 1.0 / f32(textureDimensions(t_shadow).x);
        // Penumbra widens a little with the cascade so that far leaves read as dapple.
        var s = 0.0;
        let taps = select(6, 3, g.quality == 0u);
        for (var k = 0; k < taps; k++) {
            let r = sqrt((f32(k) + 0.5) / f32(taps)) * 1.9; let b = f32(k) * 2.4;
            s += textureSampleCompareLevel(t_shadow, s_cmp, uv + rot * vec2f(cos(b), sin(b)) * r * ts, i, c.z);
        }
        return s / f32(taps);
    }
    return 1.0;
}
// Whether the direction of the sky drawn for this frame is open. Outside the maps it is.
fn sky_open(rel: vec3f, n: vec3f, px: vec2f) -> f32 {
    let h = hash2(vec2i(px), u32(g.frame) * 29u + 3u); let a = u01(h) * 6.2832;
    for (var i = 0; i < 2; i++) {
        let inf = g.sky_info[i];
        let q = rel + n * inf.y * (1.2 + 1.6 * (1.0 - sat(dot(n, g.sky_dir.xyz))));
        let c = g.sky_map[i] * vec4f(q, 1.0);
        if (max(abs(c.x), abs(c.y)) > 0.985 - 0.06 * u01(hash_u(h)) || c.z < 0.0 || c.z > 1.0) { continue; }
        let uv = c.xy * vec2f(0.5, -0.5) + 0.5; let ts = 1.0 / f32(textureDimensions(t_shadow).x); var s = 0.0;
        for (var k = 0; k < 4; k++) {
            let r = sqrt((f32(k) + 0.5) / 4.0) * 1.7; let b = a + f32(k) * 2.4;
            s += textureSampleCompareLevel(t_shadow, s_cmp, uv + vec2f(cos(b), sin(b)) * r * ts, 4 + i, c.z);
        }
        return s * 0.25;
    }
    return 1.0;
}
// Share of the sky left by the crowns, from maps: what real time uses under the trees.
fn crowns_open(p: vec3f, n: vec3f, hg: f32) -> f32 {
    let top = map_at(p.xz, 4u).w * 40.0; let above = 1.0 - smoothstep(0.30, 0.95, (p.y - hg) / max(top, 2.0));
    let a = map_at(p.xz, 1u).z; let b = map_at(p.xz + n.xz * 8.0 + vec2f(3.0, -4.0), 1u).z; let c = map_at(p.xz + n.xz * 14.0 - vec2f(5.0, -2.0), 1u).z;
    return 1.0 - 0.86 * above * smoothstep(0.05, 0.85, (a + b + c) / 3.0);
}
// Sun caught by mist between the trunks. Returns the lit share of the ray, up to 45 m.
fn shafts(rel: vec3f, px: vec2f) -> f32 {
    let n = select(6u, 14u, g.quality > 3u); let d = length(rel); let far_ = min(d, 45.0);
    let j = u01(hash2(vec2i(px), u32(g.frame) * 17u + 9u)); var s = 0.0;
    for (var i = 0u; i < n; i++) { s += shadow_at(rel / d * far_ * (f32(i) + j) / f32(n), vec3f(0.0), px + f32(i) * 3.0); }
    return s / f32(n);
}
// Relief beyond the shadow maps: walk the heightfield toward the sun.
fn relief_shadow(rel: vec3f) -> f32 {
    if (g.sun.y > 0.9) { return 1.0; }
    let p = rel + g.cam; var s = 1.0; var t = 6.0; let n = select(18, 7, g.quality == 0u); let grow = select(1.30, 1.95, g.quality == 0u);
    for (var i = 0; i < n; i++) {
        let q = p + g.sun * t;
        if (q.y > 330.0) { break; }
        var h: f32;
        if (max(abs(q.x), abs(q.z)) < 498.0) { h = terrain_h_fast(q.xz); } else { h = macro_h(q.xz); }
        s = min(s, sat(0.5 + 9.0 * (q.y - h) / t));
        t *= grow;
    }
    return s;
}
// Short march in the depth buffer for blades, pebbles and nails.
fn contact(rel: vec3f, to: vec3f, px: vec2f, len: f32) -> f32 {
    let j = u01(hash2(vec2i(px), u32(g.frame) * 3u));
    for (var i = 0; i < 7; i++) {
        let q = rel + to * len * (f32(i) + 0.3 + 0.7 * j) / 7.0;
        let c = g.vp * vec4f(q, 1.0);
        let uv = c.xy / c.w * vec2f(0.5, -0.5) + 0.5;
        if (any(uv < vec2f(0.0)) || any(uv > vec2f(1.0))) { return 1.0; }
        let z = textureLoad(t_depth, vec2i(uv * g.screen.xy), 0);
        let behind = 1.0 / max(z, 1e-6) - 1.0 / max(c.z / c.w, 1e-6);
        if (behind < 0.0 && -behind * 0.05 < len * 0.35 + 0.004 && -behind * 0.05 > 0.0006) { return 0.25; }
    }
    return 1.0;
}
fn ao_at(px: vec2f, z: f32) -> vec4f {
    let b = vec2i(floor(px * 0.5 - 0.25)); var s = vec4f(0.0); var w = 0.0;
    for (var i = 0; i < 9; i++) {
        let q = b + vec2i(i % 3 - 1, i / 3 - 1);
        let zq = textureLoad(t_depth, clamp(q * 2, vec2i(0), vec2i(g.screen.xy) - 1), 0);
        let k = 1.0 / (1e-3 + abs(zq - z) / max(z, 1e-6)); s += k * textureLoad(t_ao, clamp(q, vec2i(0), vec2i(textureDimensions(t_ao)) - 1), 0); w += k;
    }
    return s / w;
}
// Falling drops as short streaks on three shells around the eye.
fn rain(d: vec3f, dist: f32) -> f32 {
    if (g.wet < 0.15) { return 0.0; }
    let over = textureSampleLevel(t_indoor, s_lin, world_uv(g.cam.xz), 0.0);
    if (over.x > 0.4 && g.cam.y < over.y) { return 0.0; }
    let az = atan2(d.z, d.x); let el = d.y / max(length(d.xz), 0.05); var s = 0.0;
    for (var i = 0u; i < 3u; i++) {
        let z = array<f32, 3>(1.6, 4.0, 9.0)[i]; if (dist < z) { break; }
        let x = (az + el * 0.04 * g.wind) * z * 22.0; let k = floor(x); let h = u01x4(hash2(vec2i(i32(k), i32(i)), 991u));
        let y = el * z * 0.55 + g.time * 7.0 * 0.55 + h.x * 31.0; let n = u01(hash2(vec2i(i32(k), i32(floor(y))), 992u + i));
        let w = 0.030 + 0.35 * g.pix * z * 22.0;
        s += step(n, 0.75 * g.wet) * (1.0 - smoothstep(w * 0.4, w, abs(fract(x) - 0.2 - 0.6 * h.y))) * smoothstep(0.0, 0.05, fract(y)) * smoothstep(0.24, 0.12, fract(y)) * 0.030 / w;
    }
    return s * smoothstep(1.6, 0.7, abs(el));
}
fn ggx(n: vec3f, v: vec3f, l: vec3f, rough: f32, f0: vec3f) -> vec3f {
    let h = normalize(v + l); let nh = sat(dot(n, h)); let nv = max(dot(n, v), 1e-3); let nl = sat(dot(n, l));
    let a = max(rough * rough, 0.004); let a2 = a * a; let d = nh * nh * (a2 - 1.0) + 1.0;
    let vis_ = 0.5 / (nl * sqrt(nv*nv*(1.0-a2)+a2) + nv * sqrt(nl*nl*(1.0-a2)+a2) + 1e-4);
    let f90 = max(vec3f((1.0 - rough) * 0.8), f0);
    return (f0 + (f90 - f0) * pow(1.0 - sat(dot(v, h)), 5.0)) * a2 / (PI * d * d) * vis_ * nl;
}
fn ambient(n: vec3f) -> vec3f {
    let up = n.y * 0.5 + 0.5;
    return mix(mix(g.sky_ground, g.sky_side, sat(up * 2.0)), g.sky_up, sat(up * 2.0 - 1.0) * 0.8);
}

// Skin of a leaf on the ground. Just fallen, some weeks old, or last year's: each species
// browns its own way, rot spreads from the edges and leaves dark specks.
fn fallen_leaf(sp: u32, r: vec4f, uv: vec2f, ng: vec3f, fpu: f32, moist: f32) -> Surf {
    var c = mix(W_GOLD[sp], W_RUST[sp], smoothstep(0.0, 0.22, r.x)) * (0.66 + 0.60 * r.w);
    c = mix(c, vec3f(0.240, 0.160, 0.106) * (0.75 + 0.5 * r.w), smoothstep(0.22, 0.62, r.y)); c = mix(c, vec3f(0.092, 0.066, 0.050), smoothstep(0.68, 1.0, r.z));
    // Weeks on the ground take the yellow out first: what stays is a pinkish brown.
    c = mix(c, lum(c) * vec3f(1.42, 0.90, 0.60), 0.45);
    if (W_LEAF[sp].z == 6.0) { return Surf(mix(vec3f(0.235, 0.142, 0.078), vec3f(0.12, 0.080, 0.052), r.x), 0.8, normalize(ng * sign(ng.y + 1e-4) + vec3f(0.0, 1.6, 0.0)), 0.0, vec3f(0.0), 0.15, 1.0, 0.03); }
    c *= 0.88;
    let near = 1.0 - smoothstep(0.03, 0.14, fpu); var n = ng;
    if (near > 0.0) {
        let ve = veins_n(uv.x, uv.y, fpu, vein_pairs(sp)); // In real proportions: a noise squeezed into a narrow leaf turns to brush strokes.
        let q = vec2f(uv.x * W_LEAF[sp].y * 0.5, uv.y); let rot = noise2(q * 5.0 + r.zw * 90.0, 6u) + 0.5 * noise2(q * 14.0 + r.zw * 30.0, 7u);
        c = mix(c, c * (1.0 + 0.55 * ve.x) * (0.90 + 0.12 * smoothstep(0.0, 0.5, 1.0 - abs(uv.x))) * (1.0 + 0.3 * noise2(q * 11.0 + r.xy * 50.0, 5u)) * mix(1.0, 0.55, smoothstep(0.05, 0.5, rot + 0.5 * r.w - 0.3)), near);
        c *= 1.0 - 0.45 * smoothstep(0.42, 0.6, noise2(q * 34.0 + r.yz * 70.0, 8u)) * near;
        let t = normalize(cross(ng, vec3f(0.31, 0.77, 0.55))); n = normalize(ng + (t * ve.y + cross(ng, t) * ve.z) * 0.60 * near);
    }
    let wet = sat(0.75 * g.damp * moist + 0.35 * g.damp * r.w + g.wet);
    return Surf(c * (1.0 - 0.34 * wet), mix(0.82, 0.60, wet), n, 0.0, vec3f(0.0), 0.06, 1.0, 0.022);
}
// The underside is paler and matt. Leaves lie on either face.
fn fallen_back(s: ptr<function, Surf>, seen: f32, r: vec4f) {
    let back = step(0.5, abs(seen - step(0.6, r.x))); let l = lum((*s).alb);
    (*s).alb = mix((*s).alb, mix((*s).alb, vec3f(1.16, 0.98, 0.80) * l, 0.55) * 1.18, back); (*s).rough = mix((*s).rough, 0.92, 0.8 * back); (*s).spec = mix(0.022, 0.010, back);
}
// How deep in the carpet a leaf lies: those above keep the light from it.
fn fallen_deep(high: f32) -> f32 { return 0.32 + 0.68 * smoothstep(-0.25, 0.75, high); }
// The same over thousands of leaves.
fn fallen_mean(sp: u32) -> vec3f {
    var c = mix(W_GOLD[sp], W_RUST[sp], 0.89) * 0.96; c = mix(c, vec3f(0.240, 0.160, 0.106), 0.58); c = mix(c, vec3f(0.092, 0.066, 0.050), 0.16);
    return 0.88 * mix(c, lum(c) * vec3f(1.42, 0.90, 0.60), 0.45);
}

// The carpet: layers of whole leaves, each cut to its outline, turned and tilted on its own,
// with the shadow of those above. Far away it melts into its mean colour.
// What years of litter leave behind where no fresh leaf lies: needles, stalks, crumbled leaves.
fn duff(s: ptr<function, Surf>, wp: vec3f, ng: vec3f, m: Ground, fp: f32, amount: f32) {
    let on = amount * smoothstep(-0.45, 0.10, noise3d(wp * 1.9, 311u).w + 0.5 * noise3d(wp * 7.0, 312u).w); if (on < 0.02) { return; }
    var c = mix(vec3f(0.128, 0.090, 0.062), vec3f(0.058, 0.043, 0.033), sat(0.5 + 0.6 * noise3d(wp * 3.3, 313u).w + 0.5 * noise3d(wp * 23.0, 314u).w * vis(23.0, fp)));
    var gr = vec3f(0.0); let v1 = vis(90.0, fp);
    // Needles, stalks and bits of twig, strewn like the leaves: in space, laid on the ground.
    if (v1 > 0.0) { let sz = 0.05; let b = vec3i(floor(wp / sz - 0.5)); let ex = floor_x(ng); let ez = cross(ex, ng);
        for (var i = 0u; i < 8u; i++) { let cell = b + vec3i(vec3u(i & 1u, (i >> 1u) & 1u, i >> 2u)); let h0 = hash2(cell.xz, hash2(vec2i(cell.y, 7), 320u));
            for (var k = 0u; k < 6u; k++) {
                let h1 = hash_u(h0 + k * 977u); let h = u01x4(h1); let o = wp - (vec3f(cell) + h.xyz) * sz; if (abs(dot(o, ng)) > 0.022) { continue; }
                let a = h.w * 2.0 * PI; let t = ex * cos(a) + ez * sin(a); let w = cross(ng, t); let q = u01x4(hash_u(h1 ^ 5u)); let along = dot(o, t); let half_ = 0.006 + 0.018 * q.x;
                let off = dot(o, w) + 6.0 * (q.y - 0.5) * along * along; let wide = 0.0003 + 0.0010 * q.z * q.z;
                let hit = (1.0 - smoothstep(wide * 0.6, wide * 1.2 + fp * 0.5, abs(off))) * step(abs(along), half_);
                if (hit > 0.0) { c = mix(c, mix(vec3f(0.200, 0.135, 0.085), vec3f(0.060, 0.044, 0.033), q.w) * (0.8 + 0.4 * q.y), hit * v1); gr += w * clamp(off / wide, -1.0, 1.0) * hit * 0.7; }
            } }
    }
    (*s).alb = mix((*s).alb, c * (1.0 - 0.35 * m.moist * g.damp), on * 0.9); (*s).rough = mix((*s).rough, 0.9, on);
    (*s).n = normalize((*s).n + gr * on * v1 * 0.5);
}
fn leaf_floor(s: ptr<function, Surf>, wp: vec3f, m: Ground, fp: f32, ng: vec3f) -> f32 {
    let cov = leaf_cover(wp.xz, m); if (cov < 0.02) { return 0.0; }
    let share = f32(m.leaf.w) / (f32(m.leaf.z + m.leaf.w) + 0.001); let sp0 = m.leaf.x; let sp1 = m.leaf.y;
    let blot = noise3d(wp * 5.0, 71u).w + 0.6 * noise3d(wp * 14.0, 72u).w * vis(14.0, fp); let damp = 1.0 - 0.26 * g.damp * (0.5 + m.moist) - 0.2 * g.wet;
    let mean = mix(fallen_mean(sp0), fallen_mean(sp1), share) * damp; let b = vec3i(floor(wp / LC - 0.5));
    // Holes seen from afar, where single leaves have melted together.
    let hollow = smoothstep(0.03, 0.42, noise3d(wp / LC * 0.41, 811u).w); let lay = sat(1.0 - exp(-2.3 * max(cov * 1.2 - 0.85 * hollow, 0.0)));
    let fade = 1.0 - smoothstep(0.016, 0.042, fp); let far = mean * 0.80 * (1.0 + 0.20 * blot + 0.24 * noise3d(wp * 33.0, 74u).w * vis(33.0, fp));
    if (fade <= 0.0 || g.quality == 0u) {
        (*s).alb = mix((*s).alb, far, lay * 0.95); (*s).rough = mix((*s).rough, 0.85, lay); return lay;
    }
    let ex = floor_x(ng); let ez = cross(ex, ng); let per = select(LPER + LOLD, 8u, g.quality == 1u);
    var top = -9.0; var win: Fallen; var sp = 0u; var uv = vec2f(0.0); var len = 0.1; var ax = ex; var shade = 1.0;
    for (var i = 0u; i < 8u; i++) {
        let cell = b + vec3i(vec3u(i & 1u, (i >> 1u) & 1u, i >> 2u)); let hole = litter_hole(cell); let kept = vec2f(cov * 1.2 - 0.85 * hole, cov * 1.5 - 0.45 * hole); if (kept.y <= 0.0) { continue; }
        for (var k = 0u; k < per; k++) {
            let f = fallen_at(cell, k); if (f.keep > select(kept.x, kept.y, k >= LPER)) { continue; }
            let o = wp - f.c; let away = dot(o, ng); if (abs(away) > LREACH) { continue; }
            let q = select(sp0, sp1, f.pick < share); let form = W_LEAF[q]; if (form.z == 6.0) { continue; }
            let l = fallen_len(q, f) * smoothstep(LREACH, 0.8 * LREACH, abs(away)); if (dot(o, o) - away * away > l * l * 0.36) { continue; }
            let a = ex * cos(f.turn) + ez * sin(f.turn); let along = dot(o, a) / l + 0.5; let u = dot(o, cross(ng, a)) / (l * form.y * 0.5 * 0.88);
            let d = fallen_out(q, u, along, f.h);
            if (d < 0.0) { if (f.high > top) { top = f.high; win = f; sp = q; uv = vec2f(u, along); len = l; ax = a; } }
            else if (d < 0.40 && f.high > top) { shade = min(shade, mix(0.45, 1.0, d / 0.40)); }
        }
    }
    // Between the leaves of this year lie those of the last, in crumbs.
    var hit = *s; let crumb = noise3d(wp * 160.0, 75u).w * vis(160.0, fp) + 0.7 * noise3d(wp * 61.0, 76u).w * vis(61.0, fp); hit.alb = mix((*s).alb * 0.8, far * 0.5, lay * 0.45) * (1.0 + 0.55 * crumb);
    if (top > -9.0) {
        let r = u01x4(hash_u(win.h)); let r2 = u01x4(hash_u(win.h ^ 0x2c1bu)); let q = dried_n(uv.x, uv.y, W_LEAF[sp].y * 0.5, r, r2);
        var rc = u01x4(hash_u(win.h ^ 77u)); if (top < 0.0) { rc.z = 0.72 + 0.28 * rc.z; rc.y = 1.0; } hit = fallen_leaf(sp, rc, uv, normalize(cross(ng, ax) * q.x + ng * q.y + ax * q.z), fp / len, m.moist); fallen_back(&hit, 0.0, rc);
        hit.occ = fallen_deep(top);
    } else { hit.occ *= 0.42; }
    let soft = mix(1.0, shade, 0.7);
    (*s).alb = mix(mix((*s).alb, far, lay * 0.95), hit.alb * mix(1.0, soft, 0.5), fade); (*s).n = normalize(mix((*s).n, hit.n, fade)); (*s).rough = mix((*s).rough, hit.rough, fade);
    (*s).occ = mix((*s).occ, hit.occ * soft, fade); (*s).trans = mix((*s).trans, hit.trans, fade); (*s).spec = mix((*s).spec, hit.spec, fade);
    return select(lay * (1.0 - fade), 1.0, top > -9.0);
}
fn rot2(p: vec2f, a: f32) -> vec2f { let c = cos(a); let s = sin(a); return vec2f(c * p.x - s * p.y, s * p.x + c * p.y); }

// Organs of the undergrowth, coloured from the table. aux: position on the organ, organ, size.
// Veins of an ivy leaf: five, from the stalk to the lobes.
fn palm(u: f32, v: f32, fp_uv: f32) -> f32 {
    let p = vec2f(abs(u) * 0.5, v - 0.03); var d = p.x;
    for (var i = 0u; i < 2u; i++) { let e = select(vec2f(0.83, 0.56), vec2f(0.99, 0.13), i == 1u); d = min(d, abs(p.x * e.y - p.y * e.x) + 0.02 * f32(i) + 0.05 * step(dot(p, e), 0.0)); }
    let side = abs(fract((v - abs(u) * 0.35) * 9.0) - 0.5) / 9.0 + 0.016;
    return max(1.0 - smoothstep(0.002, 0.013 + fp_uv, d), 0.40 * (1.0 - smoothstep(0.006, 0.022 + fp_uv, side))) * mix(1.0, 0.55, v);
}
// A camera, like an eye, takes part of the blue out of open shade.
const NEUTRAL = 0.42;
fn plant_surface(k: u32, r: vec4f, tint: vec4f, aux: vec4f, ng: vec3f, wp: vec3f, up: f32, fp: f32) -> Surf {
    let organ = u32(aux.z + 0.5); let c0 = HERB_COL[k * 4u]; let fresh = c0.rgb; let old = HERB_COL[k * 4u + 1u].rgb; let c2 = HERB_COL[k * 4u + 2u].rgb; let c3 = HERB_COL[k * 4u + 3u].rgb;
    let going = smoothstep(-0.18, 0.18, c0.w - tint.z); let vary = 0.76 + 0.48 * r.x; var c: vec3f; var tr = 0.0; var ro = 0.65; var n = ng; var occ = 0.45 + 0.55 * smoothstep(0.0, 0.16, up);
    switch organ {
        case 0u: { let cane = select(c3, vec3f(0.155, 0.088, 0.055), c3.x > 3.0 * c3.y); c = mix(fresh * 1.25, cane, 0.35 + 0.5 * going) * vary; // berries lend no colour to stems
            ro = 0.6; tr = 0.1; }
        case 1u: {
            let len = max(aux.w, 0.006); let near = 1.0 - smoothstep(0.02, 0.09, fp / len); let ve = veins(aux.x, aux.y, fp / len); let q2 = aux.xy * vec2f(3.0, 7.0) + r.xy * 60.0 + floor(wp.xz * 9.0);
            let blot = noise2(q2, 143u) + 0.5 * noise2(q2 * 3.1, 144u);
            // The tip and the margin turn first, the midrib last.
            let part_ = sat(going * 1.4 + 0.45 * (aux.y - 0.5) + 0.35 * abs(aux.x) - 0.35 + 0.35 * blot + 0.9 * (u01(hash2(vec2i(floor(wp.xz * 14.0)), 145u)) - 0.5) * going) * step(0.02, c0.w);
            // Each leaf of a plant has its own green; its length tells it from the others.
            let own = u01x4(hash_u(u32(aux.w * 4e4 + 0.5))); let ivy = c2.x == 0.1 && c2.y == 0.1; let hue = mix(vec3f(0.86, 0.95, 1.10), vec3f(1.20, 1.04, 0.80), own.x) * (0.74 + 0.52 * own.y);
            c = mix(fresh * vary * hue * (1.0 + 0.18 * blot), old * (0.8 + 0.4 * r.y), smoothstep(0.10, 0.95, part_));
            if (ivy) { let p5 = palm(aux.x, aux.y, fp / len); c = mix(c, vec3f(0.092, 0.122, 0.060), p5 * (0.22 + 0.36 * own.z) * near); c *= 1.0 - 0.14 * (1.0 - p5) * smoothstep(0.25, 0.0, abs(blot)) * near; }
            else { c = mix(c, c * 1.55 + vec3f(0.01, 0.012, 0.002), ve.x * 0.45 * near); }
            let bite = smoothstep(0.55, 0.62, noise2(q2 * 1.4, 146u)) * step(0.5, r.w); c = mix(c, vec3f(0.12, 0.070, 0.030), bite * 0.8 * near);
            let tt = normalize(cross(ng, vec3f(0.31, 0.77, 0.55))); n = normalize(ng + (tt * ve.y + cross(ng, tt) * ve.z) * 0.40 * near + 0.24 * near * noised(aux.xy * vec2f(1.7, 3.1) + own.zw * 40.0, 147u).yzx * vec3f(1.0, 0.3, 1.0)); tr = select(0.55, 0.22, ivy); ro = select(0.52 + 0.2 * going, 0.44, ivy);
        }
        case 2u: { c = c2 * (0.72 + 0.40 * aux.y) * (0.9 + 0.2 * r.x); tr = 0.5; ro = 0.6; }
        case 3u: { c = c3 * (0.75 + 0.5 * r.y) * (0.7 + 0.5 * aux.y); ro = 0.28; tr = 0.15; }
        case 4u: { return cap_surface(k, r, aux, ng, wp, c2, c3, fp); }
        case 5u: { let l = abs(fract(aux.x * 46.0) - 0.5) * 2.0; let v = vis(46.0 / 0.12, fp); c = mix(c3, c2, 0.15) * mix(0.72, 0.35 + 0.65 * smoothstep(0.1, 0.7, l), v); ro = 0.75; tr = 0.15; occ = 0.35 + 0.4 * aux.y; }
        case 6u: { let f = noise2(vec2f(aux.x * 34.0, aux.y * 7.0) + r.xy * 9.0, 171u) * vis(700.0, fp); c = mix(c3, c2 * 0.8 + c3 * 0.2, 0.25 * smoothstep(0.5, 0.0, aux.y)) * (0.86 + 0.22 * f + 0.2 * r.x); ro = 0.75; tr = 0.08; }
        case 7u: { let f = crease3(TURN * wp, 260.0, 0.0018, 4u, fp, 73u); let h = fbm3(wp, 42.0, 0.005, 4u, fp, 74u); n = bump(ng, h.xyz * 1.2 + f.xyz * TURN * 1.4); c = fresh * (0.55 + 0.75 * aux.y) * vary * (0.85 + 0.4 * noise2(wp.xz * 60.0, 172u)) * clamp(0.72 + 60.0 * h.w + 280.0 * f.w, 0.25, 1.7); c = mix(c, old, 0.35 * smoothstep(0.3, 0.8, tint.x)); ro = 0.85; tr = 0.35; occ = 0.55 + 0.45 * aux.y; }
        case 8u: { c = c3 * (0.8 + 0.35 * noise2(wp.xz * 220.0, 173u)); ro = 0.92; }
        case 9u: { c = mix(c3, old, 0.35) * (0.7 + 0.6 * r.y); ro = 0.8; tr = 0.2; }
        case 10u: { // polished shell, with the pale scar at its foot
            let str_ = noise2(vec2f(aux.x * 30.0, aux.y * 1.5) + r.xy * 7.0, 174u); c = c2 * vec3f(0.95, 1.30, 1.25) * (0.80 + 0.45 * str_) * (0.8 + 0.4 * r.x); c = mix(c, c3, smoothstep(0.24, 0.16, aux.y)); ro = mix(0.34, 0.6, smoothstep(0.24, 0.16, aux.y)); }
        case 11u: { c = mix(fresh, old, sat(going + 0.3 * r.y)) * (0.6 + 0.6 * aux.y); if (aux.w > 0.3) { c = old * 0.55; } ro = 0.75; tr = 0.1; }
        case 12u: { let b = abs(fract((aux.y - abs(aux.x) * 0.3) * 34.0) - 0.5); c = mix(c2, c3, step(0.5, fract(aux.y * 4.0 + 0.3)) * 0.7) * (0.75 + 0.5 * b); c = mix(c, vec3f(0.5, 0.45, 0.36), step(abs(aux.x), 0.05)); ro = 0.6; tr = 0.4; }
        case 13u: { c = c3 * (0.75 + 0.6 * noise2(wp.xz * 300.0, 175u)); ro = 0.42; }
        default: { // twigs, cones, flakes of bark
            let f = noise3d(wp * vec3f(130.0, 60.0, 130.0), 176u).w * vis(130.0, fp); c = c3 * (0.75 + 0.5 * r.z) * (1.0 + 0.5 * f); c = mix(c, vec3f(0.24, 0.25, 0.20), 0.45 * smoothstep(0.15, 0.4, noise3d(wp * 38.0, 177u).w) * vis(38.0, fp)); ro = 0.88; occ = 0.8; }
    }
    return Surf(c, ro, n, 0.0, vec3f(0.0), tr, occ, 0.035);
}
// Skin of a cap: aux.w is 0 smooth, 1 warty, 2 scaly, 3 zoned.
fn cap_surface(k: u32, r: vec4f, aux: vec4f, ng: vec3f, wp: vec3f, c2: vec3f, c3: vec3f, fp: f32) -> Surf {
    let a = aux.x * 2.0 * PI; let q = vec2f(cos(a), sin(a)) * (1.0 - aux.y); let m = noise2(q * 3.0 + r.xy * 40.0, 181u); let fine = noise2(q * 26.0 + r.zw * 30.0, 182u);
    var c = c2 * (0.78 + 0.3 * r.x) * (1.0 + 0.22 * m + 0.10 * fine) * mix(1.12, 0.9, aux.y); var ro = mix(0.55, 0.30, 0.6 * g.damp); let kind = u32(aux.w / 0.75);
    if (all(c2 < vec3f(0.02))) { let y = smoothstep(0.10, 0.22, noise2(vec2f(aux.y * 60.0, aux.x * 5.0) + r.xy * 20.0, 183u)); return Surf(mix(c2, c3, y), 0.16, ng, 0.0, vec3f(0.0), 0.0, 1.0, 0.05); }
    if (aux.w > 0.5 && aux.w < 1.5) { let w = cells(q * 7.0 + r.xy * 9.0, 184u, 0.9); let on = smoothstep(0.30, 0.22, w.d1) * step(u01(w.h), 0.75) * smoothstep(0.02, 0.2, 1.0 - aux.y + 0.3); c = mix(c, c3 * 0.95, on); ro = mix(ro, 0.8, on); }
    else if (aux.w >= 1.5 && aux.w < 2.6) { let w = cells(vec2f(aux.x * 26.0, aux.y * 7.0) + r.xy * 9.0, 185u, 0.9); let on = smoothstep(0.45, 0.25, w.d1) * smoothstep(0.0, 0.5, aux.y + 0.35 * u01(w.h)); c = mix(c3 * 0.95, c * 0.75, max(on, smoothstep(0.86, 0.95, aux.y))); ro = 0.85; }
    else if (aux.w >= 2.6) { let z = sin((1.0 - aux.y) * 34.0 + 2.0 * m); c *= 0.72 + 0.45 * smoothstep(-0.4, 0.5, z); c = mix(c, c3 * 1.4, smoothstep(0.10, 0.02, aux.y)); ro = 0.75; }
    // A crumb of leaf or soil sticks to most of them.
    let dirt = smoothstep(0.42, 0.55, noise2(q * 6.0 + r.zw * 50.0, 186u)); c = mix(c, vec3f(0.10, 0.07, 0.045), dirt * 0.7 * step(0.35, r.y));
    return Surf(c, ro, ng, 0.0, vec3f(0.0), 0.10, 1.0, 0.04);
}

// The same colours for the low preset, without the grain: a handful of noises.
fn soil_plain(wp: vec3f, ng: vec3f, m: Ground, fp: f32, dist: f32) -> Surf {
    let p = wp.xz; let a = noise2(p * 0.6, 21u); let b = noise2(p * 5.0, 22u) * vis(5.0, fp); let d = noise2(p * 31.0, 23u) * vis(31.0, fp);
    let tone = 0.5 * a + 0.3 * b;
    var c = mix(vec3f(0.150, 0.105, 0.066), vec3f(0.066, 0.046, 0.031), smoothstep(0.2, 0.8, m.canopy + 0.3 * tone)); if (m.use_ == 3u) { c = vec3f(0.110, 0.074, 0.046); }
    let on_path = 1.0 - smoothstep(-0.3, 0.7, m.path + 0.35 * b);
    c = mix(c, mix(vec3f(0.128, 0.098, 0.070), vec3f(0.255, 0.215, 0.155), smoothstep(0.2, 0.7, m.lime)) * mix(1.0, 0.72, m.mud), on_path * 0.88);
    let gravel = max(max(smoothstep(0.15, 0.6, m.alluv), 0.9 * m.scree), max(on_path * (0.12 + 0.95 * m.stony - 0.35 * m.mud), smoothstep(1.6, -0.5, m.water)));
    c = mix(c, mix(vec3f(0.190, 0.178, 0.160), vec3f(0.290, 0.247, 0.178), smoothstep(0.3, 0.7, m.lime)) * (0.9 + 1.2 * d), smoothstep(0.25, 0.75, gravel + 0.4 * b));
    c = mix(c, vec3f(0.17, 0.16, 0.145) * (1.0 + b + d), smoothstep(0.25, 0.55, m.rock + 0.25 * b));
    c *= (1.0 + 0.35 * tone + 0.7 * d) * (1.0 - 0.5 * sat(smoothstep(0.35, 0.95, m.moist) * 0.55 + 0.4 * g.wet + 0.5 * smoothstep(0.7, -0.1, m.water)));
    let gd = grass_density(p, m); let dry = dryness(p, m); let far = smoothstep(18.0, 95.0, dist * (1.0 + 2.2 * abs(dot(ng, normalize(wp - g.cam.xyz)))));
    c = mix(c, mix(vec3f(0.056, 0.104, 0.020), vec3f(0.150, 0.150, 0.046), dry * 0.75) * (1.0 + 0.3 * a + 0.5 * d), gd * mix(0.55, 0.96, far));
    var s = Surf(c, 0.92, ng, 0.0, vec3f(0.0), 0.25 * gd * far, 1.0, 0.03);
    leaf_floor(&s, wp, m, fp, ng); s.alb *= 1.0 + 0.8 * d;
    return s;
}
fn soil_surface(wp: vec3f, ng: vec3f, m: Ground, fp: f32, dist: f32) -> Surf {
    if (g.quality == 0u) { return soil_plain(wp, ng, m, fp, dist); }
    let p = wp.xz;
    let rl = ground_relief(p, m, fp * 1.5);
    // Steep little faces crumble: slopes level off, or low sun fills the ground with black holes.
    let sg = rl.yz * 0.9 / (1.0 + 1.6 * length(rl.yz)); let nn = normalize(ng - vec3f(sg.x, 0.0, sg.y));
    // Bare earth, darker where leaves rot into it.
    let tone = noise3d(wp * 0.6, 21u).w * 0.5 + noise3d(wp * 5.0, 22u).w * 0.3 * vis(5.0, fp);
    var c = mix(vec3f(0.112, 0.080, 0.052), vec3f(0.060, 0.043, 0.030), smoothstep(0.1, 0.6, m.canopy + 0.3 * tone));
    if (m.use_ == 3u) { c = vec3f(0.110, 0.074, 0.046); }
    c *= 1.0 + 0.35 * tone;
    var gr = vec3f(0.0);
    // Crumbs and grit down to the millimetre.
    let f = fbm3(wp, 42.0, 0.0065, 6u, fp, 23u);
    c *= 1.0 + 42.0 * f.w * vis(42.0, fp); gr += f.xyz * 1.0;
    let sand = grit(wp, fp, 26u); gr += sand.gr * 1.6;
    let on_path = 1.0 - smoothstep(-0.3, 0.7, m.path + 0.35 * noise2(p * 1.7, g.seed ^ 203u));
    // Trodden ground takes the colour of the bedrock: grey-brown over schist, pale over limestone.
    let bed = mix(vec3f(0.108, 0.084, 0.062), vec3f(0.225, 0.192, 0.142), smoothstep(0.2, 0.7, m.lime)) * mix(vec3f(1.0), vec3f(1.35, 1.32, 1.25), 0.7 * m.stony);
    c = mix(c, bed * (1.0 + 0.3 * tone) * mix(1.0, 0.72, m.mud), on_path * 0.88);
    // Sand, crumbs of humus and specks of quartz.
    c *= 1.0 + 0.75 * sand.tone; c = mix(c, vec3f(0.040, 0.028, 0.020), sat(-sand.inc) * 0.75); c = mix(c, vec3f(0.44, 0.39, 0.31), sat(sand.inc) * mix(0.25, 0.60, on_path));
    var s = Surf(c, 0.95, nn, 0.0, vec3f(0.0), 0.0, 1.0, 0.03);

    // Tilled ground breaks into clods, each with its own crumbly skin.
    let tilled = select(0.0, smoothstep(0.3, 1.0, m.path), m.use_ == 3u || m.use_ == 5u);
    if (tilled > 0.0 && vis(9.0, fp) > 0.0) {
        for (var i = 0u; i < 3u; i++) {
            let sz = array<f32, 3>(0.070, 0.026, 0.0095)[i]; let vv = vis(0.6 / sz, fp); if (vv <= 0.0) { continue; }
            let k = pack_stones(p + 0.012 * vec2f(noise2(p * 38.0, 91u), noise2(p * 38.0, 92u)) + f32(i) * 5.3, sz, fp, 93u + i * 5u);
            let on = tilled * vv * smoothstep(0.10, 0.45, noise2(p * 3.1 + f32(i) * 7.0, 97u + i) + 0.32);
            s.alb *= mix(1.0, 0.74 + 0.55 * k.tone, on * (1.0 - k.gap)); s.occ *= 1.0 - 0.22 * k.gap * on;
            gr += vec3f(k.gr.x, 0.0, k.gr.y) * 0.85 * on * (1.0 - 0.5 * k.gap);
        }
        let cr = fbm3(wp, 75.0, 0.0042, 5u, fp, 98u); let cz = crease3(TURN * wp, 52.0, 0.0050, 5u, fp, 99u); gr += (cr.xyz + cz.xyz * TURN) * tilled; s.alb *= 1.0 + (34.0 * cr.w + 12.0 * cz.w) * tilled;
    }

    // Gravel, sorted by where it comes from.
    // At the foot of a limestone face the slope is what fell from it, not a smooth skin of rock.
    let fell = smoothstep(0.40, 0.58, ng.y + 0.12 * noise2(p * 1.1, 46u)) * smoothstep(0.25, 0.45, m.lime);
    let gravel = max(max(smoothstep(0.15, 0.6, m.alluv), max(0.9 * m.scree, fell * smoothstep(0.1, 0.5, m.rock))), max(on_path * (0.12 + 0.95 * m.stony - 0.35 * m.mud), smoothstep(1.6, -0.5, m.water)));
    let paved = select(0.0, on_path, m.use_ == 7u);
    if (paved > 0.02) {
        let k = pack_stones(p, 0.17, fp, 33u);
        let sc = vec3f(0.27, 0.25, 0.22) * (0.65 + 0.7 * k.tone);
        let lf = fbm3(wp, 60.0, 0.002, 4u, fp, 34u);
        s.alb = mix(s.alb, mix(sc * (1.0 + 60.0 * lf.w), s.alb * 0.75, k.gap), paved);
        gr += (vec3f(k.gr.x, 0.0, k.gr.y) * 0.9 + lf.xyz) * paved * (1.0 - 0.6 * k.gap);
        s.rough = mix(s.rough, 0.62, paved * (1.0 - k.gap)); s.occ *= 1.0 - 0.45 * k.gap * paved;
    } else if (gravel > 0.02) {
        var h = 0.0;
        // Rubble under a face lies the other way round from river gravel: the large stones on top.
        let rubble = max(fell * m.rock, m.scree) > 0.5;
        for (var l = 0u; l < 3u; l++) {
            let i = select(l, 2u - l, rubble); let sz = select(array<f32, 3>(0.085, 0.027, 0.008)[i], array<f32, 3>(0.27, 0.12, 0.045)[i], rubble);
            let k = pack_stones(p + f32(i) * 3.7, sz, fp, 41u + i * 5u);
            let cover_ = smoothstep(0.25, 0.75, gravel + 0.5 * noise2(p * 1.3 + f32(i) * 9.0, 43u + i) - select(0.12, 0.42, rubble) * f32(2u - i));
            let hue = u01x4(hash_u(k.id + 1u));
            let sc = mix(mix(mix(vec3f(0.150, 0.145, 0.138), vec3f(0.235, 0.215, 0.185), hue.x), vec3f(0.225, 0.193, 0.142) * (0.7 + 0.6 * hue.x), smoothstep(0.3, 0.7, m.lime)), vec3f(0.165, 0.128, 0.098), step(0.8, hue.y)) * (0.62 + 0.76 * k.tone);
            let on = cover_ * (1.0 - k.gap);
            let chip = select(1.0, 1.0 + 26.0 * crease3(wp + f32(k.id & 255u), 30.0, 0.0050, 5u, fp, 48u).w, rubble); s.alb = mix(s.alb, sc * clamp(chip, 0.55, 1.4), on * 0.95); s.occ = mix(s.occ, 1.0 - select(0.55, 0.75, rubble) * k.gap, cover_ * 0.7);
            s.rough = mix(s.rough, 0.75, on);
            gr = mix(gr, vec3f(k.gr.x, 0.0, k.gr.y) * select(0.8, 1.5, rubble), cover_ * select(1.0, 1.0 - k.gap, rubble));
        }
    }
    s.n = bump(nn, gr * mix(0.62, 1.0, max(gravel, tilled)));
    if (m.rock > 0.02) {
        var rk: Surf; let rn = normalize(mix(nn, ng, 0.3)); if (m.lime > 0.5) { rk = mat_cliff(wp, rn, fp, m.moist); } else { rk = mat_rock(wp, rn, fp, m.moist); }
        let k = smoothstep(0.25, 0.55, m.rock + 6.0 * rl.x * 0.2 + 0.25 * noise2(p * 2.7, 45u)) * (1.0 - 0.8 * fell);
        s.alb = mix(s.alb, rk.alb, k); s.n = normalize(mix(s.n, rk.n, k)); s.rough = mix(s.rough, rk.rough, k); s.occ = mix(s.occ, rk.occ, k);
    }
    // Damp earth is darker and a little shiny; puddles sit in the ruts.
    let damp = smoothstep(0.35, 0.95, m.moist) * 0.55 + 0.4 * g.wet + 0.5 * smoothstep(0.7, -0.1, m.water);
    s.alb *= 1.0 - 0.5 * sat(damp); s.rough = mix(s.rough, 0.45, sat(damp) * 0.6);
    // Mud is smooth and shines; water stands in the lowest ruts for days.
    let slick = on_path * smoothstep(0.25, 0.75, m.mud); s.rough = mix(s.rough, 0.34, slick * 0.8); s.alb *= 1.0 - 0.30 * slick;
    let full = 0.052 - 0.040 * smoothstep(0.35, 0.85, m.mud + 0.30 * noise2(p * 0.31, 51u)) - 0.03 * g.wet;
    let puddle = smoothstep(0.0, 0.006, -rl.x - 0.03 - full) * on_path * smoothstep(0.30, 0.50, max(m.mud, g.wet)) * smoothstep(0.90, 0.975, ng.y);
    s.n = normalize(mix(s.n, vec3f(0.0, 1.0, 0.0), puddle)); s.rough = mix(s.rough, 0.04, puddle); s.alb *= 1.0 - 0.6 * puddle;

    // Moss and dead thatch between the blades, then turf as blades become too small to draw.
    let gd = grass_density(p, m); let dry = dryness(p, m);
    let thatch = smoothstep(-0.1, 0.5, noise2(p * 9.0, 47u) + 0.6 * noise2(p * 60.0, 48u) * vis(60.0, fp)) * gd * 0.6;
    s.alb = mix(s.alb, mix(vec3f(0.055, 0.075, 0.018), vec3f(0.17, 0.135, 0.065), 0.35 + 0.6 * dry), thatch);
    // Seen from above, blades hide the ground sooner than at a grazing angle.
    let far = smoothstep(18.0, 95.0, dist * (1.0 + 2.2 * abs(dot(ng, normalize(wp - g.cam.xyz)))));
    var turf = mix(vec3f(0.056, 0.104, 0.020), vec3f(0.150, 0.150, 0.046), dry * 0.75);
    turf *= 1.0 + 0.30 * noise2(p * 0.9, 49u) * vis(0.9, fp) + 0.2 * noise2(p * 0.17, 50u);
    if (m.use_ == 2u) { turf = vec3f(0.33, 0.24, 0.085) * (1.0 + 0.18 * noise2(p * 0.5, 49u)); s.alb = mix(s.alb, turf, smoothstep(6.0, 60.0, dist) * smoothstep(0.4, 1.0, m.path)); }
    if (m.use_ == 6u) { turf = mix(turf, vec3f(0.16, 0.155, 0.055), 0.45); }
    s.alb = mix(s.alb, turf, gd * mix(0.35, 0.96, far));
    s.trans = 0.25 * gd * far;
    s.n = normalize(mix(s.n, ng, 0.75 * far * gd));
    overgrow(&s, wp, ng, m.moist - 0.25, sat(0.25 + m.rock + 0.5 * m.canopy - on_path), fp);
    duff(&s, wp, ng, m, fp, sat((1.0 - on_path) * (1.0 - tilled) * (1.0 - 0.85 * gravel) * (1.0 - 0.8 * gd) * (1.0 - m.rock)));
    leaf_floor(&s, wp, m, fp, ng);
    return s;
}

// Wings, feathers and shells. aux: position on the organ, organ, size.
fn fauna_surface(kind: u32, seed: u32, n: vec3f, a: vec4f) -> Surf {
    let r = u01x4(hash_u(seed)); let h = u01x4(seed); var c = vec3f(0.02); var ro = 0.5; var tr = 0.0;
    if (kind == 0u) {
        if (a.z > 0.5) {
            c = array<vec3f, 5>(vec3f(0.70, 0.24, 0.03), vec3f(0.75, 0.75, 0.68), vec3f(0.14, 0.28, 0.62), vec3f(0.78, 0.62, 0.08), vec3f(0.33, 0.12, 0.05))[u32(r.x * 4.99)];
            let d = max(length((a.xy - vec2f(0.46, 0.70)) / vec2f(0.54, 0.29)) * step(0.49, a.y), length((a.xy - vec2f(0.34, 0.28)) / vec2f(0.42, 0.29)) * step(a.y, 0.49));
            c = mix(c, vec3f(0.03, 0.022, 0.018), smoothstep(0.76, 0.84, d)); c = mix(c, vec3f(0.6), step(length(vec2f(fract(atan2(a.y - 0.5, a.x) * 5.0) - 0.5, (d - 0.91) * 7.0)), 0.25));
            let e = length(a.xy - vec2f(0.62, 0.72)); c = mix(c, vec3f(0.02), smoothstep(0.085, 0.07, e)); c = mix(c, vec3f(0.45, 0.55, 0.8), smoothstep(0.035, 0.025, e));
            c *= 0.85 + 0.15 * sin(a.y * 80.0 + a.x * 20.0); tr = 0.5; ro = 0.7;
        } else { c = vec3f(0.06, 0.045, 0.035); ro = 0.9; }
    } else if (kind == 1u) {
        if (a.z > 0.5) { c = vec3f(0.35, 0.34, 0.30); tr = 0.7; ro = 0.2; } else { c = mix(vec3f(0.03, 0.02, 0.01), vec3f(0.55, 0.32, 0.05), step(0.5, fract(a.y * 5.0)) * step(a.y, 0.62)); c = mix(c, vec3f(0.36, 0.22, 0.07), smoothstep(0.55, 0.65, a.y) * (1.0 - smoothstep(0.82, 0.9, a.y))); ro = 0.8; }
    } else if (kind == 2u) {
        let hy = h.y; c = vec3f(0.022, 0.012, 0.008); ro = 0.25;
        if (hy > 0.80) { c = mix(vec3f(0.012, 0.030, 0.026), vec3f(0.030, 0.014, 0.034), sat(n.x * 0.5 + 0.5)); ro = 0.16; }
        else if (hy > 0.62 && a.z < 0.5) { // ladybird
            c = vec3f(0.48, 0.03, 0.012); let q = vec2f((a.x - PI * 0.5) * 1.1, a.y * 3.2 - 1.3);
            for (var i = 0; i < 4; i++) { let o = array<vec2f, 4>(vec2f(0.0, 0.95), vec2f(0.75, 0.35), vec2f(0.45, -0.45), vec2f(1.0, -0.2))[i]; if (length(vec2f(abs(q.x), q.y) - o) < 0.22) { c = vec3f(0.012); } }
            if (a.y > 0.78) { c = vec3f(0.015); } ro = 0.15;
        }
        if (abs(a.x - PI * 0.5) < 0.05 && a.z < 0.5) { c *= 0.3; }
    } else if (h.y > 0.66) { c = vec3f(0.014, 0.014, 0.018); ro = 0.4; }
    else { c = mix(vec3f(0.55, 0.50, 0.42), vec3f(0.018, 0.024, 0.055), smoothstep(-0.25, 0.05, n.y)); ro = 0.4; }
    return Surf(c, ro, n, 0.0, vec3f(0.0), tr, 1.0, 0.04);
}

fn part_surface(p: Part, wp: vec3f, ng: vec3f, fp: f32, moist: f32, inside: f32, idx: u32) -> Surf {
    let o = part_pose(p); let q = o.q; let lp = quat_inv_rot(q, wp - o.c);
    let mat = (p.shape_mat >> 8u) & 0xffu; let r = u01x4(hash_u(p.seed ^ 0x51edu));
    let tint = f32((p.shape_mat >> 16u) & 0xffu) / 255.0;
    var axis = 1u; if (p.hx > p.hy && p.hx > p.hz) { axis = 0u; } else if (p.hz > p.hy) { axis = 2u; }
    let expo = 1.0 - inside;
    var s: Surf;
    switch mat {
        case 0u: { let own = mix(vec3f(0.285, 0.228, 0.158), vec3f(0.170, 0.150, 0.126), tint) * mix(vec3f(1.0), vec3f(1.15, 0.92, 0.72), 0.6 * smoothstep(0.55, 1.0, r.w)); s = mat_stone(lp, ng, p.seed, mix(mix(vec3f(0.36, 0.33, 0.275), vec3f(0.27, 0.25, 0.225), tint), own, expo), fp); overgrow(&s, wp, ng, moist, expo, fp); }
        case 1u: { s = mat_rock(wp + r.xyz * 3.0, ng, fp, moist); s.alb *= vec3f(0.86, 0.85, 0.80); overgrow(&s, wp, ng, moist + 0.24, 1.0, fp); }
        case 2u: { // mortar and render, patched and stained
            let a = fbm3(wp, 1.1, 0.5, 5u, fp, 101u); let b = fbm3(wp, 45.0, 0.0022, 5u, fp, 102u);
            let k = smoothstep(0.1, 0.35, a.w);
            var c = mix(vec3f(0.42, 0.37, 0.29), vec3f(0.60, 0.55, 0.455), tint) * mix(vec3f(1.0), vec3f(0.74, 0.66, 0.54), expo) * (1.0 + 0.25 * a.w + 40.0 * b.w * 0.6);
            c = mix(c, c * vec3f(0.80, 0.74, 0.66), k * 0.6);
            // Lime with river sand in it: pale and dark grains, pinholes, hair cracks.
            let gt = grit(wp, fp, 103u); c *= 1.0 + 0.45 * gt.tone; c = mix(c, vec3f(0.17, 0.145, 0.115), sat(-gt.inc) * 0.65); c = mix(c, vec3f(0.62, 0.55, 0.42), sat(gt.inc) * 0.45);
            let cr = noise3d(wp * 3.1, 104u); let ck = (1.0 - smoothstep(0.0, 0.0007 + fp, abs(cr.w) / (length(cr.xyz) * 3.1 + 0.3))) * smoothstep(0.0, 0.4, a.w) * vis(80.0, fp); c *= 1.0 - 0.55 * ck;
            s = Surf(c, 0.94, bump(ng, b.xyz * 1.6 + a.xyz * 0.006 + gt.gr * 1.3), 0.0, vec3f(0.0), 0.0, 1.0, 0.03);
            overgrow(&s, wp, ng, moist - 0.25, expo * 0.8, fp);
        }
        case 3u: { s = mat_wood(lp, ng, q, axis, p.seed, vec3f(0.36, 0.265, 0.175), 0.85, fp); overgrow(&s, wp, ng, moist - 0.12, expo * 0.7, fp); }
        case 4u: { s = mat_wood(lp, ng, q, axis, p.seed, mix(vec3f(0.30, 0.175, 0.085), vec3f(0.16, 0.085, 0.040), tint), 0.15, fp); s.rough = 0.42 + 0.2 * r.x; }
        case 5u: { // bark on logs and posts
            let ph = atan2(lp.z, lp.x); let wide = clamp(p.hx * 1.6, 0.02, 0.3); let v = select(vec3f(cos(ph) * wide, lp.y * 0.35, sin(ph) * wide) + r.xyz * 9.0, wp, abs(p.p1 - 0.001) < 0.0005);
            let b = fbm3(v, 14.0, 0.014, 6u, fp * 1.5, 105u);
            var c = mix(vec3f(0.115, 0.092, 0.068), vec3f(0.285, 0.245, 0.195), sat(0.5 + 50.0 * b.w)) * (0.8 + 0.5 * r.x);
            c = mix(c, vec3f(0.150, 0.108, 0.074) * (0.7 + 0.7 * r.y) * (1.0 + 18.0 * b.w), 0.7 * smoothstep(0.13, 0.08, p.hx));
            if ((p.shape_mat & 0xffu) == 1u && abs(p.p1 - 0.001) > 0.0005 && abs(lp.y) > p.hy * 0.999) { // sawn end: rings and checks
                let q = length(lp.xz) + 0.004 * noise2(lp.xz * 30.0 + r.xy * 9.0, 178u); let ring = fract(q / 0.0045); let ck = noise2(vec2f(ph * 3.2 + r.y * 40.0, q * 3.0), 163u);
                c = mix(vec3f(0.25, 0.175, 0.105), vec3f(0.150, 0.125, 0.100), r.z) * (1.0 - 0.35 * smoothstep(0.4, 0.95, ring) * vis(220.0, fp)) * (1.0 - 0.5 * (1.0 - smoothstep(0.0, 0.05, abs(ck))) * smoothstep(0.2, 0.9, q / p.hx));
            }
            s = Surf(c, 0.95, bump(ng, b.xyz * 0.8), 0.0, vec3f(0.0), 0.0, sat(0.7 + 40.0 * b.w), 0.03); overgrow(&s, wp, ng, moist, expo, fp);
        }
        case 6u: { // terracotta, fired unevenly
            let a = fbm3(lp + r.xyz * 11.0, 7.0, 0.5, 4u, fp, 107u); let b = fbm3(lp + r.xyz * 5.0, 70.0, 0.0016, 5u, fp, 108u);
            var c = mix(vec3f(0.215, 0.108, 0.066), vec3f(0.285, 0.172, 0.112), r.x) * (0.70 + 0.5 * r.y);
            c = mix(c, vec3f(0.120, 0.082, 0.064), smoothstep(0.60, 0.92, r.z) * 0.8) * (1.0 + 0.35 * a.w + 50.0 * b.w);
            // A century of soot, algae and crusts, in patches that run over many tiles.
            let old = fbm3(wp, 1.3, 0.5, 6u, fp, 110u).w; c = mix(c, vec3f(0.098, 0.090, 0.074), expo * 0.85 * smoothstep(-0.22, 0.30, old + 0.25 * (r.w - 0.5)));
            let gt = grit(lp + r.xyz, fp, 106u); c *= 1.0 + 0.4 * gt.tone + 0.25 * gt.inc;
            s = Surf(c, 0.88, bump(ng, b.xyz + gt.gr * 0.7), 0.0, vec3f(0.0), 0.0, 1.0, 0.035); overgrow(&s, wp, ng, moist + 0.06, 1.0, fp);
        }
        case 7u: { // slate
            let b = fbm3(vec3f(lp.x, lp.y * 9.0, lp.z), 16.0, 0.0034, 6u, fp, 109u);
            let c = mix(mix(vec3f(0.070, 0.072, 0.076), vec3f(0.125, 0.118, 0.108), r.x), mix(vec3f(0.086, 0.081, 0.074), vec3f(0.148, 0.128, 0.104), r.x), expo) * (0.70 + 0.5 * r.y) * (1.0 + 40.0 * b.w);
            s = Surf(c, 0.80, bump(ng, b.xyz), 0.0, vec3f(0.0), 0.0, 1.0, 0.035); overgrow(&s, wp, ng, moist + 0.04, 1.0, fp);
        }
        case 8u: { s = mat_metal(lp + r.xyz, ng, vec3f(0.20, 0.19, 0.18), 0.30 + 0.35 * expo * r.x, fp); }
        case 9u: { // old window glass
            let w = fbm3(wp, 5.0, 0.0035, 2u, fp, 111u);
            let lit = step(0.45, r.y) * g.night * tint;
            s = Surf(vec3f(0.012, 0.016, 0.016), 0.05, bump(ng, w.xyz), 0.0, vec3f(1.0, 0.55, 0.20) * 1.1 * lit, 0.0, 1.0, 0.06);
        }
        case 10u: { s = mat_cloth(lp, ng, q, array<vec3f, 4>(vec3f(0.42, 0.09, 0.07), vec3f(0.55, 0.50, 0.40), vec3f(0.10, 0.16, 0.28), vec3f(0.30, 0.32, 0.20))[u32(tint * 3.99)], fp); }
        case 11u: { // straw
            let v = vec3f(lp.x * 90.0, lp.y * 130.0, lp.z * 12.0); let n1 = noise3d(v + r.xyz * 9.0, 113u); let n2 = noise3d(v.zyx * 1.3, 114u); let k = vis(90.0, fp);
            let c = mix(vec3f(0.42, 0.31, 0.12), vec3f(0.330, 0.262, 0.130), expo) * (0.8 + 0.35 * r.x) * (1.0 + 0.45 * (n1.w + n2.w) * k);
            s = Surf(c, 0.9, bump(ng, quat_rot(q, (n1.xyz + n2.zyx) * 0.35 * k)), 0.0, vec3f(0.0), 0.15, sat(0.8 + 0.3 * n1.w * k), 0.03);
        }
        case 12u: { // glazed earthenware
            let a = fbm3(lp + r.xyz * 3.0, 12.0, 0.5, 4u, fp, 115u);
            let glaze = smoothstep(-0.15, -0.05, lp.y / max(p.hy, 0.01) + 0.25 * noise2(vec2f(atan2(lp.z, lp.x) * 3.0, r.x * 50.0), 4u));
            let gc = array<vec3f, 4>(vec3f(0.36, 0.20, 0.06), vec3f(0.12, 0.17, 0.10), vec3f(0.55, 0.50, 0.40), vec3f(0.10, 0.14, 0.24))[u32(tint * 3.99)];
            s = Surf(mix(vec3f(0.40, 0.21, 0.12), gc, glaze) * (1.0 + 0.3 * a.w), mix(0.85, 0.16, glaze), ng, 0.0, vec3f(0.0), 0.0, 1.0, 0.045);
        }
        case 13u: { s = mat_metal(lp + r.xyz, ng, vec3f(0.72, 0.38, 0.20), 0.05, fp); s.rough = 0.30; }
        case 14u: { // embers and flame tongues
            let n1 = noise3d(wp * 22.0 + vec3f(0.0, -g.time * 1.2, 0.0), 117u).w;
            s = Surf(vec3f(0.03), 0.9, ng, 0.0, vec3f(5.0, 1.35, 0.22) * sat(0.45 + 0.8 * n1) * mix(0.8, 3.0, tint), 0.0, 1.0, 0.03);
        }
        case 15u: { let on = 0.35 + 0.65 * max(g.night, inside); s = Surf(vec3f(0.6, 0.5, 0.35), 0.5, ng, 0.0, vec3f(3.6, 1.9, 0.62) * on * tint, 0.0, 1.0, 0.04); }
        case 16u: { let b = fbm3(lp, 60.0, 0.0016, 4u, fp, 119u); s = Surf(mix(vec3f(0.17, 0.075, 0.035), vec3f(0.07, 0.04, 0.025), tint) * (1.0 + 90.0 * b.w), 0.55, bump(ng, b.xyz), 0.0, vec3f(0.0), 0.0, 1.0, 0.04); }
        case 17u: { // books: leather boards, paper edges
            let edge = step(0.9, abs(lp.x) / p.hx) + step(0.92, abs(lp.y) / p.hy);
            let c = array<vec3f, 4>(vec3f(0.24, 0.04, 0.03), vec3f(0.05, 0.10, 0.06), vec3f(0.05, 0.06, 0.15), vec3f(0.20, 0.12, 0.05))[u32(r.x * 3.99)];
            let band = step(0.80, fract(lp.y * 24.0)); let page = step(0.5, edge) * step(ng.y, 2.0);
            s = Surf(mix(c * (1.0 + 0.5 * band), vec3f(0.60, 0.53, 0.38) * (0.85 + 0.15 * sin(lp.z * 4000.0) * vis(700.0, fp)), page * step(lp.x, 0.0)), 0.6, ng, 0.0, vec3f(0.0), 0.0, 1.0, 0.04);
        }
        case 18u: { // fruit, bread, vegetables
            let a = fbm3(lp + r.xyz, 40.0, 0.5, 4u, fp, 121u);
            let c = array<vec3f, 4>(vec3f(0.42, 0.045, 0.030), vec3f(0.36, 0.40, 0.06), vec3f(0.48, 0.26, 0.09), vec3f(0.55, 0.20, 0.03))[u32(tint * 3.99)];
            s = Surf(c * (0.8 + 0.4 * r.x) * (1.0 + 0.35 * a.w), 0.42, ng, 0.0, vec3f(0.0), 0.05, 1.0, 0.04);
        }
        case 19u: { // painted wood, flaking
            let w = mat_wood(lp, ng, q, axis, p.seed, vec3f(0.235, 0.150, 0.085), 0.8, fp);
            let k = smoothstep(-0.05, 0.02, fbm3(wp, 7.0, 0.5, 6u, fp, 123u).w - 0.16);
            let c = array<vec3f, 4>(vec3f(0.10, 0.18, 0.21), vec3f(0.11, 0.19, 0.11), vec3f(0.30, 0.075, 0.05), vec3f(0.40, 0.38, 0.32))[u32(tint * 3.99)];
            var pl = lp; if (axis == 0u) { pl = lp.yxz; } else if (axis == 2u) { pl = lp.xzy; }
            // Brush strokes along the plank, checks that follow the grain, chalky fading.
            let bv = vis(380.0, fp); let st = noise3d(vec3f(pl.x * 380.0, pl.y * 5.0, pl.z * 380.0) + r.xyz * 7.0, 124u);
            let cv = vis(110.0, fp); let ch = noise3d(vec3f(pl.x * 75.0, pl.y * 3.2, pl.z * 75.0) + r.zxy * 5.0, 126u);
            let check = (1.0 - smoothstep(0.0, 0.05 + 75.0 * fp, abs(ch.w))) * smoothstep(-0.1, 0.4, ch.x) * cv;
            let chalk = fbm3(wp, 3.0, 0.5, 4u, fp, 129u).w; let rim = 4.0 * k * (1.0 - k) * vis(120.0, fp);
            var pc = c * (0.9 + 0.2 * r.x) * (1.0 + 0.16 * st.w * bv + 0.22 * chalk); pc = mix(pc, vec3f(lum(pc)) * 1.25, 0.18 + 0.2 * chalk);
            pc *= 1.0 - 0.62 * check - 0.35 * rim;
            var gl = vec3f(st.x, st.y * 0.013, st.z) * 0.13 * bv + vec3f(ch.x, 0.0, ch.z) * 0.35 * check; if (axis == 0u) { gl = gl.yxz; } else if (axis == 2u) { gl = gl.xzy; }
            s = w; s.alb = mix(pc, w.alb, k); s.rough = mix(0.62, w.rough, k); s.n = normalize(mix(bump(ng, quat_rot(q, gl)), w.n, k));
        }
        case 22u: { // schist: splits in leaves, grey-brown, stained by iron
            // Split faces are dull and uneven; the leaves only show as short steps, here and there.
            let o1 = lp + r.xyz * 9.0; let rel = crease3(TURN * o1, 11.0, 0.0075, 6u, fp, 191u); let st = fbm3(o1, 6.0, 0.5, 5u, fp, 192u); let gt = grit(o1, fp, 193u);
            let lay = noise3d(vec3f(o1.x * 13.0, o1.y * 95.0 + 5.0 * st.w, o1.z * 13.0), 198u); let lv = vis(70.0, fp) * smoothstep(0.05, 0.5, st.w + 0.5 * r.z - 0.1);
            let blue = mix(vec3f(0.098, 0.104, 0.108), vec3f(0.158, 0.146, 0.126), smoothstep(0.2, 0.8, tint));
            var c = mix(blue, vec3f(0.175, 0.118, 0.070), smoothstep(0.80, 1.0, r.w) * 0.7) * (0.62 + 0.80 * r.x) * (1.0 + 0.40 * st.w) * (1.0 + 13.0 * rel.w) * (1.0 + 0.35 * gt.tone);
            // Iron stains from the joints, pale crusts of lichen, a few eyes of quartz.
            c = mix(c, vec3f(0.215, 0.120, 0.056), smoothstep(0.28, 0.62, st.w + 0.45 * (r.y - 0.5)) * 0.55); c = mix(c, vec3f(0.36, 0.35, 0.325), sat(gt.inc) * 0.28);
            c *= 1.0 - 0.30 * lv * smoothstep(0.05, 0.4, lay.w);
            s = Surf(c, 0.74, bump(ng, quat_rot(q, transpose(TURN) * rel.xyz * 1.2 + vec3f(lay.x * 0.02, lay.y * 0.16, lay.z * 0.02) * lv) + gt.gr), 0.0, vec3f(0.0), 0.0, sat(1.0 + 16.0 * rel.w), 0.045); overgrow(&s, wp, ng, moist + 0.10, 1.0, fp);
        }
        case 23u: { // limestone: pale, pitted, greyed by lichens
            let a = fbm3(lp + r.xyz * 9.0, 6.0, 0.014, 7u, fp, 194u); let gt = grit(lp + r.xyz * 3.0, fp, 195u); let pt = noise3d(TURN * (lp + r.xyz) * 62.0, 196u); let pit = smoothstep(0.32, 0.58, pt.w) * vis(62.0, fp);
            var c = mix(mix(vec3f(0.330, 0.272, 0.188), vec3f(0.245, 0.218, 0.172), tint), vec3f(0.300, 0.205, 0.118), 0.55 * smoothstep(0.62, 1.0, r.y)) * (0.60 + 0.62 * r.x) * (1.0 + 16.0 * a.w) * (1.0 + 0.28 * gt.tone) * (1.0 - 0.35 * pit);
            c = mix(c, vec3f(0.142, 0.130, 0.108), 0.70 * smoothstep(-0.05, 0.40, noise3d(wp * 2.1, 197u).w + 0.25 * ng.y));
            s = Surf(c, 0.88, bump(ng, a.xyz + pt.xyz * TURN * 0.6 * pit + gt.gr), 0.0, vec3f(0.0), 0.0, sat(1.0 + 8.0 * a.w), 0.04); overgrow(&s, wp, ng, moist - 0.05, 1.0, fp);
        }
        case 34u: { s = mat_cliff(wp, ng, fp, moist); s.alb *= 0.80 + 0.42 * r.x; overgrow(&s, wp, ng, moist - 0.12, 0.9, fp); }
        case 24u: { // flat paint, enamel, plastic: dirty, faded, chipped at the rim
            let c = array<vec3f, 8>(vec3f(0.62, 0.61, 0.57), vec3f(0.42, 0.045, 0.030), vec3f(0.60, 0.40, 0.045), vec3f(0.055, 0.13, 0.27), vec3f(0.055, 0.125, 0.060), vec3f(0.018, 0.018, 0.019), vec3f(0.55, 0.49, 0.36), vec3f(0.60, 0.20, 0.030))[u32(tint * 7.99)];
            let d = fbm3(wp, 6.0, 0.5, 5u, fp, 201u).w; let f = fbm3(wp, 60.0, 0.5, 4u, fp, 202u).w;
            s = Surf(mix(c * (1.0 + 0.18 * d), vec3f(0.135, 0.120, 0.085), sat(0.07 + 0.30 * smoothstep(0.15, 0.6, d + 0.45 * f)) * 0.75), 0.48 + 0.25 * sat(d + 0.4), ng, 0.0, vec3f(0.0), 0.0, 1.0, 0.04); overgrow(&s, wp, ng, moist - 0.22, 0.7, fp);
        }
        case 25u: { s = mat_metal(lp + r.xyz, ng, vec3f(0.13, 0.115, 0.10), 0.95, fp); }
        case 26u: { s = mat_metal(lp + r.xyz, ng, vec3f(0.42, 0.43, 0.43), 0.14, fp); s.metal *= 0.6; s.rough = max(s.rough, 0.5); }
        case 27u: { let b = fbm3(lp + r.xyz, 45.0, 0.006, 5u, fp, 203u); s = Surf(vec3f(0.018, 0.017, 0.017) * (1.0 + 60.0 * b.w), 0.55, bump(ng, b.xyz * 1.5), 0.0, vec3f(0.0), 0.0, 1.0, 0.045); }
        case 28u: { // sheet metal that was painted once
            let m0 = mat_metal(lp + r.xyz, ng, vec3f(0.16, 0.15, 0.14), 0.95, fp); let k = smoothstep(-0.08, 0.05, fbm3(wp, 3.2, 0.5, 7u, fp, 204u).w - 0.10 + 0.25 * smoothstep(0.6, 0.0, wp.y - o.c.y + 0.3));
            let c = array<vec3f, 4>(vec3f(0.30, 0.32, 0.30), vec3f(0.25, 0.29, 0.26), vec3f(0.10, 0.17, 0.27), vec3f(0.56, 0.55, 0.50))[u32(tint * 3.99)];
            s = m0; s.alb = mix(c * (0.85 + 0.3 * r.x), m0.alb, k); s.rough = mix(0.45, m0.rough, k); s.metal = 0.0; overgrow(&s, wp, ng, moist + 0.02, 1.0, fp);
        }
        case 29u: { s = Surf(vec3f(0.018, 0.042, 0.020), 0.10, ng, 0.0, vec3f(0.0), 0.35, 1.0, 0.045); s.alb = mix(s.alb, vec3f(0.12, 0.10, 0.07), 0.5 * smoothstep(0.0, 0.5, noise3d(wp * 21.0, 205u).w + 0.3 * ng.y)); }
        case 30u: { let st = noise3d(vec3f(lp.x * 330.0, lp.y * 40.0, lp.z * 330.0) + r.xyz * 9.0, 206u).w * vis(330.0, fp); s = Surf(mix(vec3f(0.115, 0.038, 0.016), vec3f(0.33, 0.24, 0.14), smoothstep(-0.5, -0.75, lp.y / p.hy)) * (0.75 + 0.5 * r.x) * (1.0 + 0.3 * st), 0.26, ng, 0.0, vec3f(0.0), 0.0, 1.0, 0.045); }
        case 31u: { let gt = grit(wp, fp, 207u); let b = fbm3(wp, 5.0, 0.02, 6u, fp, 208u); s = Surf(vec3f(0.37, 0.30, 0.20) * (1.0 + 0.5 * gt.tone) * (1.0 + 7.0 * b.w), 0.95, bump(ng, b.xyz + gt.gr), 0.0, vec3f(0.0), 0.0, 1.0, 0.03); }
        case 32u: { let b = fbm3(wp, 8.0, 0.016, 7u, fp, 209u); s = Surf(vec3f(0.085, 0.064, 0.045) * (1.0 + 14.0 * b.w), 0.55, bump(ng, b.xyz), 0.0, vec3f(0.0), 0.0, sat(0.85 + 14.0 * b.w), 0.04); }
        case 33u: { let b = fbm3(vec3f(lp.x, lp.y * 0.2, lp.z) + r.xyz, 120.0, 0.0012, 4u, fp, 210u); s = Surf(vec3f(0.30, 0.235, 0.155) * (1.0 + 160.0 * b.w), 0.6, bump(ng, b.xyz * 2.0), 0.0, vec3f(0.0), 0.0, 1.0, 0.04); }
        case 21u: { // still water in a basin
            let w = noised(wp.xz * 9.0 + g.time * vec2f(0.9, 0.6), 127u).yz + noised(wp.xz * 23.0 - g.time * vec2f(1.3, 0.8), 128u).yz;
            s = Surf(vec3f(0.02, 0.035, 0.03), 0.04, normalize(ng + vec3f(w.x, 0.0, w.y) * 0.05), 0.0, vec3f(0.0), 0.0, 1.0, 0.03);
        }
        default: { s = Surf(vec3f(0.09, 0.062, 0.04), 0.95, bump(ng, fbm3(wp, 20.0, 0.012, 6u, fp, 125u).xyz), 0.0, vec3f(0.0), 0.0, 1.0, 0.03); }
    }
    // Rain and spray darken whatever drinks water.
    let wet = g.wet * expo * smoothstep(-0.3, 0.6, ng.y + 0.3);
    s.alb *= 1.0 - 0.35 * wet * (1.0 - s.metal); s.rough = mix(s.rough, 0.25, wet * 0.6);
    // Walls darken near the ground, where splash and hands reach.
    return s;
}

fn droplets(s: ptr<function, Surf>, uv: vec2f, fp: f32, wet: f32) {
    let v = vis(1.0 / 0.004, fp); if (v <= 0.0 || wet < 0.05) { return; }
    let c = cells(uv / 0.007, 501u, 0.9); let r = 0.10 + 0.24 * u01(hash_u(c.h));
    if (c.d1 < r && u01(c.h) < wet) {
        (*s).n = normalize((*s).n + vec3f(c.dir.x, 0.0, c.dir.y) / r * 0.9); (*s).rough = 0.03; (*s).spec = 0.05; (*s).alb *= 0.8;
    }
}

// The resolve runs three times with a different constant. Each variant keeps only its own
// materials, so each one compiles quickly and needs few registers.
override GROUP: u32 = 0u; // 0 sky and ground, 1 parts, 2 plants and pebbles
fn group_of(kind: u32) -> u32 {
    if (kind == K_PART) { return 1u; }
    if (kind == K_NONE || kind == K_TERRAIN || kind == K_FAR) { return 0u; }
    return 2u;
}
struct Out { @location(0) hdr: vec4f }
@fragment fn fs(@builtin(position) fc: vec4f) -> Out {
    let px = vec2i(fc.xy); let z = textureLoad(t_depth, px, 0);
    let id = textureLoad(t_id, px, 0).x; let kind = select(id >> 28u, K_NONE, z <= 0.0); let low = id & 0xfffffffu;
    if (group_of(kind) != GROUP) { discard; }
    let far_p = unproject(fc.xy, 1e-5); let vdir = normalize(far_p);
    if (GROUP == 0u && z <= 0.0) { return Out(vec4f(sky_full(vdir, 6u) + sun_disc(vdir) + g.sky_side * 0.30 * rain(vdir, 1e4), 1.0)); }
    let rel = unproject(fc.xy, z); let wp = rel + g.cam; let dist = length(rel); let v = -rel / dist;
    let ng = normalize(textureLoad(t_n, px, 0).xyz * 2.0 - 1.0);
    let aux = textureLoad(t_aux, px, 0);
    // The low preset drops the finest octave of every material.
    let fp = dist * g.pix / sqrt(max(abs(dot(ng, v)), 0.06)) * select(1.0, 1.7, g.quality == 0u) * select(1.0, 0.45, g.sky_dir.w > 0.5); // stills add up jittered frames and can hold finer detail
    // Step off the surface first: both faces of a wall then land on their own side.
    let ip = wp + ng * 0.22; let iuv = world_uv(ip.xz);
    let roof = textureSampleLevel(t_indoor, s_lin, iuv, 0.0);
    let inside = smoothstep(0.35, 0.65, roof.x) * step(ip.y, roof.y);
    let ma = map_at(wp.xz, 0u);
    let hg = terrain_h_fast(wp.xz);
    var s: Surf; var sky_vis = 1.0; var contact_len = 0.10;
    switch kind {
        case K_TERRAIN: { if (GROUP == 0u) {
            let m = ground_at(wp.xz);
            s = soil_surface(wp, ng, m, fp, dist);
        } }
        case K_FAR: { if (GROUP == 0u) {
            let sl = 1.0 - ng.y; let n1 = noise2(wp.xz * 0.011, 5u) + 0.5 * noise2(wp.xz * 0.03, 6u);
            let wood = smoothstep(-0.25, 0.15, n1 + 1.6 * sl); let tr = cells(wp.xz / 7.0, 7u, 1.0);
            var c = mix(mix(vec3f(0.075, 0.100, 0.026), vec3f(0.140, 0.135, 0.050), sat(0.5 + n1)), vec3f(0.024, 0.046, 0.017) * (0.7 + 0.6 * u01(tr.h)), wood);
            let bare = smoothstep(0.22, 0.32, sl + 0.05 * n1 + 0.06 * noise2(wp.xz * 0.09, 8u));
            c = mix(c, vec3f(0.175, 0.165, 0.145) * (1.0 + 0.4 * noise2(vec2f(wp.x * 0.02, wp.y * 0.16), 9u)), bare);
            s = Surf(c, 0.95, normalize(ng + vec3f(tr.dir.x, 0.0, tr.dir.y) * 0.45 * wood * (1.0 - bare)), 0.0, vec3f(0.0), 0.1, 1.0 - 0.45 * wood * (1.0 - bare) * smoothstep(0.3, 0.7, tr.d1), 0.02);
        } }
        case K_PART: { if (GROUP == 1u) {
            let mat = (parts[low].shape_mat >> 8u) & 255u; let rock = mat == 1u || mat == 22u || mat == 23u; var shade = 0.0;
            if (rock && g.quality > 1u) { shade = sat(map_at(wp.xz, 1u).z * 2.0); }
            s = part_surface(parts[low], wp, ng, fp, ma.z + 0.35 * exp(-max(wp.y - hg, 0.0) * 1.4) - 0.1 + 0.16 * shade, inside, low);
            // Under trees stone is black with algae, leaf stains and runs, never bare.
            if (shade > 0.0) { let st = fbm3(wp * vec3f(1.0, 0.45, 1.0), 3.1, 0.5, 6u, fp, 172u).w; s.alb = mix(s.alb, s.alb * vec3f(0.46, 0.45, 0.38), shade * smoothstep(-0.45, 0.25, st)); }
        } }
        case K_WOOD: { if (GROUP == 2u) {
            if (((low >> 20u) & 0xffu) >= 40u) { // coat: fine hair over the painted colour
                let sp = ((low >> 20u) & 0xffu) - 40u; let curl = select(1.0, 0.0, sp >= 8u && sp <= 10u); let small = select(1.0, 3.0, sp >= 5u && sp <= 7u);
                let h1 = fbm3(wp * vec3f(1.0, mix(1.0, 0.35, curl), 1.0), mix(38.0, 120.0, curl) * small, mix(0.0085, 0.0022, curl) / small, 6u, fp, 171u); let fur = smoothstep(0.35, 0.8, aux.w);
                s = Surf(max(aux.xyz, vec3f(0.006)) * (1.0 + fur * mix(28.0, 110.0, curl) * small * h1.w), aux.w, bump(ng, h1.xyz * fur), 0.0, vec3f(0.0), 0.0, sat(1.0 + fur * 30.0 * h1.w), 0.04); break;
            }
            let whole = u32(aux.w + 0.5); let tissue = whole >> 9u;
            let aux = vec4f(aux.x + f32((whole & 511u) >> 3u) - 8.0, (aux.y + f32(whole & 7u)) * 0.125, aux.z, max(wp.y - hg, 0.0));
            let sp = (low >> 20u) & 0xffu; let r = u01x4(hash_u(low & 0xfffffu));
            if (tissue == 0u) {
                s = bark_surface(sp, r, aux, ng, fp);
                // The year's twig of a conifer is as green as its needles.
                if (W_LOOK[sp].w > 0.5) { s.alb = mix(W_GREEN[sp] * 1.15, s.alb, smoothstep(0.0013, 0.0034, aux.z)); }
                if ((low & 0x80000u) != 0u && g.quality > 0u) { peeled(&s, r, aux, ng, fp); }
                // Within arm's reach bark is all crumbs, cracks and dust.
                if (g.quality > 1u && fp < 0.0025) {
                    let near = 1.0 - smoothstep(0.0010, 0.0025, fp); let q = wp * 1.0 + r.xyz * 3.0;
                    let cr = crease3(q, 75.0, 0.0050, 6u, fp, 198u); let gt = grit(q, fp, 199u);
                    s.alb *= mix(1.0, clamp(1.0 + 95.0 * cr.w, 0.40, 1.45) * (1.0 + 0.5 * gt.tone), near); s.n = normalize(mix(s.n, bump(s.n, cr.xyz * 1.5 + gt.gr * 1.3), near)); s.occ *= mix(1.0, sat(0.95 + 60.0 * cr.w), near);
                }
                let old = smoothstep(0.012, 0.07, aux.z);
                // Splashed soil, dust and humus stain whatever touches the ground.
                let foot = exp(-max(wp.y - hg, 0.0) * 11.0) * (0.75 + 0.5 * noise2(wp.xz * 40.0 + wp.y * 31.0, 168u)); s.alb = mix(s.alb, vec3f(0.085, 0.062, 0.042), 0.70 * foot); s.occ *= 1.0 - 0.35 * foot;
                // Leaves drift against a trunk and between its roots, higher here than there.
                if ((low & 0x80000u) == 0u && g.quality > 0u && aux.z > 0.03) {
                    let up = wp.y - hg - 0.030 - 0.085 * smoothstep(-0.35, 0.55, noise3d(wp * 3.1, 171u).w) - 0.05 * noise3d(wp * 17.0, 172u).w - 0.05 * smoothstep(0.3, 0.9, ng.y);
                    if (up < 0.0) { let m = ground_at(wp.xz); var o = s; o.alb = mix(s.alb, vec3f(0.060, 0.043, 0.030), 0.75); leaf_floor(&o, wp, m, fp, ng); let on = smoothstep(0.0, 0.006 + fp, -up) * smoothstep(0.02, 0.15, leaf_cover(wp.xz, m));
                        s.alb = mix(s.alb, o.alb, on); s.n = normalize(mix(s.n, o.n, on)); s.rough = mix(s.rough, o.rough, on); s.occ = mix(s.occ, o.occ, on); }
                }
                // What lies on the ground catches leaves and crumbs like the ground does.
                if ((low & 0x80000u) != 0u && ng.y > 0.45 && g.quality > 0u) { let m = ground_at(wp.xz); var o = s; o.alb = mix(s.alb, vec3f(0.070, 0.050, 0.035), 0.6); leaf_floor(&o, wp + vec3f(7.0, 3.0, 7.0), m, fp, ng); let on = smoothstep(0.76, 0.79, ng.y + 0.35 * noise2(wp.xz * 5.0, 169u) + 0.2 * noise2(wp.xz * 19.0, 170u)); s.alb = mix(s.alb, o.alb, on * mix(0.55, 0.95, 1.0 - smoothstep(0.004, 0.02, fp))); s.n = normalize(mix(s.n, o.n, on)); s.rough = mix(s.rough, o.rough, on); }
                let id = low & 0x7ffffu; let lies = (low & 0x80000u) != 0u; let moss = moss_on(wp, ng, select(aux.w, 0.35, lies), id); overgrow(&s, wp, ng, moss * 1.60 - 0.78 + 0.3 * (ma.z - 0.5) + 0.42 * noise3d(wp * 4.3, 173u).w, old * smoothstep(0.012, 0.045, wp.y - hg), fp);
            } else if (tissue == 1u) { // broken or sawn wood: rings, rays, checks, rot from the middle
                let q = aux.x; let a = fract(aux.y) * 2.0 * PI; let pp = vec3f(cos(a) * q, 0.0, sin(a) * q);
                let w = 0.010 * noise3d(pp * 9.0 + r.xyz * 9.0, 161u).w; let ring = fract((q + w) / 0.0045); let torn = f32((low & 0x80000u) != 0u);
                // Torn fibres have sides: their grain lives in space, not on the flat of a cut.
                let gp = mix(pp + r.xyz * 5.0, wp, torn); let b = fbm3(gp, 60.0, 0.0030, 6u, fp, 162u);
                var c = mix(vec3f(0.27, 0.185, 0.105), vec3f(0.17, 0.115, 0.070), r.x) * (1.0 - 0.35 * smoothstep(0.4, 0.95, ring) * vis(220.0, fp)) * (1.0 + 60.0 * b.w);
                let ck = noise2(vec2f(a * 3.2 + r.y * 40.0, q * 3.0), 163u); c *= 1.0 - 0.6 * (1.0 - smoothstep(0.0, 0.05, abs(ck))) * smoothstep(0.2, 0.9, q / max(aux.z, 0.01));
                c = mix(c, vec3f(0.12, 0.10, 0.085), 0.55 * r.z);
                // A snapped log is torn, grey with rain and rotten from the heart.
                let tear = fbm3(gp, 26.0, 0.012, 5u, fp, 167u); let heart = smoothstep(0.75, 0.25, q / max(aux.z, 0.01) + 25.0 * tear.w);
                c = mix(c, mix(vec3f(0.115, 0.096, 0.074) * (1.0 + 45.0 * tear.w), vec3f(0.050, 0.032, 0.018), 0.85 * heart), torn); let sliver = crease3(gp, 95.0, 0.0040, 5u, fp, 217u); c *= mix(1.0, clamp(1.0 + 110.0 * sliver.w, 0.35, 1.5), torn);
                s = Surf(c, 0.92, bump(ng, b.xyz * 1.6 + (tear.xyz * 2.5 + sliver.xyz * 1.4) * torn), 0.0, vec3f(0.0), 0.0, 1.0, 0.03);
                overgrow(&s, wp, ng, ma.z + 0.05, 1.0, fp);
            } else { // earth held by torn roots
                let b = fbm3(wp, 14.0, 0.016, 8u, fp, 164u); let gt = grit(wp, fp, 165u);
                let cr = crease3(TURN * wp, 17.0, 0.016, 6u, fp, 166u); let st = cells(wp.zy * 13.0 + wp.x * 7.0 + 0.35 * vec2f(noise2(wp.zy * 40.0, 169u), noise2(wp.yz * 40.0, 170u)), 167u, 1.0); let stone = smoothstep(0.30, 0.20, st.d1 + 0.25 * u01(st.h * 5u)) * step(u01(st.h), 0.13);
                var c = mix(vec3f(0.060, 0.043, 0.030), vec3f(0.135, 0.100, 0.066), sat(0.5 + 13.0 * b.w)) * clamp(1.0 + 42.0 * cr.w, 0.3, 1.5) * (1.0 + 0.7 * gt.tone); c = mix(c, vec3f(0.135, 0.122, 0.105) * (0.7 + 0.6 * u01(st.h * 7u)), stone * 0.8);
                s = Surf(c, 0.96, bump(ng, b.xyz + gt.gr * 1.4 + cr.xyz), 0.0, vec3f(0.0), 0.0, sat(0.8 + 20.0 * b.w), 0.03);
            }
        } }
        case K_LEAF: { if (GROUP == 2u) {
            let sp = (low >> 20u) & 0xffu; let r = u01x4(hash_u(low & 0x3fffu));
            if (sp >= 64u) { s = fauna_surface(sp - 64u, low & 0xfffffu, ng, aux); break; }
            var c = foliage_colour(sp, low, r); var n = ng; let size = max(aux.w, 0.004); let form = W_LEAF[sp]; let turn = f32((low >> 14u) & 63u) / 63.0; var occ = 1.0; var ro = 0.50; var tr = 0.62;
            if (form.z != 6.0) {
                let near = 1.0 - smoothstep(0.035, 0.16, fp / size); let ve = veins_n(aux.x, aux.y, fp / size, vein_pairs(sp)); let blotch = noise2(aux.xy * vec2f(4.0, 8.0) + r.xy * 30.0, 141u);
                c = mix(c, c * 1.55 + vec3f(0.015, 0.02, 0.004), ve.x * 0.60 * near) * (1.0 + 0.34 * blotch * near) * (1.0 + 0.30 * noise2(aux.xy * vec2f(13.0, 24.0) + r.zx * 50.0, 143u) * near);
                // Autumn starts at the edge and between the veins; green lasts along them.
                let edge = smoothstep(0.35, 0.95, abs(aux.x) + 0.35 * aux.y) + 0.5 * blotch - 0.6 * ve.x; let going = smoothstep(0.15, 0.5, turn) * smoothstep(0.95, 0.6, turn);
                c = mix(c, mix(W_GOLD[sp], W_RUST[sp], smoothstep(0.6, 1.0, edge)), going * smoothstep(0.35, 0.9, edge) * 0.75 * near);
                let spot = smoothstep(0.50, 0.60, noise2(aux.xy * vec2f(9.0, 17.0) + r.zw * 90.0, 142u) + 0.12 * turn) * step(0.45, r.w); c = mix(c, vec3f(0.085, 0.045, 0.020), spot * 0.75 * near);
                // No two leaves alike, no leaf of one tone: paler along the rib, duller at the foot, one half in the shade of the other.
                c *= (0.72 + 0.56 * r.x) * (0.80 + 0.30 * aux.y) * (1.0 + 0.16 * sign(aux.x) * (r.y - 0.5) * 2.0) * (1.0 + 0.25 * (1.0 - smoothstep(0.0, 0.16, abs(aux.x))));
                let t = normalize(cross(ng, vec3f(0.31, 0.77, 0.55))); n = normalize(ng + (t * ve.y + cross(ng, t) * ve.z) * 0.62 * near + 0.22 * near * noised(aux.xy * vec2f(3.0, 6.0) + r.xy * 30.0, 144u).yzx * vec3f(1.0, 0.3, 1.0));
                if (sp == 11u || sp == 12u) { ro = 0.42; tr = 0.15; } else { ro = 0.46 + 0.25 * turn; }
            } else { c *= 0.75 + 0.5 * aux.y; ro = 0.55; tr = 0.30; }
            // A distant crown drawn on one card shades itself like the real one.
            if (aux.w < 0.0045 && form.z != 6.0) { c *= mix(0.42, 0.85, aux.z); tr = 0.40; ro = 1.0; }
            // Leaves turn every way within one pixel: the farther, the duller.
            ro = mix(ro, 0.95, smoothstep(0.03, 0.35, fp / size));
            s = Surf(c, ro, n, 0.0, vec3f(0.0), tr, mix(0.62, 1.0, aux.z), 0.025);
            droplets(&s, vec2f(aux.x * form.y * 0.5, aux.y) * size, fp, max(g.wet, 0.12 * g.damp));
        } }
        case K_BLADE: { if (GROUP == 2u) {
            let c0 = cover[low]; let t = unpack4x8unorm(c0.tint); let r = u01x4(hash_u(c0.seed ^ 77u));
            var c = mix(vec3f(0.058, 0.088, 0.026), vec3f(0.112, 0.132, 0.045), r.x);
            // Dry blades: the fallen ones, some at random, and the ends of many others.
            let down = smoothstep(0.80, 0.90, u01x4(hash_u(c0.seed)).w + 0.12 * t.x); let dead = max(smoothstep(0.35, 1.1, t.x + 0.55 * (r.y - 0.4)), max(0.85 * down, step(0.86, r.w)));
            c = mix(c, mix(vec3f(0.26, 0.205, 0.115), vec3f(0.155, 0.118, 0.072), r.z), max(dead, 0.8 * smoothstep(1.05 - 0.6 * r.w, 1.15 - 0.45 * r.w, aux.y)));
            if ((c0.kind & 255u) == 1u) { c = vec3f(0.40, 0.285, 0.105) * (0.8 + 0.4 * r.x); }
            c *= 0.62 + 0.62 * aux.y;
            let rib = abs(fract(aux.x * 3.0) - 0.5) * vis(900.0, fp); c *= 1.0 + 0.35 * rib;
            c = mix(c, c * vec3f(1.5, 1.1, 0.7), smoothstep(0.8, 1.0, aux.y) * r.z);
            s = Surf(c, 0.48, ng, 0.0, vec3f(0.0), 0.55, mix(0.30, 1.0, smoothstep(0.0, 0.7, aux.y)), 0.035);
            droplets(&s, vec2f(aux.x * 0.004, aux.y * aux.z), fp, max(g.wet, g.fog * 150.0)); contact_len = 0.06;
        } }
        case K_PLANT: { if (GROUP == 2u) {
            let c0 = cover[low]; let r = u01x4(hash_u(c0.seed ^ 77u)); s = plant_surface(c0.kind >> 8u, r, unpack4x8unorm(c0.tint), aux, ng, wp, wp.y - c0.y, fp);
            if (s.trans > 0.3) { s.spec = 0.022; s.rough = mix(max(s.rough, 0.56), 0.95, smoothstep(0.02, 0.25, fp / max(aux.w, 0.01))); }
            // Dew beads on leaves; moss drinks it and caps are only slick.
            if (u32(aux.z + 0.5) == 1u) { droplets(&s, wp.xz, fp, max(max(g.wet, 0.25 * g.damp), g.fog * 200.0)); }
        } }
        case K_LITTER: { if (GROUP == 2u) {
            let c0 = cover[low]; let r = u01x4(hash_u(c0.seed ^ 77u)); let sp = c0.kind >> 8u;
            let t0 = unpack4x8unorm(c0.tint); s = fallen_leaf(sp, r, aux.xy, ng, fp / max(aux.w, 0.02), t0.y); s.occ = fallen_deep(t0.x); fallen_back(&s, aux.z, r);
        } }
        case K_PEBBLE: { if (GROUP == 2u) {
            let c0 = cover[low]; let r = u01x4(hash_u(c0.seed ^ 77u));
            let b = mix(mix(vec3f(0.125, 0.118, 0.105), vec3f(0.215, 0.195, 0.165), r.x), vec3f(0.120, 0.090, 0.070), step(0.7, r.y));
            s = mat_stone(wp - vec3f(c0.x, c0.y, c0.z), ng, c0.seed, b, fp); if (r.z > 0.88) { s.alb = mix(s.alb, vec3f(0.40, 0.38, 0.34), smoothstep(0.6, 0.9, sin((wp.y - c0.y) * 260.0 + r.w * 9.0) * vis(60.0, fp))); }
            let wet = smoothstep(0.65, 1.0, unpack4x8unorm(c0.tint).y) + g.wet; s.alb *= 1.0 - 0.4 * sat(wet); s.rough = mix(s.rough, 0.25, sat(wet)); contact_len = 0.05;
        } }
        default: { s = Surf(vec3f(1.0, 0.0, 1.0), 1.0, ng, 0.0, vec3f(0.0), 0.0, 1.0, 0.04); }
    }
    s.alb = clamp(s.alb, vec3f(0.004), vec3f(0.9));
    if (g.sky_dir.w > 1.5) { s = Surf(vec3f(0.25), 1.0, ng, 0.0, vec3f(0.0), 0.0, 1.0, 0.0); }

    let nl = dot(s.n, g.sun); var sh = 0.0;
    let leafy = s.trans > 0.0;
    if (g.sun_col.x + g.sun_col.y > 1e-4 && (nl > 0.0 || leafy)) {
        sh = cloud_shadow(wp);
        if (kind != K_FAR) { sh *= shadow_at(rel, ng * select(sign(dot(ng, v)), sign(dot(ng, g.sun)), kind == K_LITTER), fc.xy); }
        sh *= relief_shadow(rel);
        if (sh > 0.01 && dist < 14.0 && g.quality > 0u) { sh *= mix(contact(rel + ng * select(1.0, sign(dot(ng, g.sun)), kind == K_LITTER) * (0.005 + dist * g.pix * 1.5), g.sun, fc.xy, contact_len), 1.0, smoothstep(8.0, 14.0, dist)); }
    }
    let near_ = ao_at(fc.xy, z); let ao = near_.x * s.occ;
    // Indoors the sky only enters through openings, which are listed as portal lights.
    let indoor = mix(1.0, 0.035, inside); sky_vis *= indoor;
    let f0 = mix(vec3f(s.spec), s.alb, s.metal); let dif = s.alb * (1.0 - s.metal);
    var c = s.emit;
    c += g.sun_col * sh * (dif / PI * sat(nl) + min(ggx(s.n, v, g.sun, s.rough, f0), vec3f(select(1e3, 0.055, leafy))));
    if (leafy) { c += g.sun_col * sh * dif * vec3f(1.25, 1.35, 0.55) / PI * s.trans * sat(-nl * 0.8 + 0.2) * (1.0 + 2.0 * pow(sat(-dot(v, g.sun)), 5.0)); }
    // Coloured multi-bounce keeps occluded corners from going grey.
    let mb = max(vec3f(ao), pow(vec3f(ao), 1.0 / (1.0 + 1.6 * dif)));
    let under = select(1.0, crowns_open(wp, s.n, hg), kind != K_FAR);
    if (g.sky_dir.w > 0.5 && kind != K_FAR) {
        // Stills add up one direction of the sky per frame, with its own shadows down to the leaf
        // that lies on another, and the light that the ground, trunks and crowns send back.
        let d = g.sky_dir.xyz; let side = ng * sign(dot(ng, v)); var open = mix(sky_open(rel, side, fc.xy), 1.0, inside);
        // The narrow shadow of whatever stands or lies close by, toward that direction.
        var close_ = 1.0; let shade = 1.0 - under;
        if ((open > 0.01 || shade > 0.05) && dist < 30.0) { let c0 = contact(rel + side * (0.004 + dist * g.pix * 1.5), d, fc.xy, 0.10 + 0.02 * dist); let c1 = contact(rel + side * (0.01 + dist * g.pix * 2.0), d, fc.xy, 0.6 + 0.04 * dist); close_ = mix((min(c0, c1) - 0.25) / 0.75, 1.0, smoothstep(18.0, 30.0, dist)); }
        open *= close_;
        // Under the crowns the light has met leaves on its way, and lost most of its blue.
        let sieve = mix(vec3f(1.0), vec3f(1.05, 1.02, 0.76), sat(shade * 1.9));
        let blue = (sky_clear(d) * 0.75 + g.sky_side * 0.25) * 2.0; let sky = mix(blue, vec3f(lum(blue)), NEUTRAL) * sieve; let nd = dot(s.n, d);
        c += dif * sky * open * indoor * mix(1.0, s.occ, 0.55) * (sat(nd) + s.trans * vec3f(1.1, 1.2, 0.5) * sat(-nd * 0.8 + 0.1));
        c += 1.15 * dif * near_.yzw * mix(1.0, s.occ, 0.5) * (1.0 + 0.8 * s.trans);
        // Crowns glow with the sun and the sky they strain: warm, from above and from the sunny side,
        // and shut out of every hollow.
        let glow = (g.sun_col * max(g.sun.y, 0.0) * 0.0125 + g.sky_up * 0.050) * vec3f(1.06, 1.0, 0.82) * sat(shade * 1.1);
        c += dif * glow * (0.36 + 0.64 * near_.x) * mix(0.62, 1.0, close_) * mix(1.0, s.occ, 0.5) * 1.06 * max(0.58 + 0.50 * max(nd, 0.0) + 0.32 * s.n.y + 0.30 * dot(s.n.xz, normalize(g.sun.xz)), 0.34) * indoor * (1.0 + 0.8 * s.trans);
    } else {
        sky_vis *= under;
        let amb = ambient(s.n); c += dif * mix(amb, vec3f(lum(amb)), NEUTRAL) * mix(vec3f(1.0), vec3f(1.03, 1.05, 0.84), sat((1.0 - under) * 1.9)) * sky_vis * mb;
        if (leafy) { c += dif * ambient(-s.n) * s.trans * 0.5 * sky_vis * ao; }
        c += dif * (1.0 - under) * (g.sky_up * 0.07 + g.sun_col * max(g.sun.y, 0.0) * 0.008) * vec3f(1.05, 1.0, 0.84) * indoor * mb;
    }
    let rd = reflect(-v, s.n); let fr = f0 + (max(vec3f(1.0 - s.rough), f0) - f0) * pow(1.0 - sat(dot(s.n, v)), 5.0);
    let env = mix(mix(sky_clear(normalize(rd + vec3f(0.0, 0.02, 0.0))), ambient(rd), smoothstep(0.1, 0.6, s.rough)), g.sky_ground, smoothstep(0.05, -0.15, rd.y));
    // Rough and leafy things seen at a low angle mirror their neighbours, not the sky.
    let veil = select(1.0, 0.24, kind == K_WOOD || kind == K_LEAF || kind == K_PLANT || kind == K_LITTER || kind == K_BLADE || kind == K_TERRAIN && s.rough > 0.2);
    // A shiny nut or cap sees its own hand's breadth of forest floor.
    let own = select(vec3f(1.0), 0.35 * (vec3f(0.4) + 4.0 * s.alb), kind == K_PLANT);
    c += env * own * mix(vec3f(1.0), vec3f(1.0, 1.02, 0.60), sat((1.0 - under) * 1.6)) * fr * veil * indoor * mix(0.15, 1.0, under) * ao * (1.0 - 0.6 * s.rough);
    for (var i = 0u; i < g.nlights; i++) {
        let l = g.lights[i]; let d = l.pos - rel; let d2 = dot(d, d);
        if (d2 > l.radius * l.radius) { continue; }
        // Portals, hearths and candles light their own room; walls keep it from the grass outside.
        if (abs(l.kind) > 0.5 && inside < 0.5) { continue; }
        let ld = d / sqrt(d2); let fall = pow(sat(1.0 - pow(d2 / (l.radius * l.radius), 2.0)), 2.0) / (d2 + 0.25);
        if (l.kind > 0.5) {
            // Cosine emitter, plus what the room bounces around.
            let face = sat(-dot(ld, vec3f(cos(l.kind - 1.0), 0.0, sin(l.kind - 1.0))));
            c += l.col * ao * dif / PI * (fall * face * sat(dot(s.n, ld) * 0.85 + 0.15) + 0.045 * sat(1.0 - d2 / (l.radius * l.radius)));
            c += l.col * ao * fall * face * ggx(s.n, v, ld, max(s.rough, 0.3), f0) * 0.5;
            continue;
        }
        c += l.col * fall * ao * (dif / PI * sat(dot(s.n, ld)) + ggx(s.n, v, ld, max(s.rough, 0.2), f0));
    }
    let mist = g.quality > 2u && g.sun_col.x > 1e-3 && inside < 0.5 && kind != K_FAR;
    var lit = 1.0; if (mist) { lit = shafts(rel, fc.xy); }
    // Mist under the crowns only glows with the light that reaches it.
    var gloom = 0.0;
    if (g.quality > 0u && inside < 0.5) {
        for (var i = 0; i < 3; i++) { let q = wp - rel * (1.0 - min(1.0, 50.0 / dist) * (0.15 + 0.35 * f32(i))); let m1 = map_at(q.xz, 1u).z;
            gloom += m1 * (1.0 - smoothstep(0.5, 1.1, (q.y - terrain_hg(q.xz).x) / max(map_at(q.xz, 4u).w * 40.0, 2.0))) / 3.0; }
    }
    let veil_ = apply_fog(vec3f(0.0), rel, lit * (1.0 - 0.5 * gloom)); c = apply_fog(c, rel, 0.0) - apply_fog(vec3f(0.0), rel, 0.0) + veil_ * (1.0 - 0.50 * gloom) + g.sky_side * 0.30 * rain(-v, dist);
    return Out(vec4f(max(c, vec3f(0.0)), 1.0));
}
