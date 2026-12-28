// A camera or one shadow cascade. Selected with a dynamic offset.
struct View {
    vp: mat4x4f,
    planes: array<vec4f, 6>, // camera-relative
    px: f32,                 // pixels per unit of (size / distance)
    shadow: f32,             // 1 in shadow passes
    min_px: f32,
    ortho: f32,              // metres per pixel when orthographic, else 0
}
@group(2) @binding(0) var<uniform> view: View;

fn size_px(size: f32, rel: vec3f) -> f32 {
    if (view.ortho > 0.0) { return size / view.ortho; }
    return size * view.px / max(length(rel), 0.05);
}
