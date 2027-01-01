import bevy_sprite_render::mesh2d::vertex_output::VertexOutput;
import bevy_render::color_operations::{linear_to_srgb, srgb_to_linear};
import package::ui::{output, pixel};

struct Sick {
    flip: u32,
}

@group(2) @binding(0) var<uniform> sick: Sick;
@group(2) @binding(1) var frame: texture_2d<f32>;

// Added in sRGB, as to the original's palette. 0x47a2d0.
const GREEN = vec3<f32>(28.0, 67.0, 35.0) / 255.0;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let size = vec2<i32>(textureDimensions(frame));
    var at = pixel(in.uv, size);
    if sick.flip != 0 {
        at.x = size.x - 1 - at.x;
    }
    let ink = textureLoad(frame, at, 0);
    let color = min(linear_to_srgb(ink.rgb) + GREEN, vec3<f32>(1.0));
    return output(vec4<f32>(srgb_to_linear(color), ink.a));
}
