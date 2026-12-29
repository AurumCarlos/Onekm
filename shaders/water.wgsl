@group(1) @binding(1) var t_depth: texture_depth_2d;
@group(1) @binding(2) var t_scene: texture_2d<f32>;

struct VOut { @builtin(position) pos: vec4f, @location(0) rel: vec3f }

fn load_w(c: vec2i) -> f32 { return textureLoad(t_water, clamp(c, vec2i(0), vec2i(1023)), 0).x; }
fn water_h(p: vec2f) -> vec2f { // level, 1 when all corners are valid
    let q = (p + HALF_KM) / TEXEL; let f = floor(q); let t = q - f; let c = vec2i(f);
    let a = load_w(c); let b = load_w(c + vec2i(1,0)); let d = load_w(c + vec2i(0,1)); let e = load_w(c + vec2i(1,1));
    let lo = min(min(a,b), min(d,e)); let hi = max(max(a,b), max(d,e));
    if (hi < -900.0) { return vec2f(-1000.0, 0.0); }
    if (lo < -900.0) { return vec2f(hi - 0.3, 0.0); }
    return vec2f(mix(mix(a,b,t.x), mix(d,e,t.x), t.y), 1.0);
}
@vertex fn vs(@builtin(vertex_index) vi: u32, @location(0) patch_: vec4f) -> VOut {
    let c = vec2f(f32(vi % 33u), f32(vi / 33u)); let spacing = patch_.z / 32.0;
    var p = clamp(patch_.xy + c * spacing, vec2f(-HALF_KM), vec2f(HALF_KM));
    let k = smoothstep(0.62, 0.92, length(vec3f(p.x, water_h(p).x, p.y) - g.cam) / patch_.w);
    p = clamp(p - fract(c * 0.5) * 2.0 * spacing * k, vec2f(-HALF_KM), vec2f(HALF_KM));
    let rel = vec3f(p.x, water_h(p).x, p.y) - g.cam;
    return VOut(view.vp * vec4f(rel, 1.0), rel);
}

// Ripples carried by the current: two phases of the same noise hide the stretch.
fn ripples(p: vec2f, flow: vec2f, fp: f32, rough: f32) -> vec3f {
    var r = vec3f(0.0);
    for (var k = 0; k < 2; k++) {
        let ph = fract(g.time * 0.45 + f32(k) * 0.5); let w = 1.0 - abs(ph * 2.0 - 1.0);
        let q = p - flow * ph * 2.2 + f32(k) * 17.0;
        var f = 0.9; var a = 0.020 * rough;
        for (var i = 0u; i < 6u; i++) {
            let v = 1.0 - smoothstep(0.2, 0.55, f * fp); if (v <= 0.0) { break; }
            // Wavelets stretch across the current.
            let n = noised(q * f + f32(i) * 5.0, 601u + i);
            r += v * w * a * vec3f(n.x, n.yz * f); f *= 2.05; a *= 0.50;
        }
    }
    return r;
}

