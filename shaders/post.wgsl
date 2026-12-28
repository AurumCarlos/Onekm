@group(1) @binding(0) var t_a: texture_2d<f32>;
@group(1) @binding(1) var t_b: texture_2d<f32>;
@group(1) @binding(2) var t_depth: texture_depth_2d;
struct PostU { blend: f32, clip: f32, overlay: f32, frame: f32 }
@group(1) @binding(3) var<uniform> u: PostU;
@group(1) @binding(4) var<storage, read> expo: array<f32>;
@group(1) @binding(5) var t_text: texture_2d<f32>;

@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return vec4f(f32((i << 1u) & 2u) * 2.0 - 1.0, f32(i & 2u) * 2.0 - 1.0, 0.0, 1.0);
}
fn lum(c: vec3f) -> f32 { return dot(c, vec3f(0.2126, 0.7152, 0.0722)); }
fn squash(c: vec3f) -> vec3f { return c / (1.0 + lum(c) * expo[0]); }
fn unsquash(c: vec3f) -> vec3f { return c / max(1.0 - lum(c) * expo[0], 1e-3); }

// t_a is the current frame, t_b the history.
@fragment fn fs_taa(@builtin(position) fc: vec4f) -> @location(0) vec4f {
    let px = vec2i(fc.xy); let s = vec2i(g.screen.xy) - 1;
    let cur = squash(textureLoad(t_a, px, 0).rgb);
    if (u.frame < 0.5) { return vec4f(unsquash(cur), 1.0); }
    var zmax = 0.0; var m1 = vec3f(0.0); var m2 = vec3f(0.0);
    for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) {
        let q = clamp(px + vec2i(x, y), vec2i(0), s); let c = squash(textureLoad(t_a, q, 0).rgb);
        m1 += c; m2 += c * c; zmax = max(zmax, textureLoad(t_depth, q, 0));
    } }
    m1 /= 9.0; let sd = sqrt(max(m2 / 9.0 - m1 * m1, vec3f(0.0)));
    let ndc = vec2f(fc.x * g.screen.z * 2.0 - 1.0, 1.0 - fc.y * g.screen.w * 2.0);
    let w = g.inv_vp * vec4f(ndc, max(zmax, 1e-6), 1.0); let rel = w.xyz / w.w;
    let c1 = g.vp_clean * vec4f(rel, 1.0); let c0 = g.prev_vp * vec4f(rel + g.cam - g.prev_cam, 1.0);
    let uv = fc.xy * g.screen.zw + (c0.xy / c0.w - c1.xy / c1.w) * vec2f(0.5, -0.5);
    if (any(uv < vec2f(0.0)) || any(uv > vec2f(1.0)) || c0.w <= 0.0) { return vec4f(unsquash(cur), 1.0); }
    // Catmull-Rom history, five taps, keeps fine detail from washing out while moving.
    let sp = uv * g.screen.xy; let tc = floor(sp - 0.5) + 0.5; let f = sp - tc;
    let w0 = f * (-0.5 + f * (1.0 - 0.5 * f)); let w1 = 1.0 + f * f * (-2.5 + 1.5 * f); let w2 = f * (0.5 + f * (2.0 - 1.5 * f)); let w3 = f * f * (-0.5 + 0.5 * f);
    let w12 = w1 + w2; let p0 = (tc - 1.0) * g.screen.zw; let p3 = (tc + 2.0) * g.screen.zw; let p12 = (tc + w2 / w12) * g.screen.zw;
    var h = textureSampleLevel(t_b, s_lin, vec2f(p12.x, p0.y), 0.0).rgb * w12.x * w0.y + textureSampleLevel(t_b, s_lin, vec2f(p0.x, p12.y), 0.0).rgb * w0.x * w12.y
          + textureSampleLevel(t_b, s_lin, p12, 0.0).rgb * w12.x * w12.y + textureSampleLevel(t_b, s_lin, vec2f(p3.x, p12.y), 0.0).rgb * w3.x * w12.y
          + textureSampleLevel(t_b, s_lin, vec2f(p12.x, p3.y), 0.0).rgb * w12.x * w3.y;
    h /= w12.x * w0.y + w0.x * w12.y + w12.x * w12.y + w3.x * w12.y + w12.x * w3.y;
    var hist = squash(max(h, vec3f(0.0)));
    if (u.clip > 0.5) {
        let d = hist - m1; let k = abs(d) / max(sd * 1.35, vec3f(1e-4)); let m = max(k.x, max(k.y, k.z));
        if (m > 1.0) { hist = m1 + d / m; }
    }
    return vec4f(unsquash(mix(hist, cur, u.blend)), 1.0);
}

