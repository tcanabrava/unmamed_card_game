import bevy_pbr::render::{forward_io::VertexOutput, mesh_view_bindings::globals};

struct Pulse {
    color: vec4<f32>,
    // z: 0 leaves only the contact shadow. x: rings per second (0 holds everything still), y: 1 adds the four target brackets.
    // w: 1 adds a steady ring, for stops in reach.
    style: vec4<f32>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> pulse: Pulse;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = (in.uv - 0.5) * 2.0;
    let r = length(p);
    if r > 1.0 { discard; }
    let edge = max(fwidth(r), 0.001) * 1.5;
    // A soft contact shadow holds the piece to the ground.
    var alpha = (1.0 - smoothstep(0.25, 0.62, r)) * 0.55;
    var color = vec3<f32>(0.006, 0.004, 0.022);
    for (var i = 0; i < 2 && pulse.style.z > 0.5; i++) {
        let age = fract(globals.time * pulse.style.x + f32(i) * 0.5);
        let ring = 1.0 - smoothstep(0.035, 0.035 + edge, abs(r - mix(0.42, 0.95, age)));
        let a = ring * (1.0 - age) * 0.95;
        color = mix(color, pulse.color.rgb, a);
        alpha = max(alpha, a);
    }
    if pulse.style.w > 0.5 {
        // A steady inked ring stays readable on pale roofs and at night.
        let band = abs(r - 0.6);
        let ink = 1.0 - smoothstep(0.15, 0.15 + edge, band);
        let fill = 1.0 - smoothstep(0.08, 0.08 + edge, band);
        color = mix(mix(color, vec3<f32>(0.006, 0.004, 0.022), ink), pulse.color.rgb, fill);
        alpha = max(alpha, ink);
    }
    if pulse.style.y > 0.5 {
        let turn = globals.time * 0.6 * step(0.001, pulse.style.x);
        let angle = atan2(p.y, p.x) + turn;
        let gap = abs(fract(angle / 1.5707963) - 0.5);
        let band = abs(r - 0.68);
        let inside = 1.0 - smoothstep(0.24, 0.26, gap);
        let ink = inside * (1.0 - smoothstep(0.10, 0.10 + edge, band));
        let fill = inside * (1.0 - smoothstep(0.055, 0.055 + edge, band));
        color = mix(mix(color, vec3<f32>(0.006, 0.004, 0.022), ink), pulse.color.rgb, fill);
        alpha = max(alpha, ink);
    }
    return vec4<f32>(color, alpha * pulse.color.a);
}
