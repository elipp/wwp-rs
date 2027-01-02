import bevy_sprite_render::mesh2d::vertex_output::VertexOutput;
import package::ui::{BORDER, OUTSIDE, frame, output, pixel};

struct Panel {
    // Around the hovered cell.
    frame: vec4<f32>,
    size: vec2<i32>,
    // Column, row.
    hovered: vec2<i32>,
    // Two for each row: weapons (0: none, < 0: it is on) of its five cells, then its label.
    rows: array<vec4<i32>, 26>,
    count: i32,
}

@group(2) @binding(0) var<uniform> panel: Panel;
@group(2) @binding(1) var low: texture_2d<f32>;
@group(2) @binding(2) var high: texture_2d<f32>;
@group(2) @binding(3) var labels: texture_2d<f32>;
@group(2) @binding(4) var caption: texture_2d<f32>;

const CELL: i32 = 29;
const GREY: vec3<f32> = vec3<f32>(0.337);

fn over(ink: vec4<f32>, under: vec3<f32>) -> vec3<f32> {
    return mix(under, ink.rgb, ink.a);
}

// 0x45bf90, 0x45b6e0, 0x45b8f0.
@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let at = pixel(in.uv, panel.size);
    let part = frame(at, panel.size, 2);
    if part == OUTSIDE {
        return vec4<f32>(0.0);
    }
    var color = vec3<f32>(0.0);
    let bottom = panel.count * CELL + 1;
    if part == BORDER {
        color = GREY;
    } else if at.y < bottom {
        let row = (at.y - 1) / CELL;
        let y = (at.y - 1) % CELL;
        let cells = panel.rows[2 * row];
        let rest = panel.rows[2 * row + 1];
        if y == 0 {
            color = GREY;
        } else if at.x < 33 {
            let ink = vec2<i32>(at.x - 6, y - 3);
            if ink.x >= 0 && ink.y >= 0 {
                color = over(textureLoad(labels, ink + vec2<i32>(0, rest.y * CELL), 0), color);
            }
        } else {
            let column = (at.x - 33) / CELL;
            let inner = vec2<i32>((at.x - 33) % CELL, y) - 2;
            let hovered = all(vec2<i32>(column, row) == panel.hovered);
            var weapon = rest.x;
            if column < 4 {
                weapon = cells[column];
            }
            if inner.x == -2 {
                color = GREY;
            } else if all(inner >= vec2<i32>(1)) && all(inner <= vec2<i32>(24)) {
                // The icon's middle.
                let ink = inner + vec2<i32>(3, abs(weapon) * 32 - 29);
                if weapon > 0 && hovered {
                    color = over(textureLoad(high, ink, 0), color);
                } else if weapon > 0 || (weapon < 0 && ((inner.x ^ inner.y) & 1) == 0) {
                    color = over(textureLoad(low, ink, 0), color);
                }
            } else if hovered && all(inner >= vec2<i32>(0)) && all(inner <= vec2<i32>(25)) {
                color = panel.frame.rgb;
            }
        }
    } else if at.y == bottom {
        color = GREY;
    } else {
        let y = at.y - (panel.size.y - 19);
        if y >= 0 && y < 16 {
            color = over(textureLoad(caption, vec2<i32>(at.x, y), 0), color);
        }
    }
    return output(vec4<f32>(color, 1.0));
}
