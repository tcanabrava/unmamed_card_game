import bevy_pbr::render::forward_io::VertexOutput;

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var picture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var picture_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var<uniform> shade: vec4<f32>;

// The artwork as painted: no light, no tone mapping, like the battle stage.
@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    // A little sharper than the graphics card would choose.
    let color = textureSampleBias(picture, picture_sampler, in.uv, -0.5);
    if color.a < 0.1 { discard; }
    let grey = vec3<f32>(dot(color.rgb, vec3<f32>(0.21, 0.72, 0.07)));
    let far = mix(grey, color.rgb, 0.25) * 0.38 + vec3<f32>(0.02, 0.025, 0.04);
    return vec4<f32>(mix(color.rgb, far, shade.x), color.a);
}
