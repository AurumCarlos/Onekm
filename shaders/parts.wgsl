@group(1) @binding(0) var<storage, read> visible: array<u32>;

struct VOut {
    @builtin(position) pos: vec4f,
    @location(0) n: vec3f,
    @location(1) @interpolate(flat) id: u32,
}

// Radius along the axis (0 bottom, 1 top) of turned and thrown objects.
fn lathe(kind: u32, t: f32) -> f32 {
    switch kind {
        case 0u: { return 0.80 + 0.20 * sin(PI * t); }                                  // barrel
        case 1u: { return mix(0.55, 1.0, smoothstep(0.0, 0.45, t)) * mix(1.0, 0.62, smoothstep(0.6, 0.95, t)) + 0.10 * smoothstep(0.94, 1.0, t); } // jar
        case 2u: { return 0.35 + 0.65 * sqrt(sat(t * 1.05)); }                          // bowl
        case 3u: { return mix(1.0, 0.32, smoothstep(0.55, 0.72, t)); }                  // bottle
        case 4u: { return mix(0.78, 1.0, t); }                                          // bucket
        case 5u: { return sqrt(sat(1.0 - (2.0*t-1.0)*(2.0*t-1.0))); }                   // ball
        case 6u: { return mix(1.0, 0.04, t); }                                          // cone
        default: { return 1.0; }
    }
}

