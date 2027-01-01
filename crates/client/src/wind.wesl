import bevy_sprite_render::mesh2d::vertex_output::VertexOutput;
import package::ui::{BORDER, OUTSIDE, frame, output, pixel};

struct Wind {
    size: vec2<f32>,
    // -1..1 of half the width; pixels the arrows have moved, 0..8.
    wind: f32,
    offset: f32,
}

@group(2) @binding(0) var<uniform> gauge: Wind;
@group(2) @binding(1) var left: texture_2d<f32>;
@group(2) @binding(2) var right: texture_2d<f32>;

// 0x40f790.
@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let size = vec2<i32>(gauge.size);
    let at = pixel(in.uv, size);
    let part = frame(at, size, 1);
    let middle = size.x / 2;
    let end = middle + i32(trunc(gauge.wind * f32(size.x - 4) / 2.0));
    let offset = i32(gauge.offset);
    let inside = at.y >= 2 && at.y < 15;
    let corner = at.x == end && (at.y == 2 || at.y == 14);
    var color = vec4<f32>(0.0, 0.0, 0.0, 1.0);
    if part == OUTSIDE {
        color = vec4<f32>(0.0);
    } else if part == BORDER || at.x == middle {
        color = vec4<f32>(1.0);
    } else if inside && !corner {
        var arrow = vec4<f32>(0.0);
        if at.x >= end && at.x < middle - 1 {
            arrow = textureLoad(left, vec2<i32>(at.x - end + offset, at.y - 2), 0);
        } else if at.x >= middle + 2 && at.x <= end {
            arrow = textureLoad(right, vec2<i32>(at.x - middle - 2 + (offset ^ 7), at.y - 2), 0);
        }
        color = mix(color, vec4<f32>(arrow.rgb, 1.0), arrow.a);
    }
    return output(color);
}
