use super::wire::Reply;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Function {
    pub target: &'static str,
    pub name: &'static str,
    pub parameters: &'static [(&'static str, &'static str)],
    pub result: &'static str,
}

macro_rules! function {
    ($target:literal, $name:literal, $result:literal, $parameters:expr) => {
        Function {
            target: $target,
            name: $name,
            result: $result,
            parameters: $parameters,
        }
    };
}

pub const ORACLE: &[Function] = &include!("functions.rs");
pub const LIFECYCLE: &[Function] = &[
    function!("filefinder", "version", "string", &[]),
    function!("filefinder", "quit", "void", &[]),
    function!("filefinderpicker", "version", "string", &[]),
    function!("filefinderpicker", "quit", "void", &[]),
];

pub const VISUAL: &[Function] = &[
    function!("filefinder", "outlineState", "string", &[]),
    function!("filefinder", "rowDepth", "int", &[("i", "int")]),
    function!("filefinder", "rowExpanded", "bool", &[("i", "int")]),
    function!("filefinder", "rowRelativePath", "string", &[("i", "int")]),
    function!("filefinder", "omiState", "string", &[]),
    function!(
        "filefinder",
        "scene",
        "string",
        &[
            ("window", "string"),
            ("name", "string"),
            ("settings", "string")
        ]
    ),
    function!(
        "filefinder",
        "nativeGeometry",
        "string",
        &[
            ("window", "string"),
            ("scene", "string"),
            ("frame", "string")
        ]
    ),
    function!("filefinder", "pendingRequests", "int", &[]),
    function!("filefinder", "previewReadiness", "string", &[]),
    function!("filefinder", "sceneState", "string", &[]),
    function!("filefinder", "presentedFrame", "string", &[]),
    function!("filefinder", "crumbCentreOf", "string", &[("label", "string")]),
    function!("filefinder", "dragState", "string", &[]),
    function!("filefinder", "railIconSize", "int", &[]),
    function!("filefinder", "previewQuality", "string", &[]),
    // GPUI-only readers v0.3.12 never exposed over IPC: the Combine card, the pane's folder walks and their cancels, the Columns counters, the clipboard text and the tab tear-off.
    function!("filefinder", "combineState", "string", &[]),
    function!("filefinder", "dirSizeState", "string", &[]),
    function!("filefinder", "columnsState", "string", &[]),
    function!("filefinder", "columnAnimationState", "string", &[]),
    function!("filefinder", "clipboardText", "string", &[]),
    function!("filefinder", "dirSizeCancels", "int", &[]),
    function!("filefinder", "tabTearoffState", "string", &[]),
];

/// The action entry point behind `filefinder --action` and `filefinder --actions`; see PLUGINS.md "Run an action from outside".
pub const ACTIONS: &[Function] = &[
    function!("filefinder", "runAction", "string", &[("id", "string")]),
    function!("filefinder", "actionIds", "string", &[]),
];

pub fn functions() -> impl Iterator<Item = &'static Function> {
    ORACLE.iter().chain(LIFECYCLE).chain(VISUAL).chain(ACTIONS)
}

/// Quickshell's answer for a target with no seam loaded, which v0.3.12 gave until its first listing settled.
pub fn no_target() -> Reply {
    Reply::value("Target not found.")
}

pub fn validate(
    target: &str,
    name: &str,
    arguments: &[String],
) -> Result<&'static Function, Reply> {
    if !["filefinder", "filefinderpicker", "filefindertab"].contains(&target) {
        return Err(no_target());
    }
    let function = functions()
        .find(|f| f.target == target && f.name == name)
        .ok_or_else(|| Reply::value("Function not found."))?;
    if function.parameters.len() != arguments.len() {
        let amount = if arguments.len() < function.parameters.len() {
            "few"
        } else {
            "many"
        };
        return Err(Reply::value(format!("Too {amount} arguments provided ({} required but {} were provided.)\nFunction definition: {}",
            function.parameters.len(), arguments.len(), signature(function))));
    }
    for (index, ((_, kind), value)) in function.parameters.iter().zip(arguments).enumerate() {
        let valid = match *kind {
            "int" => value.trim().parse::<i32>().is_ok(),
            "bool" => ["true", "false", "1", "0"].contains(&value.as_str()),
            "string" => true,
            _ => false,
        };
        if !valid {
            return Err(Reply::value(format!("Unable to parse argument {} as \"{kind}\". Provided argument: \"{value}\"\nFunction definition: {}",
                index + 1, signature(function))));
        }
    }
    Ok(function)
}

fn signature(function: &Function) -> String {
    let parameters = function
        .parameters
        .iter()
        .map(|(name, kind)| format!("{name}: {kind}"))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "function {}({parameters}): {}",
        function.name, function.result
    )
}

pub fn refused(function: &Function) -> Reply {
    Reply::error(
        3,
        format!("FILEFINDER_IPC_NOT_PORTED {}.{}", function.target, function.name),
    )
}

pub fn show() -> Reply {
    let mut output = String::new();
    for target in ["filefinder", "filefinderpicker", "filefindertab"] {
        output.push_str(&format!("target {target}\n"));
        for function in functions().filter(|f| f.target == target) {
            output.push_str(&format!("  {}\n", signature(function)));
        }
    }
    Reply {
        code: 0,
        stdout: output,
        stderr: String::new(),
    }
}

#[cfg(test)]
#[path = "registry_tests.rs"]
mod tests;
