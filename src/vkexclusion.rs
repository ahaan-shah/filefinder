//! The Vulkan driver filter a launch writes for itself, and how a child is handed the environment without it.
//! Shared by the launcher (src/icdexclude.rs writes the filter) and the GUI's own spawns, which must not pass it on:
//! the filter can name a GPU that is present but asleep, and a program Filefinder starts may want that GPU.
use std::ffi::OsStr;
use std::process::Command;

// The loader's own filter: comma-separated, case-insensitive globs over manifest file names, read at vkCreateInstance.
pub const DISABLE: &str = "VK_LOADER_DRIVERS_DISABLE";
// Holds the exact filter Filefinder wrote, so a filter that differs from it is the operator's even when the marker leaked.
pub const MARKER: &str = "FILEFINDER_VK_DISABLE";

// Undo this launcher's exclusion for a child, leaving an operator's own filter untouched.
pub fn drop_exclusion(command: &mut Command) {
    let marker = std::env::var_os(MARKER);
    if owned(std::env::var_os(DISABLE).as_deref(), marker.as_deref()) {
        command.env_remove(DISABLE);
    }
    if marker.is_some() {
        command.env_remove(MARKER);
    }
}

// Sample input: filter "nvidia_icd.json" beside marker "nvidia_icd.json" is Filefinder's; beside "1" or nothing it is the operator's.
pub fn owned(filter: Option<&OsStr>, marker: Option<&OsStr>) -> bool {
    matches!((filter, marker), (Some(filter), Some(marker)) if !marker.is_empty() && filter == marker)
}
