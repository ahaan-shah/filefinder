// A Vulkan driver for a GPU vendor this box does not hold is disabled before the probe and before qs.
use crate::vulkan::{is_card, is_hasvk_intel, is_render_node, parse_hex_id, PCI_VENDOR_NVIDIA};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

// The manifest inventory lives in its own file, read here and by the probe cache's key.
#[path = "icdmanifests.rs"]
pub(crate) mod manifests;
use manifests::{manifests_in, Manifest, SOFTWARE};

// The filter's names and its child hand-off live in the library, so the GUI's own spawns drop it too.
pub use filefinder::vkexclusion::{drop_exclusion, MARKER};
use filefinder::vkexclusion::{owned, DISABLE};
// Each of these is the operator choosing drivers, which a launch never second-guesses.
const OPERATOR_CHOICES: [&str; 5] = ["VK_DRIVER_FILES", "VK_ICD_FILENAMES", "VK_ADD_DRIVER_FILES", "VK_LOADER_DRIVERS_SELECT", DISABLE];
// A loader settings file can add drivers or choose them outright, so its presence is an operator choice too.
pub(crate) const SETTINGS_FILE: &str = "vulkan/loader_settings.d/vk_loader_settings.json";
// PCI base class 0x03 is a display controller: VGA, 3D and other display all carry it.
pub(crate) const PCI_CLASS_DISPLAY: u32 = 0x03;
// A PCI class code carries its base class in bits 16 to 23.
pub(crate) const PCI_CLASS_SHIFT: u32 = 16;
// The loader reads only the first 16 entries of its filter (MAX_ADDITIONAL_FILTERS) and drops the rest silently.
const LOADER_FILTERS: usize = 16;

// Before the probe and qs in every arm; the launcher is single threaded until exec, so these writes are sound.
pub fn exclude_absent_vendors() {
    let roots = xdg_roots(|name| std::env::var_os(name));
    let filter = decide_exclusion(|name| std::env::var_os(name), Path::new("/sys/bus/pci/devices"), Path::new("/sys/class/drm"), &roots);
    // A filter its marker names is a parent Filefinder's, so it goes with its marker before this launch writes its own.
    if owned(std::env::var_os(DISABLE).as_deref(), std::env::var_os(MARKER).as_deref()) {
        std::env::remove_var(DISABLE);
    }
    // A launch with nothing to remove writes nothing: a setenv racing another thread's getenv is the hazard.
    if std::env::var_os(MARKER).is_some() {
        std::env::remove_var(MARKER);
    }
    if let Some(filter) = filter {
        std::env::set_var(DISABLE, &filter);
        std::env::set_var(MARKER, &filter);
    }
}

// The filter to write, or None: a stale marker is re-decided, an operator choice or settings file wins, else absent vendors.
pub(crate) fn decide_exclusion(var: impl Fn(&str) -> Option<OsString>, pci: &Path, drm: &Path, roots: &[PathBuf]) -> Option<String> {
    let stale = owned(var(DISABLE).as_deref(), var(MARKER).as_deref());
    if operator_chose_drivers(|name| if stale && name == DISABLE { None } else { var(name) }) {
        return None;
    }
    if roots.iter().any(|root| root.join(SETTINGS_FILE).exists()) {
        return None;
    }
    let dirs: Vec<PathBuf> = roots.iter().map(|root| root.join("vulkan/icd.d")).collect();
    let names = absent_vendor_manifests(pci, drm, &dirs, |name| var(name));
    (!names.is_empty()).then(|| names.join(","))
}

// Empty is absent, the rule QSG_RHI_BACKEND and the pin's loader variables already follow.
fn operator_chose_drivers(var: impl Fn(&str) -> Option<OsString>) -> bool {
    OPERATOR_CHOICES.iter().any(|name| var(name).is_some_and(|value| !value.is_empty()))
}

// Sample input: XDG_DATA_DIRS="/usr/share:/usr/local/share" gives one root per entry, empties dropped.
// Every root the loader searches, in raw OsStrings so one non-UTF-8 path loses nothing.
pub(crate) fn xdg_roots(var: impl Fn(&str) -> Option<OsString>) -> Vec<PathBuf> {
    let set = |name: &str| var(name).filter(|value| !value.is_empty()).map(PathBuf::from);
    let list = |name: &str| var(name).map(|value| std::env::split_paths(&value).filter(|dir| !dir.as_os_str().is_empty()).collect::<Vec<_>>()).unwrap_or_default();
    let home = set("HOME");
    let mut roots: Vec<PathBuf> = Vec::new();
    roots.extend(set("XDG_CONFIG_HOME").or_else(|| home.as_ref().map(|h| h.join(".config"))));
    roots.extend(list("XDG_CONFIG_DIRS"));
    roots.extend(["/etc/xdg", "/etc"].map(PathBuf::from));
    roots.extend(set("XDG_DATA_HOME").or_else(|| home.as_ref().map(|h| h.join(".local/share"))));
    roots.extend(list("XDG_DATA_DIRS"));
    roots.extend(["/usr/local/share", "/usr/share"].map(PathBuf::from));
    let mut unique: Vec<PathBuf> = Vec::new();
    for root in roots {
        if !unique.contains(&root) {
            unique.push(root);
        }
    }
    unique
}

