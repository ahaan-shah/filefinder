//! Provider enable-state gating, one menu row per provider; the ids are pinned to st2 and mn1 by tests.
use crate::jsondoc::{self, Json};

// The st2 built-in id carrying the send target, as st2 builtin.rs writes it.
pub const PLUGIN_LOCALSEND: &str = "filefinder.localsend";

// The menu row this unit gates, as mn1 inventory.rs spells its stored id.
pub const MENU_LOCALSEND: &str = "localsend";

// Which provider a menu row or peer list asks about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    LocalSend,
}

impl Role {
    pub fn plugin_id(self) -> &'static str {
        PLUGIN_LOCALSEND
    }

    pub fn menu_id(self) -> &'static str {
        MENU_LOCALSEND
    }
}

// One provider: installed from the facts, enabled and failed from st2.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Provider {
    pub plugin: String,
    pub installed: bool,
    pub enabled: bool,
    pub failed: bool,
}

impl Provider {
    // The st2 contributing rule: enabled and started; any other draws nothing.
    pub fn contributing(&self) -> bool {
        self.enabled && !self.failed
    }

    // The row shows only while the binary is there, its plugin is on and Settings leaves it on.
    pub fn row_on(&self, hidden: &[String], menu_id: &str) -> bool {
        self.installed && self.contributing() && !hidden.iter().any(|id| id == menu_id)
    }
}

pub fn provider(providers: &[Provider], role: Role) -> Option<&Provider> {
    providers.iter().find(|p| p.plugin == role.plugin_id())
}

// The backend's providers facts as one GPUI snapshot; malformed input never panics, it errs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    pub localsend_installed: bool,
    pub localsend_command: String,
    // The provider's own reason when the CLI is missing; the caller words the sentence when it is empty.
    pub localsend_reason: String,
}

// Sample input: {"localsend":{"installed":false,"command":"","reason":"localsend-cli is not installed."}}
pub fn parse_facts(raw: &str) -> Result<Facts, String> {
    let data = jsondoc::parse(raw).map_err(|problem| format!("providers facts do not parse: {problem}"))?;
    let localsend = data.get("localsend");
    let field = |key: &str| localsend.and_then(|facts| facts.get(key)).and_then(Json::as_str).unwrap_or_default().to_string();
    Ok(Facts {
        localsend_installed: localsend.and_then(|facts| facts.get("installed")).and_then(Json::as_bool) == Some(true),
        localsend_command: field("command"),
        localsend_reason: field("reason"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on() -> Provider {
        Provider { plugin: PLUGIN_LOCALSEND.into(), installed: true, enabled: true, failed: false }
    }

    #[test]
    fn only_an_installed_enabled_healthy_provider_keeps_its_row() {
        let providers = vec![on()];
        let host = provider(&providers, Role::LocalSend).expect("localsend");
        assert!(host.row_on(&[], MENU_LOCALSEND));
        assert!(!host.row_on(&[MENU_LOCALSEND.to_string()], MENU_LOCALSEND));
        assert!(!Provider { enabled: false, ..on() }.row_on(&[], MENU_LOCALSEND));
        assert!(!Provider { failed: true, ..on() }.row_on(&[], MENU_LOCALSEND));
        assert!(!Provider { installed: false, ..on() }.row_on(&[], MENU_LOCALSEND));
    }

    #[test]
    fn the_facts_read_localsend_and_never_panic() {
        let facts = parse_facts(r#"{"localsend":{"installed":true,"command":"/usr/bin/localsend","reason":""}}"#).unwrap();
        assert!(facts.localsend_installed);
        assert_eq!(facts.localsend_command, "/usr/bin/localsend");
        assert!(parse_facts("not json").is_err());
    }
}
