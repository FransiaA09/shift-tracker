//! `shift-api` binary.
//!
//! - `shift-api` (no arguments): read configuration, open and migrate the database, serve until
//!   a shutdown signal, then close the pool cleanly.
//! - `shift-api user create <username>`: create the single user (password typed twice, hidden);
//!   prints the one-time recovery phrase.
//! - `shift-api user reset-password`: console emergency reset; signs out every session and
//!   prints a new recovery phrase.

#![deny(clippy::float_arithmetic)]

use std::process::ExitCode;

use shift_api::auth::account;
use shift_api::clock::{Clock, SystemClock};
use shift_api::config::Config;
use shift_api::{AppState, db, server, telemetry};

const USAGE: &str = "usage: shift-api [user create <username> | user reset-password]";

enum Command {
    Serve,
    CreateUser(String),
    ResetPassword,
}

fn parse_args(args: &[String]) -> Option<Command> {
    match args {
        [] => Some(Command::Serve),
        [user, create, name] if user == "user" && create == "create" => {
            Some(Command::CreateUser(name.clone()))
        }
        [user, reset] if user == "user" && reset == "reset-password" => {
            Some(Command::ResetPassword)
        }
        _ => None,
    }
}

#[tokio::main]
async fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(command) = parse_args(&args) else {
        eprintln!("{USAGE}");
        return ExitCode::FAILURE;
    };
    let config = match Config::from_env() {
        Ok(config) => config,
        Err(err) => {
            // The subscriber is not installed yet; the message names the variable only.
            eprintln!("shift-api: configuration error: {err}");
            return ExitCode::FAILURE;
        }
    };
    telemetry::init(config.log_level);

    let result = match command {
        Command::Serve => run(config).await,
        Command::CreateUser(name) => console(config, Some(name)).await,
        Command::ResetPassword => console(config, None).await,
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("shift-api: {err}");
            ExitCode::FAILURE
        }
    }
}

async fn run(config: Config) -> Result<(), Box<dyn std::error::Error>> {
    let pool = db::connect(&config.database_path).await?;
    db::migrate(&pool).await?;
    tracing::info!(
        database = %config.database_path.display(),
        migrations = db::MIGRATIONS.len(),
        "database ready"
    );

    let listener = tokio::net::TcpListener::bind(config.bind).await?;
    tracing::info!(bind = %listener.local_addr()?, "listening");

    if config.origin_secrets.is_enabled() {
        tracing::info!("origin-secret check on");
    } else {
        tracing::warn!("no origin secret configured; every request is accepted (local only)");
    }
    let state = AppState::new(pool.clone())?.with_origin_secrets(config.origin_secrets.clone());
    server::serve(listener, state, server::shutdown_signal()).await?;

    pool.close().await;
    tracing::info!("stopped cleanly");
    Ok(())
}

/// Reads the new password twice from the terminal without echo.
fn read_new_password() -> Result<String, Box<dyn std::error::Error>> {
    let first = rpassword::prompt_password("New password: ")?;
    let second = rpassword::prompt_password("Repeat new password: ")?;
    if first != second {
        return Err("the two passwords differ".into());
    }
    Ok(first)
}

/// `user create` (with a username) or `user reset-password` (without).
async fn console(
    config: Config,
    username: Option<String>,
) -> Result<(), Box<dyn std::error::Error>> {
    let pool = db::connect(&config.database_path).await?;
    db::migrate(&pool).await?;
    let password = read_new_password()?;
    let now = SystemClock.now();
    let phrase = match username {
        Some(name) => account::create_user(&pool, now, &name, password).await?,
        None => account::console_reset(&pool, now, password).await?,
    };
    pool.close().await;
    println!("Done. Recovery phrase (shown once; write it down and keep it offline):");
    println!();
    println!("    {}", phrase.display());
    println!();
    Ok(())
}
