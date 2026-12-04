use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use which::which;

mod provider;

fn main() {
    let env = |key: &str| std::env::var(key).ok();
    let provider = provider::detect(env);

    let deps = ["just", "fzf", provider.binary()];
    for dep in &deps {
        if which(dep).is_err() {
            eprintln!("Error: `{}` is not installed or not in PATH.", dep);
            std::process::exit(1);
        }
    }

    let cwd = std::env::current_dir().expect("Failed to get current directory");
    let justfiles = find_justfiles(&cwd);

    if justfiles.is_empty() {
        eprintln!("No justfile found in current directory.");
        std::process::exit(1);
    }

    let multi = justfiles.len() > 1;
    let mut all_recipes: Vec<Recipe> = Vec::new();

    for path in &justfiles {
        let abs_path = std::fs::canonicalize(path).unwrap_or_else(|_| path.clone());

        let summary_out = Command::new("just")
            .arg("--justfile")
            .arg(&abs_path)
            .arg("--summary")
            .output()
            .expect("Failed to execute just --summary");

        if !summary_out.status.success() {
            eprintln!(
                "Warning: skipping {:?}: {}",
                abs_path.file_name().unwrap_or_default(),
                String::from_utf8_lossy(&summary_out.stderr).trim()
            );
            continue;
        }

        let summary_stdout = String::from_utf8_lossy(&summary_out.stdout);
        let valid_names = parse_valid_names(&summary_stdout);

        let list_out = Command::new("just")
            .arg("--justfile")
            .arg(&abs_path)
            .arg("--list")
            .output()
            .expect("Failed to execute just --list");

        if !list_out.status.success() {
            eprintln!(
                "Warning: skipping {:?}: {}",
                abs_path.file_name().unwrap_or_default(),
                String::from_utf8_lossy(&list_out.stderr).trim()
            );
            continue;
        }

        let list_stdout = String::from_utf8_lossy(&list_out.stdout);
        let mut recipes = parse_recipes(&valid_names, &list_stdout, &abs_path, multi);
        all_recipes.append(&mut recipes);
    }

    if all_recipes.is_empty() {
        println!("No just recipes found.");
        return;
    }

    let fzf_input = all_recipes
        .iter()
        .map(|r| r.display.as_str())
        .collect::<Vec<_>>()
        .join("\n");

    let mut fzf = Command::new("fzf")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("Failed to spawn fzf");

    if let Some(mut stdin) = fzf.stdin.take() {
        stdin
            .write_all(fzf_input.as_bytes())
            .expect("Failed to write to fzf stdin");
    }

    let fzf_output = fzf.wait_with_output().expect("Failed to read fzf output");

    if !fzf_output.status.success() {
        std::process::exit(0);
    }

    let selected_display = String::from_utf8_lossy(&fzf_output.stdout);
    let selected_display = selected_display.trim();

    if selected_display.is_empty() {
        std::process::exit(0);
    }

    let selected = match all_recipes.iter().find(|r| r.display == selected_display) {
        Some(r) => r,
        None => std::process::exit(0),
    };

    // TODO: Support passing arguments to `just` jobs.

    if provider == provider::Provider::Terminal
        && let Some(message) = provider::fallback_message(env)
    {
        eprintln!("{message}");
    }

    let mut command = provider.run_command(env, &selected.justfile, &selected.name);

    if provider == provider::Provider::Herdr {
        let split = command
            .output()
            .expect("Failed to execute herdr pane split");
        let stdout = String::from_utf8_lossy(&split.stdout);
        let Some(pane_id) = split
            .status
            .success()
            .then(|| provider::parse_pane_id(&stdout))
            .flatten()
        else {
            eprintln!(
                "Failed to split herdr pane: {}",
                String::from_utf8_lossy(&split.stderr).trim()
            );
            std::process::exit(1);
        };
        command = provider::herdr_run_command(&pane_id, &selected.justfile, &selected.name);
    }

    if provider == provider::Provider::Rex {
        // `rex split` prints the new block id; zeju's caller has no use for it.
        command.stdout(Stdio::null());
    }

    let status = command
        .status()
        .unwrap_or_else(|e| panic!("Failed to execute {}: {e}", provider.binary()));

    if !status.success() {
        eprintln!("Failed to run the recipe through {}.", provider.binary());
        std::process::exit(1);
    }
}

fn find_justfiles(dir: &Path) -> Vec<PathBuf> {
    let mut defaults = Vec::new();
    let mut variants = Vec::new();

    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let name = entry.file_name();
            let lower = name.to_string_lossy().to_lowercase();
            if lower.starts_with("justfile") {
                if lower == "justfile" {
                    defaults.push(path);
                } else {
                    variants.push(path);
                }
            }
        }
    }

    variants.sort();
    let mut result = defaults;
    result.append(&mut variants);
    result
}

