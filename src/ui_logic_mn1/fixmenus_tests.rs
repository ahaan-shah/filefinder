//! FIX-MENUS: the menu model rows the GPUI fixes feed, Flash to drive on a zip (EY-488), Taildrop that cannot run (EY-185) and its peer mark (EY-537).
use super::{
    build::listing_entries,
    testkit::{entry, state},
    Context,
};

// Ops.js noteZip arms Flash to drive on a zip only through its one image member, as Menu.js isDiskImage reads it.
#[test]
fn fixmenus_ey488_a_zip_offers_flash_to_drive_only_with_its_image_member() {
    let zip = |member: &str| Context {
        row_name: "archive-iso.zip".into(),
        flash_zip_member: member.into(),
        ..state()
    };
    assert!(entry(&listing_entries(&zip("archive-iso.iso")), "flashDrive").is_some());
    assert!(entry(&listing_entries(&zip("")), "flashDrive").is_none());
    assert!(entry(&listing_entries(&zip("notes.txt")), "flashDrive").is_none());
}
