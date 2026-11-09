//! Provider actions keep their ordering and reply ownership on the originating pane.
use super::{Action, Shell};
use gpui::{Context, Window};

impl Shell {
    // Says go to the footer.
    pub(in crate::g2::sd1) fn provider_actions(
        &mut self,
        _side: usize,
        actions: Vec<Action>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        for action in actions {
            match action {
                Action::Say(text, error) => {
                    self.status_messages(cx, |messages, now| {
                        messages.say(
                            &text,
                            error,
                            "",
                            filefinder::ui_logic_fb1::status::Hint::None,
                            now,
                        );
                    });
                }
            }
        }
    }
}
