//! One subscriber per host process; filters start at OFF, not at a global debug level.

use tracing::Subscriber;
use tracing_subscriber::{
    filter::{LevelFilter, ParseError},
    fmt::{format::FmtSpan, MakeWriter},
    EnvFilter,
};

/// Build an isolated subscriber for a host or test. More-specific directives win:
/// `changeset=debug,changeset::format::syntax=off` disables only the parser.
pub fn subscriber<W>(
    directives: &str,
    writer: W,
) -> Result<impl Subscriber + Send + Sync, ParseError>
where
    W: for<'writer> MakeWriter<'writer> + Send + Sync + 'static,
{
    let directives = directives.trim();
    let mut filter = EnvFilter::builder()
        .with_default_directive(LevelFilter::OFF.into())
        .with_regex(false)
        .parse(directives)?;
    if !directives.is_empty() && directives != "off" {
        // The request envelope carries correlation even when its caller's module
        // is disabled. It does not enable any other business module's events.
        filter = filter.add_directive("conlang_request=trace".parse()?);
    }
    Ok(tracing_subscriber::fmt()
        .with_env_filter(filter)
        .json()
        .with_current_span(true)
        .with_span_list(true)
        .with_span_events(FmtSpan::NEW | FmtSpan::CLOSE)
        .without_time()
        .with_ansi(false)
        .with_writer(writer)
        .finish())
}

/// Optional host setup. No variable, an empty value, or `off` installs nothing.
/// Invalid configuration and an existing subscriber are returned to the host;
/// they never turn a successful business operation into an error.
pub fn init_from_env() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let value = match std::env::var("CONLANG_LOG") {
        Ok(value) => value,
        Err(std::env::VarError::NotPresent) => return Ok(()),
        Err(error) => return Err(error.into()),
    };
    if value.trim().is_empty() || value.trim() == "off" {
        return Ok(());
    }
    tracing::subscriber::set_global_default(subscriber(&value, std::io::stderr)?)?;
    Ok(())
}
