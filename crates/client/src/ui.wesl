// What the quads share; see `ui.rs`.
@if(SRGB_OUTPUT)
import bevy_render::color_operations::linear_to_srgb;

const OUTSIDE: i32 = 0;
const BORDER: i32 = 1;
const INSIDE: i32 = 2;

// From the top left.
fn pixel(uv: vec2<f32>, size: vec2<i32>) -> vec2<i32> {
    return clamp(vec2<i32>(floor(uv * vec2<f32>(size))), vec2<i32>(0), size - 1);
}

// The part of a box with a rounded border, `thick` px. 0x4068a0.
fn frame(at: vec2<i32>, size: vec2<i32>, thick: i32) -> i32 {
    let edge = min(at, size - 1 - at);
    if edge.x + edge.y == 0 {
        return OUTSIDE;
    }
    if min(edge.x, edge.y) < thick || (edge.x == thick && edge.y == thick) {
        return BORDER;
    }
    return INSIDE;
}

// A fragment shader's last step. Linear in.
fn output(color: vec4<f32>) -> vec4<f32> {
    var out = color;
    @if(SRGB_OUTPUT)
    out = vec4<f32>(linear_to_srgb(color.rgb), color.a);
    return out;
}
