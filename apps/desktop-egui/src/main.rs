//! Entry point for the desktop app and worker process.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> eframe::Result<()> {
    #[cfg(windows)]
    attach_parent_console();

    use std::io::Write;

    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("--list-cores") => {
            print_cores();
            std::process::exit(0);
        }
        Some("--list-consoles") => {
            print_consoles();
            std::process::exit(0);
        }
        Some("--list-env" | "--list-env-vars") => {
            print_env_vars();
            std::process::exit(0);
        }
        Some("--info" | "--cli" | "--help" | "-h") => {
            print_info();
            std::process::exit(0);
        }
        Some("--version" | "-v" | "-V") => {
            println!("{} {}", app_config::APP_NAME, app_config::APP_VERSION);
            std::process::exit(0);
        }
        Some("--worker") => {
            let core = args.next();
            let cfg = match args.next() {
                Some(json) => serde_json::from_str::<retro_core::WorkerConfig>(&json)
                    .unwrap_or_else(|e| {
                        eprintln!("[worker] invalid config payload ({e}); using defaults");
                        retro_core::WorkerConfig::defaults(&app_config::AppPaths::resolve())
                    }),
                None => retro_core::WorkerConfig::defaults(&app_config::AppPaths::resolve()),
            };
            env_logger::Builder::new()
                .parse_filters(&cfg.log_level)
                .format(|buf, record| {
                    writeln!(
                        buf,
                        "{}|{}|{}",
                        record.level(),
                        record.target(),
                        record.args()
                    )
                })
                .init();
            retro_core::worker::run(core, cfg);
        }
        Some("--introspect-core") => {
            env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn"))
                .format(|buf, record| {
                    writeln!(
                        buf,
                        "{}|{}|{}",
                        record.level(),
                        record.target(),
                        record.args()
                    )
                })
                .init();
            let core_path = match args.next() {
                Some(p) => std::path::PathBuf::from(p),
                None => {
                    eprintln!("error: --introspect-core requires a path to a core library");
                    std::process::exit(2);
                }
            };
            let paths = app_config::AppPaths::resolve();
            let wait_for_options = std::time::Duration::from_millis(500);
            let result = retro_core::introspect::run_introspect(
                &core_path,
                paths.system_dir(),
                paths.saves_dir(),
                wait_for_options,
            );
            match result {
                Ok(output) => match serde_json::to_string_pretty(&output) {
                    Ok(json) => {
                        println!("{}", json);
                        std::process::exit(0);
                    }
                    Err(e) => {
                        eprintln!("error: serialize introspection output: {}", e);
                        std::process::exit(1);
                    }
                },
                Err(e) => {
                    eprintln!("error: {}", e);
                    std::process::exit(1);
                }
            }
        }
        Some(arg) if arg.starts_with("--") => {
            eprintln!("error: unknown option {arg}");
            eprintln!();
            print_usage();
            std::process::exit(2);
        }
        _ => {}
    }

    retro_ui_egui::run()
}

#[cfg(windows)]
#[allow(unsafe_code)]
fn attach_parent_console() {
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::Console::{
        AttachConsole, GetStdHandle, SetStdHandle, ATTACH_PARENT_PROCESS, STD_ERROR_HANDLE,
        STD_INPUT_HANDLE, STD_OUTPUT_HANDLE,
    };

    // SAFETY: ATTACH_PARENT_PROCESS is a valid sentinel; failure simply
    // means there is no parent console.
    if unsafe { AttachConsole(ATTACH_PARENT_PROCESS) }.is_err() {
        return;
    }

    // Attaching does not necessarily populate the process std handles.
    // Preserve valid inherited handles (pipes, redirections) and only
    // replace missing ones with the newly attached console.
    let streams = [
        (STD_INPUT_HANDLE, "CONIN$"),
        (STD_OUTPUT_HANDLE, "CONOUT$"),
        (STD_ERROR_HANDLE, "CONOUT$"),
    ];
    for (id, name) in streams {
        // SAFETY: GetStdHandle is safe for standard handle ids.
        let valid = unsafe { GetStdHandle(id) }
            .map(|handle| !handle.is_invalid() && !handle.0.is_null())
            .unwrap_or(false);
        if valid {
            continue;
        }
        let Ok(file) = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(name)
        else {
            continue;
        };
        let handle = HANDLE(file.as_raw_handle());
        // SAFETY: `handle` refers to `file`; on success we leak `file`
        // so the handle stays valid for the process lifetime.
        if unsafe { SetStdHandle(id, handle) }.is_ok() {
            std::mem::forget(file);
        }
    }
}

fn build_label() -> &'static str {
    if cfg!(debug_assertions) {
        "development"
    } else {
        "release"
    }
}

fn print_cores() {
    for (stem, _) in app_config::cores::iter() {
        println!("{stem}");
    }
}

fn print_consoles() {
    for console in app_config::ConsoleDb::iter() {
        println!("{}\t{}", console.key, console.display_name);
    }
}

fn print_env_vars() {
    for var in app_config::env_vars::USER_ENV_VARS {
        println!(
            "{}\tdefault: {}\t{}",
            var.name, var.default, var.description
        );
    }
}

fn print_usage() {
    println!("Usage:");
    println!("  retro-desktop [CORE]");
    println!("  retro-desktop --list-cores");
    println!("  retro-desktop --list-consoles");
    println!("  retro-desktop --list-env");
    println!("  retro-desktop --cli");
    println!();
    println!("CORE is an optional path to a supported libretro core library.");
}

fn print_info() {
    println!(
        "{} {} ({} build)",
        app_config::APP_NAME,
        app_config::APP_VERSION,
        build_label()
    );
    println!("{}", app_config::APP_DESCRIPTION);
    println!();
    print_usage();
    println!();
    println!(
        "Environment variables ({}):",
        app_config::env_vars::USER_ENV_VARS.len()
    );
    for var in app_config::env_vars::USER_ENV_VARS {
        println!("  {}", var.name);
    }
    println!();
    println!("Supported cores ({}):", app_config::cores::iter().count());
    for (stem, info) in app_config::cores::iter() {
        println!("  {stem}  ({})", info.display_name);
    }
    println!();
    println!(
        "Supported consoles ({}):",
        app_config::ConsoleDb::iter().count()
    );
    for console in app_config::ConsoleDb::iter() {
        println!("  {}  ({})", console.key, console.display_name);
    }
    println!();
    println!("List commands print one core per line, or one console key and name per line.");
}
