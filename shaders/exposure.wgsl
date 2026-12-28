@group(1) @binding(0) var t_hdr: texture_2d<f32>;
@group(1) @binding(1) var<storage, read_write> expo: array<f32>;
struct ExpU { rate: f32, a: f32, b: f32, c: f32 }
@group(1) @binding(2) var<uniform> u: ExpU;
var<workgroup> acc: array<f32, 64>;
var<workgroup> high: array<f32, 64>;
@compute @workgroup_size(64) fn cs(@builtin(local_invocation_index) i: u32) {
    let s = vec2f(textureDimensions(t_hdr)); var a = 0.0; var w = 0.0; var sq = 0.0;
    for (var k = 0u; k < 16u; k++) {
        let h = u01x2(hash_u(i * 16u + k)); let uv = (vec2f(f32(i % 8u) + h.x, f32(i / 8u) + h.y)) / 8.0;
        let c = textureLoad(t_hdr, vec2i(uv * s), 0).rgb; let k2 = exp(-3.0 * dot(uv - 0.5, uv - 0.5));
        let y = dot(c, vec3f(0.2126, 0.7152, 0.0722)); a += k2 * log2(max(y, 1e-5)); sq += k2 * min(y * y, 1e6); w += k2;
    }
    acc[i] = a / w; high[i] = sq / w;
    workgroupBarrier();
    if (i == 0u) {
        var m = 0.0; var hi = 0.0; for (var k = 0u; k < 64u; k++) { m += acc[k]; hi += high[k]; }
        // Adapt fully by day, only partly at night, so that night stays dark.
        let l = exp2(m / 64.0); let target_ = 0.20 / (l + 0.0045);
        // Outdoors, sun patches in the shade hold the exposure back, as a photographer would.
        let keep = mix(1.0, clamp(pow(sqrt(hi / 64.0) / (l + 1e-4), 0.45), 1.0, 1.75), u.a);
        let e = clamp(target_ / keep, 0.02, 20.0);
        expo[0] = select(mix(expo[0], e, u.rate), e, expo[0] <= 0.0);
    }
}
