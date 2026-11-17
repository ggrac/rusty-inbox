mod ai;
mod ai_cli;
mod ai_inbox;
mod ai_settings;
mod assistant;
mod bridge;
mod engine;
mod instance;
mod platform;
mod settings;
mod theme;
mod updater;

/// Product name shown in the window title and notifications (rename here).
pub const APP_NAME: &str = "Rusty Inbox";
/// Desktop entry / Wayland app id (`rusty-inbox.desktop`, window class `rusty-inbox`).
pub const APP_ID: &str = "rusty-inbox";
/// Desktop file id; packaging (Flatpak) overrides it at compile time via `RUSTY_INBOX_DESKTOP_ID`.
pub const DESKTOP_ID: &str = match option_env!("RUSTY_INBOX_DESKTOP_ID") {
    Some(id) => id,
    None => APP_ID,
};

use cxx_qt_lib::{QFont, QGuiApplication, QQmlApplicationEngine, QString, QUrl};

fn main() {
    if std::env::args().any(|a| a == "--version" || a == "-V") {
        println!("{APP_ID} {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    if std::env::args().any(|a| a == "--help" || a == "-h") {
        println!(
            "{APP_NAME} {}\n\
            \n\
            Usage: {APP_ID} [mailto:URL] [--compose]\n\
            \n\
            AI commands (offline mode, no store needed):\n\
            \
                --ai-briefing              Daily briefing from unread mail\n\
                --ai-summarize --thread=ID  Summarize a conversation\n\
                --ai-phishing --message=ID  Check a message for phishing\n\
                --ai-classify [--folder=ID] Classify messages\n\
                --ai-search \"query\"         Natural language → search query\n\
                --ai-smart-replies --thread=ID  Smart replies for a thread\n\
                --ai-expects-reply --message=ID  Check if a sent email expects a reply\n\
                --ai-proofread \"text\"       Proofread a draft\n\
                --ai-translate-draft \"text\" --to=LANGUAGE  Translate a draft\n\
                --ai-subject-ideas --body=\"text\"  Generate subject line ideas\n\
            \n\
            Other flags: [--import-thunderbird[=EMAILS]] [--add-account=FILE] [--check-update] [--version]",
            env!("CARGO_PKG_VERSION")
        );
        return;
    }
    if std::env::args().any(|a| a == "--check-update") {
        // what the Updates page would find, without opening the app
        let m = updater::detect();
        match updater::fetch_latest() {
            Ok(r) if r.version > updater::current_version() => {
                println!(
                    "{APP_NAME} {} is available (installed: {}, as {}): {}",
                    r.version,
                    env!("CARGO_PKG_VERSION"),
                    m.label(),
                    r.url
                )
            }
            Ok(_) => println!("{APP_NAME} {} is the latest version ({})", env!("CARGO_PKG_VERSION"), m.label()),
            Err(e) => {
                eprintln!("update check failed: {e}");
                std::process::exit(1);
            }
        }
        return;
    }

    // AI CLI commands: standalone, no GUI needed
    // These read from the existing store and call the AI features directly
    {
        let args: Vec<String> = std::env::args().collect();
        // Only AI CLI runs offline; a normal GUI launch must keep syncing mail.
        if args.iter().any(|a| a.starts_with("--ai-")) {
            std::env::set_var("RUSTY_INBOX_OFFLINE", "1");
            // Initialize the engine (reads local SQLite store)
            engine::core().store();
        }

        // --ai-briefing
        if args.iter().any(|a| a == "--ai-briefing") {
            match ai_cli::briefing() {
                Ok(()) => std::process::exit(0),
                Err(e) => {
                    eprintln!("{e}");
                    std::process::exit(1);
                }
            }
        }

        // --ai-summarize --thread=ID
        if let Some(thread_arg) = args.iter().find(|a| a.starts_with("--ai-summarize")) {
            let thread_id = thread_arg
                .split_once('=')
                .and_then(|(_, v)| v.parse::<i64>().ok())
                .or_else(|| {
                    args.iter().skip_while(|a| **a != "--ai-summarize").nth(1).and_then(|v| v.parse::<i64>().ok())
                });
            match thread_id {
                Some(id) => match ai_cli::summarize(id) {
                    Ok(()) => std::process::exit(0),
                    Err(e) => {
                        eprintln!("{e}");
                        std::process::exit(1);
                    }
                },
                None => {
                    eprintln!("--ai-summarize requires --thread=ID");
                    std::process::exit(1);
                }
            }
        }

        // --ai-phishing --message=ID
        if let Some(msg_arg) = args.iter().find(|a| a.starts_with("--ai-phishing")) {
            let message_id = msg_arg
                .split_once('=')
                .and_then(|(_, v)| v.parse::<i64>().ok())
                .or_else(|| {
                    args.iter().skip_while(|a| **a != "--ai-phishing").nth(1).and_then(|v| v.parse::<i64>().ok())
                });
            match message_id {
                Some(id) => match ai_cli::phishing(id) {
                    Ok(()) => std::process::exit(0),
                    Err(e) => {
                        eprintln!("{e}");
                        std::process::exit(1);
                    }
                },
                None => {
                    eprintln!("--ai-phishing requires --message=ID");
                    std::process::exit(1);
                }
            }
        }

        // --ai-classify [--folder=ID]
        if args.iter().any(|a| a == "--ai-classify") {
            let folder_id = args.iter().find_map(|a| {
                if a.starts_with("--folder=") {
                    a.strip_prefix("--folder=").and_then(|v| v.parse::<i64>().ok())
                } else {
                    None
                }
            });
            match ai_cli::classify(folder_id) {
                Ok(()) => std::process::exit(0),
                Err(e) => {
                    eprintln!("{e}");
                    std::process::exit(1);
                }
            }
        }

        // --ai-search "query"
        if let Some(search_arg) = args.iter().find(|a| a.starts_with("--ai-search")) {
            let query = search_arg
                .split_once('=')
                .map(|(_, v)| v.to_string())
                .or_else(|| {
                    args.iter().skip_while(|a| **a != "--ai-search").nth(1).cloned()
                })
                .unwrap_or_default();
            match ai_cli::search(&query) {
                Ok(()) => std::process::exit(0),
                Err(e) => {
                    eprintln!("{e}");
                    std::process::exit(1);
                }
            }
        }

        // --ai-smart-replies --thread=ID
        if let Some(sr_arg) = args.iter().find(|a| a.starts_with("--ai-smart-replies")) {
            let thread_id = sr_arg
                .split_once('=')
                .and_then(|(_, v)| v.parse::<i64>().ok())
                .or_else(|| {
                    args.iter().skip_while(|a| **a != "--ai-smart-replies").nth(1).and_then(|v| v.parse::<i64>().ok())
                });
            match thread_id {
                Some(id) => match ai_cli::smart_replies(id) {
                    Ok(()) => std::process::exit(0),
                    Err(e) => {
                        eprintln!("{e}");
                        std::process::exit(1);
                    }
                },
                None => {
                    eprintln!("--ai-smart-replies requires --thread=ID");
                    std::process::exit(1);
                }
            }
        }

        // --ai-expects-reply --message=ID
        if let Some(er_arg) = args.iter().find(|a| a.starts_with("--ai-expects-reply")) {
            let message_id = er_arg
                .split_once('=')
                .and_then(|(_, v)| v.parse::<i64>().ok())
                .or_else(|| {
                    args.iter().skip_while(|a| **a != "--ai-expects-reply").nth(1).and_then(|v| v.parse::<i64>().ok())
                });
            match message_id {
                Some(id) => match ai_cli::expects_reply(id) {
                    Ok(()) => std::process::exit(0),
                    Err(e) => {
                        eprintln!("{e}");
                        std::process::exit(1);
                    }
                },
                None => {
                    eprintln!("--ai-expects-reply requires --message=ID");
                    std::process::exit(1);
                }
            }
        }

        // --ai-proofread "text"
        if let Some(pr_arg) = args.iter().find(|a| a.starts_with("--ai-proofread")) {
            let text = pr_arg
                .split_once('=')
                .map(|(_, v)| v.to_string())
                .or_else(|| {
                    args.iter().skip_while(|a| **a != "--ai-proofread").nth(1).cloned()
                })
                .unwrap_or_default();
            match ai_cli::proofread(&text) {
                Ok(()) => std::process::exit(0),
                Err(e) => {
                    eprintln!("{e}");
                    std::process::exit(1);
                }
            }
        }

        // --ai-translate-draft "text" --to=LANGUAGE
        if let Some(td_arg) = args.iter().find(|a| a.starts_with("--ai-translate-draft")) {
            let text = td_arg
                .split_once('=')
                .map(|(_, v)| v.to_string())
                .or_else(|| {
                    args.iter().skip_while(|a| **a != "--ai-translate-draft").nth(1).cloned()
                })
                .unwrap_or_default();
            let target = args.iter().find_map(|a| {
                if a.starts_with("--to=") {
                    Some(a.strip_prefix("--to").unwrap_or(a).trim().to_string())
                } else {
                    None
                }
            }).unwrap_or_else(|| "English".to_string());
            match ai_cli::translate_draft(&text, &target) {
                Ok(()) => std::process::exit(0),
                Err(e) => {
                    eprintln!("{e}");
                    std::process::exit(1);
                }
            }
        }

        // --ai-subject-ideas --body="text"
        if let Some(si_arg) = args.iter().find(|a| a.starts_with("--ai-subject-ideas")) {
            let body = si_arg
                .split_once('=')
                .map(|(_, v)| v.to_string())
                .or_else(|| {
                    args.iter().skip_while(|a| **a != "--ai-subject-ideas").nth(1).cloned()
                })
                .unwrap_or_default();
            match ai_cli::subject_ideas(&body) {
                Ok(()) => std::process::exit(0),
                Err(e) => {
                    eprintln!("{e}");
                    std::process::exit(1);
                }
            }
        }
    }

    init_logging();

    // scripted test runs perform real actions (done, trash...): never let them reach a mail server
    if std::env::args().any(|a| a.starts_with("--autotest") || a == "--stress") {
        std::env::set_var("RUSTY_INBOX_OFFLINE", "1");
    }

    // headless setup: `rusty-inbox --add-account=account.json` where the JSON has email, name and
    // either password or passwordFile (a file holding only the password), plus optional servers
    if let Some(path) = std::env::args().find_map(|a| a.strip_prefix("--add-account=").map(str::to_string)) {
        std::process::exit(add_account_cli(&path));
    }

    // one copy per user: a second launch (shortcut, mailto link) goes to the running window
    let scripted = std::env::args().any(|a| a.starts_with("--autotest") || a == "--stress");
    let args: Vec<String> = std::env::args().skip(1).collect();
    let request = instance::request_from_args(&args);
    if !scripted && instance::forward(&request) {
        return;
    }
    if !scripted {
        bridge::set_initial_request(&request);
    }

    // `rusty-inbox --import-thunderbird[=a@x.com,b@y.org]`: bring Thunderbird accounts over
    if let Some(arg) = std::env::args().find(|a| a.starts_with("--import-thunderbird")) {
        std::process::exit(import_thunderbird_cli(arg.split_once('=').map(|x| x.1).unwrap_or("")));
    }

    // The native macOS controls do not support the custom backgrounds used by the UI.
    // Default to a customizable style unless the user explicitly selected another one.
    #[cfg(target_os = "macos")]
    if std::env::var_os("QT_QUICK_CONTROLS_STYLE").is_none() {
        std::env::set_var("QT_QUICK_CONTROLS_STYLE", "Basic");
    }

    // must precede QGuiApplication (stock QtWebEngine requirement)
    bridge::rustyinbox_init_webengine();

    // a QApplication (Qt Widgets) underneath: KDE's platform theme builds widgets for the tray menu
    // and file dialogs, which abort the process under a bare QGuiApplication (issue #4)
    let args: Vec<String> = std::env::args_os().map(|a| a.to_string_lossy().into_owned()).collect();
    let mut app = bridge::rustyinbox_new_application(&args);
    if let Some(mut a) = app.as_mut() {
        a.as_mut().set_application_name(&QString::from(APP_NAME));
        a.as_mut().set_application_display_name(&QString::from(APP_NAME));
        QGuiApplication::set_desktop_file_name(&QString::from(DESKTOP_ID));
        // the system font (Omarchy: `omarchy font current`) for every Text, not only Controls
        if let Some(family) = theme::current()["font"].as_str() {
            let mut f: QFont = a.font();
            f.set_family(&QString::from(family));
            a.as_mut().set_application_font(&f);
        }
    }
    let mut qml = QQmlApplicationEngine::new();
    if let Some(qml) = qml.as_mut() {
        qml.load(&QUrl::from("qrc:/qt/qml/org/rustyinbox/qml/Main.qml"));
    }
    if let Some(app) = app.as_mut() {
        app.exec();
    }
}

/// Log to stderr and to `rusty-inbox.log` in the platform state dir (`~/.local/state/rusty-inbox`
/// on Linux), which is where to look when mail stops arriving. The file restarts past 5 MB.
fn init_logging() {
    use tracing_subscriber::fmt::writer::MakeWriterExt;
    let filter = std::env::var("RUSTY_INBOX_LOG").unwrap_or_else(|_| "info".into());
    let dir = dirs::state_dir().or_else(dirs::data_local_dir).unwrap_or_else(std::env::temp_dir).join(APP_ID);
    let path = dir.join("rusty-inbox.log");
    let file = std::fs::create_dir_all(&dir).ok().and_then(|_| {
        let big = std::fs::metadata(&path).map(|m| m.len() > 5 << 20).unwrap_or(false);
        std::fs::OpenOptions::new().create(true).append(!big).write(true).truncate(big).open(&path).ok()
    });
    let builder = tracing_subscriber::fmt().with_env_filter(filter).with_ansi(false);
    let _ = match file {
        Some(f) => builder.with_writer(std::io::stderr.and(std::sync::Mutex::new(f))).try_init(),
        None => builder.with_writer(std::io::stderr).try_init(),
    };
    // panics in background threads would otherwise only reach a stderr nobody reads
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let thread = std::thread::current().name().unwrap_or("?").to_string();
        tracing::error!("panic in thread {thread}: {info}");
        default_hook(info);
    }));
}

