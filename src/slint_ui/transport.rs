pub use splinter::data::transport::{BufferStorage, FRAME_STORE};
pub use crate::slint_ui::channels::BufferChannel;

use crate::slint_ui::frames::UiFrame;

pub fn active_len_for(ch: BufferChannel) -> usize {
    FRAME_STORE
        .read::<UiFrame>()
        .map(|f| *f.active_len.get(ch))
        .unwrap_or(0)
}
