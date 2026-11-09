//! The rail's local source paths, read together on its existing mount poll.
use std::path::PathBuf;

#[derive(Clone)]
pub(crate) struct Sources {
    pub home: PathBuf,
    pub mountinfo: PathBuf,
}

impl Default for Sources {
    fn default() -> Self {
        let home = if cfg!(test) {
            PathBuf::new()
        } else {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
        };
        Self {
            mountinfo: "/proc/self/mountinfo".into(),
            home,
        }
    }
}

impl Sources {
    pub fn read_mountinfo(&self) -> String {
        std::fs::read_to_string(&self.mountinfo).unwrap_or_default()
    }

    pub fn load_rows(
        &self,
        gio: &str,
        marks: &str,
        info: &str,
    ) -> Vec<filefinder::ui_logic_pl1::RailEntry> {
        let mut rows = filefinder::ui_logic_pl2::rail::rebuild(
            gio,
            &filefinder::ui_logic_pl1::mounts::non_file_bookmarks(marks),
            info,
        );
        let local = filefinder::ui_logic_pl2::cloud::rows(info, &self.home.to_string_lossy());
        let at = rows
            .iter()
            .position(|row| !row.path.is_empty())
            .unwrap_or(rows.len());
        rows.splice(at..at, local);
        rows
    }
}
