//! What moves on the land, exact in 16.16 at 50 ticks a second. Addresses are `w2.exe` functions (see `scripts/re`).
//! No looks in here; the logic random is part of the state, so its calls are kept even where the result is unused.

pub mod anim;
pub mod animal;
mod bag;
pub mod body;
mod drill;
pub mod drum;
pub mod fixed;
pub mod flame;
pub mod gas;
mod gun;
pub mod homing;
pub mod jet;
pub mod melee;
pub mod mine;
pub mod missile;
pub mod rope;
pub mod shape;
pub mod supply;
pub mod torch;
pub mod turn;
pub mod weapon;
pub mod world;
pub mod worm;