@fragment fn fs(v: VOut) -> @location(0) vec4f {
    let p = v.rel.xz + g.cam.xz; let lv = water_h(p); if (lv.y < 0.5) { discard; }
    let dist = length(v.rel); let vd = v.rel / dist; let fp = dist * g.pix / sqrt(max(-vd.y, 0.04));
    let e = 3.0;
    let gx = water_h(p + vec2f(e,0.0)); let gX = water_h(p - vec2f(e,0.0)); let gz = water_h(p + vec2f(0.0,e)); let gZ = water_h(p - vec2f(0.0,e));
    var gr = vec2f(0.0); if (gx.y * gX.y > 0.5 && abs(gx.x - gX.x) < 2.5) { gr.x = (gx.x - gX.x) / (2.0*e); } if (gz.y * gZ.y > 0.5 && abs(gz.x - gZ.x) < 2.5) { gr.y = (gz.x - gZ.x) / (2.0*e); }
    let steep = length(gr); let bed = terrain_hg(p); let depth0 = max(lv.x - bed.x, 0.0);
    let speed = clamp(0.35 + 14.0 * steep, 0.3, 2.4) * smoothstep(0.0, 0.45, depth0 + 0.1);
    let flow = select(vec2f(0.0), -gr / max(steep, 1e-5) * speed, steep > 1e-5);
    let choppy = clamp(0.45 + 12.0 * steep + 0.35 * smoothstep(0.5, 0.1, depth0), 0.4, 2.2);
    let rp = ripples(p, flow, fp, choppy);
    var n = normalize(vec3f(-gr.x - rp.y, 1.0, -gr.y - rp.z));
    if (g.wet > 0.4) {
        let c = cells(p * 5.0, 611u + u32(g.time * 1.7 + u01(hash2(vec2i(floor(p * 5.0)), 3u))) * 7u, 1.0); let t = fract(g.time * 1.7 + u01(c.h));
        n = normalize(n + vec3f(c.dir.x, 0.0, c.dir.y) * sin((c.d1 - t * 0.6) * 40.0) * exp(-40.0 * pow(c.d1 - t * 0.6, 2.0)) * (1.0 - t) * 0.8 * (1.0 - smoothstep(0.01, 0.05, fp)));
    }
    // Refraction: shift the lookup, unless that would pick something in front of the water.
    let uv = v.pos.xy * g.screen.zw; let zw = v.pos.z;
    var ruv = uv + n.xz * 0.05 * sat(depth0 * 2.0) * sat(3.0 / dist);
    var zs = textureLoad(t_depth, vec2i(clamp(ruv, vec2f(0.0), vec2f(0.9999)) * g.screen.xy), 0);
    if (zs > zw) { ruv = uv; zs = textureLoad(t_depth, vec2i(uv * g.screen.xy), 0); }
    let scale = dist * zw; // reverse infinite depth: distance along this ray = scale / z
    let thick = clamp(scale / max(zs, 1e-6) - dist, 0.0, 12.0);
    var under = textureSampleLevel(t_scene, s_lin, ruv, 0.0).rgb;
    // Brown with the leaves it has steeped: clear over the pebbles, dark in the pools.
    under *= exp(-thick * vec3f(1.15, 1.35, 2.30)) * 0.72;
    let inscatter = (g.sky_up * 0.6 + g.sun_col * 0.10 * sat(g.sun.y + 0.1)) * vec3f(0.0050, 0.0046, 0.0022);
    under += inscatter * (1.0 - exp(-thick * 1.3));
    // Reflection: march the depth buffer, fall back to the sky.
    let rd = reflect(vd, n); var refl = sky_full(normalize(vec3f(rd.x, max(rd.y, 0.01), rd.z)), 3u);
    // Trees out of the picture still stand between the water and the sky.
    var wall = 0.0;
    for (var i = 1; i <= 4; i++) { let s = f32(i * i) * 2.6; let q = p + rd.xz * s; let top = terrain_hg(q).x + map_at(q, 4u).w * 40.0;
        wall = max(wall, map_at(q, 1u).z * smoothstep(-1.5, 3.0, top - (lv.x + rd.y * s))); }
    // Under the crowns the mirror shows leaves, with a glint of sky where they part.
    let roof = max(map_at(p, 1u).z, map_at(p + rd.xz * 6.0, 1u).z); wall = max(wall, smoothstep(0.10, 0.55, roof) * (1.0 - 0.10 * smoothstep(0.45, 0.65, noise2(p * 1.7 + n.xz * 25.0, 641u))));
    refl = mix(refl, (g.sky_side * 0.085 + g.sun_col * 0.0045) * vec3f(0.46, 0.50, 0.22) * 0.8, 0.975 * wall);
    refl *= mix(0.55, 1.0, smoothstep(0.0, 0.35, rd.y));
    var t = 0.25 + 0.4 * u01(hash2(vec2i(v.pos.xy), u32(g.frame)));
    let steps = select(12, 28, g.quality > 1u);
    for (var i = 0; i < steps; i++) {
        let q = v.rel + rd * t; let c = g.vp * vec4f(q, 1.0); if (c.w < 0.05) { break; }
        let s = c.xy / c.w * vec2f(0.5, -0.5) + 0.5; if (any(s < vec2f(0.0)) || any(s > vec2f(1.0))) { break; }
        let z = textureLoad(t_depth, vec2i(s * g.screen.xy), 0);
        if (z > c.z / c.w) {
            let gap = 0.05 / (c.z / c.w) - 0.05 / z;
            if (gap < t * 0.35 + 0.3) { let ed = min(min(s.x, 1.0 - s.x), min(s.y, 1.0 - s.y)); refl = mix(refl, textureSampleLevel(t_scene, s_lin, s, 0.0).rgb, smoothstep(0.0, 0.08, ed)); break; }
        }
        t *= select(1.42, 1.19, g.quality > 1u);
    }
    let cosv = sat(dot(-vd, n)); let fr = 0.02 + 0.98 * pow(1.0 - cosv, 5.0);
    var c = mix(under, refl, fr);
    var hedge = 0.0; let sh = g.sun.xz / max(g.sun.y, 0.05);
    for (var i = 1; i <= 4; i++) { let up = f32(i) * f32(i) * 1.4; let q = p + sh * up; hedge = max(hedge, map_at(q, 1u).z * smoothstep(-1.5, 2.5, terrain_hg(q).x + map_at(q, 4u).w * 40.0 - lv.x - up)); }
    let sun_vis = cloud_shadow(v.rel + g.cam) * (1.0 - 0.93 * hedge); let hv = normalize(g.sun - vd); let a2 = 0.0009 + fp * 0.004; let lit = 1.0 - 0.96 * smoothstep(0.1, 0.6, map_at(p, 1u).z);
    let nh = sat(dot(n, hv)); let dd = nh * nh * (a2 - 1.0) + 1.0;
    c += min(g.sun_col * sun_vis * lit * a2 / (PI * dd * dd) * 0.25 * fr * 4.0 * sat(g.sun.y * 8.0), vec3f(40.0));
    // Foam rides steep reaches and gathers along the edges.
    let fo = noise2((p - flow * fract(g.time * 0.25) * 4.0) * 3.0, 621u) + 0.5 * noise2((p - flow * fract(g.time * 0.25 + 0.5) * 4.0) * 9.0, 622u) + 0.35 * noise2(p * 40.0 - flow * g.time * 12.0, 623u) * vis(40.0, fp);
    let want = smoothstep(0.30, 0.55, steep);
    let foam = smoothstep(0.35, 0.8, fo + want * 1.1 - 0.35) * sat(want * 1.6);
    // Under the alders the sun hardly reaches it.
    let shade = 1.0 - 0.85 * smoothstep(0.1, 0.7, map_at(p, 1u).z);
    c = mix(c, (g.sun_col * sun_vis * shade * sat(g.sun.y) / PI + g.sky_up * mix(0.35, 1.0, shade)) * 0.42, foam * 0.6 * smoothstep(0.02, 0.16, depth0 + 0.10 * smoothstep(0.55, 0.95, fo)) * mix(0.25, 1.0, shade));
    // Leaves caught along the banks and turning in the slack water.
    let here = ground_at(p); let shed = f32(here.leaf.z + here.leaf.w) / 255.0;
    if (shed > 0.02 && fp < 0.05) {
        let calm = smoothstep(1.3, 0.3, speed) * (0.10 + 0.75 * smoothstep(0.42, 0.10, depth0) + 0.5 * smoothstep(0.1, 0.5, noise2(p * 0.7, 631u)));
        for (var i = 0; i < 2; i++) {
            let q = p * 7.5 + f32(i) * 11.3; let b = floor(q);
            for (var k = 0; k < 9; k++) {
                let ci = vec2i(b) + vec2i(k % 3 - 1, k / 3 - 1); let r = u01x4(hash2(ci, 632u + u32(i))); if (r.w > shed * calm * 0.75 * smoothstep(-0.25, 0.45, noise2(p * 1.6, 642u) + 0.5 * noise2(p * 4.3, 643u))) { continue; }
                let r2 = u01x4(hash2(ci, 640u + u32(i))); let sp = select(here.leaf.x, here.leaf.y, r2.x * f32(here.leaf.z + here.leaf.w) > f32(here.leaf.z)); let form = W_LEAF[sp]; if (form.z == 6.0) { continue; }
                let o = (q - vec2f(ci) - r.xy) / 7.5; let a = r.z * 6.2832 + 0.15 * sin(g.time * 0.4 + r.x * 6.0); let ax = vec2f(cos(a), sin(a)); let len = clamp(form.x, 0.045, 0.16) * (0.7 + 0.4 * r2.y);
                let u = dot(o, vec2f(-ax.y, ax.x)) / len / (form.y * 0.45); let vv = dot(o, ax) / len + 0.5;
                if (leaf_sdf(u32(form.z), u, vv, r2.x * 9.0) < 0.0) {
                    let ve = veins(u, vv, fp / len); let alb = mix(W_GOLD[sp], W_RUST[sp], r2.z) * (0.55 + 0.45 * r2.w) * (1.0 + 0.5 * ve.x);
                    c = alb * (g.sun_col * sun_vis * shade * sat(g.sun.y) / PI + g.sky_up * mix(0.30, 1.0, shade)) + refl * 0.04;
                }
            }
        }
    }
    // Fade in over the first centimetre so the waterline is not a hard cut.
    let edge = smoothstep(0.0, 0.012, thick * max(-vd.y, 0.15));
    let bare = textureSampleLevel(t_scene, s_lin, uv, 0.0).rgb;
    return vec4f(mix(bare, apply_fog(c, v.rel, 1.0), edge), 1.0);
}
