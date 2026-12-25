import bevy_ui_render::ui_vertex_output::UiVertexOutput;
struct Flash { color: vec4<f32>, region: vec4<f32>, light: vec4<f32> }
@group(1) @binding(0) var<uniform> flash: Flash;
@group(1) @binding(1) var image: texture_2d<f32>;
@group(1) @binding(2) var image_sampler: sampler;
@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let uv = flash.region.xy + in.uv * flash.region.zw;
    var pixel = textureSample(image, image_sampler, uv);
    // Scene light, falling off towards the floor.
    let ground = mix(1.0, 0.72, smoothstep(0.45, 1.0, in.uv.y));
    pixel = vec4<f32>(pixel.rgb * flash.light.rgb * ground, pixel.a);
    if flash.color.a <= 0.0 { return pixel; }
    // Keep the face and costume visible. Only opaque pixels along the silhouette
    // receive the full flash. Explicit LOD keeps sampling valid in this branch.
    let step = 3.0 / vec2<f32>(textureDimensions(image));
    let dx = vec2<f32>(step.x, 0.0);
    let dy = vec2<f32>(0.0, step.y);
    let horizontal = min(textureSampleLevel(image,image_sampler,uv+dx,0.0).a,
                         textureSampleLevel(image,image_sampler,uv-dx,0.0).a);
    let vertical = min(textureSampleLevel(image,image_sampler,uv+dy,0.0).a,
                       textureSampleLevel(image,image_sampler,uv-dy,0.0).a);
    let edge = 1.0 - min(horizontal, vertical);
    let light = mix(flash.color.rgb, vec3<f32>(1.0,0.91,0.65), edge);
    return vec4<f32>(mix(pixel.rgb, light, flash.color.a * (0.25 + 0.75 * edge)), pixel.a);
}
