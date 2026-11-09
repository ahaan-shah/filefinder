use super::*;
use std::collections::BTreeSet;

#[test]
fn s5_native_animation_reader_is_registered_outside_the_frozen_oracle() {
    let function = validate("filefinder", "columnAnimationState", &[]).unwrap();
    assert_eq!(function.result, "string");
    assert!(function.parameters.is_empty());
    assert!(!ORACLE
        .iter()
        .any(|entry| entry.name == "columnAnimationState"));
    assert!(VISUAL.contains(function));
}

#[test]
fn every_registered_function_has_a_distinct_not_ported_answer() {
    let mut messages = BTreeSet::new();
    for function in ORACLE {
        let reply = refused(function);
        assert_eq!(reply.code, 3);
        assert!(reply.stdout.is_empty());
        assert!(messages.insert(reply.stderr));
    }
    assert_eq!(messages.len(), 328);
}

#[test]
fn lookup_arity_and_argument_errors_match_quickshell() {
    assert_eq!(
        validate("missing", "path", &[]),
        Err(Reply::value("Target not found."))
    );
    assert_eq!(
        validate("filefinder", "missing", &[]),
        Err(Reply::value("Function not found."))
    );
    assert_eq!(validate("filefinder", "rowAt", &[]), Err(Reply::value(
        "Too few arguments provided (1 required but 0 were provided.)\nFunction definition: function rowAt(i: int): string")));
    assert_eq!(validate("filefinder", "rowAt", &["x".into()]), Err(Reply::value(
        "Unable to parse argument 1 as \"int\". Provided argument: \"x\"\nFunction definition: function rowAt(i: int): string")));
    assert_eq!(validate("filefinder", "rowAt", &["1".into(), "2".into()]), Err(Reply::value(
        "Too many arguments provided (1 required but 2 were provided.)\nFunction definition: function rowAt(i: int): string")));
    for value in ["true", "false", "1", "0"] {
        assert!(validate("filefinder", "htmlState", &[value.into()]).is_ok());
    }
    assert!(validate("filefinder", "rowAt", &["  +12  ".into()]).is_ok());
}
