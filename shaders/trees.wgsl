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
    // Library trees are bent a little so that no two look cut from one mould.
    let r = u01x4(hash_u(t.seed)) * 2.0 - 1.0;
    var q = p * vec3f(t.wide, t.scale, t.wide);
    let e = t.pad * q.y;
    // Wider one way than the other, and never by the same amount.
    q *= vec3f(1.0 + 0.16 * r.x * t.pad, 1.0, 1.0 - 0.16 * r.x * t.pad);
    q += vec3f(sin(q.y * 0.55 + r.z * 9.0), 0.0, sin(q.y * 0.47 + r.w * 9.0)) * 0.022 * e;
    q = rot_y(q, t.yaw);
    q += vec3f(t.lean.x, 0.0, t.lean.y) * max(q.y, 0.0) * (1.0 - t.lying);
    // No trunk is straight: a slow sweep, and a foot that slid downhill before it stood up.
    // `Tree::axis` in world.rs follows the same curve.
    let y = max(q.y, 0.0) * (1.0 - t.lying); let a = f32(t.seed & 1023u) / 1023.0 * 6.2832; let b = f32((t.seed >> 10u) & 1023u) / 1023.0 * 6.2832;
    let c = f32((t.seed >> 20u) & 1023u) / 1023.0; let k = 3.7 / max(t.tall, 1.0); let amp = 0.011 * t.tall * (0.4 + 2.2 * c * c);
    let sweep = vec2f(sin(y * k + a) - sin(a), sin(y * k * 0.83 + b) - sin(b)) * amp - t.slope * (0.18 + 0.30 * c) * (1.0 - exp(-y / 0.7));
    q += vec3f(sweep.x, 0.0, sweep.y);
    // Roots and the lowest twigs lie on the slope.
    q.y += dot(t.slope, q.xz) * mix(exp(-max(q.y - 0.15, 0.0) / 0.70), 1.0, t.lying);
    return q;
}

