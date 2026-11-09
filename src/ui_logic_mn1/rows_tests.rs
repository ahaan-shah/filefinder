//! tests/js/menu.js row rules and menuhunt.js eligibility: providers, state words, permissions, flyouts and steps.
use super::build::{listing_entries, Context};
use super::entry::{Entry, Text};
use super::refresh::{validate_choice, EMPTY_CLIPBOARD};
use super::rows::*;
use super::testkit::*;

fn st(change: impl FnOnce(&mut Context)) -> Context {
    let mut p = state();
    change(&mut p);
    p
}

fn refusal(i18n: &crate::i18n::I18n, r: &Refusal) -> String {
    let hint = r
        .hint
        .as_ref()
        .map_or_else(|| "undefined".into(), |t| t.resolve(i18n));
    format!("{}|{}|{hint}", r.disabled, r.errored)
}

fn row_refusal(i18n: &crate::i18n::I18n, e: Option<&Entry>) -> String {
    let e = e.unwrap();
    refusal(
        i18n,
        &Refusal {
            disabled: e.disabled,
            errored: e.errored,
            hint: e.hint.clone(),
        },
    )
}

#[test]
fn make_executable_and_capabilities() {
    let exe = |change: &dyn Fn(&mut Context)| {
        listing_entries(&st(|p| {
            p.hidden.clear();
            p.row_mode = 0o100644;
            p.has_shebang = true;
            p.cursor_is_target = true;
            change(p)
        }))
    };
    check(
        "Make executable shows on a script missing its bit",
        entry(&exe(&|_| {}), "makeExecutable").is_some(),
        true,
    );
    check(
        "and wears the play mark no neighbour wears",
        entry(&exe(&|_| {}), "makeExecutable").unwrap().glyph,
        Some("play"),
    );
    check(
        "without a shebang it is absent",
        entry(&exe(&|p| p.has_shebang = false), "makeExecutable").is_none(),
        true,
    );
    check(
        "with the execute bit already set it is absent too",
        entry(&exe(&|p| p.row_mode = 0o100744), "makeExecutable").is_none(),
        true,
    );
    check(
        "hunt: Make executable is absent with group execute already set",
        entry(&exe(&|p| p.row_mode = 0o100654), "makeExecutable").is_none(),
        true,
    );
    check(
        "hunt: Make executable is absent with everyone execute already set",
        entry(&exe(&|p| p.row_mode = 0o100645), "makeExecutable").is_none(),
        true,
    );
    check(
        "on a directory it is absent",
        entry(&exe(&|p| p.row_mode = 0o040755), "makeExecutable").is_none(),
        true,
    );
    check(
        "on a multi-selection it is absent",
        entry(&exe(&|p| p.selection_count = 2), "makeExecutable").is_none(),
        true,
    );
    check(
        "on a single selection that is not the cursor row it is absent",
        entry(&exe(&|p| p.cursor_is_target = false), "makeExecutable").is_none(),
        true,
    );
    check(
        "and the Menus switch takes it away like any other row",
        entry(
            &exe(&|p| p.hidden = strings(&["makeExecutable"])),
            "makeExecutable",
        )
        .is_none(),
        true,
    );
    let rows = exe(&|p| p.selection_modes = vec![0o100644]);
    let at = rows
        .iter()
        .position(|r| !r.separator && r.action == "makeExecutable")
        .unwrap();
    check(
        "it sits with Open, in the first group before Move to Trash's",
        rows[0].action == "open" && rows[..at].iter().all(|r| !r.separator),
        true,
    );
    check(
        "missing converter removes Convert",
        entry(&listing_entries(&st(|p| p.can_convert = false)), "convert").is_none(),
        true,
    );
    check(
        "missing archiver removes Compress",
        entry(
            &listing_entries(&st(|p| p.archive_formats.clear())),
            "compress",
        )
        .is_none(),
        true,
    );
    let i18n = english();
    let no_reader = listing_entries(&st(|p| {
        p.row_is_archive = true;
        p.can_extract = false;
        p.archive_formats = strings(&["zip", "tar"])
    }));
    let extract = entry(&no_reader, "extract");
    check(
        "a recognized archive with no reader keeps its Extract row",
        extract.is_some(),
        true,
    );
    check(
        "and the disabled row carries the missing reader as its reason",
        format!(
            "{}|{}|{}",
            extract.unwrap().disabled,
            hint(&i18n, extract),
            extract.unwrap().hint_wrap
        ),
        "true|7-Zip is not installed|true".into(),
    );
    check(
        "supported archive offers Extract",
        entry(
            &listing_entries(&st(|p| p.row_is_archive = true)),
            "extract",
        )
        .is_some(),
        true,
    );
}

