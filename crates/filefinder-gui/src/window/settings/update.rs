use crate::state::Shell;
use gpui::{Context, Window};

// Update checking is stripped from this build: nothing polls, asks a package source or launches an updater.
impl Shell {
    /// The background menu hides its Update Filefinder row while this is empty.
    pub(crate) fn menu_update_version(&self) -> String {
        String::new()
    }

    pub(crate) fn settings_update(&mut self, _manual: bool, _window: &Window, _cx: &mut Context<Self>) {}
}