@vertex fn vs_wood(@builtin(instance_index) ii: u32, @location(0) p: vec3f, @location(1) n: vec2f,
                   @location(2) uvrw: vec4f, @location(3) sp: vec2u) -> VOut {
    let t = trees[ii];
    let nn = oct_dec(n);
    let radius = uvrw.z;
    if (sp.x >= 40u) { // an animal: the four numbers are its colour and its gloss
        let q = vec3f(t.x, t.y, t.z) - g.cam + tree_point(t, p);
        return VOut(view.vp * vec4f(q, 1.0), rot_y(nn, t.yaw), uvrw, (K_WOOD << 28u) | (sp.x << 20u) | (t.seed & 0xfffffu));
    }
    let base = vec3f(t.x, t.y, t.z) - g.cam;
    // Twigs thinner than a fraction of a pixel fold onto their axis.
    let px = size_px(radius * t.wide, base + vec3f(0.0, p.y, 0.0));
    let keep = select(1.0, smoothstep(0.10, 0.22, px), radius < 0.05);
    let fat = max(1.0, 0.35 / max(px, 0.02)) ;
    // No trunk is turned on a lathe: swellings, hollows and a foot that spreads, different on each tree.
    var lump = 0.0; var ln = nn;
    if (g.quality > 0u && (radius > 0.03 && uvrw.y < 2.0 && t.lying < 0.5 || radius > 0.05 && uvrw.y < 2.0)) {
        let o = p * vec3f(1.0, 0.42, 1.0) / (0.10 + radius) + vec3f(f32(t.seed & 1023u), 0.0, f32((t.seed >> 10u) & 1023u)) * 0.37;
        let a = noise3d(o * 0.55, 211u); let b = noise3d(o * 1.5, 212u);
        // Only the stem swells at the foot: the roots that leave it stay thin.
        let foot = select(0.0, exp(-max(p.y, 0.0) / (0.10 + 1.3 * radius)), t.lying < 0.5) * smoothstep(2.6, 1.5, length(p.xz) / radius);
        // Dead wood sinks, splits and swells more unevenly than living trunks.
        let rot = 1.0 + 0.9 * t.lying; lump = rot * (0.12 * a.w + 0.06 * b.w) - 0.015 + foot * (0.30 + 0.55 * max(a.w, 0.0));
        let gd = (a.xyz * 0.55 * 0.12 + b.xyz * 1.5 * 0.06) * vec3f(1.0, 0.42, 1.0) / (0.10 + radius) * radius; ln = normalize(nn - (gd - nn * dot(gd, nn)));
    }
    // Cushions of moss stand a centimetre or two off the bark.
    var pad = 0.0;
    if (g.quality > 1u && radius > 0.035 && uvrw.y < 2.0 && p.y < 7.0 && length(base) < 40.0) {
        let w = vec3f(t.x, t.y, t.z) + rot_y(p, t.yaw); let on = moss_on(w, rot_y(nn, t.yaw), select(max(p.y, 0.0), 0.35, t.lying > 0.5), t.seed & 0x7ffffu);
        pad = on * (0.010 + 0.012 * sat(0.5 + 1.4 * noise3d(w * 13.0, 233u).w)) * min(radius / 0.08, 1.0);
    }
    var q = tree_point(t, p + nn * (radius * (keep * min(fat, 2.5) - 1.0 + lump) + pad));
    q += sway(vec3f(t.x, t.y, t.z) + q, q.y, f32(t.seed & 255u) / 255.0, uvrw.w) * (1.0 - t.lying);
    let rel = base + q;
    // The top bit of the seed tells dead trees from living ones.
    let id = (K_WOOD << 28u) | (sp.x << 20u) | (t.seed & 0x7ffffu) | select(0u, 0x80000u, t.lod < 0.5);
    return VOut(view.vp * vec4f(rel, 1.0), rot_y(ln, t.yaw), vec4f(uvrw.xy, radius * t.wide * (1.0 + max(lump, 0.0)), p.y * t.scale), id);
}
// Sixteen bits hold the place along a stem to a centimetre at ten metres. Whole metres, eighths
// of a turn and the tissue travel together as one integer, what is left over in x and y. The
// height above the ground is found again from the position.
fn along_split(uv: vec4f, id: u32) -> vec4f {
    if (((id >> 20u) & 0xffu) >= 40u) { return uv; }
    let x = uv.x + 8.0; let y = fract(uv.y) * 8.0;
    return vec4f(fract(x), fract(y), uv.z, floor(x) * 8.0 + floor(y) + 512.0 * floor(uv.y * 0.5 + 0.001));
}
@fragment fn fs_wood(v: VOut) -> GOut {
    if (v.uv.z < 0.03 && in_lens(v.pos, v.id)) { discard; } // twigs go with their leaves, trunks stay
    return gout(v.n, along_split(v.uv, v.id), v.id); }

fn oct_dec(e: vec2f) -> vec3f {
    var v = vec3f(e.xy, 1.0 - abs(e.x) - abs(e.y));
    if (v.z < 0.0) { v = vec3f((1.0 - abs(v.yx)) * select(vec2f(-1.0), vec2f(1.0), v.xy >= vec2f(0.0)), v.z); }
    return normalize(v);
}

const CORNERS = array<vec2f, 6>(vec2f(0.,0.), vec2f(1.,0.), vec2f(0.,1.), vec2f(0.,1.), vec2f(1.,0.), vec2f(1.,1.));

// How far a leaf has turned, 0 green to 1 brown, packed with its own random bits.
// Leaves of one shoot turn together, give or take a few days.
fn leaf_seed(sp: u32, phase: f32, high: f32, h: u32, shoot: u32) -> u32 {
    let share = W_LOOK[sp].x * (0.35 + 1.3 * phase) + 0.10 * (high - 0.5);
    let turn = sat(0.5 + (share - mix(u01(hash_u(shoot ^ 77u)), u01(hash_u(h ^ 77u)), 0.35)) * 1.7 - 0.12);
    return (u32(turn * 63.0) << 14u) | (h & 0x3fffu);
}