// Split from exclude_absent_vendors so a test can drive it against a fake sysfs and fake manifest directories.
fn absent_vendor_manifests(pci: &Path, drm: &Path, dirs: &[PathBuf], var: impl Fn(&str) -> Option<OsString>) -> Vec<String> {
    let Some(mut present) = present_devices(pci, drm) else {
        return Vec::new();
    };
    let Some(manifests) = manifests_in(dirs) else {
        return Vec::new();
    };
    // Loading NVIDIA's driver powers a runtime-suspended dGPU back up, seconds of launch on a hybrid laptop for a GPU the window never draws on.
    // Awake but driving no screen it is as unused, and its driver is still the largest thing the process would map.
    if nvidia_asleep(pci) || (nvidia_idle(drm, var) && drives_another(&manifests, &present)) {
        present.retain(|(vendor, _)| *vendor != PCI_VENDOR_NVIDIA);
    }
    excluded(&manifests, &present)
}

// True when every NVIDIA display device is runtime-suspended and another vendor's GPU is here to draw on.
// A suspended GPU scans out no display, so the compositor and this window are on the other one; reading the status wakes nothing.
// Sample input: /sys/bus/pci/devices/0000:01:00.0 with vendor 0x10de and power/runtime_status "suspended", beside an Intel 0000:00:02.0.
fn nvidia_asleep(pci: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(pci) else { return false };
    let (mut nvidia, mut other) = (false, false);
    for entry in entries.flatten() {
        let device = entry.path();
        let read = |name: &str| std::fs::read_to_string(device.join(name)).ok().and_then(|raw| parse_hex_id(&raw));
        if !read("class").is_some_and(|class| class >> PCI_CLASS_SHIFT == PCI_CLASS_DISPLAY) {
            continue;
        }
        match read("vendor") {
            Some(PCI_VENDOR_NVIDIA) => {
                let status = std::fs::read_to_string(device.join("power/runtime_status")).unwrap_or_default();
                if status.trim() != "suspended" {
                    return false;
                }
                nvidia = true;
            }
            Some(_) => other = true,
            None => return false,
        }
    }
    nvidia && other
}

// An awake NVIDIA card is given up only for a card that has a driver of its own; without one the window would draw on the CPU.
fn drives_another(manifests: &[Manifest], present: &[(u32, u32)]) -> bool {
    let other: Vec<(u32, u32)> = present.iter().copied().filter(|(vendor, _)| *vendor != PCI_VENDOR_NVIDIA).collect();
    drives(manifests, &other)
}

// Whether a GPU that is here has a driver installed, the CPU one aside.
fn drives(manifests: &[Manifest], present: &[(u32, u32)]) -> bool {
    let hasvk_class_here = present.iter().any(|id| is_hasvk_intel(*id));
    manifests.iter().any(|(_, vendor, hasvk)| {
        vendor.is_some_and(|id| id != SOFTWARE && present.iter().any(|(held, _)| *held == id)) && (!hasvk || hasvk_class_here)
    })
}

// Each of these asks for a GPU by name, so an idle NVIDIA one may be exactly the one that is wanted.
const OFFLOAD_CHOICES: [&str; 4] = ["__NV_PRIME_RENDER_OFFLOAD", "__VK_LAYER_NV_optimus", "DRI_PRIME", "MESA_VK_DEVICE_SELECT"];
// The compositor's own list of cards, its renderer first.
const COMPOSITOR_CARDS: [&str; 2] = ["AQ_DRM_DEVICES", "WLR_DRM_DEVICES"];

