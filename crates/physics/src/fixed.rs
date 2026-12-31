//! 16.16 numbers. Angles: 0x10000 is a full turn, 0 up, clockwise; the direction of one is (sin, -cos).

use std::sync::LazyLock;

pub const ONE: i32 = 0x10000;

/// Truncates toward zero, unlike `>> 16`. 0x483e40.
pub fn mul(a: i32, b: i32) -> i32 {
    (a as i64 * b as i64 / ONE as i64) as i32
}

/// Truncates toward zero. 0x483e60.
pub fn div(a: i32, b: i32) -> i32 {
    // The original converts an infinity, whose low half is 0.
    if b == 0 { 0 } else { (a as i64 * ONE as i64 / b as i64) as i32 }
}

/// 0x933d10.
static SINES: LazyLock<[i32; 1281]> =
    LazyLock::new(|| std::array::from_fn(|i| ((std::f64::consts::TAU * i as f64 / 1024.0).sin() * 65536.0) as i32));

fn sine(angle: i32, offset: usize) -> i32 {
    let i = (angle >> 6 & 0x3ff) as usize + offset;
    SINES[i] + mul(SINES[i + 1] - SINES[i], (angle & 0x3f) << 10)
}

/// 0x483ea0.
pub fn sin(angle: i32) -> i32 {
    sine(angle, 0)
}

/// 0x483ef0.
pub fn cos(angle: i32) -> i32 {
    sine(angle, 256)
}

/// Makes `v` a unit vector and returns its length; one of length 0 is left alone. 0x4840c0.
/// The f32 roundings are the original's; between them it is assumed to run at f64 precision.
pub fn normalize(v: &mut [i32; 2]) -> i32 {
    let [x, y] = v.map(|a| (a as f64 / 65536.0) as f32 as f64);
    let square = (x * x + y * y) as f32;
    let length = ((square as f64).sqrt() as f32 as f64 * 65536.0) as i32;
    if length != 0 {
        *v = v.map(|a| (a as f64 * 65536.0 / (length as f32) as f64) as i32);
    }
    length
}

/// Of a ratio within +-1.0. 0x483f40; its floats are all exact.
fn small_atan(x: i32) -> i32 {
    let square = mul(x, x);
    let sum = [0x15cb, 0x2e1d, 0x548e, 0xfff7].iter().fold(1365, |sum, k| k - mul(sum, square));
    (mul(sum, x) as i64 * ONE as i64 / 411774) as i32
}

/// Of any ratio. 0x483ff0.
pub(crate) fn atan(x: i32) -> i32 {
    let angle = match x {
        ..-0x10000 => -0x4000 - small_atan(div(ONE, x)),
        -0x10000..=0x10000 => small_atan(x),
        _ => 0x4000 - small_atan(div(ONE, x)),
    };
    angle & 0xffff
}

/// The angle of direction (x, -up). 0x484160.
pub fn atan2(x: i32, up: i32) -> i32 {
    let angle = if x.abs() + up.abs() < 6 {
        0
    } else if up.abs() < x.abs() {
        (if x >= 0 { 0x4000 } else { -0x4000 }) - small_atan(div(up, x))
    } else {
        small_atan(div(x, up)) + if up < 0 { 0x8000 } else { 0 }
    };
    angle & 0xffff
}

/// The logic random; returns the new seed. 0x432570.
pub fn random(seed: &mut u32, tick: i32) -> u32 {
    *seed = (tick as u32).wrapping_add(*seed).wrapping_mul(0x19660d).wrapping_add(0x3c6ef35f);
    *seed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncates_toward_zero() {
        assert_eq!([mul(-1, 0x8000), mul(-3, 0x8000), mul(3, 0x8000), mul(-0x18000, 0x8000)], [0, -1, 1, -0xc000]);
        assert_eq!([div(-1, 0x30000), div(-ONE, 3 * ONE), div(ONE, -3 * ONE)], [0, -0x5555, -0x5555]);
    }

    #[test]
    fn sines() {
        assert_eq!([0, 0x4000, 0x8000, 0xc000, 0x10000, -0x4000].map(sin), [0, ONE, 0, -ONE, 0, -ONE]);
        assert_eq!([0, 0x4000, 0x8000, 0xc000, 0xffff].map(cos), [ONE, 0, -ONE, 0, 65535]);
        // 46340.95: the table truncates.
        assert_eq!([sin(0x2000), cos(0x2000), cos(0x6000)], [46340, 46340, -46340]);
        // Halfway between 0 and 402.
        assert_eq!([sin(0x20), sin(0x40)], [201, 402]);
    }

    #[test]
    fn angles() {
        let angles = [[0, 1], [1, 1], [1, 0], [1, -1], [0, -1], [-1, 0]].map(|[x, up]| atan2(x * ONE, up * ONE));
        assert_eq!(angles, [0, 0x2000, 0x4000, 0x6000, 0x8000, 0xc000]);
        assert_eq!(atan2(2, 3), 0);
    }

    #[test]
    fn normalizes() {
        let mut v = [3 * ONE, -4 * ONE];
        assert_eq!((normalize(&mut v), v), (5 * ONE, [0x9999, -0xcccc]));
        let mut v = [0, 0];
        assert_eq!((normalize(&mut v), v), (0, [0, 0]));
    }

    #[test]
    fn random_depends_on_the_tick() {
        let (mut a, mut b) = (0, 0);
        assert_eq!(random(&mut a, 0), 0x3c6ef35f);
        assert_eq!(random(&mut b, 1), 0x3c6ef35f + 0x19660d);
    }
}
