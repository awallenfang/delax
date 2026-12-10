pub use splinter::data::channels::{BufferChannel, Channels};

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Heads {
    pub read: f32,
    pub write: f32,
}