struct Recipe {
    display: String,
    name: String,
    justfile: PathBuf,
}

fn parse_recipes(
    summary: &std::collections::HashSet<String>,
    list_stdout: &str,
    justfile: &Path,
    multi: bool,
) -> Vec<Recipe> {
    let filename = justfile
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();

    list_stdout
        .lines()
        .skip(1)
        .filter(|line| !line.trim().is_empty())
        .filter_map(|line| {
            let trimmed = line.trim_start();
            let name = trimmed.split_whitespace().next().unwrap_or("").to_string();
            if !summary.contains(&name) {
                return None;
            }
            let display = if multi {
                format!("[{}] {}", filename, trimmed)
            } else {
                trimmed.to_string()
            };
            Some(Recipe {
                display,
                name,
                justfile: justfile.to_path_buf(),
            })
        })
        .collect()
}

fn parse_valid_names(stdout: &str) -> std::collections::HashSet<String> {
    stdout.split_whitespace().map(|s| s.to_string()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use tempfile::tempdir;

    #[test]
    // When multi=true, recipe display lines are prefixed with [filename].
    // Given: valid_names = {"build"}, justfile = "justfile.claude", multi = true
    // When: parse_recipes(...)
    // Then: display = "[justfile.claude] build"
    fn test_parse_recipes_prefixes_display_with_filename_when_flagged() {
        let valid_names: std::collections::HashSet<String> = ["build".to_string()].into();
        let list_stdout = "Available recipes:\n    build\n";
        let justfile = Path::new("justfile.claude");

        let result = parse_recipes(&valid_names, list_stdout, justfile, true);

        assert_eq!(result.len(), 1);
        assert_eq!(result[0].display, "[justfile.claude] build");
        assert_eq!(result[0].name, "build");
    }

    #[test]
    // Keeps only lines whose first word is a valid recipe name.
    // Given: valid_names = {"build", "test"}, list with _internal
    // When: parse_recipes(&valid_names, list_stdout, justfile, false)
    // Then: returns 2 Recipes; _internal excluded
    fn test_parse_recipes_filters_by_valid_names() {
        let valid_names: std::collections::HashSet<String> =
            ["build".to_string(), "test".to_string()].into();
        let list_stdout = "Available recipes:\n    build   # compile\n    test\n    _internal\n";
        let justfile = Path::new("justfile");

        let result = parse_recipes(&valid_names, list_stdout, justfile, false);
        let names: Vec<&str> = result.iter().map(|r| r.name.as_str()).collect();

        assert_eq!(names.len(), 2);
        assert!(names.contains(&"build"));
        assert!(names.contains(&"test"));
        assert!(!names.contains(&"_internal"));
    }

    #[test]
    // Returns empty vec when no justfile variants exist.
    // Given: temp dir with only other.txt
    // When: find_justfiles(&dir)
    // Then: returns empty Vec
    fn test_find_justfiles_returns_empty_when_none_present() {
        let dir = tempdir().unwrap();
        File::create(dir.path().join("other.txt")).unwrap();

        let result = find_justfiles(dir.path());
        assert!(result.is_empty());
    }

    #[test]
    // Parses `just --summary` stdout into a set of recipe names.
    // Given: stdout = "build test lint\n"
    // When: parse_valid_names(stdout)
    // Then: returns {"build", "test", "lint"}
    fn test_parse_valid_names_splits_on_whitespace() {
        let result = parse_valid_names("build test lint\n");
        assert_eq!(result.len(), 3);
        assert!(result.contains("build"));
        assert!(result.contains("test"));
        assert!(result.contains("lint"));
    }

    #[test]
    // Finds all files whose name starts with "justfile" (case-insensitive).
    // Given: temp dir with justfile, justfile.claude, justfile.local, other.txt, README.md
    // When: find_justfiles(&dir)
    // Then: returns 3 paths; excludes other.txt and README.md
    fn test_find_justfiles_returns_all_variants() {
        let dir = tempdir().unwrap();
        for name in &["justfile", "justfile.claude", "justfile.local", "other.txt", "README.md"] {
            File::create(dir.path().join(name)).unwrap();
        }

        let result = find_justfiles(dir.path());
        let names: Vec<&str> = result.iter()
            .map(|p| p.file_name().unwrap().to_str().unwrap())
            .collect();

        assert_eq!(names.len(), 3);
        assert!(names.contains(&"justfile"));
        assert!(names.contains(&"justfile.claude"));
        assert!(names.contains(&"justfile.local"));
        assert!(!names.contains(&"other.txt"));
        assert!(!names.contains(&"README.md"));
    }
}
