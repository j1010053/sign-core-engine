//! Host boundary: argv, request tracing, stdout/stderr and exit status.
fn main() -> std::process::ExitCode {
    // Logging is opt-in and never changes command results or stdout.
    let _ = conlang_observability::init_from_env();
    let _request = conlang_observability::request_span("cli").entered();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut out = String::new();
    match conlang_cli::run(&args, &mut out) {
        Ok(()) => {
            print!("{out}");
            std::process::ExitCode::SUCCESS
        }
        Err(error) => {
            log_error(&error);
            print!("{out}");
            eprintln!("{error}");
            std::process::ExitCode::FAILURE
        }
    }
}

// Keep diagnostics off the interpreter's main-thread stack and preserve CliError.
#[inline(never)]
fn log_error(error: &conlang_cli::CliError) {
    tracing::error!(target: "cli", error = %error, "command failed");
}
