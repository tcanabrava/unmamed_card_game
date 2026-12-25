import bevy_pbr::render::{forward_io::VertexOutput, mesh_view_bindings::globals};

struct Ribbon {
    color: vec4<f32>,
    // Drawn from `tail` to `head`, in ribbon pixels; z is the flow speed.
    span: vec4<f32>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> ribbon: Ribbon;

// Keep in step with HALF_WIDTH in route_ribbon.rs.
const HALF: f32 = 16.0;
const INK: f32 = 12.0;
const BODY: f32 = 9.0;
const TEXEL: f32 = 1.5;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    // uv.x runs across (-1..1), uv.y along the route in pixels.
    let across = in.uv.x * HALF;
    let along = in.uv.y;
    let side = abs(across);
    if along < ribbon.span.x || along > ribbon.span.y { discard; }

    // Chunky texels, so the line belongs with the pixel-art pieces.
    let row = (floor(side / TEXEL) + 0.5) * TEXEL;
    let march = floor((along - globals.time * ribbon.span.z) / TEXEL) * TEXEL;
    let phase = fract((march + row) / 33.0) * 33.0;

    let gold = ribbon.color.rgb;
    var color = mix(gold, gold * 0.6, step(BODY * 0.6, across));
    if phase < 10.5 { color = vec3<f32>(1.0, 0.95, 0.78); }
    let fresh = 1.0 - smoothstep(0.0, 26.0, ribbon.span.y - along);
    color = mix(color, vec3<f32>(1.0), fresh * ribbon.span.w);

    let soft = max(fwidth(across), 0.001);
    let body = 1.0 - smoothstep(BODY - soft, BODY, side);
    let ink = 1.0 - smoothstep(INK - soft, INK, side);
    let glow = pow(1.0 - clamp((side - INK) / (HALF - INK), 0.0, 1.0), 2.0) * 0.4;
    let outline = vec3<f32>(0.006, 0.004, 0.022);
    return vec4<f32>(mix(outline, color, body), max(ink, glow) * in.color.a);
}
