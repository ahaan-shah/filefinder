use super::plugins_tests::{ask, code, env, get, plugin};
use super::testdir::TestDir;
use filefinder::jsondoc::{self, Json};
use filefinder::ui_logic_st2::wire;

fn running(dir: &TestDir, name: &str) -> String {
    std::fs::read_to_string(dir.join(name))
        .unwrap()
        .trim()
        .to_owned()
}

#[test]
fn plugin_runtime_backend_enable_run_disable_uses_one_child() {
    let dir = TestDir::new("plugin-runtime-lifecycle");
    let env = env(&dir);
    let source = format!(
        "#!/bin/sh\nprintf '%s\\n' $$ > '{}/pid'\nwhile IFS= read -r line; do\ncase $line in\n*'\"op\":\"hello\"'*) echo '{{\"op\":\"ready\"}}';;\n*) printf '%s\\n' \"$line\" >> '{}/requests'; echo '{{\"op\":\"done\"}}';;\nesac\ndone\n",
        dir.path().display(), dir.path().display()
    );
    plugin(
        &dir,
        "config/filefinder/plugins/example.lifecycle",
        "example.lifecycle",
        &source,
    );
    let (outcome, listing) = ask(
        &env,
        r#"{"c":"plugins","op":"enable","id":1,"plugin":"example.lifecycle"}"#,
    );
    assert_eq!(code(outcome), "");
    assert!(get(&listing, "example.lifecycle").failure.is_none());
    let pid = running(&dir, "pid");
    let selected = dir.file("selected.txt", "selected\n");
    let request = format!(
        r#"{{"c":"plugins","op":"runtime","id":2,"plugin":"example.lifecycle","request":{{"op":"run","action":"go","paths":["{}"]}}}}"#,
        selected.display()
    );
    let lines = super::plugins::handle(&request, &env);
    let reply = jsondoc::parse(&lines[0]).unwrap();
    assert_eq!(reply.get("t").and_then(Json::as_str), Some("pluginruntime"));
    assert_eq!(reply.get("ok").and_then(Json::as_bool), Some(true));
    assert_eq!(running(&dir, "pid"), pid);
    let received = jsondoc::parse(&running(&dir, "requests")).unwrap();
    assert_eq!(
        received.get("paths").and_then(Json::as_array).unwrap(),
        &[Json::Str(selected.display().to_string())]
    );
    ask(
        &env,
        r#"{"c":"plugins","op":"disable","id":3,"plugin":"example.lifecycle"}"#,
    );
    assert!(!std::path::Path::new(&format!("/proc/{pid}")).exists());
    let lines = super::plugins::handle(&request, &env);
    assert_eq!(
        jsondoc::parse(&lines[0])
            .unwrap()
            .get("ok")
            .and_then(Json::as_bool),
        Some(false)
    );
}

#[test]
fn plugin_runtime_backend_failed_answer_stays_failed_after_listing() {
    let dir = TestDir::new("plugin-runtime-bad-answer");
    let env = env(&dir);
    plugin(
        &dir,
        "config/filefinder/plugins/example.bad-answer",
        "example.bad-answer",
        "#!/bin/sh\nread hello\necho '{\"op\":\"ready\"}'\nread run\necho broken\nsleep 30\n",
    );
    ask(
        &env,
        r#"{"c":"plugins","op":"enable","id":1,"plugin":"example.bad-answer"}"#,
    );
    let lines = super::plugins::handle(
        r#"{"c":"plugins","op":"runtime","id":2,"plugin":"example.bad-answer","request":{"op":"run","action":"go","paths":[]}}"#,
        &env,
    );
    assert_eq!(
        jsondoc::parse(&lines[0])
            .unwrap()
            .get("ok")
            .and_then(Json::as_bool),
        Some(false)
    );
    for id in 3..5 {
        let (_, listing) = ask(&env, &wire::request_line(id, "list", "", Vec::new()));
        assert_eq!(
            get(&listing, "example.bad-answer")
                .failure
                .as_ref()
                .map(|e| e.code),
            Some("start")
        );
    }
    ask(
        &env,
        r#"{"c":"plugins","op":"disable","id":5,"plugin":"example.bad-answer"}"#,
    );
}

#[test]
fn plugin_runtime_backend_refuses_undeclared_kind_without_starting() {
    let dir = TestDir::new("plugin-runtime-kind");
    let env = env(&dir);
    plugin(
        &dir,
        "config/filefinder/plugins/example.kind",
        "example.kind",
        super::plugins_tests::READY,
    );
    let request = r#"{"c":"plugins","op":"runtime","id":1,"plugin":"example.kind","request":{"op":"section"}}"#;
    assert_eq!(
        jsondoc::parse(&super::plugins::handle(request, &env)[0])
            .unwrap()
            .get("ok")
            .and_then(Json::as_bool),
        Some(false)
    );
    ask(
        &env,
        r#"{"c":"plugins","op":"enable","id":2,"plugin":"example.kind"}"#,
    );
    assert_eq!(
        jsondoc::parse(&super::plugins::handle(request, &env)[0])
            .unwrap()
            .get("ok")
            .and_then(Json::as_bool),
        Some(false)
    );
    ask(
        &env,
        r#"{"c":"plugins","op":"disable","id":3,"plugin":"example.kind"}"#,
    );
}
