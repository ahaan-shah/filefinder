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

// Directive 71: what Filefinder can drive is localsend-cli, not the app's own window, so the row is offered
// when that is on PATH. The helper still takes a list, because a rename upstream is one name away.
fn command_json_any(names: &[&str], paths: &[PathBuf]) -> String {
    let mut answer = (false, String::new(), String::new());
    for name in names {
        answer = command(name, paths);
        if answer.0 && !answer.1.is_empty() { break; }
    }
    if !answer.0 { answer.2 = format!("{} is not installed.", names.join(" or ")); }
    format!(r#"{{"installed":{},"command":"{}","reason":"{}"}}"#, answer.0, escape(&answer.1), escape(&answer.2))
}

pub(crate) fn facts() -> String {
    let paths: Vec<PathBuf> = std::env::var_os("PATH").map(|value| std::env::split_paths(&value).collect()).unwrap_or_default();
    format!(r#"{{"localsend":{},"rclone":{}}}"#,
        command_json_any(&["localsend-cli"], &paths),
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

    // Directive 71: the row is offered when localsend-cli is on PATH, which is what the backend
    // drives; the app's own window is never opened, so its wrapper is not what this looks for.
    #[test]
    fn the_row_waits_for_the_cli_the_backend_can_actually_drive() {
        let root = TestDir::new("localsend");
        let paths = vec![root.path().to_path_buf()];
        let absent = command_json_any(&["localsend-cli"], &paths);
        assert!(absent.contains(r#""installed":false"#), "{}", absent);
        assert!(absent.contains("localsend-cli is not installed."), "{}", absent);
        // The app's own wrapper is not the CLI, and a box with only that one offers no row.
        let app = root.file("localsend", "exit 0\n");
        std::fs::set_permissions(&app, std::fs::Permissions::from_mode(0o700)).unwrap();
        assert!(command_json_any(&["localsend-cli"], &paths).contains(r#""installed":false"#));
        let cli = root.file("localsend-cli", "exit 0\n");
        std::fs::set_permissions(&cli, std::fs::Permissions::from_mode(0o700)).unwrap();
        let found = command_json_any(&["localsend-cli"], &paths);
        assert!(found.contains(r#""installed":true"#), "{}", found);
        assert!(found.contains(&escape(&cli.to_string_lossy())), "{}", found);
    }
}
