//! ProviderSend against a fake backend.
use super::seams::{Action, ProviderState, Wire};
use super::ProviderSend;
use filefinder::i18n::{I18n, Paths};
use filefinder::ui_logic_mn1::entry::Text;
use filefinder::ui_logic_sd1::providers::{Facts, Role, Tool};
use std::cell::RefCell;
use std::path::PathBuf;
mod browser;
mod devices;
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
    let here = Tool {
        installed: true,
        reason: String::new(),
    };
    Facts {
        localsend: here.clone(),
        taildrop: here,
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
    Role::ALL.iter().map(|role| on(role.plugin_id())).collect()
}

// A sender whose menu just opened with everything on.
fn opened() -> (ProviderSend, Fake, I18n) {
    let mut send = ProviderSend::default();
    send.menu_opened(&facts(), Some(&states()), &[]);
    (send, Fake::default(), english())
}

fn peers(id: u64, looking: bool, found: &[(&str, &str)], reason: &str) -> String {
    let rows: Vec<String> = found
        .iter()
        .map(|(id, name)| format!(r#"{{"id":"{id}","name":"{name}","address":"10.0.0.{}"}}"#, id.len()))
        .collect();
    format!(
        r#"{{"t":"localsendpeers","via":"localsend","id":{id},"looking":{looking},"peers":[{}],"reason":"{reason}"}}"#,
        rows.join(",")
    )
}

fn labels(send: &ProviderSend, role: Role) -> Vec<&str> {
    send.peers_for(role)
        .iter()
        .map(|peer| peer.label.as_str())
        .collect()
}
