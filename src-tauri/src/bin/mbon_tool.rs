fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let output = match args.first().map(String::as_str) {
        Some("stage-port") => app_lib::mbon::stage_port::cli::run(args[1..].iter().cloned()),
        Some("help") if args.get(1).map(String::as_str) == Some("stage-port") => {
            app_lib::mbon::stage_port::cli::run(std::iter::once("--help".to_string()))
        }
        _ => exvs_mbon::cli::run_cli_with_args(&args),
    };
    match output {
        Ok(output) => println!("{output}"),
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    }
}