const SHOOT = 8u; // leaves on a shoot
// A shoot: a bent twig and its leaves. `detail` 2 gives curved leaves and the twig, 1 flat leaves,
// 0 a single card whose fragments draw the leaves.
fn shoot_vertex(vi: u32, ii: u32, detail: u32) -> VOut {
    let per = array<u32, 3>(6u, 54u, 300u)[detail];
    let li = vi / per; let k = vi % per;
    let t = trees[ii]; var sp = u32(t.sp);
    let d = leaves[li]; let a = unpack2x16float(d.x); var b = unpack2x16float(d.y);
    if (b.y < 0.0) { b.y = -b.y; sp = 21u; } // ivy on the trunk
    let axis = oct_dec(unpack2x16snorm(d.z)); let nrm = oct_dec(unpack2x16snorm(d.w)); let side = cross(axis, nrm);
    let h0 = hash_u(li ^ t.seed);
    // `lod` is the number of shoots kept; the last tenth fades out.
    let fade = 1.0 - smoothstep(0.86, 1.0, f32(li - t.variant) / max(t.lod, 1.0));
    let len = b.y * fade * t.grow * mix(1.0, t.scale, 0.35);
    let form = W_LEAF[sp]; let needle = form.z == 6.0; let droop = W_LOOK[sp].y;
    let leaf = form.x * len / W_SHOOT[sp];
    let bend = nrm * -0.22 * len; // twigs arch under their leaves
    let centre = tree_point(t, vec3f(a, b.x));
    let high = sat(centre.y / max(t.tall, 1.0));
    let crown = sat(length(centre.xz) / max(t.reach, 0.5));
    var q: vec3f; var n2 = nrm; var uv = vec4f(0.0, 0.0, crown, leaf); var id: u32;
    if (detail == 0u) {
        let c = CORNERS[k]; let w = select(leaf * 1.05, leaf * 0.9, needle);
        q = axis * (c.y * (len + leaf * 0.6)) + side * (c.x * 2.0 - 1.0) * w + bend * c.y * c.y;
        uv = vec4f(c.x * 2.0 - 1.0, c.y, crown, leaf); id = leaf_seed(sp, t.phase, high, h0, h0);
        if (needle) { let up = CORNERS[k].x * 2.0 - 1.0; n2 = normalize(nrm + side * up * 0.5); }
    } else {
        let per_leaf = select(6u, 36u, detail == 2u); let j = k / per_leaf;
        if (j >= SHOOT) { // the twig itself
            let s = k - SHOOT * per_leaf; let c = CORNERS[s % 6u]; let y = (f32(s / 6u) + c.y) / select(1.0, 2.0, detail == 2u);
            let r = select(0.0021, 0.0011, needle) * (1.0 - 0.6 * y) * min(len / W_SHOOT[sp], 2.0);
            q = axis * y * len + bend * y * y + normalize(cross(axis, view_dir(t, centre))) * (c.x * 2.0 - 1.0) * r;
            let rel = vec3f(t.x, t.y, t.z) - g.cam + centre + rot_y(q, t.yaw) + sway(vec3f(t.x, t.y, t.z) + centre, centre.y, f32(t.seed & 255u) / 255.0, 1.0 + y);
            return VOut(view.vp * vec4f(rel, 1.0), rot_y(nrm, t.yaw), vec4f(y * len, c.x * 0.5, r, 2.0), (K_WOOD << 28u) | (sp << 20u) | (h0 & 0xfffffu));
        }
        let m = k % per_leaf; let quad = m / 6u; let c = CORNERS[m % 6u];
        let cols = select(1u, 2u, detail == 2u); let rows = select(1u, 3u, detail == 2u);
        let u = (f32(quad % cols) + c.x) / f32(cols) * 2.0 - 1.0; let v = (f32(quad / cols) + c.y) / f32(rows);
        let r = u01x4(hash_u(h0 + j * 977u)) * 2.0 - 1.0; let r2 = u01x4(hash_u(h0 + j * 977u + 5u)) * 2.0 - 1.0;
        let s = select(-1.0, 1.0, (j & 1u) == 1u);
        var y = (f32(j) + 0.75) / f32(SHOOT); if (form.w > 0.5) { y = (f32(j / 2u) + 0.9) / 4.0; }
        let foot = axis * y * len + bend * y * y;
        if (needle) {
            // Needles stand all around the shoot, in fans.
            let an = f32(j) * 2.4 + r.x; let out = normalize(side * cos(an) + nrm * sin(an) + axis * (0.55 + 0.25 * r.y));
            let l = select(leaf, leaf * 1.0, true) * (0.85 + 0.25 * r.z);
            q = foot + axis * u * len * 0.16 + out * v * l; n2 = normalize(cross(axis, out) + out * 0.3); if (dot(n2, nrm) < 0.0) { n2 = -n2; }
            uv = vec4f(u, v, crown, l);
        } else {
            let last = select(0.0, 1.0, j == SHOOT - 1u && form.w < 0.5);
            let l = leaf * (0.86 + 0.24 * r.x) * (0.75 + 0.35 * smoothstep(0.0, 0.5, y));
            // Blades reach sideways, hang by their own weight and turn their face to the light.
            var ax = normalize(axis * mix(0.55, 1.6, last) + side * s * mix(0.85, 0.12, last) - vec3f(0.0, 0.26 + 2.4 * droop, 0.0) + r.yzw * 0.55);
            var fc = normalize(nrm + r2.xyz * 0.62 + vec3f(0.0, 0.25, 0.0)); fc = normalize(fc - ax * dot(fc, ax)); let sd = cross(ax, fc);
            let curl = -0.10 + 0.72 * r2.w * r2.w + 0.22 * r2.w; let fold = 0.12 + 0.42 * r.w * r.w;
            let stalk = 0.10 * l;
            q = foot + ax * (stalk + v * l) + sd * u * l * form.y * 0.5 * (1.0 - 0.15 * fold)
              + fc * l * (abs(u) * form.y * fold - curl * v * v + 0.055 * sin(v * 10.0 + r.x * 6.0 + 2.0 * sign(u)) * abs(u));
            n2 = normalize(fc - sd * u * fold * 1.2 + ax * curl * 1.6 * v);
            uv = vec4f(u, v, crown, l);
        }
        id = leaf_seed(sp, t.phase, high, hash_u(h0 + j * 31u), h0);
    }
    q = centre + rot_y(q, t.yaw);
    q += sway(vec3f(t.x, t.y, t.z) + centre, centre.y, f32(t.seed & 255u) / 255.0, 1.0 + uv.y);
    let rel = vec3f(t.x, t.y, t.z) - g.cam + q;
    return VOut(view.vp * vec4f(rel, 1.0), rot_y(n2, t.yaw), uv, (K_LEAF << 28u) | (sp << 20u) | id);
}
fn view_dir(t: Tree, c: vec3f) -> vec3f {
    if (view.ortho > 0.0) { return g.sun; }
    return rot_y(normalize(vec3f(t.x, t.y, t.z) + c - g.cam), -t.yaw);
}
@vertex fn vs_shoot_near(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> VOut { return shoot_vertex(vi, ii, 2u); }
@vertex fn vs_shoot_mid(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> VOut { return shoot_vertex(vi, ii, 1u); }
@vertex fn vs_shoot_far(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> VOut { return shoot_vertex(vi, ii, 0u); }

fn leaf_cut(v: VOut) -> bool {
    if ((v.id >> 28u) == K_WOOD) { return false; }
    let sp = (v.id >> 20u) & 0xffu; let r = f32(v.id & 1023u);
    if (W_LEAF[sp].z == 6.0) {
        // Needles below a pixel merge into fewer, broader ones instead of sparkling.
        let n = max(9.0 * exp2(-max(ceil(log2(fwidth(v.uv.x) * 9.0)), 0.0)), 2.0);
        return needle_sdf(v.uv.x, v.uv.y, r, n) > 0.0;
    }
    if (leaf_sdf(u32(W_LEAF[sp].z), v.uv.x, v.uv.y, r) > 0.0) { return true; }
    // By October something has eaten one leaf in three; the ribs are left for last.
    let h = u01x4(hash_u((v.id & 0xfffffu) ^ 0x3b1u));
    if (h.x > 0.36 || g.quality < 2u) { return false; }
    let q = v.uv.xy * vec2f(2.2, 5.0) + h.yz * 40.0;
    return noise2(q, 234u) + 0.35 * noise2(q * 3.1, 235u) > 0.46 + 0.35 * h.w + 0.5 * (1.0 - smoothstep(0.02, 0.10, abs(v.uv.x)));
}
@fragment fn fs_leaf(v: VOut, @builtin(front_facing) ff: bool) -> GOut {
    if (in_lens(v.pos, v.id) || leaf_cut(v)) { discard; }
    return gout(select(-v.n, v.n, ff), select(v.uv, along_split(v.uv, v.id), (v.id >> 28u) == K_WOOD), v.id);
}
@fragment fn fs_leaf_shadow(v: VOut) { if (leaf_cut(v)) { discard; } }

// All the leaves of a shoot on one card. Returns the leaf hit, or 99.
fn shoot_hit(uv: vec2f, sp: u32, id: u32) -> u32 {
    let form = W_LEAF[sp]; let ratio = W_SHOOT[sp] / form.x;
    let p = vec2f(uv.x * 1.05, uv.y * (ratio + 0.6)); // in leaf lengths
    if (form.z == 6.0) {
        let w = 0.75 * smoothstep(0.0, 0.15, uv.y) * smoothstep(1.0, 0.8, uv.y);
        return select(99u, u32(uv.y * 8.0), abs(uv.x) < w && fract(abs(uv.x) * 1.5 + uv.y * 6.0 + f32(id & 7u)) < 0.62);
    }
    for (var j = 0u; j < SHOOT; j++) {
        let s = select(-1.0, 1.0, (j & 1u) == 1u); var y = (f32(j) + 0.75) / 8.0; if (form.w > 0.5) { y = (f32(j / 2u) + 0.9) / 4.0; }
        let r = u01x4(hash_u(id + j * 977u)); let last = j == 7u && form.w < 0.5;
        let ax = normalize(select(vec2f(s * 0.85, 0.35 + 0.5 * r.x), vec2f(0.1, 1.0), last)); let q = p - vec2f(0.0, y * ratio);
        let along = dot(q, ax); let across = dot(q, vec2f(-ax.y, ax.x)) / (form.y * 0.5 * (0.45 + 0.55 * r.y));
        if (along > 0.0 && along < 1.0 && abs(across) < sqrt(sin(PI * along))) { return j; }
    }
    return 99u;
}
@fragment fn fs_shoot(v: VOut, @builtin(front_facing) ff: bool) -> GOut {
    let sp = (v.id >> 20u) & 0xffu; let j = shoot_hit(v.uv.xy, sp, v.id); if (j > 90u) { discard; }
    let h = hash_u(v.id + j * 131u); let r = u01x4(h) * 2.0 - 1.0; let n = select(-v.n, v.n, ff);
    // Leaves of one shoot do not turn together.
    let turn = clamp(f32((v.id >> 14u) & 63u) + r.w * 14.0, 0.0, 63.0);
    return gout(normalize(n + r.xyz * 0.45), vec4f(0.45, 0.5, v.uv.zw), (v.id & 0xfff00000u) | (u32(turn) << 14u) | (h & 0x3fffu));
}
@fragment fn fs_shoot_shadow(v: VOut) { if (shoot_hit(v.uv.xy, (v.id >> 20u) & 0xffu, v.id) > 90u) { discard; } }

// Last level: one card per tree. The crown is drawn by the fragment shader as a function
// of the direction of view, so nothing is stored and the outline is sharp at any size.
struct CardOut {
    @builtin(position) pos: vec4f,
    @location(0) uv: vec2f,
    @location(1) @interpolate(flat) id: u32,
    @location(2) @interpolate(flat) dir: vec4f,  // toward the eye; w: seed
    @location(3) @interpolate(flat) size: vec4f, // half width, half height, crown base, pixels
}
@vertex fn vs_card(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> CardOut {
    let t = trees[ii]; let c = CORNERS[vi] * 2.0 - 1.0; let sp = u32(t.sp);
    let h = t.tall; let w = t.reach * 0.97;
    let base = vec3f(t.x, t.y, t.z) - g.cam;
    let mid = base + vec3f(0.0, h * 0.54, 0.0);
    var d = -normalize(mid); if (view.ortho > 0.0) { d = g.sun; }
    let right = normalize(cross(vec3f(0.0, 1.0, 0.0), d) + vec3f(1e-5, 0.0, 0.0)); let up = cross(d, right);
    let el = abs(d.y); let hh = sqrt(1.0 - el * el) * h * 0.48 + el * w;
    // `grow` runs from 0 to 1 while the last real leaves shrink away.
    let k = mix(0.62, 1.0, t.grow);
    let rel = mid + (right * c.x * w + up * c.y * hh) * k;
    return CardOut(view.vp * vec4f(rel, 1.0), c, (K_LEAF << 28u) | (sp << 20u) | (u32(t.phase * 63.0) << 14u) | (t.seed & 0x3fffu), vec4f(d, f32(t.seed & 0xfffu) * 0.37), vec4f(w, hh, el, size_px(hh, mid)));
}
// Returns coverage above zero and the height of the crown surface toward the eye.
fn crown(uv: vec2f, sp: u32, el: f32, seed: f32, px: f32, slim: f32) -> vec3f {
    let fine = smoothstep(5.0, 16.0, px);
    let n1 = noised(uv * 2.6 + seed, 151u); let n2 = noised(uv * 6.5 + seed * 1.7, 152u);
    let n3 = noised(uv * 17.0 + seed * 2.9, 154u); let finer = smoothstep(12.0, 30.0, px);
    let rag = 0.17 * n1.x + 0.15 * n2.x * fine + 0.16 * n3.x * finer;
    var r: f32;
    if (W_LOOK[sp].w > 0.5) {
        let y = uv.y * 0.5 + 0.5; let tier = 0.13 * abs(fract(y * 7.0 + seed) - 0.5) * fine;
        let side = abs(uv.x) / max((1.02 - y) * select(1.0, 1.5, sp == 16u) * smoothstep(select(0.02, 0.30, sp == 16u), select(0.10, 0.45, sp == 16u), y) + 0.02, 0.01);
        r = mix(side + tier, length(uv), el * el);
    } else {
        // A dome on a trunk: broad shoulders, flat underneath. Trees in the open keep their branches low.
        let foot = mix(0.10, 0.33, smoothstep(0.46, 0.34, slim)) * (0.8 + 0.4 * fract(seed * 3.7)); let h = uv.y * 0.5 + 0.5; let y = (h - foot) / (1.0 - foot) * 2.0 - 1.0;
        let yy = mix((y + 0.22) / select(1.22, 0.78, y < -0.22), uv.y, el * el);
        r = pow(pow(abs(uv.x), 2.4) + pow(abs(yy), 2.4), 1.0 / 2.4);
        if (el < 0.8 && h < foot + 0.1 && abs(uv.x) * slim < 0.012) { r = min(r, 0.7); }
    }
    return vec3f(1.0 - r + rag - 0.10, n1.yz * 0.20 + n2.yz * 0.26 * fine + n3.yz * 0.30 * finer);
}
@fragment fn fs_card(v: CardOut) -> GOut {
    let sp = (v.id >> 20u) & 0xffu; let c = crown(v.uv, sp, v.size.z, v.dir.w, v.size.w, v.size.x / v.size.y * 0.5); if (c.x < 0.0) { discard; }
    let hole = 0.6 * noise2(v.uv * 6.0 + v.dir.w, 153u) + 0.5 * noise2(v.uv * 15.0 + v.dir.w, 155u); if (hole > 0.24 + 0.55 * c.x && v.size.w > 9.0) { discard; }
    let d = v.dir.xyz; let right = normalize(cross(vec3f(0.0, 1.0, 0.0), d) + vec3f(1e-5, 0.0, 0.0)); let up = cross(d, right);
    let q = v.uv * 0.92; let n = normalize(right * (q.x - c.y) + up * (q.y - c.z) + d * sqrt(max(1.0 - dot(q, q), 0.05)) + vec3f(0.0, 0.25, 0.0));
    // Sprays of a few pixels, in real proportions and off any grid.
    let sp_ = vec2f(v.uv.x * v.size.x / v.size.y, v.uv.y) * clamp(v.size.w * 0.6, 4.0, 60.0); let cell = hash2(vec2i(floor(sp_ + 1.3 * vec2f(noise2(sp_ * 0.7, 157u), noise2(sp_ * 0.7, 158u)))), v.id);
    return gout(n, vec4f(0.4, 0.5, sat(0.45 - 0.9 * hole + 0.35 * noise2(v.uv * 6.5 + v.dir.w * 1.7, 152u) + 0.35 * v.uv.y), 0.004), (v.id & 0xfff00000u) | leaf_seed(sp, f32((v.id >> 14u) & 63u) / 63.0, v.uv.y * 0.5 + 0.5, cell, cell));
}
@fragment fn fs_card_shadow(v: CardOut) { if (crown(v.uv, (v.id >> 20u) & 0xffu, v.size.z, v.dir.w, v.size.w, v.size.x / v.size.y * 0.5).x < 0.0) { discard; } }
