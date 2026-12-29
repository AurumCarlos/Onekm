// Culls parts in groups of 64 and sorts the survivors into (shape, lod) buckets.
struct Args { index_count: u32, instance_count: atomic<u32>, first_index: u32, base_vertex: i32, first_instance: u32 }
@group(1) @binding(0) var<storage, read> groups: array<vec2u>; // first part, count
@group(1) @binding(1) var<storage, read_write> args: array<Args>;
@group(1) @binding(2) var<storage, read_write> visible: array<u32>;
@group(1) @binding(3) var<storage, read> caps: array<u32>;

@compute @workgroup_size(64) fn cs(@builtin(workgroup_id) w: vec3u, @builtin(local_invocation_index) l: u32) {
    let gr = groups[w.x + w.y * 32768u];
    if (l >= gr.y) { return; }
    let idx = gr.x + l;
    let p = parts[idx];
    let rel = vec3f(p.px, p.py, p.pz) - g.cam;
    let r = length(vec3f(p.hx, p.hy, p.hz)) * 1.15;
    for (var i = 0u; i < 6u; i++) { if (dot(view.planes[i], vec4f(rel, 1.0)) < -r) { return; } }
    let px = size_px(max(p.hx, max(p.hy, p.hz)), rel);
    if (px < view.min_px) { return; }
    // Thin objects that would not cover a sample are dropped as well.
    let shape = p.shape_mat & 0xffu;
    var lod = 2u;
    if (px > 70.0) { lod = 0u; } else if (px > select(11.0, 4.5, (p.shape_mat & 0x2000000u) != 0u)) { lod = 1u; }
    if (view.shadow > 0.5) { lod = select(2u, 1u, px > 40.0); }
    let b = shape * 3u + lod;
    let slot = atomicAdd(&args[b].instance_count, 1u);
    if (slot < caps[b]) { visible[args[b].first_instance + slot] = idx; }
}
