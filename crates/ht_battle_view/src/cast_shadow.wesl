import bevy_ui_render::ui_vertex_output::UiVertexOutput;
struct Shadow {
    color: vec4<f32>,
    region: vec4<f32>,
    // Shadow node size, then fighter size, in pixels.
    size: vec4<f32>,
    // Where the shadow of the head falls, then the fighter's origin in this node.
    fall: vec4<f32>,
}
@group(1) @binding(0) var<uniform> shadow: Shadow;
@group(1) @binding(1) var image: texture_2d<f32>;
@group(1) @binding(2) var image_sampler: sampler;

// Coverage of the fighter at a point of its own frame. Neighbouring atlas
// frames never leak in.
fn body(at: vec2<f32>) -> f32 {
    if any(at < vec2<f32>(0.0)) || any(at > vec2<f32>(1.0)) { return 0.0; }
    let uv = shadow.region.xy + at * shadow.region.zw;
    return textureSampleLevel(image, image_sampler, uv, 0.0).a;
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let actor = shadow.size.zw;
    // Pixels from the left end of the line between the feet.
    let p = in.uv * shadow.size.xy - shadow.fall.zw;
    let along = p.y / shadow.fall.y;

    // The silhouette lies on the floor, sharp at the shoes and soft at the head.
    let soft = (0.010 + 0.045 * clamp(along, 0.0, 1.0)) * actor.y;
    var cast_sum = 0.0;
    for (var i = 0; i < 16; i++) {
        let angle = f32(i) * 2.399963;
        let tap = sqrt((f32(i) + 0.5) / 16.0) * soft * vec2<f32>(cos(angle), sin(angle));
        let x = p.x - shadow.fall.x * along + tap.x;
        let y = 1.0 - along + tap.y / actor.y;
        cast_sum += body(vec2<f32>(x / actor.x, y));
    }
    let fade = 1.0 - 0.6 * smoothstep(0.0, 1.0, along);
    let thrown = shadow.color.a * fade * cast_sum / 16.0;

    // Each foot darkens the ground right below it. Feet further back end a
    // little higher in the frame, so look for them in the lowest rows.
    var contact = 0.0;
    for (var row = 0; row < 6; row++) {
        let above = 0.011 * f32(row);
        var touch = 0.0;
        for (var i = -3; i <= 3; i++) {
            let x = (p.x + f32(i) * 0.012 * actor.y) / actor.x;
            touch += body(vec2<f32>(x, 0.985 - above));
        }
        let depth = (p.y / actor.y + above) / 0.022;
        contact = max(contact, 0.8 * touch / 7.0 * exp(-depth * depth));
    }

    // Blending happens in linear light, where a plain alpha looks far too weak.
    let light = pow((1.0 - thrown) * (1.0 - contact), 2.2);
    return vec4<f32>(shadow.color.rgb, 1.0 - light);
}
