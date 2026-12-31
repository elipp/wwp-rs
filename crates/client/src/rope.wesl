import bevy_sprite_render::mesh2d::vertex_output::VertexOutput;
@if(SRGB_OUTPUT)
import bevy_render::color_operations::linear_to_srgb;

struct Rope {
    line: vec4<f32>,
    border: vec4<f32>,
    count: i32,
    // xy, game pixels, y down.
    points: array<vec4<f32>, 129>,
}

@group(2) @binding(0) var<uniform> rope: Rope;

// Of the segment a-b at a pixel. 0: nothing, 1: border, 2: line. 2 px wide, 1 px of border, 0x402cd0.
fn covers(a: vec2<f32>, b: vec2<f32>, at: vec2<i32>) -> i32 {
    var start = a;
    var stop = b;
    var p = at;
    // y is the longer way, down.
    if abs(b.x - a.x) >= abs(b.y - a.y) {
        start = a.yx;
        stop = b.yx;
        p = at.yx;
    }
    if stop.y < start.y {
        let swap = start;
        start = stop;
        stop = swap;
    }
    let first = i32(floor(start.y));
    let end = i32(floor(stop.y));
    if first == end {
        return 0;
    }
    let slope = (stop.x - start.x) / (stop.y - start.y);
    var found = 0;
    for (var row = max(first, p.y - 2); row < min(end, p.y + 2); row++) {
        let x = p.x - i32(floor(start.x + slope * (f32(row) + 0.5 - start.y)));
        let y = p.y - row;
        let in_x = x == 0 || x == 1;
        let in_y = y == 0 || y == 1;
        if in_x && in_y {
            return 2;
        }
        if in_x || (in_y && x >= -1 && x <= 2) {
            found = 1;
        }
    }
    return found;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let world = vec2<f32>(in.world_position.x, -in.world_position.y);
    let at = vec2<i32>(floor(world));
    var found = 0;
    // The later ones are on top.
    for (var i = rope.count - 2; i >= 0 && found == 0; i--) {
        let a = rope.points[i].xy;
        let b = rope.points[i + 1].xy;
        if all(world > min(a, b) - 4.0) && all(world < max(a, b) + 4.0) {
            found = covers(a, b, at);
        }
    }
    var color = vec4<f32>(0.0);
    if found == 1 {
        color = rope.border;
    } else if found == 2 {
        color = rope.line;
    }
    @if(SRGB_OUTPUT)
    color = vec4<f32>(linear_to_srgb(color.rgb), color.a);
    return color;
}