#[test]
fn permissions_refusals() {
    let i18n = english();
    let r = |mode, count| refusal(&i18n, &permissions_entry(mode, count, &[]));
    check(
        "permissions accepts ordinary file",
        permissions_entry(0o100644, 1, &[]).disabled,
        false,
    );
    check(
        "permissions accepts directory",
        permissions_entry(0o040755, 1, &[]).disabled,
        false,
    );
    check(
        "permissions on a symlink reads as an error with one word",
        r(0o120777, 1),
        "true|true|symlink".into(),
    );
    check(
        "permissions on a row whose mode could not be read names no word",
        r(0, 1),
        "true|true|undefined".into(),
    );
    check(
        "permissions with nothing selected is refused with no kind to name",
        r(0o100644, 0),
        "true|true|undefined".into(),
    );
    check(
        "permissions with nothing selected names no kind even for a link",
        r(0o120777, 0),
        "true|true|undefined".into(),
    );
    check(
        "permissions on a fifo says special file",
        r(0o010644, 1),
        "true|true|special file".into(),
    );
    check(
        "permissions on a socket says special file",
        r(0o140644, 1),
        "true|true|special file".into(),
    );
    check(
        "and a file's row can act, so it is not red",
        r(0o100644, 1),
        "false|false|undefined".into(),
    );
    let perms = |change: &dyn Fn(&mut Context)| {
        row_refusal(
            &i18n,
            entry(
                &listing_entries(&st(|p| {
                    p.hidden.clear();
                    change(p)
                })),
                "permissions",
            ),
        )
    };
    check(
        "the menu row under a parent without execute reads red with no word",
        perms(&|p| p.row_mode = 0),
        "true|true|undefined".into(),
    );
    check(
        "the menu row for a multi-selection reads plain on files",
        perms(&|p| {
            p.selection_count = 2;
            p.selection_modes = vec![0o100644, 0o100644]
        }),
        "false|false|undefined".into(),
    );
    check(
        "and red when one of them is a link",
        perms(&|p| {
            p.selection_count = 2;
            p.selection_modes = vec![0o100644, 0o120777]
        }),
        "true|true|symlink".into(),
    );
    check(
        "and red with no word when one of them could not be read",
        perms(&|p| {
            p.selection_count = 2;
            p.selection_modes = vec![0o100644, 0]
        }),
        "true|true|undefined".into(),
    );
    check(
        "the menu row for a symlink reads the same way",
        perms(&|p| p.row_mode = 0o120777),
        "true|true|symlink".into(),
    );
    check(
        "the menu row for a folder it can change is plain",
        perms(&|p| p.row_mode = 0o040755),
        "false|false|undefined".into(),
    );
    check(
        "permissions rejects missing metadata",
        permissions_entry(0, 1, &[]).disabled,
        true,
    );
    check(
        "permissions rejects fifo",
        permissions_entry(0o010644, 1, &[]).disabled,
        true,
    );
    check(
        "permissions allows read-only inspection of special bits",
        permissions_entry(0o104755, 1, &[]).disabled,
        false,
    );
    check(
        "hidden files toggle uses inverse wording",
        i18n.tr(hidden_row(true).0),
        "Hide Hidden Files".into(),
    );
}

