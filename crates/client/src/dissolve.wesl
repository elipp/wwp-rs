import bevy_sprite_render::mesh2d::vertex_output::VertexOutput;
@if(SRGB_OUTPUT)
import bevy_render::color_operations::linear_to_srgb;

// 0..=0x10000.
@group(2) @binding(0) var<uniform> phase: vec4<u32>;
@group(2) @binding(1) var box: texture_2d<f32>;

// 0x4068a0, 0x401870: a sum over the pixels in reading order; where it runs over there is none.
@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let size = textureDimensions(box);
    let at = min(vec2<u32>(in.uv * vec2<f32>(size)), size - 1u);
    var color = textureLoad(box, at, 0);
    if phase.x < 0x10000u {
        let step = phase.x << 15u;
        let sum = ((at.y * size.x + at.x) * step) & 0x7fffffffu;
        if sum + step >= 0x80000000u {
            color.a = 0.0;
        }
    }
    @if(SRGB_OUTPUT)
    color = vec4<f32>(linear_to_srgb(color.rgb), color.a);
    return color;
}
