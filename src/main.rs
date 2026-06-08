use std::io::Write;
use std::process::{Command, Stdio};
use which::which;

fn main() {
    // 1. Check dependencies
    let deps = ["zellij", "just", "fzf"];
    for dep in &deps {
        if which(dep).is_err() {
            eprintln!("Error: `{}` is not installed or not in PATH.", dep);
            std::process::exit(1);
        }
    }

    // 2. Get valid recipe names using `just --summary`
    let summary_output = Command::new("just")
        .arg("--summary")
        .output()
        .expect("Failed to execute just --summary");

    if !summary_output.status.success() {
        eprintln!(
            "Error running `just --summary`: {}",
            String::from_utf8_lossy(&summary_output.stderr)
        );
        std::process::exit(1);
    }

    let summary_stdout = String::from_utf8_lossy(&summary_output.stdout);
    let valid_recipes: std::collections::HashSet<&str> = summary_stdout.split_whitespace().collect();

    // 3. Get `just --list` output
    let just_output = Command::new("just")
        .arg("--list")
        .output()
        .expect("Failed to execute just --list");

    if !just_output.status.success() {
        eprintln!(
            "Error running `just --list`: {}",
            String::from_utf8_lossy(&just_output.stderr)
        );
        std::process::exit(1);
    }

    let just_stdout = String::from_utf8_lossy(&just_output.stdout);

    // 4. Parse output: Skip "Available recipes:" and format for fzf
    let mut recipes = Vec::new();
    let lines = just_stdout.lines().skip(1); // Skip the first line

    for line in lines {
        if line.trim().is_empty() {
            continue;
        }

        let trimmed_line = line.trim_start();

        // Extract the recipe name (the first word)
        let recipe_name = trimmed_line.split_whitespace().next().unwrap_or("");

        // Only include the line if it starts with a valid recipe name
        if valid_recipes.contains(recipe_name) {
            recipes.push(trimmed_line.to_string());
        }
    }

    if recipes.is_empty() {
        println!("No just recipes found.");
        return;
    }

    let fzf_input = recipes.join("\n");

    // 4. Run fzf and pipe the recipes into it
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
        // User likely pressed ESC to cancel fzf
        std::process::exit(0);
    }

    let selected_line = String::from_utf8_lossy(&fzf_output.stdout);
    let selected_line = selected_line.trim();

    if selected_line.is_empty() {
        std::process::exit(0);
    }

    // 5. Extract the recipe name
    // The line usually looks like: `recipe_name   # Docstring` or just `recipe_name`
    let recipe_name = selected_line.split_whitespace().next().unwrap_or("");

    if recipe_name.is_empty() {
        std::process::exit(0);
    }

    // TODO: Supporst -ssing arguments to `just` jobs.
    // E.g., intercepting the selected recipe,t -rsing expected arguments,
    // and prompting the user for them if needed.

    // 6. Launch in Zellij
    // Command: zellij run --name "just: <job>" -- just <job>
    let name_arg = format!("just: {}", recipe_name);

    let status = Command::new("zellij")
        .arg("run")
        .arg("--name")
        .arg(&name_arg)
        .arg("--")
        .arg("just")
        .arg(recipe_name)
        .status()
        .expect("Failed to execute zellij run");

    if !status.success() {
        eprintln!("Failed to run zellij command.");
        std::process::exit(1);
    }
}
