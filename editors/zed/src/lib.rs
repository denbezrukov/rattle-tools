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
        pair_command(id.as_ref(), &worktree.root_path(), &config)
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
            zed::CodeLabelSpan::literal("   Request again after edits", None),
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

#[cfg(test)]
mod tests {
    use super::pair_command;

    const PAIR: &str = "/tmp/copy 🦀";
    const TOOL: &str = "/tmp/trusted tools/rattle-tools";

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
            assert!(note.text.contains("after edits"));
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
