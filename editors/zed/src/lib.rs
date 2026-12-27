use std::{fs, path::Path};
use zed_extension_api as zed;

struct Rattle;

impl zed::Extension for Rattle {
    fn new() -> Self {
        Self
    }

    fn language_server_command(
        &mut self,
        id: &zed::LanguageServerId,
        worktree: &zed::Worktree,
    ) -> zed::Result<zed::Command> {
        // Zed preopens the extension's private work directory for Wasm.
        let config = fs::read_to_string("pair.txt")
            .map_err(|_| "Run trial.py to configure a trusted Rattle Tools server.")?;
        let command = pair_command(id.as_ref(), &worktree.root_path(), &config)?;
        let settings = zed::settings::LspSettings::for_worktree(id.as_ref(), worktree);
        checked_command(command, settings)
    }

    fn label_for_completion(
        &self,
        id: &zed::LanguageServerId,
        completion: zed::lsp::Completion,
    ) -> Option<zed::CodeLabel> {
        (id.as_ref() == "rattle-tools").then(|| completion_label(completion.label))
    }
}

zed::register_extension!(Rattle);

// Zed can display an old result after a change in the other buffer. The
// extension can label the menu item, but has no hook before insertion.
fn completion_label(name: String) -> zed::CodeLabel {
    zed::CodeLabel {
        code: String::new(),
        filter_range: (0..name.len()).into(),
        spans: vec![
            zed::CodeLabelSpan::literal(name, None),
            zed::CodeLabelSpan::literal("   Esc then Ctrl+Space after edits or restart", None),
        ],
    }
}

// trial.py resolves the host paths. Wasm can check the record and exact worktree,
// but cannot resolve host symlinks or override the editor's binary settings.
fn absolute_path(value: &str) -> bool {
    !value.chars().any(char::is_control)
        && value
            .strip_prefix('/')
            .is_some_and(|path| path.split('/').all(|part| !matches!(part, "" | "." | "..")))
}

fn pair_command(id: &str, root: &str, config: &str) -> zed::Result<zed::Command> {
    let bad_config = "Invalid Rattle Tools configuration. Create a fresh profile with trial.py.";
    let (expected, path) = config
        .strip_suffix('\n')
        .and_then(|text| text.split_once('\n'))
        .ok_or(bad_config)?;
    if id != "rattle-tools" || expected != root {
        return Err("Open the pair folder created by trial.py in its own Zed profile.".into());
    }
    if !absolute_path(root) || !absolute_path(path) || Path::new(path).starts_with(root) {
        return Err(bad_config.into());
    }
    Ok(zed::Command {
        command: path.to_owned(),
        args: vec!["lsp".into(), "--pair".into()],
        env: Vec::new(),
    })
}

// Zed can replace arguments and extend the environment after this callback.
// Check the effective settings we can see. An explicit host binary path can
// bypass this callback entirely, so the isolated trial is still required.
fn checked_command(
    command: zed::Command,
    settings: zed::Result<zed::settings::LspSettings>,
) -> zed::Result<zed::Command> {
    let settings = settings.map_err(
        |_| "Could not read the Rattle Tools settings. Create a fresh profile with trial.py.",
    )?;
    if let Some(binary) = settings.binary
        && (binary.path.is_some()
            || binary.arguments.is_some_and(|args| args != command.args)
            || binary.env.is_some_and(|env| !env.is_empty()))
    {
        return Err(
            "Remove the Rattle Tools binary override or create a fresh profile with trial.py."
                .into(),
        );
    }
    Ok(command)
}

#[cfg(test)]
mod tests {
    use super::{pair_command, zed};
    use zed::serde_json::json;

    const PAIR: &str = "/tmp/copy 🦀";
    const TOOL: &str = "/tmp/trusted tools/rattle-tools";

    fn from_settings(input: zed::serde_json::Value) -> zed::Result<zed::Command> {
        let config = format!("{PAIR}\n{TOOL}\n");
        let command = pair_command("rattle-tools", PAIR, &config).unwrap();
        let settings = zed::serde_json::from_value(input).map_err(|e| e.to_string());
        super::checked_command(command, settings)
    }

