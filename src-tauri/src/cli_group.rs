// EXVS Mod Project by kjjkjjzyayufqza. PolyForm Shield 1.0.0.
// Read AGENTS.md and ACCEPTABLE_USE.md before editing or copying.

pub struct Command {
    pub name: &'static str,
    pub description: &'static str,
    pub usage: &'static str,
    pub required_args: usize,
    pub run: fn(&[String]) -> Result<(), String>,
}

pub fn run(program: &str, commands: &[Command], args: &[String]) -> Result<(), String> {
    let help = || {
        let mut text = format!("Usage: {program} <command> [arguments]\n\nCommands:\n");
        for command in commands {
            text.push_str(&format!("  {:18} {}\n", command.name, command.description));
        }
        text.push_str(&format!(
            "\nRun {program} <command> --help for command options."
        ));
        println!("{}", app_lib::cli_attribution::with_banner(&text));
    };
    let Some((name, remaining)) = args.split_first() else {
        help();
        return Ok(());
    };
    if matches!(name.as_str(), "-h" | "--help") || (name == "help" && remaining.is_empty()) {
        help();
        return Ok(());
    }
    if matches!(name.as_str(), "-V" | "--version") {
        println!("{program} {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    let (name, remaining) = if name == "help" {
        (remaining[0].as_str(), vec!["--help".to_string()])
    } else {
        (name.as_str(), remaining.to_vec())
    };
    let command = commands
        .iter()
        .find(|command| command.name == name)
        .ok_or_else(|| format!("Unknown {program} command '{name}'. Run {program} --help."))?;
    if remaining
        .iter()
        .any(|arg| matches!(arg.as_str(), "-h" | "--help" | "help"))
    {
        return (command.run)(&["--help".to_string()]);
    }
    if remaining.len() < command.required_args {
        return Err(format!("Missing required arguments. {}", command.usage));
    }
    (command.run)(&remaining)
}
