import bevy_sprite_render::mesh2d::vertex_output::VertexOutput;
import package::ui::{BORDER, OUTSIDE, frame, output, pixel};

struct Bar {
    fill: vec4<f32>,
    border: vec4<f32>,
    // With the border.
    size: vec2<f32>,
}

@group(2) @binding(0) var<uniform> bar: Bar;

// 0x438f60.
@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let size = vec2<i32>(bar.size);
    let at = pixel(in.uv, size);
    let edge = min(at, size - 1 - at);
    let part = frame(at, size, 1);
    var color = vec4<f32>(0.0, 0.0, 0.0, 1.0);
    if part == OUTSIDE {
        color = vec4<f32>(0.0);
    } else if part == BORDER {
        color = bar.border;
    } else if min(edge.x, edge.y) >= 2 && edge.x + edge.y > 4 {
        color = bar.fill;
    }
    return output(color);
}
