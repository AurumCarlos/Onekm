@group(1) @binding(0) var t_hdr: texture_2d<f32>;
@group(1) @binding(1) var<storage, read_write> expo: array<f32>;
struct ExpU { rate: f32, a: f32, b: f32, c: f32 }
@group(1) @binding(2) var<uniform> u: ExpU;
var<workgroup> acc: array<f32, 64>;
@compute @workgroup_size(64) fn cs(@builtin(local_invocation_index) i: u32) {
    let s = vec2f(textureDimensions(t_hdr)); var a = 0.0; var w = 0.0;
    for (var k = 0u; k < 16u; k++) {
        let h = u01x2(hash_u(i * 16u + k)); let uv = (vec2f(f32(i % 8u) + h.x, f32(i / 8u) + h.y)) / 8.0;
        let c = textureLoad(t_hdr, vec2i(uv * s), 0).rgb; let k2 = exp(-3.0 * dot(uv - 0.5, uv - 0.5));
        a += k2 * log2(max(dot(c, vec3f(0.2126, 0.7152, 0.0722)), 1e-5)); w += k2;
    }
    acc[i] = a / w;
    workgroupBarrier();
    if (i == 0u) {
        var m = 0.0; for (var k = 0u; k < 64u; k++) { m += acc[k]; }
        // Adapt fully by day, only partly at night, so that night stays dark.
        let l = exp2(m / 64.0); let target_ = 0.20 / (l + 0.012) * smoothstep(0.0, 0.03, l + 0.004);
        let e = clamp(target_, 0.02, 9.0);
        expo[0] = select(mix(expo[0], e, u.rate), e, expo[0] <= 0.0);
    }
}
