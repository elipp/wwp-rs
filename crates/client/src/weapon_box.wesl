import bevy_sprite_render::mesh2d::vertex_output::VertexOutput;
import package::ui::{output, pixel};

struct Icon {
    border: vec4<f32>,
    // With the border; of the sheet, 32 px each.
    size: i32,
    row: i32,
}

@group(2) @binding(0) var<uniform> icon: Icon;
@group(2) @binding(1) var sheet: texture_2d<f32>;

// 0x4330c0: the icon's middle, not scaled.
@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let at = pixel(in.uv, vec2<i32>(icon.size));
    let edge = min(at, icon.size - 1 - at);
    var color = vec4<f32>(0.0, 0.0, 0.0, 1.0);
    if edge.x + edge.y == 0 {
        color = vec4<f32>(0.0);
    } else if min(edge.x, edge.y) == 0 {
        color = icon.border;
    } else {
        let ink = textureLoad(sheet, at + 16 - icon.size / 2 + vec2<i32>(0, icon.row * 32), 0);
        color = vec4<f32>(ink.rgb * ink.a, 1.0);
    }
    return output(color);
}
