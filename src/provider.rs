use std::ffi::OsStr;
use std::path::Path;
use std::process::Command;

#[derive(Debug, PartialEq)]
pub enum Provider {
    Tuios,
    Herdr,
    Zellij,
    Rex,
    Terminal,
}

pub fn detect(env: impl Fn(&str) -> Option<String>) -> Provider {
    if env("TUIOS_ENV").as_deref() == Some("1") {
        return Provider::Tuios;
    }
    if env("HERDR_PANE_ID").is_some() {
        return Provider::Herdr;
    }
    if env("ZELLIJ").is_some() {
        return Provider::Zellij;
    }
    // Rex is the terminal app: a multiplexer running inside it also sets REX_BLOCK, and must win.
    if env("REX_BLOCK").is_some() {
        return Provider::Rex;
    }
    Provider::Terminal
}

pub fn fallback_message(env: impl Fn(&str) -> Option<String>) -> Option<&'static str> {
    if env("ZEJU_QUIET").as_deref() == Some("1") {
        return None;
    }
    Some("zeju: no provider found, running in the current window.")
}

pub fn parse_pane_id(split_stdout: &str) -> Option<String> {
    let json: serde_json::Value = serde_json::from_str(split_stdout).ok()?;
    json.pointer("/result/pane/pane_id")?
        .as_str()
        .map(str::to_string)
}

pub fn herdr_run_command(pane_id: &str, justfile: &Path, recipe: &str) -> Command {
    // `herdr pane run` types one line into the pane's shell, so argv must be shell-quoted.
    let line = ["just", "--justfile", &justfile.to_string_lossy(), recipe]
        .map(|arg| format!("'{}'", arg.replace('\'', r"'\''")))
        .join(" ");
    let mut command = Command::new("herdr");
    command.args(["pane", "run", pane_id, &line]);
    command
}

