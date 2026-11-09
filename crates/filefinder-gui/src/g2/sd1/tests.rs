//! ProviderSend against a fake backend; review round 1 findings with a unit shape have a named case.
use super::seams::{Action, ProviderState, Wire};
use super::ProviderSend;
use filefinder::i18n::{I18n, Paths};
use filefinder::ui_logic_sd1::providers::{Facts, Role, PLUGIN_LOCALSEND};
use std::cell::RefCell;
use std::path::PathBuf;
mod browser;
mod localsend;
mod plugins;

#[derive(Default)]
struct Fake {
    lines: RefCell<Vec<String>>,
    dead: RefCell<bool>,
}

impl Wire for Fake {
    fn send(&self, line: String) -> bool {
        if *self.dead.borrow() {
            return false;
        }
        self.lines.borrow_mut().push(line);
        true
    }
}

fn english() -> I18n {
    let none = PathBuf::from("/nonexistent/filefinder-sd1");
    I18n::load(Paths {
        omarchy: none.clone(),
        language_file: none,
        catalogs: Vec::new(),
    })
}

fn facts() -> Facts {
    Facts {
        localsend_command: "/usr/bin/localsend-cli".into(),
        localsend_reason: String::new(),
        ..Facts::default()
    }
}

fn on(plugin: &str) -> ProviderState {
    ProviderState {
        plugin: plugin.into(),
        enabled: true,
        failed: false,
    }
}

fn states() -> Vec<ProviderState> {
    vec![on(PLUGIN_LOCALSEND)]
}