#[test]
fn clamp_flyouts_and_steps() {
    check("menu fits at pointer", clamp(20., 80., 300.), 20.);
    check("menu flips before shifting", clamp(270., 80., 300.), 190.);
    check(
        "oversized menu pins to near edge",
        clamp(30., 500., 300.),
        0.,
    );
    check("negative point clamps", clamp(-20., 80., 300.), 0.);
    check(
        "submenu array is recognized even when empty",
        Entry {
            submenu: Some(Vec::new()),
            ..Entry::default()
        }
        .has_submenu(),
        true,
    );
    check(
        "missing entry has no submenu",
        entry(&[], "open").is_some_and(Entry::has_submenu),
        false,
    );
    check(
        "ordinary entry has no submenu",
        Entry::row("open", Text::Key("menu.row.open"), "folder-open").has_submenu(),
        false,
    );
    let i18n = english();
    check(
        "header keeps required Name column outside toggles",
        header_entries(&[], false)
            .iter()
            .filter(|r| !r.separator)
            .map(|r| r.action.to_string())
            .collect::<Vec<_>>()
            .join(","),
        "col:mode,col:size,col:date,col:kind,toggleHidden".into(),
    );
    check(
        "cold header uses its hidden-column state",
        label(
            &i18n,
            entry(&header_entries(&strings(&["size"]), false), "col:size"),
        ),
        "Show Size".into(),
    );
    check(
        "sort submenu uses real backend order ids",
        sort_entries(false, "")
            .iter()
            .map(|r| r.id.to_string())
            .collect::<Vec<_>>()
            .join(","),
        "name,size,mtime,kind".into(),
    );
    check(
        "Sort By checks the order in effect and no other",
        sort_entries(false, "size")
            .iter()
            .map(|r| r.check == Some(true))
            .collect::<Vec<_>>(),
        vec![false, true, false, false],
    );
    let hidden_rows = listing_entries(&st(|p| p.clipboard_available = true));
    check(
        "the shipped defaults hide the Copy as row",
        entry(&hidden_rows, "copyAs").is_none(),
        true,
    );
    check(
        "and the Paste as row",
        entry(&hidden_rows, "pasteAs").is_none(),
        true,
    );
    check(
        "yet Copy as still builds its flyout from the action",
        flyout_entries("copyAs")
            .iter()
            .map(|l| l.id.to_string())
            .collect::<Vec<_>>()
            .join(","),
        "copyPath,copyName,copyStem,copydirpath,copyUri,copyQuoted".into(),
    );
    check(
        "and Paste as builds its own",
        flyout_entries("pasteAs")
            .iter()
            .map(|l| l.id.to_string())
            .collect::<Vec<_>>()
            .join(","),
        "pasteLink,pasteAbsoluteLink,pasteHardLink".into(),
    );
    check(
        "while any other action builds no flyout",
        flyout_entries("trash").len(),
        0,
    );
    check(
        "hidden Copy as with clipboard opens lone",
        submenu_for("copyAs", &hidden_rows, true),
        Submenu::Lone,
    );
    check(
        "hidden Paste as with clipboard opens lone",
        submenu_for("pasteAs", &hidden_rows, true),
        Submenu::Lone,
    );
    check(
        "hidden Paste as with empty clipboard refuses",
        submenu_for("pasteAs", &listing_entries(&state()), false),
        Submenu::Refuse,
    );
    check(
        "and names the empty-clipboard sentence",
        i18n.tr(EMPTY_CLIPBOARD),
        "There is nothing to paste; y copies and x cuts.".into(),
    );
    // 0.4.0 hides Paste As on an empty clipboard, so the shown case meets no row and refuses the same way.
    check(
        "shown Paste as with empty clipboard refuses",
        submenu_for(
            "pasteAs",
            &listing_entries(&st(|p| p.hidden.clear())),
            false,
        ),
        Submenu::Refuse,
    );
    let full = listing_entries(&st(|p| {
        p.clipboard_available = true;
        p.hidden.clear()
    }));
    check(
        "shown Paste as with clipboard opens its row",
        matches!(submenu_for("pasteAs", &full, true), Submenu::Row(_)),
        true,
    );
    check(
        "shown Copy as opens its row",
        matches!(submenu_for("copyAs", &full, true), Submenu::Row(_)),
        true,
    );
    let tags_row = vec![Entry {
        submenu: Some(vec![Entry::leaf("tag1", Text::Key("menu.row.tags"))]),
        ..Entry::row("tags", Text::Key("menu.row.tags"), "tag")
    }];
    check(
        "a Tags row opens the leaves it carries",
        submenu_for("tags", &tags_row, true),
        Submenu::Row(0),
    );
    check(
        "an action with no flyout opens nothing",
        submenu_for("trash", &full, true),
        Submenu::None,
    );
    check(
        "a known leaf with no move fires",
        lone_choice("copyAs", "copyPath", false, false, true, "a", "a"),
        Lone::Fire("copyAs:copyPath".into()),
    );
    check(
        "and names the fired action with its leaf",
        matches!(lone_choice("copyAs", "copyPath", false, false, true, "a", "a"), Lone::Fire(ref fired) if fired == "copyAs:copyPath"),
        true,
    );
    check(
        "an unknown leaf refuses",
        lone_choice("copyAs", "bogus", false, false, true, "a", "a"),
        Lone::Unknown,
    );
    check(
        "a moved selection refuses",
        lone_choice("copyAs", "copyPath", false, false, true, "a", "b"),
        Lone::Moved,
    );
    check(
        "a moved selection outranks an unknown leaf",
        lone_choice("copyAs", "bogus", false, false, true, "a", "b"),
        Lone::Moved,
    );
    check(
        "a rail move never counts as moved",
        lone_choice("copyAs", "copyPath", true, false, true, "a", "b"),
        Lone::Fire("copyAs:copyPath".into()),
    );
    let steps = vec![
        Entry::row("open", Text::Key("menu.row.open"), "folder-open"),
        Entry::separator(),
        Entry {
            disabled: true,
            ..Entry::row("cut", Text::Key("menu.row.cut"), "cut")
        },
        Entry::row("copy", Text::Key("menu.row.copy"), "copy"),
    ];
    check(
        "a step skips a separator and a disabled row",
        step_row(&steps, 0, 1),
        3,
    );
    check("and back again", step_row(&steps, 3, -1), 0);
    check(
        "an end keeps the cursor where it is",
        (step_row(&steps, 3, 1), step_row(&steps, 0, -1)),
        (3, 0),
    );
    check(
        "the opening cursor is the first row a step from before the top reaches",
        step_row(&steps[1..], -1, 1),
        2,
    );
}