impl Provider {
    pub fn binary(&self) -> &'static str {
        match self {
            Provider::Tuios => "tuios",
            Provider::Herdr => "herdr",
            Provider::Zellij => "zellij",
            Provider::Rex => "rex",
            Provider::Terminal => "just",
        }
    }

    pub fn run_command(
        &self,
        env: impl Fn(&str) -> Option<String>,
        justfile: &Path,
        recipe: &str,
    ) -> Command {
        let just = [
            OsStr::new("just"),
            OsStr::new("--justfile"),
            justfile.as_os_str(),
            OsStr::new(recipe),
        ];
        let mut command = Command::new(self.binary());
        match self {
            Provider::Zellij => command
                .args(["run", "--name", &format!("just: {recipe}"), "--"])
                .args(just),
            Provider::Tuios => command
                .args([
                    "split-window",
                    "-s",
                    &env("TUIOS_SESSION").unwrap_or_default(),
                    "right",
                    "--keep-open",
                    "--",
                ])
                .args(just),
            Provider::Rex => command
                .args([
                    "split",
                    "-b",
                    &env("REX_BLOCK").unwrap_or_default(),
                    "--split=right",
                    "--keep-open",
                    "--",
                ])
                .args(just),
            // herdr cannot split and run at once: main follows up with `herdr_run_command`.
            Provider::Herdr => command.args([
                "pane",
                "split",
                "--current",
                "--direction",
                "right",
                "--focus",
            ]),
            Provider::Terminal => command.args(&just[1..]),
        };
        command
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env_of(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> + use<> {
        let vars: std::collections::HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        move |key| vars.get(key).cloned()
    }

    fn argv(command: &Command) -> Vec<String> {
        std::iter::once(command.get_program())
            .chain(command.get_args())
            .map(|s| s.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    // Given: env {ZELLIJ=0}
    // When: detect(env)
    // Then: Provider::Zellij
    fn test_detect_returns_zellij_when_zellij_env_set() {
        assert_eq!(detect(env_of(&[("ZELLIJ", "0")])), Provider::Zellij);
    }

    #[test]
    // Given: env {REX_BLOCK=block:x}
    // When: detect(env)
    // Then: Provider::Rex
    fn test_detect_returns_rex_when_rex_block_set() {
        assert_eq!(detect(env_of(&[("REX_BLOCK", "block:x")])), Provider::Rex);
    }

    #[test]
    // Given: env {TUIOS_ENV=1}
    // When: detect(env)
    // Then: Provider::Tuios
    fn test_detect_returns_tuios_when_tuios_env_is_1() {
        assert_eq!(detect(env_of(&[("TUIOS_ENV", "1")])), Provider::Tuios);
    }

    #[test]
    // Given: env {HERDR_PANE_ID=w1:p1}
    // When: detect(env)
    // Then: Provider::Herdr
    fn test_detect_returns_herdr_when_herdr_pane_id_set() {
        assert_eq!(
            detect(env_of(&[("HERDR_PANE_ID", "w1:p1")])),
            Provider::Herdr
        );
    }

    #[test]
    // Given: env {REX_BLOCK=block:x, ZELLIJ=0} (zellij running inside Rex)
    // When: detect(env)
    // Then: Provider::Zellij
    fn test_detect_prefers_multiplexer_over_rex() {
        let env = env_of(&[("REX_BLOCK", "block:x"), ("ZELLIJ", "0")]);
        assert_eq!(detect(env), Provider::Zellij);
    }

    #[test]
    // Given: an empty env
    // When: detect(env)
    // Then: Provider::Terminal
    fn test_detect_falls_back_to_terminal_outside_any_provider() {
        assert_eq!(detect(env_of(&[])), Provider::Terminal);
    }

    #[test]
    // Given: Provider::Terminal, justfile /p/justfile, recipe build
    // When: run_command(...)
    // Then: just --justfile /p/justfile build, run in place
    fn test_terminal_run_command_runs_just_in_place() {
        let command =
            Provider::Terminal.run_command(env_of(&[]), Path::new("/p/justfile"), "build");
        assert_eq!(
            argv(&command),
            ["just", "--justfile", "/p/justfile", "build"]
        );
    }

    #[test]
    // Given: an empty env
    // When: fallback_message(env)
    // Then: the "no provider found" message
    fn test_fallback_message_shown_by_default() {
        assert_eq!(
            fallback_message(env_of(&[])),
            Some("zeju: no provider found, running in the current window.")
        );
    }

    #[test]
    // Given: env {ZEJU_QUIET=1}
    // When: fallback_message(env)
    // Then: None
    fn test_fallback_message_hidden_when_zeju_quiet() {
        assert_eq!(fallback_message(env_of(&[("ZEJU_QUIET", "1")])), None);
    }

    #[test]
    // Given: Provider::Zellij, justfile /p/justfile, recipe build
    // When: run_command(...)
    // Then: zellij run names the pane "just: build" and runs the recipe
    fn test_zellij_run_command_names_pane_after_recipe() {
        let command = Provider::Zellij.run_command(env_of(&[]), Path::new("/p/justfile"), "build");
        assert_eq!(
            argv(&command),
            [
                "zellij",
                "run",
                "--name",
                "just: build",
                "--",
                "just",
                "--justfile",
                "/p/justfile",
                "build"
            ]
        );
    }

    #[test]
    // Given: Provider::Rex, env {REX_BLOCK=block:x}, justfile /p/justfile, recipe build
    // When: run_command(...)
    // Then: rex splits block:x to the right and runs the recipe there, kept open after it exits
    fn test_rex_run_command_splits_current_block() {
        let block = "block:x";
        let env = env_of(&[("REX_BLOCK", block)]);
        let command = Provider::Rex.run_command(env, Path::new("/p/justfile"), "build");
        assert_eq!(
            argv(&command),
            [
                "rex",
                "split",
                "-b",
                block,
                "--split=right",
                "--keep-open",
                "--",
                "just",
                "--justfile",
                "/p/justfile",
                "build"
            ]
        );
    }

    #[test]
    // Given: Provider::Tuios, env {TUIOS_SESSION=s1}, justfile /p/justfile, recipe build
    // When: run_command(...)
    // Then: tuios splits a window to the right in session s1 and runs the recipe there, kept open after it exits
    fn test_tuios_run_command_targets_current_session() {
        let session = "s1";
        let env = env_of(&[("TUIOS_SESSION", session)]);
        let command = Provider::Tuios.run_command(env, Path::new("/p/justfile"), "build");
        assert_eq!(
            argv(&command),
            [
                "tuios",
                "split-window",
                "-s",
                session,
                "right",
                "--keep-open",
                "--",
                "just",
                "--justfile",
                "/p/justfile",
                "build"
            ]
        );
    }

    #[test]
    // Given: `herdr pane split` stdout, shaped per `herdr api schema` (pane_id at .result.pane.pane_id)
    // When: parse_pane_id(stdout)
    // Then: the new pane's id
    fn test_herdr_parse_pane_id_reads_split_output() {
        let stdout = r#"{"id":"cli:pane:split","result":{"type":"pane_info","pane":{"pane_id":"w1:p3","workspace_id":"w1","focused":true}}}"#;
        assert_eq!(parse_pane_id(stdout).as_deref(), Some("w1:p3"));
    }

    #[test]
    // Given: pane w1:p3, justfile "/p q/justfile" (with a space), recipe build
    // When: herdr_run_command(...)
    // Then: herdr pane run gets one shell line with every argument single-quoted
    fn test_herdr_run_command_runs_in_given_pane() {
        let command = herdr_run_command("w1:p3", Path::new("/p q/justfile"), "build");
        assert_eq!(
            argv(&command),
            [
                "herdr",
                "pane",
                "run",
                "w1:p3",
                "'just' '--justfile' '/p q/justfile' 'build'"
            ]
        );
    }

    #[test]
    // Given: Provider::Herdr
    // When: run_command(...)
    // Then: herdr splits the calling pane to the right and focuses it (the recipe runs in a second call)
    fn test_herdr_run_command_splits_current_pane() {
        let command = Provider::Herdr.run_command(env_of(&[]), Path::new("/p/justfile"), "build");
        assert_eq!(
            argv(&command),
            [
                "herdr",
                "pane",
                "split",
                "--current",
                "--direction",
                "right",
                "--focus"
            ]
        );
    }

    #[test]
    // Given: each Provider
    // When: binary()
    // Then: the CLI zeju must find in PATH (just for the current window)
    fn test_binary_names_each_provider_cli() {
        let binaries = [
            Provider::Tuios,
            Provider::Herdr,
            Provider::Zellij,
            Provider::Rex,
            Provider::Terminal,
        ]
        .map(|provider| provider.binary());
        assert_eq!(binaries, ["tuios", "herdr", "zellij", "rex", "just"]);
    }

    #[test]
    // Given: pane w1:p3, justfile "/kev's/justfile" (with an apostrophe), recipe build
    // When: herdr_run_command(...)
    // Then: the apostrophe is escaped as '\'' so the shell line stays one argument
    fn test_herdr_run_command_escapes_single_quote() {
        let command = herdr_run_command("w1:p3", Path::new("/kev's/justfile"), "build");
        assert_eq!(
            argv(&command)[4],
            r"'just' '--justfile' '/kev'\''s/justfile' 'build'"
        );
    }
}
