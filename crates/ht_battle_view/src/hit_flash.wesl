import bevy_ui_render::ui_vertex_output::UiVertexOutput;
struct Flash { color: vec4<f32> }
@group(1) @binding(0) var<uniform> flash: Flash;
@group(1) @binding(1) var image: texture_2d<f32>;
@group(1) @binding(2) var image_sampler: sampler;
@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let pixel = textureSample(image, image_sampler, in.uv);
    return vec4<f32>(mix(pixel.rgb, flash.color.rgb, flash.color.a), pixel.a);
}