fn import_thunderbird_cli(only: &str) -> i32 {
    let have: Vec<String> =
        engine::core().store().accounts().unwrap_or_default().into_iter().map(|a| a.email).collect();
    let wanted: Vec<String> = only.split(',').map(|e| e.trim().to_lowercase()).filter(|e| !e.is_empty()).collect();
    let found = rusty_inbox_core::thunderbird::find_accounts();
    if found.is_empty() {
        eprintln!("no Thunderbird accounts found");
        return 1;
    }
    let emails: Vec<String> = found
        .iter()
        .map(|a| a.email.clone())
        .filter(|e| if wanted.is_empty() { !have.contains(e) } else { wanted.contains(e) })
        .collect();
    let failed = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let f = failed.clone();
    engine::runtime().block_on(engine::import_thunderbird(emails, Default::default(), move |email, r| match r {
        Ok(()) => println!("added {email}"),
        Err(e) => {
            f.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            eprintln!("{email}: {e}");
        }
    }));
    i32::from(failed.load(std::sync::atomic::Ordering::SeqCst) > 0)
}

fn add_account_cli(path: &str) -> i32 {
    let req = std::fs::read_to_string(path)
        .map_err(|e| e.to_string())
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).map_err(|e| e.to_string()));
    let mut req = match req {
        Ok(r) => r,
        Err(e) => {
            eprintln!("{path}: {e}");
            return 2;
        }
    };
    if let Some(f) = req["passwordFile"].as_str().map(str::to_string) {
        let f = f.strip_prefix("~/").map(|r| format!("{}/{r}", std::env::var("HOME").unwrap_or_default())).unwrap_or(f);
        match std::fs::read_to_string(&f) {
            Ok(p) => req["password"] = serde_json::Value::String(p.trim_end_matches(['\n', '\r']).to_string()),
            Err(e) => {
                eprintln!("passwordFile: {e}");
                return 2;
            }
        }
    }
    match engine::runtime().block_on(engine::add_account(req)) {
        Ok(email) => {
            println!("added {email}");
            0
        }
        Err(e) => {
            eprintln!("could not add the account: {e}");
            1
        }
    }
}
