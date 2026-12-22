// Menu capability discovery reads metadata only; provider status runs on explicit UI entry.
use crate::json::escape;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

fn command(name: &str, paths: &[PathBuf]) -> (bool, String, String) {
    const ENOTDIR: i32 = 20;
    let mut unavailable = None;
    for directory in paths {
        let path = directory.join(name);
        match path.metadata() {
            Ok(meta) if meta.is_file() && meta.permissions().mode() & 0o111 != 0 =>
                return (true, path.to_string_lossy().into_owned(), String::new()),
            Ok(_) => unavailable = Some(format!("{} is not executable.", path.display())),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound || error.raw_os_error() == Some(ENOTDIR) => {
                if path.symlink_metadata().is_ok() {
                    unavailable = Some(format!("{} is a link to an item that is gone.", path.display()));
                }
            }
            Err(error) => unavailable = Some(format!("Could not inspect {}: {}.", path.display(), crate::error::io_message(&error))),
        }
    }
    match unavailable {
        Some(reason) => (true, String::new(), reason),
        None => (false, String::new(), format!("{} is not installed.", name)),
    }
}

fn command_json(name: &str, paths: &[PathBuf]) -> String {
    let (installed, command, reason) = command(name, paths);
    format!(r#"{{"installed":{},"command":"{}","reason":"{}"}}"#, installed, escape(&command), escape(&reason))
}

// LocalSend is spoken from here and needs nothing installed; Taildrop is Tailscale's own command, found only where
// a package puts it.
fn taildrop_json() -> String {
    match super::taildrop::program() {
        Some(path) => format!(r#"{{"installed":true,"command":"{path}","reason":""}}"#),
        None => r#"{"installed":false,"command":"","reason":"Tailscale is not installed."}"#.into(),
    }
}

pub(crate) fn facts() -> String {
    let paths: Vec<PathBuf> = std::env::var_os("PATH").map(|value| std::env::split_paths(&value).collect()).unwrap_or_default();
    format!(r#"{{"localsend":{{"installed":true,"command":"","reason":""}},"taildrop":{},"rclone":{}}}"#,
        taildrop_json(),
        command_json("rclone", &paths))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::testdir::TestDir;

    #[test]
    fn absence_and_an_unusable_installation_remain_distinct() {
        let root = TestDir::new("providers");
        let paths = vec![root.path().to_path_buf()];
        assert!(!command("rclone", &paths).0);
        let binary = root.file("rclone", "exit 0\n");
        let result = command("rclone", &paths);
        assert!(result.0 && result.1.is_empty() && result.2.contains("not executable"));
        std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(command("rclone", &paths), (true, binary.to_string_lossy().into_owned(), String::new()));
    }

    #[test]
    fn a_link_to_an_item_that_is_gone_says_so() {
        let root = TestDir::new("providers-dangling");
        let paths = vec![root.path().to_path_buf()];
        std::os::unix::fs::symlink(root.join("gone"), root.join("rclone")).unwrap();
        assert_eq!(command("rclone", &paths).2, format!("{} is a link to an item that is gone.", root.join("rclone").display()));
    }

    #[test]
    fn localsend_needs_nothing_installed_and_the_facts_parse() {
        let facts = filefinder::ui_logic_sd1::providers::parse_facts(&facts()).unwrap();
        assert!(facts.localsend.installed);
        assert_eq!(facts.taildrop.installed, crate::backend::taildrop::program().is_some());
        assert_eq!(facts.taildrop.reason.is_empty(), facts.taildrop.installed);
    }
}
