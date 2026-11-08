use std::process::exit;

pub(crate) fn usage(message: &str) -> ! {
    eprintln!("filefinder: {}", message);
    eprintln!("usage: filefinder [--tui|--gui] [--select <uri|path>] [path]");
    eprintln!(
        "       filefinder --tui [--cwd-file PATH] [--chooser-file PATH] [--tui-keymap PRESET] [path]"
    );
    eprintln!("       filefinder --default [off]");
    eprintln!("       filefinder --picker [off]");
    eprintln!("       filefinder --ui-state [<json patch>]");
    eprintln!("       filefinder --update [check]");
    eprintln!("       filefinder --run <path> <dev> <ino> <size> <mtime_s> <mtime_ns>");
    eprintln!("       filefinder --run-terminal <path> <dev> <ino> <size> <mtime_s> <mtime_ns>");
    eprintln!("       filefinder --open-text <path>");
    eprintln!(
        "       filefinder --open-handler <path> <desktop id> <dev> <ino> <size> <mtime_s> <mtime_ns>"
    );
    eprintln!("       filefinder --clip get|set copy|cut|clear TOKEN");
    eprintln!("       filefinder flash choose [start]");
    eprintln!("       filefinder plugin list [--json] | add <git url|folder> | enable|disable|update|remove <id> | validate <folder>");
    eprintln!("       filefinder --action <id> [--window <pid>] | --actions [--window <pid>]");
    eprintln!("       filefinder ipc [--pid N|--any] call <target> <function> [args...] | show");
    eprintln!("       filefinder --version");
    exit(2)
}
