//! Command line of halite-forge, Halite's Git host.
//!
//! - `halite-forge --version`
//! - `halite-forge check [--config PATH]`: validate the configuration
//! - `halite-forge serve [--config PATH]`: connect to the database and serve until SIGTERM or
//!   Ctrl-C. Log level from `HALITE_LOG` (`error`, `warn`, `info`, `debug`; default `info`).
//! - `halite-forge openapi`: print the OpenAPI document of Forge's own API

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use halite_core::About;
use halite_forge::config::{self, Config};
use halite_forge::{AppState, api, db, router};
use tracing::{error, info};

const ABOUT: About = About::new(env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION"));

#[derive(Debug, PartialEq, Eq)]
enum Command {
    Version,
    Check { config: PathBuf },
    Serve { config: PathBuf },
    OpenApi,
    Usage,
}

fn parse(args: &[String]) -> Command {
    let config_from = |rest: &[String]| match rest {
        [] => Some(PathBuf::from(config::DEFAULT_PATH)),
        [flag, path] if flag == "--config" => Some(PathBuf::from(path)),
        _ => None,
    };
    match args {
        [v] if v == "--version" || v == "-V" => Command::Version,
        [c, rest @ ..] if c == "check" => {
            config_from(rest).map_or(Command::Usage, |config| Command::Check { config })
        }
        [c, rest @ ..] if c == "serve" => {
            config_from(rest).map_or(Command::Usage, |config| Command::Serve { config })
        }
        [c] if c == "openapi" => Command::OpenApi,
        _ => Command::Usage,
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match parse(&args) {
        Command::Version => {
            println!("{ABOUT}");
            ExitCode::SUCCESS
        }
        Command::OpenApi => {
            print!("{}", api::openapi_json());
            ExitCode::SUCCESS
        }
        Command::Check { config } => check(&config),
        Command::Serve { config } => {
            tracing_subscriber::fmt().with_max_level(log_level()).with_target(false).init();
            let config = match Config::load(&config) {
                Ok(c) => c,
                Err(e) => {
                    error!("{e}");
                    return ExitCode::FAILURE;
                }
            };
            let runtime = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
                Ok(r) => r,
                Err(e) => {
                    error!("cannot start: {e}");
                    return ExitCode::FAILURE;
                }
            };
            match runtime.block_on(serve(config)) {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    error!("{e}");
                    ExitCode::FAILURE
                }
            }
        }
        Command::Usage => {
            eprintln!(
                "usage: halite-forge --version | check [--config PATH] | serve [--config PATH] | openapi\n\
                 (default config: {})",
                config::DEFAULT_PATH
            );
            ExitCode::from(2)
        }
    }
}

fn check(path: &Path) -> ExitCode {
    match Config::load(path) {
        Ok(_) => {
            println!("{}: ok", path.display());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn log_level() -> tracing::Level {
    match std::env::var("HALITE_LOG").as_deref() {
        Ok("error") => tracing::Level::ERROR,
        Ok("warn") => tracing::Level::WARN,
        Ok("debug") => tracing::Level::DEBUG,
        _ => tracing::Level::INFO,
    }
}

async fn wait_for_signal() {
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut s) => {
                s.recv().await;
            }
            Err(_) => std::future::pending::<()>().await,
        }
    };
    tokio::select! {
        () = terminate => {}
        _ = tokio::signal::ctrl_c() => {}
    }
}

async fn serve(config: Config) -> Result<(), String> {
    let pool = db::open(&config.database_url).await.map_err(|e| e.to_string())?;
    let listener = tokio::net::TcpListener::bind(config.web.listen)
        .await
        .map_err(|e| format!("cannot listen on {}: {e}", config.web.listen))?;
    let app = router(AppState { pool: pool.clone(), about: ABOUT });
    info!("{ABOUT}: on http://{} (public {})", config.web.listen, config.web.public_url);
    axum::serve(listener, app).with_graceful_shutdown(wait_for_signal()).await.map_err(|e| e.to_string())?;
    pool.close().await;
    info!("stopped");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(s: &str) -> Vec<String> {
        s.split_whitespace().map(str::to_owned).collect()
    }

    #[test]
    fn the_command_line() {
        let default = PathBuf::from(config::DEFAULT_PATH);
        assert_eq!(parse(&args("--version")), Command::Version);
        assert_eq!(parse(&args("check")), Command::Check { config: default.clone() });
        assert_eq!(parse(&args("serve --config /x.toml")), Command::Serve { config: "/x.toml".into() });
        assert_eq!(parse(&args("openapi")), Command::OpenApi);
        for bad in ["", "serve --config", "serve /x.toml", "check --nope x", "openapi x", "frobnicate"] {
            assert_eq!(parse(&args(bad)), Command::Usage, "{bad:?}");
        }
    }
}
