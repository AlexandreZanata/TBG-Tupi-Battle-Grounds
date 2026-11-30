//! Parse the local load harness invocation and print a sanitized JSON report.

use std::{collections::BTreeMap, env, path::PathBuf, process::ExitCode};

use tbg_world_loadtest::{Config, Credentials, Distribution, Scenario, run};

const USAGE: &str = "Usage: tbg-world-loadtest --endpoint 127.0.0.1:8787 --token-dir PATH \
--clients N --seconds N [--seed N] [--scenario spread|concentrated|passage|reconnect|slow-reader|companions] \
[--distribution capital|split]\n\
Use private files named 1.hex through N.hex from tbg-world-server issue. \
Load scenarios are restricted to numeric loopback, 25 clients, and 60 seconds; \
companions (validation bots) to 8 clients and 6 hours.";

#[tokio::main(flavor = "multi_thread", worker_threads = 2)]
async fn main() -> ExitCode {
    let arguments: Vec<_> = env::args_os().skip(1).collect();
    if arguments.len() == 1 && arguments[0] == "--help" {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    match execute(&arguments).await {
        Ok(exit) => exit,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

async fn execute(arguments: &[std::ffi::OsString]) -> Result<ExitCode, Box<dyn std::error::Error>> {
    let values = options(arguments).ok_or(USAGE)?;
    let option = |key: &str| values.get(key).and_then(|value| value.to_str());
    let scenario = Scenario::parse(option("--scenario").unwrap_or("spread")).ok_or(USAGE)?;
    let distribution =
        Distribution::parse(option("--distribution").unwrap_or("capital")).ok_or(USAGE)?;
    let config = Config::new(
        option("--endpoint")
            .ok_or(USAGE)?
            .parse()
            .map_err(|_| USAGE)?,
        option("--clients")
            .ok_or(USAGE)?
            .parse()
            .map_err(|_| USAGE)?,
        option("--seconds")
            .ok_or(USAGE)?
            .parse()
            .map_err(|_| USAGE)?,
        option("--seed").unwrap_or("0").parse().map_err(|_| USAGE)?,
        scenario,
        distribution,
    )?;
    let directory = PathBuf::from(values.get("--token-dir").ok_or(USAGE)?);
    let credentials = Credentials::from_directory(&config, &directory)?;
    let report = run(config, credentials).await?;
    let result = &report.measurements;
    let failed = result.admission_failures
        + result.protocol_failures
        + result.transport_failures
        + result.timeout_failures
        != 0;
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}

fn options(arguments: &[std::ffi::OsString]) -> Option<BTreeMap<&str, &std::ffi::OsStr>> {
    const FLAGS: [&str; 7] = [
        "--endpoint",
        "--token-dir",
        "--clients",
        "--seconds",
        "--seed",
        "--scenario",
        "--distribution",
    ];
    let mut values = BTreeMap::new();
    let (pairs, remainder) = arguments.as_chunks::<2>();
    if !remainder.is_empty() {
        return None;
    }
    for [key, value] in pairs {
        let key = key.to_str()?;
        if !FLAGS.contains(&key)
            || (key != "--token-dir" && value.to_str().is_none())
            || values.insert(key, value.as_os_str()).is_some()
        {
            return None;
        }
    }
    Some(values)
}
