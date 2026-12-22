//! Provider enable-state gating, one menu row per provider; the ids are pinned to st2 and mn1 by tests.
use crate::jsondoc::{self, Json};

// The st2 built-in ids carrying the send targets, as st2 builtin.rs writes them.
pub const PLUGIN_LOCALSEND: &str = "filefinder.localsend";
pub const PLUGIN_TAILSCALE: &str = "filefinder.tailscale";

// The menu rows this unit gates, as mn1 inventory.rs spells their stored ids.
pub const MENU_LOCALSEND: &str = "localsend";
pub const MENU_TAILDROP: &str = "taildrop";

// Which provider a menu row or peer list asks about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Taildrop,
    LocalSend,
}

impl Role {
    /// In the order the menu lists them.
    pub const ALL: [Self; 2] = [Self::Taildrop, Self::LocalSend];

    pub fn plugin_id(self) -> &'static str {
        match self {
            Self::Taildrop => PLUGIN_TAILSCALE,
            Self::LocalSend => PLUGIN_LOCALSEND,
        }
    }

    pub fn menu_id(self) -> &'static str {
        match self {
            Self::Taildrop => MENU_TAILDROP,
            Self::LocalSend => MENU_LOCALSEND,
        }
    }

    pub fn from_menu(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|role| role.menu_id() == id)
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

// Whether one provider can be used here, and its own reason when it cannot.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tool {
    pub installed: bool,
    pub reason: String,
}

// The backend's providers facts as one GPUI snapshot; malformed input never panics, it errs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    pub localsend: Tool,
    pub taildrop: Tool,
}

impl Facts {
    pub fn of(&self, role: Role) -> &Tool {
        match role {
            Role::Taildrop => &self.taildrop,
            Role::LocalSend => &self.localsend,
        }
    }
}

// Sample input: {"taildrop":{"installed":false,"command":"","reason":"Tailscale is not installed."}}
pub fn parse_facts(raw: &str) -> Result<Facts, String> {
    let data = jsondoc::parse(raw).map_err(|problem| format!("providers facts do not parse: {problem}"))?;
    let tool = |name: &str| Tool {
        installed: data.get(name).and_then(|facts| facts.get("installed")).and_then(Json::as_bool) == Some(true),
        reason: data.get(name).and_then(|facts| facts.get("reason")).and_then(Json::as_str).unwrap_or_default().to_string(),
    };
    Ok(Facts { localsend: tool(MENU_LOCALSEND), taildrop: tool(MENU_TAILDROP) })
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
    fn the_facts_read_each_provider_and_never_panic() {
        let facts = parse_facts(
            r#"{"localsend":{"installed":true,"command":"","reason":""},"taildrop":{"installed":false,"reason":"Tailscale is not installed."}}"#,
        )
        .unwrap();
        assert!(facts.of(Role::LocalSend).installed);
        assert_eq!(facts.of(Role::Taildrop), &Tool { installed: false, reason: "Tailscale is not installed.".into() });
        assert_eq!(parse_facts("{}").unwrap(), Facts::default());
        assert!(parse_facts("not json").is_err());
    }

    #[test]
    fn a_menu_row_names_its_own_provider() {
        for role in Role::ALL {
            assert_eq!(Role::from_menu(role.menu_id()), Some(role));
        }
        assert_eq!(Role::from_menu("rclone"), None);
    }
}