fn shape_part(p: Part, a: vec3f, b: vec3f, lp: ptr<function, vec3f>, ln: ptr<function, vec3f>) {
    let h = vec3f(p.hx, p.hy, p.hz);
    let s = f32(p.seed & 0xffffu) * 0.137;
    switch p.shape_mat & 0xffu {
        case 0u: {
            let r = min(p.p0, min(h.x, min(h.y, h.z)) * 0.95);
            var q = a * (h - r) + b * r;
            if (dot(b, b) > 3.0) { *lp = a * h; *ln = b * 0.5; if ((p.shape_mat & 0x2000000u) != 0u) { *lp *= 0.93; } return; }
            if ((p.shape_mat & 0x2000000u) != 0u) {
                // Rubble: every corner moves on its own, then faces break along creases.
                let m = max(h.x, max(h.y, h.z)); let t = clamp(q / h, vec3f(-1.0), vec3f(1.0)) * 0.5 + 0.5;
                let reach = vec3f(min(h.x * 0.26, h.y * 0.8), h.y * 0.28, min(h.z * 0.3, h.y * 0.8));
                var o = vec3f(0.0); var gx = vec3f(0.0); var gy = vec3f(0.0); var gz = vec3f(0.0);
                for (var i = 0u; i < 8u; i++) {
                    let c = vec3f(f32(i & 1u), f32((i >> 1u) & 1u), f32(i >> 2u)); let v = mix(1.0 - t, t, c); let sg = c * 2.0 - 1.0;
                    // Corners only move inward, or neighbours would run through one another.
                    let e = -sg * u01x4(hash_u(p.seed + i * 2417u)).xyz * reach;
                    o += e * v.x * v.y * v.z; gx += e * sg.x * v.y * v.z; gy += e * v.x * sg.y * v.z; gz += e * v.x * v.y * sg.z;
                }
                let nb = normalize(b); var nn = nb - vec3f(dot(gx, nb), dot(gy, nb), dot(gz, nb)) / (2.0 * h);
                let f1 = 2.1 / m; let w = noise3d(q * f1 + s, 11u); let w2 = noise3d(q * f1 * 2.7 + s, 12u);
                q += o + nb * p.p1 * (1.1 * w.w - 0.8 * abs(w2.w));
                nn -= p.p1 * f1 * 0.8 * (1.1 * w.xyz - 0.8 * 2.7 * sign(w2.w) * w2.xyz) ;
                *ln = normalize(nn);
            } else if (p.p1 > 0.0) {
                // Hand-dressed: faces are neither flat nor square.
                let w = noise3d(q / max(h.x, max(h.y, h.z)) * 1.9 + s, 11u);
                q += b * p.p1 * w.w + p.p1 * 0.8 * vec3f(w.x, w.y, w.z) * 0.25;
                *ln = normalize(b - 0.35 * p.p1 / max(h.x, max(h.y, h.z)) * (w.xyz - dot(w.xyz, b) * b));
            } else { *ln = normalize(b); }
            *lp = q;
        }
        case 1u: {
            let t = a.y * 0.5 + 0.5;
            let k = mix(1.0, p.p0, t);
            var q = vec3f(a.x * h.x * k, a.y * h.y, a.z * h.z * k);
            if (p.p1 > 0.0) {
                let bend = vec2f(noise2(vec2f(q.y * 1.3, s), 5u), noise2(vec2f(q.y * 1.3, s + 9.0), 5u)) * p.p1;
                q += vec3f(bend.x, 0.0, bend.y);
            }
            *lp = q; *ln = normalize(b);
        }
        case 2u: {
            let m = max(h.x, max(h.y, h.z));
            var d = 1.0; var gr = vec3f(0.0);
            var f = 1.1; var amp = 0.34 * p.p0;
            // Large blocks need detail down to the hand: a smooth skin reads as clay.
            let oct = select(4u, 6u, m > 0.35 && g.quality > 0u);
            for (var i = 0u; i < oct; i++) {
                let w = noise3d(a * f + s * 3.1, 21u + i);
                // Creased noise gives planes and edges, not potatoes.
                let c = abs(w.w); let sg = sign(w.w);
                d += amp * (0.35 - c); gr -= amp * sg * w.xyz * f;
                f *= 2.05; amp *= 0.5;
            }
            // Bedrock is boxy: push the sphere out toward a rounded cube.
            var cube = vec3f(0.0);
            if (p.p1 > 0.0) {
                let q4 = a * a * a * a; let sum = q4.x * a.x * a.x + q4.y * a.y * a.y + q4.z * a.z * a.z;
                d *= mix(1.0, pow(sum, -1.0 / 6.0), p.p1);
                cube = normalize(q4 * a) * p.p1 * 1.4;
            }
            // Cut by a few planes, like bedding and fractures.
            var face = vec3f(0.0); let cuts = select(4u, 11u, p.p1 > 0.2 && g.quality > 0u);
            for (var i = 0u; i < cuts; i++) {
                let r = u01x4(hash_u(p.seed + i * 7919u)) * 2.0 - 1.0; if (r.w > 0.7) { continue; }
                let pn = normalize(r.xyz + vec3f(0.001));
                let lim = 0.60 + 0.28 * abs(r.w) + 0.06 * p.p1;
                let x = dot(a, pn) * d;
                if (x > lim) { d *= mix(1.0, lim / x, 0.92); face = mix(face, pn, smoothstep(0.0, 0.05, x - lim)); }
            }
            *lp = a * h * d;
            let tg = gr - a * dot(gr, a);
            // A broken face is flat: its normal is the plane's own, with a little of the relief left.
            let round_ = normalize((a * d + cube * d - tg) / (h / m)); let fl = length(face);
            *ln = normalize(mix(round_, normalize(face + vec3f(1e-5)) / (h / m) + 0.25 * round_, 0.70 * fl));
        }
        case 3u: {
            let t = a.y; let k = u32(p.p0);
            let r = lathe(k, t); let e = 0.02;
            let dr = (lathe(k, min(t + e, 1.0)) - lathe(k, max(t - e, 0.0))) / (min(t + e, 1.0) - max(t - e, 0.0));
            let cap = abs(b.y);
            // Open vessels: the top cap sinks inside.
            let sink = select(0.0, p.p1, b.y > 0.5);
            *lp = vec3f(a.x * h.x * r, (t * 2.0 - 1.0) * h.y - sink * 2.0 * h.y * (1.0 - smoothstep(0.80, 1.0, length(a.xz))), a.z * h.z * r);
            *ln = select(normalize(vec3f(a.x, -dr * h.x / (2.0 * h.y), a.z)), vec3f(0.0, b.y, 0.0), cap > 0.5);
        }
        case 4u: {
            // Canal tile: a.x is the arc 0..1, a.z runs along the slope, b.x is 1 outside, 0 inside.
            let ang = a.x * PI;
            let taper = 1.0 + 0.10 * a.z * sign(p.p0 + 0.5);
            let r = vec2f(h.x * taper, h.y) - (1.0 - b.x) * 0.014;
            let warp = 0.004 * sin(a.z * 2.0 + s);
            let flip = select(1.0, -1.0, p.p0 < 0.0);
            *lp = vec3f(-cos(ang) * r.x + warp, flip * sin(ang) * r.y, a.z * h.z);
            *ln = normalize(vec3f(-cos(ang) / h.x, flip * sin(ang) / h.y, 0.0)) * (b.x * 2.0 - 1.0) * h.x;
            if (abs(b.z) > 0.5) { *ln = vec3f(0.0, 0.0, b.z); }
        }
        default: {
            // Ring: a is the direction around the axis, b around the tube.
            let c = vec3f(a.x, 0.0, a.z);
            let n = c * b.x + vec3f(0.0, b.y, 0.0);
            *lp = c * h.x + vec3f(n.x * h.z, n.y * h.y, n.z * h.z);
            *ln = normalize(n);
        }
    }
}

