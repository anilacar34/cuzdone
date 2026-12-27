//! Cuzdone: shows the page (index.html) in a window and saves the records to data.json in the data folder.
//! Never goes online and opens no port. platform.rs decides where the data folder is.

// No black console window behind the app on Windows
#![cfg_attr(windows, windows_subsystem = "windows")]

mod storage;
mod cli;
mod commands;
mod platform;
mod password;

use std::{
    borrow::Cow,
    fs, io,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    thread,
    time::Duration,
};

use storage::{Opened, Storage};

use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
    window::{ResizeDirection, WindowBuilder},
};
use wry::{
    WebContext, WebViewBuilder,
    http::{Response, header::CONTENT_TYPE},
};

enum AppEvent {
    PageChanged,
    /// Banner on top of the page: (text, is it an error). Empty text removes it.
    Notify(String, bool),
    Reload,
    /// Calls a function of the page with a text: (function, text)
    Call(&'static str, String),
    /// Window buttons, dragging and edges, from the page
    Window(String),
    Close,
    KeepOpen,
}

enum Job {
    Write(String),
    /// Finishes the pending save, answers with the reason if it cannot
    Finish(Sender<Option<String>>),
}

/// The page built into the program. An index.html in the data folder is used instead and reloaded when it changes.
const PAGE: &str = include_str!("../../index.html");

fn main() -> wry::Result<()> {
    let dir = platform::data_dir();
    let dir_error = fs::create_dir_all(&dir).and_then(|()| storage::rename_old_files(&dir)).err();

    let arg: Vec<String> = std::env::args().skip(1).collect();
    let no_password = arg.len() == 1 && matches!(arg[0].as_str(), "--no-password" | "-no-password");
    if !arg.is_empty() && !no_password {
        platform::attach_console();
        if let Some(e) = dir_error {
            eprintln!("{}: {e}", dir.display());
            std::process::exit(1);
        }
        let done = if cli::is_for(&arg) { cli::run(&dir, &arg) } else { commands::run(&dir, &arg) };
        match done {
            Ok(m) => println!("{m}"),
            Err(m) => {
                eprintln!("{m}");
                std::process::exit(1);
            }
        }
        return Ok(());
    }

    // Two windows must not overwrite each other's file: lock on the data folder
    let lock = platform::lock_file(&dir);
    if let Ok(k) = &lock
        && k.try_lock().is_err()
    {
        let en = fs::read_to_string(dir.join("data.json")).is_ok_and(|m| serde_json::from_str::<serde_json::Value>(&m).is_ok_and(|v| v["aylik_gider_dil"] == "en"));
        platform::notify(match (en, no_password) {
            (false, false) => "Cuzdone zaten açık",
            (false, true) => "Cuzdone zaten açık. Şifresiz açmak için önce o pencereyi kapat.",
            (true, false) => "Cuzdone is already open",
            (true, true) => "Cuzdone is already open. Close that window first to open it without the password.",
        });
        return Ok(());
    }

    let storage = Arc::new(Storage::new(dir.clone()));
    let state = Arc::new(Mutex::new(match dir_error {
        Some(e) => Opened::Stop(format!("{} açılamadı: {e}", dir.display())),
        None => storage.open(),
    }));
    let locked = Arc::new(AtomicBool::new(!no_password && password::is_set(&dir)));

    let event_loop = EventLoopBuilder::<AppEvent>::with_user_event().build();
    #[cfg(target_os = "macos")]
    let menu = platform::menu();
    let window = platform::style(WindowBuilder::new())
        .with_title("Cuzdone")
        .with_inner_size(LogicalSize::new(1400.0, 900.0))
        .with_min_inner_size(LogicalSize::new(420.0, 480.0))
        .build(&event_loop)
        .expect("could not open the window");

    let (tx, rx) = mpsc::channel();
    {
        let (storage, proxy) = (storage.clone(), event_loop.create_proxy());
        thread::spawn(move || writer(&storage, rx, proxy));
    }
    {
        let (paths, proxy) = ([dir.join("index.html"), dir.join(commands::FILE)], event_loop.create_proxy());
        thread::spawn(move || watch(&paths, proxy));
    }

    let page = {
        let (dir, path, state, locked) = (dir.clone(), dir.join("index.html"), state.clone(), locked.clone());
        // While locked, neither the page nor the data is sent to the window
        move || match (&*state.lock().unwrap(), page_text(&path)) {
            (a, _) if locked.load(Ordering::Relaxed) => localize(include_str!("lock.html"), a).replacen("<!--LOGO-->", include_str!("../cuzdone.svg"), 1),
            (Opened::Stop(m), _) => error_page(m),
            (a @ Opened::Recover { reason, candidates }, _) => {
                let list: Vec<_> = candidates.iter().map(|a| serde_json::json!({"name": a.name, "expenses": a.expenses})).collect();
                let info = serde_json::json!({"reason": reason, "candidates": list}).to_string().replace('<', "\\u003c");
                localize(include_str!("recovery.html"), a).replacen("/*INFO*/{}", &info, 1)
            }
            (_, Err(e)) => error_page(&format!("{} açılamadı: {e}", path.display())),
            (a @ Opened::Ready(data), Ok(h)) => {
                // An unreadable added.json does not harm the table: rows missing from the list stay in it
                let (chat, error) = commands::read(&dir).map_or_else(|e| (vec![], e), |l| (l, String::new()));
                let info = serde_json::json!({"chat": chat, "error": error}).to_string();
                let program = std::env::current_exe().map_or("cuzdone".into(), |p| p.display().to_string());
                let password = serde_json::json!({"set": password::is_set(&dir), "program": program}).to_string();
                let backups = serde_json::json!(platform::short(&dir.join("backups"))).to_string();
                let bridge = localize(include_str!("bridge.js"), a)
                    .replacen("/*PASSWORD*/{}", &password.replace('<', "\\u003c"), 1)
                    .replacen("/*BACKUPS*/\"\"", &backups.replace('<', "\\u003c"), 1)
                    .replacen("/*CHAT*/{}", &info.replace('<', "\\u003c"), 1)
                    .replacen("/*DATA*/{}", &data.replace('<', "\\u003c"), 1);
                h.replacen("<head>", &format!("<head><script>{bridge}</script>"), 1)
            }
        }
    };

    let ipc = {
        let (dir, storage, tx, proxy) = (dir.clone(), storage.clone(), tx.clone(), event_loop.create_proxy());
        move |request: wry::http::Request<String>| {
            let message = request.body().as_str();
            // The window buttons work while locked too
            if let Some(("window", action)) = message.split_once(':') {
                let _ = proxy.send_event(AppEvent::Window(action.to_string()));
                return;
            }
            if locked.load(Ordering::Relaxed) {
                // While locked, only a password attempt is accepted
                if let Some(("unlock", typed)) = message.split_once(':') {
                    let event = match password::verify(&dir, typed) {
                        Ok(true) => {
                            locked.store(false, Ordering::Relaxed);
                            AppEvent::Reload
                        }
                        Ok(false) => AppEvent::Call("cuzdoneWrong", "Şifre yanlış.".into()),
                        Err(e) => AppEvent::Call("cuzdoneWrong", e),
                    };
                    let _ = proxy.send_event(event);
                }
                return;
            }
            let notify = |m: String| drop(proxy.send_event(AppEvent::Notify(m, true)));
            let mut state = state.lock().unwrap();
            match (message.split_once(':').unwrap_or((message, "")), &*state) {
                (("save", json), Opened::Ready(_)) => match storage::check(json) {
                    Ok(_) => {
                        *state = Opened::Ready(json.to_string());
                        let _ = tx.send(Job::Write(json.to_string()));
                    }
                    Err(k) => notify(format!("Son değişiklik kaydedilmedi, veri beklenen biçimde değil: {k:?}")),
                },
                // Empty name: start with an empty table
                (("recover", name), Opened::Recover { candidates, .. }) => {
                    let chosen = if name.is_empty() { Some("{}") } else { candidates.iter().find(|a| a.name == name).map(|a| a.text.as_str()) };
                    if let Some(text) = chosen.map(str::to_string) {
                        match storage.recover(&text) {
                            Ok(()) => {
                                *state = Opened::Ready(text);
                                let _ = proxy.send_event(AppEvent::Reload);
                            }
                            Err(e) => notify(format!("Yedekten dönülemedi: {e}")),
                        }
                    }
                }
                (("setpassword", s), Opened::Ready(_)) => {
                    let _ = proxy.send_event(AppEvent::Call("cuzdonePassword", password::set(&dir, s).err().unwrap_or_default()));
                }
                // The page blanked itself: the lock screen comes if there is a password, otherwise the page again
                (("lock", _), Opened::Ready(_)) => {
                    locked.store(password::is_set(&dir), Ordering::Relaxed);
                    let _ = proxy.send_event(AppEvent::Reload);
                }
                (("removepassword", _), Opened::Ready(_)) => {
                    let _ = proxy.send_event(AppEvent::Call("cuzdonePassword", password::remove(&dir).err().unwrap_or_default()));
                }
                (("close", _), _) => drop(proxy.send_event(AppEvent::Close)),
                (("keepopen", _), _) => drop(proxy.send_event(AppEvent::KeepOpen)),
                // The page made the backup text; it goes to a new file, an older download is never overwritten
                (("download", text), Opened::Ready(_)) => {
                    let file = platform::downloads().join(format!("cuzdone-backup-{}.json", storage::timestamp()));
                    let done = fs::OpenOptions::new().write(true).create_new(true).open(&file).and_then(|mut f| std::io::Write::write_all(&mut f, text.as_bytes()));
                    let answer = serde_json::json!({"path": platform::short(&file), "error": done.err().map(|e| e.to_string())});
                    let _ = proxy.send_event(AppEvent::Call("cuzdoneDownloaded", answer.to_string()));
                }
                (("folder", _), _) => {
                    let _ = fs::create_dir_all(storage.backups());
                    if let Ok(mut c) = platform::open_folder(&storage.backups()).spawn() {
                        thread::spawn(move || c.wait());
                    }
                }
                _ => {}
            }
        }
    };

    // Keep WebView2 from writing its own files next to the program on Windows
    let mut context = WebContext::new(std::env::var_os("LOCALAPPDATA").filter(|_| cfg!(windows)).map(|d| PathBuf::from(d).join("Cuzdone")));
    let webview = WebViewBuilder::new_with_web_context(&mut context)
        .with_incognito(true) // the browser side stores nothing, data.json is the only record
        .with_custom_protocol("cuzdone".into(), move |_, _| {
            Response::builder()
                .header(CONTENT_TYPE, "text/html; charset=utf-8")
                .body(Cow::from(page().into_bytes()))
                .unwrap()
        })
        .with_navigation_handler(|url| url.starts_with("cuzdone:") || url.starts_with("http://cuzdone.localhost"))
        .with_ipc_handler(ipc)
        .with_initialization_script(include_str!("window.js"))
        .with_url("cuzdone://localhost/");
    #[cfg(not(any(windows, target_os = "macos")))]
    let webview = {
        use {tao::platform::unix::WindowExtUnix, wry::WebViewBuilderExtUnix};
        webview.build_gtk(window.default_vbox().expect("the window has no box"))?
    };
    #[cfg(any(windows, target_os = "macos"))]
    let webview = webview.build(&window)?;

    let proxy = event_loop.create_proxy();
    let mut maximized = false;
    let mut warned = false; // the closing warning is on screen
    event_loop.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        let _ = (&window, &lock, &context); // keep them alive as long as the app
        #[cfg(target_os = "macos")]
        let _ = &menu;
        match event {
            Event::UserEvent(AppEvent::PageChanged) => {
                let _ = webview.evaluate_script("window.cuzdoneReload ? cuzdoneReload() : location.reload()");
            }
            Event::UserEvent(AppEvent::Notify(m, error)) => {
                let _ = webview.evaluate_script(&format!("window.cuzdoneNotify?.({}, {error})", serde_json::Value::from(m)));
            }
            Event::UserEvent(AppEvent::Reload) => {
                let _ = webview.evaluate_script("location.reload()");
            }
            Event::UserEvent(AppEvent::Call(function, m)) => {
                let _ = webview.evaluate_script(&format!("window.{function}?.({})", serde_json::Value::from(m)));
            }
            Event::UserEvent(AppEvent::Window(action)) if action != "close" => {
                let edge = match action.as_str() {
                    "n" => ResizeDirection::North,
                    "s" => ResizeDirection::South,
                    "w" => ResizeDirection::West,
                    "e" => ResizeDirection::East,
                    "nw" => ResizeDirection::NorthWest,
                    "ne" => ResizeDirection::NorthEast,
                    "sw" => ResizeDirection::SouthWest,
                    "se" => ResizeDirection::SouthEast,
                    _ => {
                        match action.as_str() {
                            "drag" => drop(window.drag_window()),
                            "minimize" => window.set_minimized(true),
                            "maximize" => window.set_maximized(!window.is_maximized()),
                            "state" => {
                                maximized = window.is_maximized();
                                let _ = proxy.send_event(AppEvent::Call("cuzdoneWindow", u8::from(maximized).to_string()));
                            }
                            _ => {}
                        }
                        return;
                    }
                };
                let _ = window.drag_resize_window(edge);
            }
            Event::WindowEvent { event: WindowEvent::Resized(_), .. } if window.is_maximized() != maximized => {
                maximized = !maximized;
                let _ = proxy.send_event(AppEvent::Call("cuzdoneWindow", u8::from(maximized).to_string()));
            }
            Event::UserEvent(AppEvent::Close) => *flow = ControlFlow::Exit,
            Event::UserEvent(AppEvent::KeepOpen) => warned = false,
            Event::UserEvent(AppEvent::Window(_)) | Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                // Do not close before the pending save reaches the disk. Ask if it cannot be saved; a second × closes.
                let (done, wait) = mpsc::channel();
                let _ = tx.send(Job::Finish(done));
                let error = wait.recv_timeout(Duration::from_secs(5)).unwrap_or_else(|_| Some("disk yanıt vermiyor".into()));
                match error {
                    Some(e) if !warned => {
                        warned = true;
                        let _ = webview.evaluate_script(&format!("window.cuzdoneClose?.({})", serde_json::Value::from(e)));
                    }
                    _ => *flow = ControlFlow::Exit,
                }
            }
            _ => {}
        }
    });
}

