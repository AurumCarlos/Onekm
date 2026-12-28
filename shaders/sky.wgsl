// The clear sky comes from a small table computed on the CPU by ray marching the
// atmosphere. Clouds, stars and the moon are added here.
@group(1) @binding(0) var t_sky: texture_2d<f32>;

fn sky_clear(d: vec3f) -> vec3f {
    let az = atan2(d.z, d.x) / (2.0 * PI) + 0.5;
    let e = clamp(d.y, -1.0, 1.0);
    let v = 0.5 + 0.5 * sign(e) * sqrt(abs(e));
    // Wrap the azimuth by hand: the sampler clamps.
    let w = 128.0; let x = az * w - 0.5; let x0 = floor(x); let f = x - x0;
    let a = textureSampleLevel(t_sky, s_lin, vec2f((((x0 + w) % w) + 0.5) / w, v), 0.0).rgb;
    let b = textureSampleLevel(t_sky, s_lin, vec2f((((x0 + 1.0 + w) % w) + 0.5) / w, v), 0.0).rgb;
    return mix(a, b, f);
}
fn cloud_density(p: vec2f, oct: u32) -> f32 {
    var q = p * 0.00062 + vec2f(g.time * 0.0011, g.time * 0.0004) + f32(g.seed & 255u);
    var s = 0.0; var a = 0.55;
    for (var i = 0u; i < oct; i++) { s += a * noise2(q, 77u + i); q = q * 2.07 + vec2f(3.1, 1.7); a *= 0.5; }
    return s + mix(-0.10, 0.55, g.wet);
}
fn cloud_shadow(p: vec3f) -> f32 {
    let q = p.xz + g.sun.xz / max(g.sun.y, 0.12) * 1100.0;
    return 1.0 - 0.80 * smoothstep(0.02, 0.38, cloud_density(q, 3u));
}
fn sky_full(d: vec3f, oct: u32) -> vec3f {
    var c = sky_clear(vec3f(d.x, max(d.y, 0.004), d.z));
    let mu = dot(d, g.sun);
    if (d.y > 0.0 && g.night > 0.01) {
        let q = d * 210.0; let i = vec3i(floor(q)); let h = hash3(i, 9u);
        if ((h & 255u) < 3u) {
            let s = length(fract(q) - 0.2 - 0.6 * vec3f(u01x2(h), u01(hash_u(h))));
            c += g.night * vec3f(0.9, 0.95, 1.1) * 0.02 * smoothstep(0.16, 0.0, s) * f32((h >> 8u) & 15u) / 5.0;
        }
    }
    if (d.y > 0.015 && oct > 0u) {
        let t = 1100.0 / (d.y + 0.035);
        let p = g.cam.xz + d.xz * t;
        let den = cloud_density(p, oct);
        let cov = smoothstep(0.02, 0.42, den) * smoothstep(0.015, 0.10, d.y);
        if (cov > 0.0) {
            let toward = cloud_density(p + g.sun.xz * 260.0 / max(g.sun.y, 0.25), min(oct, 4u));
            let lit = exp(-3.2 * max(toward, 0.0)) ;
            let silver = pow(sat(mu), 9.0) * (1.0 - cov) * 1.6;
            let base = (g.sky_up * 0.75 + g.sky_side * 0.35) * mix(1.0, 0.75, g.wet);
            let col = base + g.sun_col * (0.16 * lit + 0.12 * silver) * smoothstep(-0.05, 0.1, g.sun.y + 0.04);
            c = mix(c, col, cov * mix(0.93, 1.0, g.wet) * exp(-t * 0.00004));
        }
    }
    return c;
}
fn sun_disc(d: vec3f) -> vec3f {
    let mu = dot(d, g.sun);
    return g.sun_col * 60.0 * smoothstep(0.99996, 0.999975, mu) * (1.0 - g.wet);
}
// Aerial perspective plus valley mist that lies low and thickens at dawn.
fn apply_fog(c: vec3f, rel: vec3f, lit: f32) -> vec3f {
    let d = length(rel); let v = rel / max(d, 0.001);
    let y0 = g.cam.y; let y1 = g.cam.y + rel.y;
    let base = 0.000055 + 0.0009 * g.wet;
    let H = 26.0; let dy = y1 - y0;
    let e0 = exp(-max(y0, -5.0) / H); let e1 = exp(-max(y1, -5.0) / H);
    let low = select((e0 - e1) * H / dy, e0, abs(dy) < 0.5);
    let tau = d * (base + g.fog * low);
    let k = 1.0 - exp(-tau);
    let mu = sat(dot(v, g.sun));
    let hz = sky_clear(normalize(vec3f(v.x, 0.06, v.z)));
    let col = mix(hz, g.sky_side, 0.4) + g.sun_col * lit * (0.012 + 0.07 * pow(mu, 5.0));
    let blue = 1.0 - exp(-d * vec3f(0.000022, 0.000048, 0.000105));
    return mix(c * (1.0 - blue), col, k) + hz * blue * (1.0 - k);
}
