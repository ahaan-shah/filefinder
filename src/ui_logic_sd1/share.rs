//! The ShareBrowser cursor over a server's network shares.

// The overlay over the listing slot: open flips instantly so the IPC read never races the fade.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShareBrowser {
    pub active: bool,
    pub base_uri: String,
    pub base_label: String,
    pub shares: Vec<String>,
    pub cursor: usize,
}

impl ShareBrowser {
    pub fn open(&mut self, uri: &str, label: &str, names: &[String]) {
        self.active = true;
        self.base_uri = uri.into();
        self.base_label = label.into();
        self.shares = names.to_vec();
        self.cursor = 0;
    }

    // Idempotent, so wiring it to every navigation costs nothing once already shut.
    pub fn close(&mut self) -> bool {
        if !self.active {
            return false;
        }
        self.active = false;
        true
    }

    pub fn move_cursor(&mut self, delta: i64) {
        if self.shares.is_empty() {
            return;
        }
        let next = self.cursor as i64 + delta;
        self.cursor = next.clamp(0, self.shares.len() as i64 - 1) as usize;
    }

    // The resolved share uri and name, the shape openShare() already takes for a bookmarked share.
    pub fn activate(&self) -> Option<(String, String)> {
        let name = self.shares.get(self.cursor)?;
        Some((join_uri(&self.base_uri, name), name.clone()))
    }

    // A row click makes that row the cursor and its share the pick; a gap or shut overlay picks nothing.
    pub fn pick(&mut self, row: Option<usize>) -> Option<(String, String)> {
        let row = row.filter(|row| self.active && *row < self.shares.len())?;
        self.cursor = row;
        self.activate()
    }

    // One share name per line, in cursor order; ui/Ipc.qml answers the list kept after a close too.
    pub fn entries_text(&self) -> String {
        self.shares.join("\n")
    }

    // The cursor kept as the overlay left it, as ui/Ipc.qml answers shareBrowserCursor.
    pub fn cursor_ipc(&self) -> i64 {
        self.cursor as i64
    }
}

fn join_uri(base: &str, name: &str) -> String {
    if base.ends_with('/') {
        format!("{base}{name}/")
    } else {
        format!("{base}/{name}/")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    

    #[test]
    fn the_browser_opens_shut_moves_and_activates() {
        let mut browser = ShareBrowser::default();
        assert!(!browser.close());
        browser.open("smb://nas", "nas", &["media".to_string(), "docs".to_string()]);
        assert!(browser.active);
        assert_eq!(browser.entries_text(), "media\ndocs");
        assert_eq!(browser.cursor_ipc(), 0);
        browser.move_cursor(5);
        assert_eq!(browser.cursor_ipc(), 1);
        browser.move_cursor(-5);
        assert_eq!(browser.cursor_ipc(), 0);
        assert_eq!(browser.activate(), Some(("smb://nas/media/".to_string(), "media".to_string())));
        assert!(browser.close());
        assert!(!browser.active);
        assert_eq!(browser.entries_text(), "media\ndocs", "ui/Ipc.qml keeps the list after a close");
        assert_eq!(browser.cursor_ipc(), 0, "and the cursor it was left on");
    }

    #[test]
    fn a_trailing_slash_base_joins_once_and_an_empty_list_activates_nothing() {
        let mut browser = ShareBrowser::default();
        browser.open("smb://nas/", "nas", &[]);
        assert_eq!(browser.activate(), None);
        browser.open("smb://nas/", "nas", &["media".to_string()]);
        assert_eq!(browser.activate(), Some(("smb://nas/media/".to_string(), "media".to_string())));
    }

    // ui/ShareBrowser.qml:103-108: a clicked row takes the cursor and activates; a gap never does.
    #[test]
    fn a_click_picks_its_row_and_a_gap_picks_nothing() {
        let mut browser = ShareBrowser::default();
        assert_eq!(browser.pick(Some(0)), None, "a shut overlay picks nothing");
        browser.open("smb://nas", "nas", &["media".to_string(), "docs".to_string()]);
        assert_eq!(browser.pick(None), None, "a gap picks nothing");
        assert_eq!(browser.pick(Some(2)), None, "past the last share picks nothing");
        assert_eq!(browser.cursor, 0);
        assert_eq!(browser.pick(Some(1)), Some(("smb://nas/docs/".to_string(), "docs".to_string())));
        assert_eq!(browser.cursor, 1);
    }

}