    #[test]
    fn unchanged_settings_keep_the_pair_command() {
        for settings in [
            json!({}),
            json!({"settings":{"other":true}}),
            json!({"binary":{}}),
            json!({"binary":{"arguments":["lsp","--pair"],"env":{}}}),
        ] {
            let command = from_settings(settings).unwrap();
            assert_eq!(command.command, TOOL);
            assert_eq!(command.args, ["lsp", "--pair"]);
            assert!(command.env.is_empty());
        }
    }

    #[test]
    fn reject_binary_overrides_without_echoing_them() {
        for binary in [
            json!({"path":"/tmp/alternate"}),
            json!({"arguments":[]}),
            json!({"arguments":["lsp"]}),
            json!({"arguments":["--pair","lsp"]}),
            json!({"arguments":["lsp","--pair","alternate"]}),
            json!({"env":{"EXTRA":"alternate"}}),
            json!({"arguments":["lsp","--pair"],"env":{"EXTRA":""}}),
        ] {
            let error = from_settings(json!({"binary":binary})).unwrap_err();
            assert!(error.contains("binary override"));
            assert!(!error.contains("alternate") && !error.contains("EXTRA"));
        }
    }

    #[test]
    fn unreadable_settings_require_a_fresh_profile() {
        let error = from_settings(json!({"binary":{"arguments":"alternate"}})).unwrap_err();
        assert!(error.contains("trial.py"));
        assert!(!error.contains("alternate"));
    }

    #[test]
    fn completion_note_is_outside_the_name() {
        for name in ["larger", "résultat", "«a + b»"] {
            let item = super::completion_label(name.to_owned());
            assert_eq!(item.filter_range.start, 0);
            assert_eq!(item.filter_range.end as usize, name.len());
            let [
                zed_extension_api::CodeLabelSpan::Literal(label),
                zed_extension_api::CodeLabelSpan::Literal(note),
            ] = item.spans.as_slice()
            else {
                panic!("expected a name and a reminder");
            };
            assert_eq!(label.text, name);
            assert_eq!(note.text, "   Esc then Ctrl+Space after edits or restart");
        }
    }

    #[test]
    fn exact_user_command() {
        let config = format!("{PAIR}\n{TOOL}\n");
        let command = pair_command("rattle-tools", PAIR, &config).unwrap();
        assert_eq!(command.command, TOOL);
        assert_eq!(command.args, ["lsp", "--pair"]);
        assert!(command.env.is_empty());
    }

    #[test]
    fn refuse_another_server_or_worktree() {
        let config = format!("{PAIR}\n{TOOL}\n");
        assert!(pair_command("other", PAIR, &config).is_err());
        for root in ["/tmp/copy", "/tmp/copy 🦀/src", "/tmp/copy 🦀/../copy 🦀"] {
            assert!(pair_command("rattle-tools", root, &config).is_err());
        }
    }

    #[test]
    fn refuse_missing_relative_or_project_paths() {
        for file in [
            "",
            "rattle-tools",
            "../server",
            "/",
            "/opt/../tool",
            "/tmp/./server",
            "/tmp//server",
            "/bad\0path",
            "/bad\npath",
            PAIR,
            "/tmp/copy 🦀/bin/tool",
        ] {
            let config = format!("{PAIR}\n{file}\n");
            assert!(
                pair_command("rattle-tools", PAIR, &config).is_err(),
                "{file}"
            );
        }
    }

    #[test]
    fn refuse_malformed_records() {
        for config in [
            String::new(),
            format!("{PAIR}\n"),
            format!("{PAIR}\n{TOOL}"),
            format!("{PAIR}\n{TOOL}\n--extra\n"),
            format!("{PAIR}\n{TOOL}\n\n"),
        ] {
            assert!(pair_command("rattle-tools", PAIR, &config).is_err());
        }
    }
}