// Quarter-resolution bright pass and separable blur for a restrained glow.
@fragment fn fs_down(@builtin(position) fc: vec4f) -> @location(0) vec4f {
    var c = vec3f(0.0); let s = vec2f(textureDimensions(t_a));
    for (var i = 0; i < 4; i++) { c += min(textureSampleLevel(t_a, s_lin, (fc.xy * 4.0 + vec2f(f32(i % 2) * 2.0 - 1.0, f32(i / 2) * 2.0 - 1.0)) / s, 0.0).rgb * expo[0], vec3f(30.0)); }
    return vec4f(c * 0.25, 1.0);
}
fn blur(fc: vec2f, d: vec2f) -> vec4f {
    var c = vec3f(0.0); var w = 0.0; let s = vec2f(textureDimensions(t_a));
    for (var i = -7; i <= 7; i++) { let k = exp(-f32(i * i) / 18.0); c += k * textureSampleLevel(t_a, s_lin, (fc + d * f32(i) * 1.5) / s, 0.0).rgb; w += k; }
    return vec4f(c / w, 1.0);
}
@fragment fn fs_blur_h(@builtin(position) fc: vec4f) -> @location(0) vec4f { return blur(fc.xy, vec2f(1.0, 0.0)); }
@fragment fn fs_blur_v(@builtin(position) fc: vec4f) -> @location(0) vec4f { return blur(fc.xy, vec2f(0.0, 1.0)); }

fn agx(c0: vec3f) -> vec3f {
    let m = mat3x3f(0.842479062253094, 0.0423282422610123, 0.0423756549057051, 0.0784335999999992, 0.878468636469772, 0.0784336, 0.0792237451477643, 0.0791661274605434, 0.879142973793104);
    let v = clamp(log2(max(m * c0, vec3f(1e-10))), vec3f(-12.47393), vec3f(4.026069));
    let x = (v + 12.47393) / 16.5; let x2 = x * x; let x4 = x2 * x2;
    var y = 15.5 * x4 * x2 - 40.14 * x4 * x + 31.96 * x4 - 6.868 * x2 * x + 0.4298 * x2 + 0.1191 * x - 0.00232;
    // A little more slope and saturation than the neutral look.
    let l = lum(y); y = l + 1.28 * (pow(max(y, vec3f(0.0)), vec3f(1.12)) * 1.02 - l);
    let o = mat3x3f(1.19687900512017, -0.0528968517574562, -0.0529716355144438, -0.0980208811401368, 1.15190312990417, -0.0980434501171241, -0.0990297440797205, -0.0989611768448433, 1.15107367264116);
    return pow(clamp(o * y, vec3f(0.0), vec3f(1.0)), vec3f(2.2));
}
// t_a is the resolved frame, t_b the glow.
@fragment fn fs_final(@builtin(position) fc: vec4f) -> @location(0) vec4f {
    let s = vec2f(textureDimensions(t_a)); let out = g.screen.xy; let uv = fc.xy / vec2f(u.blend, u.clip); let px = 1.0 / s;
    let c0 = textureSampleLevel(t_a, s_lin, uv, 0.0).rgb;
    let nb = textureSampleLevel(t_a, s_lin, uv + vec2f(px.x, 0.0), 0.0).rgb + textureSampleLevel(t_a, s_lin, uv - vec2f(px.x, 0.0), 0.0).rgb
           + textureSampleLevel(t_a, s_lin, uv + vec2f(0.0, px.y), 0.0).rgb + textureSampleLevel(t_a, s_lin, uv - vec2f(0.0, px.y), 0.0).rgb;
    var c = squash(c0); let b = squash(nb * 0.25); c = max(c + (c - b) * 0.35, min(c, b) * 0.6); c = unsquash(min(c, vec3f(0.98 / expo[0])));
    c = c * expo[0] + textureSampleLevel(t_b, s_lin, uv, 0.0).rgb * 0.045;
    let q = uv - 0.5; c *= 1.0 - 0.22 * dot(q, q);
    var o = agx(c * 0.92);
    o += (u01(hash2(vec2i(fc.xy), u32(g.frame))) - 0.5) / 400.0;
    if (u.overlay > 0.5) {
        let t = vec2i((fc.xy - 12.0) / u.overlay); let d = vec2i(textureDimensions(t_text));
        if (all(t >= vec2i(0)) && all(t < d)) { let a = textureLoad(t_text, t, 0).x; let sh = textureLoad(t_text, max(t - 1, vec2i(0)), 0).x; o = mix(o * (1.0 - 0.6 * sh), vec3f(0.92), a * 0.9); }
    }
    return vec4f(o, 1.0);
}
