//! Application configuration, loaded from environment variables with the
//! `OSA_` prefix exactly like the Go original (`caarlos0/env` + godotenv).

use std::env;

#[derive(Debug)]
pub struct Config {
    pub server_host: String,
    pub server_port: u16,
    pub admin_token: String,
    pub db: DbConfig,
}

#[derive(Debug)]
pub struct DbConfig {
    pub host: String,
    pub port: u16,
    pub user: String,
    pub password: String,
    pub dbname: String,
}

fn load_dotenv() {
    // godotenv autoload: reads .env from the current working directory if
    // present; a missing file is not an error. Existing env vars win.
    let _ = dotenvy::dotenv();
}

fn var(name: &str) -> Option<String> {
    // Present-but-empty counts as set (the Go original starts with
    // OSA_DB_PASSWORD="").
    env::var(name).ok()
}

fn require(name: &str) -> Result<String, String> {
    var(name).ok_or_else(|| format!("env: required environment variable \"{}\" is not set", name))
}

fn as_port(name: &str, value: String) -> Result<u16, String> {
    value.parse::<u16>().map_err(|_| {
        format!("env: parse environment variable \"{}\" to int: strconv.ParseInt: parsing {:?}: invalid syntax", name, value)
    })
}

pub fn load_config() -> Result<Config, String> {
    load_dotenv();

    let server_host = var("OSA_SERVER_HOST").unwrap_or_else(|| "localhost".to_string());
    let server_port = match var("OSA_SERVER_PORT") {
        Some(v) => as_port("OSA_SERVER_PORT", v)?,
        None => 3530,
    };
    let admin_token = require("OSA_ADMINTOKEN")?;

    let db_host = require("OSA_DB_HOST")?;
    let db_port = as_port("OSA_DB_PORT", require("OSA_DB_PORT")?)?;
    let db_user = require("OSA_DB_USER")?;
    let db_password = require("OSA_DB_PASSWORD")?;
    let db_name = require("OSA_DB_NAME")?;

    Ok(Config {
        server_host,
        server_port,
        admin_token,
        db: DbConfig {
            host: db_host,
            port: db_port,
            user: db_user,
            password: db_password,
            dbname: db_name,
        },
    })
}