@vertex fn vs(@builtin(instance_index) ii: u32, @location(0) a: vec3f, @location(1) b: vec3f) -> VOut {
    let idx = visible[ii];
    let p = parts[idx];
    var lp: vec3f; var ln: vec3f;
    shape_part(p, a, b, &lp, &ln);
    let o = part_pose(p); let q = o.q;
    let c = o.c - g.cam;
    let sz = size_px(max(p.hx, max(p.hy, p.hz)), c);
    lp *= smoothstep(view.min_px, view.min_px * 1.8, sz);
    // Wires stay a third of a pixel wide instead of breaking up.
    if (p.hx < 0.004 && p.hy > 0.3) { lp *= vec3f(1.0, 0.0, 1.0) * clamp(0.33 / max(size_px(p.hx, c), 0.03), 1.0, 9.0) + vec3f(0.0, 1.0, 0.0); }
    let rel = c + quat_rot(q, lp);
    return VOut(view.vp * vec4f(rel, 1.0), quat_rot(q, ln), (K_PART << 28u) | idx);
}
@fragment fn fs(v: VOut) -> GOut { return gout(v.n, vec4f(0.0), v.id); }

// Pebbles reuse the rock template with instances scattered by the GPU.
@group(1) @binding(1) var<storage, read> cover: array<Cover>;
struct PebOut {
    @builtin(position) pos: vec4f,
    @location(0) n: vec3f,
    @location(1) @interpolate(flat) id: u32,
}
@vertex fn vs_pebble(@builtin(instance_index) ii: u32, @location(0) a: vec3f, @location(1) b: vec3f) -> PebOut {
    let c = cover[ii];
    let r = u01x4(hash_u(c.seed));
    let s = unpack2x16float(c.yaw_scale);
    let ext = vec3f(1.0, 0.30 + 0.32 * r.x, 0.58 + 0.36 * r.y) * s.y;
    var d = 1.0; var gr = vec3f(0.0);
    let w = noise3d(a * 1.3 + r.xyz * 20.0, 3u);
    let w2 = noise3d(a * 3.1 + r.wyz * 20.0, 4u); d += 0.34 * w.w + 0.10 * abs(w2.w); gr = 0.34 * w.xyz * 1.3 + 0.10 * sign(w2.w) * w2.xyz * 3.1;
    let lp = a * ext * d;
    let ln = normalize((a * d - (gr - a * dot(gr, a))) / (ext / s.y));
    let rel = vec3f(c.x, c.y, c.z) - g.cam + rot_y(lp, s.x);
    return PebOut(view.vp * vec4f(rel, 1.0), rot_y(ln, s.x), (K_PEBBLE << 28u) | ii);
}
@fragment fn fs_pebble(v: PebOut) -> GOut { return gout(v.n, vec4f(0.0), v.id); }