#[test]
fn choices_validate_against_live_rows() {
    let i18n = english();
    let live = listing_entries(&st(|p| p.hidden = strings(&["trash"])));
    check(
        "cold ordinary validation refuses a hidden row",
        validate_choice(&live, "trash", "", false),
        Err(super::refresh::Refusal::Unavailable),
    );
    check(
        "cold sheet validation allows its hidden copy row",
        validate_choice(
            &listing_entries(&st(|p| p.hidden.clear())),
            "trash",
            "",
            false,
        ),
        Ok(()),
    );
    let all = listing_entries(&st(|p| p.hidden.clear()));
    check(
        "cold flyout validation allows a known leaf",
        validate_choice(&all, "copyAs", "copyPath", false),
        Ok(()),
    );
    check(
        "cold validation refuses an unknown leaf",
        validate_choice(&all, "copyAs", "missing", false),
        Err(super::refresh::Refusal::Unavailable),
    );
    check(
        "cold validation refuses disabled Paste",
        validate_choice(&all, "paste", "", false),
        Err(super::refresh::Refusal::Unavailable),
    );
    check(
        "cold validation refuses a moved selection",
        validate_choice(&all, "copy", "", true),
        Err(super::refresh::Refusal::Moved),
    );
    check(
        "lone copyPath refuses with its named reason",
        i18n.tr(super::refresh::Refusal::Moved.key()),
        "Selected item moved or disappeared; reopen the menu.".into(),
    );
    check(
        "lone unknown refuses with its named reason",
        i18n.tr(super::refresh::Refusal::Unavailable.key()),
        "That action is no longer available; reopen the menu.".into(),
    );
    check(
        "cold header validation ignores row identity",
        validate_choice(
            &header_entries(&strings(&["size"]), false),
            "col:size",
            "",
            false,
        ),
        Ok(()),
    );
}
