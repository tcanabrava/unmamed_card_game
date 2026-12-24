import bevy_ui_render::ui_vertex_output::UiVertexOutput;

@group(1) @binding(0) var<uniform> curtain: vec4<f32>;

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let progress = curtain.x;
    if progress <= 0.0 { return vec4<f32>(0.0); }

    // Two opposing ink strokes meet along a stepped slash. Use a fixed
    // low-resolution grid so the broken edges hold still as the ink moves.
    let grid = vec2<f32>(320.0, 180.0);
    let uv = (floor(in.uv * grid) + 0.5) / grid;
    let seam = 0.58 - 0.16 * uv.y;
    let left = uv.x < seam;
    let d = select((1.0 - uv.x) / (1.0 - seam), uv.x / seam, left);
    let row = floor(uv.y * 60.0);
    let streak = fract(row * 0.618 + select(0.13, 0.62, left));
    let edge = progress * 1.24 - 0.12 + (streak - 0.5) * 0.20;
    let gold = vec3<f32>(1.0, 0.64, 0.09);
    let accent = select(vec3<f32>(0.86, 0.08, 0.21), gold, left);
    if d > edge { return vec4<f32>(0.008, 0.006, 0.027, progress * 0.62); }
    if d > edge - 0.019 || d > 0.993 { return vec4<f32>(accent, 1.0); }

    let ink = vec3<f32>(0.006, 0.004, 0.022);
    let speed = max(0.0, 1.0 - (edge - d) * 3.8);
    let line = select(0.04, 0.36, streak > 0.80);
    return vec4<f32>(ink + accent * (0.014 + speed * line), 1.0);
}
