import bevy_sprite_render::mesh2d::vertex_output::VertexOutput;
@if(SRGB_OUTPUT)
import bevy_render::color_operations::linear_to_srgb;

struct Water {
    fill: vec4<f32>,
    // The line's y; the first and last strip from the front; where the fill is.
    line: f32,
    first: i32,
    last: i32,
    fill_from: f32,
    fill_to: f32,
    // Of the strips -2..=2.
    frames_a: vec4<f32>,
    frames_b: vec4<f32>,
}

@group(2) @binding(0) var<uniform> water: Water;
// The frames below each other.
@group(2) @binding(1) var frames: texture_2d<f32>;

const WIDTH: i32 = 256;
const HEIGHT: i32 = 48;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    // Whole game pixels, y down.
    let at = vec2<i32>(floor(vec2<f32>(in.world_position.x, -in.world_position.y)));
    let below = at.y - i32(water.line);
    var color = vec4<f32>(0.0);
    for (var i = water.first; i <= water.last; i++) {
        let y = below + 20 * i + 4 + HEIGHT / 2;
        if y < 0 || y >= HEIGHT || color.a > 0.0 {
            continue;
        }
        var frame = water.frames_b.x;
        if i < 2 {
            frame = water.frames_a[i + 2];
        }
        // (% keeps the sign.)
        let x = ((at.x % WIDTH) + WIDTH) % WIDTH;
        color = textureLoad(frames, vec2<i32>(x, y + i32(frame) * HEIGHT), 0);
    }
    if color.a == 0.0 && f32(below) >= water.fill_from && f32(below) < water.fill_to {
        color = water.fill;
    }
    @if(SRGB_OUTPUT)
    color = vec4<f32>(linear_to_srgb(color.rgb), color.a);
    return color;
}
