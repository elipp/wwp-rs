//! Draws all of them before any comes again (`RandomList`, 0x4356f0).

#[derive(Clone, Debug)]
pub(crate) struct Bag<T> {
    pub(crate) left: Vec<T>,
    drawn: Vec<T>,
}

impl<T: Copy> Bag<T> {
    /// Not empty.
    pub(crate) fn new(left: Vec<T>) -> Self {
        Self { left, drawn: Vec::new() }
    }

    pub(crate) fn draw(&mut self, dice: u32) -> T {
        let one = self.left.swap_remove((dice & 0xffff) as usize % self.left.len());
        self.drawn.push(one);
        if self.left.is_empty() {
            std::mem::swap(&mut self.left, &mut self.drawn);
        }
        one
    }
}