/// Puts the saved language and theme into a screen (from the last backup if the record is damaged).
fn localize(screen: &str, opened: &Opened) -> String {
    let text = match opened {
        Opened::Ready(m) => m.as_str(),
        Opened::Recover { candidates, .. } => candidates.first().map_or("", |a| &a.text),
        Opened::Stop(_) => "",
    };
    let data: serde_json::Value = serde_json::from_str(text).unwrap_or_default();
    let lang = if data["aylik_gider_dil"] == "en" { "en" } else { "tr" };
    let theme = data["aylik_gider_tema"].as_str().filter(|t| t.bytes().all(|b| b.is_ascii_lowercase())).unwrap_or("lila");
    screen.replacen("/*THEME*/", theme, 1).replacen("/*LANGUAGE*/", &include_str!("language.js").replacen("/*LANG*/", lang, 1), 1)
}

fn page_text(path: &Path) -> io::Result<String> {
    match fs::read_to_string(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(PAGE.into()),
        m => m,
    }
}

fn error_page(message: &str) -> String {
    let m = message.replace('&', "&amp;").replace('<', "&lt;");
    format!("<!DOCTYPE html><meta charset=utf-8><body style='font:16px/1.6 system-ui;max-width:560px;margin:15vh auto;padding:0 20px'><h1 style='font-size:22px'>Cuzdone açılamadı</h1><p>{m}</p>")
}

