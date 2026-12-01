//! Reads the worker's stderr, parses `LEVEL|target|message` lines into
//! the shared log buffer, and passes unrecognized lines through as
//! `Info` on the `tab<N>:stdout` target.

use retro_core::logs::LogSource;
use std::process::ChildStderr;

pub(super) fn spawn(session_id: u64, stderr: ChildStderr, logs: retro_core::logs::LogBuffer) {
    std::thread::spawn(move || {
        use std::io::{BufRead, BufReader};
        let reader = BufReader::new(stderr);
        for line in reader.lines() {
            let Ok(line) = line else { continue };
            match parse_worker_stderr(&line) {
                Some((level, target, message)) => {
                    logs.push_with_source(
                        level,
                        LogSource::Core,
                        &format!("tab{}:{}", session_id, target),
                        message,
                    );
                }
                None => {
                    logs.push_with_source(
                        log::Level::Info,
                        LogSource::Core,
                        &format!("tab{}:stdout", session_id),
                        &line,
                    );
                }
            }
        }
    });
}

fn parse_worker_stderr(line: &str) -> Option<(log::Level, &str, &str)> {
    let mut parts = line.splitn(3, '|');
    let level = match parts.next()? {
        "ERROR" => log::Level::Error,
        "WARN" => log::Level::Warn,
        "INFO" => log::Level::Info,
        "DEBUG" => log::Level::Debug,
        "TRACE" => log::Level::Trace,
        _ => return None,
    };
    let target = parts.next()?;
    let message = parts.next()?;
    Some((level, target, message))
}