// True when no NVIDIA card has a screen connected, another vendor's card does, and nothing in the environment asks for NVIDIA.
// Sample input: card0 (0x10de) with card0-HDMI-A-1/status "disconnected", beside card1 (0x8086) with card1-eDP-1/status "connected".
fn nvidia_idle(drm: &Path, var: impl Fn(&str) -> Option<OsString>) -> bool {
    let set = |name: &str| var(name).filter(|value| !value.is_empty());
    if OFFLOAD_CHOICES.iter().any(|name| set(name).is_some()) {
        return false;
    }
    let vendor = |card: &str| std::fs::read_to_string(drm.join(card).join("device/vendor")).ok().and_then(|raw| parse_hex_id(&raw));
    // A list this cannot follow, a by-path link among them, decides nothing.
    for name in COMPOSITOR_CARDS {
        let Some(list) = set(name) else { continue };
        let list = list.to_string_lossy().into_owned();
        let first = list.split(':').next().and_then(|path| path.strip_prefix("/dev/dri/")).unwrap_or_default();
        if !is_card(first) || !vendor(first).is_some_and(|id| id != PCI_VENDOR_NVIDIA) {
            return false;
        }
    }
    let Ok(entries) = std::fs::read_dir(drm) else { return false };
    let mut other = false;
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let Some((card, _)) = name.split_once('-').filter(|(card, _)| is_card(card)) else { continue };
        let status = std::fs::read_to_string(entry.path().join("status")).unwrap_or_default();
        if status.trim() == "disconnected" {
            continue;
        }
        match vendor(card) {
            Some(id) if id != PCI_VENDOR_NVIDIA => other |= status.trim() == "connected",
            _ => return false,
        }
    }
    other
}

// Every display device as (vendor, device), or None when the box holds a GPU this cannot name, so nothing is excluded.
// Sample input: /sys/bus/pci/devices/0000:03:00.0 with class 0x030000, vendor 0x1002 and device 0x744c, and drm card1 on that device.
fn present_devices(pci: &Path, drm: &Path) -> Option<Vec<(u32, u32)>> {
    let mut devices = Vec::new();
    for entry in std::fs::read_dir(pci).ok()? {
        let device = entry.ok()?.path();
        let class = parse_hex_id(&std::fs::read_to_string(device.join("class")).ok()?)?;
        if class >> PCI_CLASS_SHIFT != PCI_CLASS_DISPLAY {
            continue;
        }
        let vendor = parse_hex_id(&std::fs::read_to_string(device.join("vendor")).ok()?)?;
        // An unreadable device id names no class, so it decides nothing, exactly as an unreadable vendor does.
        let id = parse_hex_id(&std::fs::read_to_string(device.join("device")).ok()?)?;
        if !devices.contains(&(vendor, id)) {
            devices.push((vendor, id));
        }
    }
    for entry in std::fs::read_dir(drm).ok()? {
        let entry = entry.ok()?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if !is_card(&name) && !is_render_node(&name) {
            continue;
        }
        let device = entry.path().join("device");
        // A card off the PCI bus, a SoC GPU, a virtio-mmio GPU or an evdi dock, has no PCI vendor, and any ICD might drive it.
        if std::fs::read_link(device.join("subsystem")).ok()?.file_name()? != "pci" {
            return None;
        }
        let vendor = parse_hex_id(&std::fs::read_to_string(device.join("vendor")).ok()?)?;
        let id = parse_hex_id(&std::fs::read_to_string(device.join("device")).ok()?)?;
        if !devices.contains(&(vendor, id)) {
            devices.push((vendor, id));
        }
    }
    (!devices.is_empty()).then_some(devices)
}

// Disabled only when every case-insensitive namesake names an absent vendor or a hasvk with no hasvk-class GPU here, NVIDIA's names first.
fn excluded(manifests: &[Manifest], present: &[(u32, u32)]) -> Vec<String> {
    let absent = |vendor: &Option<u32>| vendor.is_some_and(|id| !present.iter().any(|(held, _)| *held == id));
    let hasvk_class_here = present.iter().any(|id| is_hasvk_intel(*id));
    // The CPU driver goes only beside one for a GPU that is here; should that one fail, the window still has OpenGL.
    let hardware = drives(manifests, present);
    let useless = |entry: &Manifest| {
        (absent(&entry.1) && (entry.1 != Some(SOFTWARE) || hardware)) || (entry.2 && !hasvk_class_here)
    };
    let mut names: Vec<(bool, String)> = manifests
        .iter()
        .filter(|(name, _, _)| literal_glob(name))
        .filter(|(name, _, _)| {
            manifests
                .iter()
                .filter(|(other, _, _)| other.eq_ignore_ascii_case(name))
                .all(useless)
        })
        .map(|(name, vendor, _)| (*vendor != Some(PCI_VENDOR_NVIDIA), name.to_ascii_lowercase()))
        .collect();
    // One entry a name, kept NVIDIA's if any namesake is, then NVIDIA's names ahead of the rest.
    names.sort_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0)));
    names.dedup_by(|later, earlier| later.1 == earlier.1);
    names.sort();
    names.into_iter().take(LOADER_FILTERS).map(|(_, name)| name).collect()
}

// A comma splits the loader's list and a star or tilde is special in it, so only a name the filter reads literally is written.
fn literal_glob(name: &str) -> bool {
    !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"._+-".contains(&b))
}

#[cfg(test)]
#[path = "icdexclude_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "icdexclude_manifests_tests.rs"]
mod manifest_tests;
