//! A sprite's queue of animations (0x401210, 0x401310). Part of the logic: worms' states end with them.

use std::collections::VecDeque;

use crate::fixed::{ONE, div, mul};

/// Bit of an id: plays backward.
pub const REVERSED: u32 = 0x400;
/// Pending ones at most.
const ROOM: usize = 15;
/// 1 / 50 s.
const TICK: i32 = 0x51e;

pub struct Info {
    pub id: u32,
    /// Frames a second; 0: the phase is set by the worm.
    pub speed: i32,
    /// As in the bank. There and back again takes 2 n - 1.
    pub frames: i32,
    /// `loader::anim::Anim::flags`: 1 loops, 2 there and back.
    pub flags: u16,
}

const fn info(id: u32, speed: i32, frames: i32, flags: u16) -> Info {
    Info { id, speed, frames, flags }
}

/// The worms'; the last one in `water.bnk`, the others in `mainspr.bnk`. Checked by `needs_game_animations`.
pub const INFOS: [Info; 96] = [
    info(0x94, 0, 15, 1),
    info(0x97, 0, 15, 1),
    info(0x9a, 0, 13, 0),
    info(0x9d, 0, 19, 0),
    info(0x9e, 0, 64, 1),
    info(0x9f, 0, 64, 1),
    info(0xa0, 0, 64, 1),
    info(0xb2, 25, 1, 1),
    info(0xb3, 25, 1, 1),
    info(0xb4, 25, 1, 1),
    info(0xb5, 25, 1, 1),
    info(0xbe, 25, 13, 3),
    info(0xc4, 25, 20, 3),
    info(0xc7, 25, 13, 3),
    info(0x118, 25, 10, 0),
    info(0x11b, 25, 6, 0),
    info(0x11e, 25, 9, 0),
    info(0x121, 25, 7, 0),
    info(0x122, 35, 22, 0),
    info(0x123, 25, 9, 0),
    info(0x126, 25, 13, 0),
    info(0x127, 25, 8, 0),
    info(0x12a, 25, 17, 0),
    info(0x12b, 25, 17, 3),
    info(0x12c, 25, 6, 0),
    info(0x12f, 25, 42, 0),
    info(0x130, 25, 6, 0),
    info(0x133, 25, 22, 0),
    info(0x136, 25, 36, 0),
    info(0x139, 25, 15, 0),
    info(0x13c, 25, 15, 0),
    info(0x145, 25, 10, 0),
    info(0x148, 25, 10, 0),
    info(0x14b, 25, 10, 0),
    info(0x14e, 25, 10, 0),
    info(0x151, 25, 10, 0),
    info(0x154, 25, 8, 0),
    info(0x157, 25, 10, 0),
    info(0x15a, 25, 10, 0),
    info(0x163, 25, 10, 0),
    info(0x169, 25, 10, 0),
    info(0x172, 25, 13, 0),
    info(0x175, 25, 4, 1),
    info(0x176, 25, 6, 0),
    info(0x179, 25, 5, 0),
    info(0x17c, 25, 10, 0),
    info(0x183, 15, 20, 0),
    info(0x186, 25, 24, 0),
    info(0x189, 25, 12, 0),
    info(0x18c, 25, 11, 0),
    info(0x18d, 25, 9, 0),
    info(0x190, 25, 10, 0),
    info(0x199, 25, 15, 0),
    info(0x19c, 25, 23, 0),
    info(0x19f, 25, 4, 0),
    info(0x1a2, 25, 18, 0),
    info(0x1a5, 50, 26, 0),
    info(0x1b7, 25, 10, 0),
    info(0x1ba, 25, 10, 0),
    info(0x1bd, 25, 10, 0),
    info(0x1c0, 25, 7, 0),
    info(0x1c6, 25, 7, 0),
    info(0x1ee, 25, 10, 0),
    info(0x1f1, 25, 10, 0),
    info(0x1f4, 25, 10, 0),
    info(0x1f7, 25, 10, 0),
    info(0x200, 25, 10, 0),
    info(0x203, 25, 10, 0),
    info(0x206, 35, 60, 0),
    info(0x208, 25, 2, 3),
    info(0x209, 25, 2, 3),
    info(0x20a, 25, 2, 3),
    info(0x20c, 25, 3, 3),
    info(0x20d, 25, 3, 3),
    info(0x213, 0, 32, 0),
    info(0x216, 0, 32, 0),
    info(0x219, 0, 32, 0),
    info(0x21f, 0, 32, 0),
    info(0x225, 0, 32, 0),
    info(0x228, 0, 32, 0),
    info(0x22b, 0, 32, 0),
    info(0x22e, 0, 32, 0),
    info(0x231, 0, 32, 0),
    info(0x23a, 0, 32, 0),
    info(0x23d, 0, 32, 0),
    info(0x240, 0, 32, 0),
    info(0x243, 0, 32, 0),
    info(0x246, 0, 32, 0),
    info(0x249, 0, 32, 0),
    info(0x24c, 0, 32, 0),
    info(0x24f, 0, 32, 0),
    info(0x252, 0, 32, 0),
    info(0x255, 0, 32, 0),
    info(0x258, 0, 32, 0),
    info(0x25b, 0, 32, 0),
    info(0x28d, 25, 10, 3),
];