/// Saves on its own thread. Skips the older versions that pile up while typing fast,
/// keeps the last one that could not be written and retries every 5 seconds.
fn writer(storage: &Storage, rx: Receiver<Job>, proxy: EventLoopProxy<AppEvent>) {
    let mut pending: Option<String> = None;
    let mut banner = String::new(); // the notice on screen
    loop {
        let first = if pending.is_some() {
            match rx.recv_timeout(Duration::from_secs(5)) {
                Ok(job) => Some(job),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return,
            }
        } else {
            match rx.recv() {
                Ok(job) => Some(job),
                Err(_) => return,
            }
        };
        let mut done = None;
        for job in first.into_iter().chain(rx.try_iter()) {
            match job {
                Job::Write(m) => pending = Some(m),
                Job::Finish(b) => done = Some(b),
            }
        }
        let mut error = None;
        if let Some(m) = &pending {
            let notice = match storage.write(m) {
                Ok(warning) => {
                    pending = None;
                    warning.map_or(String::new(), |u| format!("Kaydedildi ama yedek alınamadı: {u}"))
                }
                Err(e) => {
                    error = Some(e.to_string());
                    format!("Kaydedilemedi: {e}. Uygulamayı kapatma, yeniden deneniyor.")
                }
            };
            if notice != banner {
                let _ = proxy.send_event(AppEvent::Notify(notice.clone(), error.is_some()));
                banner = notice;
            }
        }
        if let Some(b) = done {
            let _ = b.send(error);
        }
    }
}

/// Tells the window when index.html or added.json changes.
fn watch(paths: &[PathBuf; 2], proxy: EventLoopProxy<AppEvent>) {
    let mtimes = || paths.each_ref().map(|y| fs::metadata(y).and_then(|m| m.modified()).ok());
    let mut last = mtimes();
    let from_disk = last[0].is_some(); // with the built-in page only the chat file is watched
    loop {
        thread::sleep(Duration::from_secs(1));
        let now = mtimes();
        if now[0].is_some() == from_disk && now != last {
            last = now;
            if proxy.send_event(AppEvent::PageChanged).is_err() {
                return;
            }
        }
    }
}