/// Speed (16.16), frames (16.16), loops.
fn look_up(id: u32) -> (i32, i32, bool) {
    let info = INFOS.iter().find(|i| i.id == id & !REVERSED).expect("a worm's animation");
    let frames = if info.flags & 2 != 0 { 2 * info.frames - 1 } else { info.frames };
    (info.speed << 16, frames << 16, info.flags & 1 != 0)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Queue {
    /// 0: none.
    pub id: u32,
    /// Of the current one; the last one's goes on past 1.0.
    pub phase: i32,
    next: VecDeque<(u32, i32)>,
}

impl Queue {
    /// 0x401080.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn push(&mut self, id: u32) {
        self.push_at(id, 0);
    }

    pub fn push_at(&mut self, id: u32, phase: i32) {
        if self.next.len() < ROOM {
            self.next.push_back((id, phase));
            if self.id == 0 {
                self.pop();
            }
        }
    }

    fn pop(&mut self) {
        if let Some((id, phase)) = self.next.pop_front() {
            (self.id, self.phase) = (id, phase);
        }
    }

    /// Only if the animation does not run by itself.
    pub fn set_phase(&mut self, phase: i32) {
        if self.id != 0 && look_up(self.id).0 == 0 {
            self.phase = phase;
        }
    }

    pub fn advance(&mut self) {
        let mut time = TICK;
        while self.id != 0 && time != 0 {
            let (speed, frames, loops) = look_up(self.id);
            let before = self.phase;
            self.phase += div(mul(time, speed), frames);
            if self.next.is_empty()
                || (self.phase ^ before) & !0xffff == 0 && (loops || self.phase < ONE) && speed != 0
            {
                return;
            }
            // (All of the time again, not what is left of it.)
            time = if speed == 0 { 0 } else { div(mul(self.phase - before, frames), speed) };
            self.pop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Updates until the last one of them ends.
    fn updates(ids: &[u32]) -> i32 {
        let mut queue = Queue::default();
        ids.iter().for_each(|&id| queue.push(id));
        let mut n = 0;
        while queue.id != ids[ids.len() - 1] || queue.phase < ONE {
            queue.advance();
            n += 1;
        }
        n
    }

    #[test]
    fn lengths() {
        let ids: [&[u32]; 9] =
            [&[0x118], &[0x11b], &[0x11e], &[0x133], &[0x136], &[0x122], &[0x12f, 0x130], &[0x145], &[0x206]];
        assert_eq!(ids.map(updates), [21, 13, 19, 45, 73, 32, 97, 21, 86]);
    }

    #[test]
    fn a_still_one_gives_way_at_once() {
        let mut queue = Queue::default();
        queue.push_at(0x24c, 0x1234);
        queue.advance();
        assert_eq!((queue.id, queue.phase), (0x24c, 0x1234));
        queue.push_at(0x25b, 0x4321);
        queue.advance();
        assert_eq!((queue.id, queue.phase), (0x25b, 0x4321));
    }
}
