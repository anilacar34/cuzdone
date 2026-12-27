//! Everything that differs between systems: data folder, opening folders, notices, window style.

use std::{
    fs::File,
    io,
    path::{Path, PathBuf},
    process::Command,
};

use tao::window::WindowBuilder;

/// The folder that holds the data:
/// 1. CUZDONE_DIR if it is set,
/// 2. the program's own folder if index.html is there (running from source, or portable use),
/// 3. otherwise the user's application data folder.
pub fn data_dir() -> PathBuf {
    let env_path = |name: &str| std::env::var_os(name).filter(|d| !d.is_empty()).map(PathBuf::from);
    if let Some(d) = env_path("CUZDONE_DIR") {
        return d;
    }
    if let Some(d) = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.to_path_buf()))
        && d.join("index.html").is_file()
    {
        return d;
    }
    #[cfg(windows)]
    let base = env_path("APPDATA").map(|d| d.join("Cuzdone"));
    #[cfg(target_os = "macos")]
    let base = env_path("HOME").map(|d| d.join("Library/Application Support/Cuzdone"));
    #[cfg(not(any(windows, target_os = "macos")))]
    let base = env_path("XDG_DATA_HOME").or_else(|| env_path("HOME").map(|d| d.join(".local/share"))).map(|d| d.join("cuzdone"));
    base.unwrap_or_else(|| PathBuf::from("."))
}

/// Lock that keeps two windows from overwriting each other's file. Windows cannot lock a folder, so a file is used there.
pub fn lock_file(dir: &Path) -> io::Result<File> {
    #[cfg(windows)]
    return File::create(dir.join(".window.lock"));
    #[cfg(not(windows))]
    File::open(dir)
}

/// The user's Downloads folder, or the home folder if there is none.
pub fn downloads() -> PathBuf {
    let home = std::env::home_dir().unwrap_or_default();
    let mut found = home.join("Downloads");
    if cfg!(target_os = "linux")
        && let Ok(o) = Command::new("xdg-user-dir").arg("DOWNLOAD").output()
        && let Ok(p) = String::from_utf8(o.stdout)
        && Path::new(p.trim()).is_absolute()
    {
        found = PathBuf::from(p.trim());
    }
    if found.is_dir() { found } else { home }
}

/// A path as the user reads it, with ~ for the home folder.
pub fn short(path: &Path) -> String {
    match std::env::home_dir().map(|h| path.strip_prefix(h).map(Path::to_owned)) {
        Some(Ok(rest)) if !cfg!(windows) => format!("~/{}", rest.display()),
        _ => path.display().to_string(),
    }
}

pub fn open_folder(path: &Path) -> Command {
    let mut k = Command::new(if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    });
    k.arg(path);
    k
}

/// Tells the user something short before there is a window.
pub fn notify(message: &str) {
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn MessageBoxW(pencere: isize, text: *const u16, title: *const u16, kind: u32) -> i32;
        }
        let w = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        unsafe { MessageBoxW(0, w(message).as_ptr(), w("Cuzdone").as_ptr(), 0x40) };
    }
    #[cfg(target_os = "macos")]
    let _ = Command::new("osascript").args(["-e", "on run a", "-e", "display notification (item 1 of a) with title \"Cuzdone\"", "-e", "end run", message]).status();
    #[cfg(not(any(windows, target_os = "macos")))]
    let _ = Command::new("notify-send").args(["-a", "Cuzdone", message]).spawn();
}

/// A window program on Windows cannot write to the command line by itself, it attaches to the console that started it.
pub fn attach_console() {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn AttachConsole(process: u32) -> i32;
        }
        unsafe { AttachConsole(u32::MAX) };
    }
}

/// No system title bar, the top row is in the page (window.js). On macOS the coloured buttons are the system's own.
pub fn style(p: WindowBuilder) -> WindowBuilder {
    #[cfg(target_os = "macos")]
    {
        use tao::platform::macos::WindowBuilderExtMacOS;
        p.with_titlebar_transparent(true).with_title_hidden(true).with_fullsize_content_view(true)
    }
    #[cfg(windows)]
    {
        use tao::{platform::windows::IconExtWindows, window::Icon};
        p.with_decorations(false).with_window_icon(Icon::from_resource(1, None).ok())
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    p.with_decorations(false)
}

/// On macOS copy, paste and ⌘Q do not work without a menu.
#[cfg(target_os = "macos")]
pub fn menu() -> muda::Menu {
    use muda::{Menu, PredefinedMenuItem as M, Submenu};
    let menu = Menu::new();
    let app = Submenu::with_items("Cuzdone", true, &[&M::hide(None), &M::separator(), &M::quit(None)]);
    let edit = Submenu::with_items("Edit", true, &[&M::undo(None), &M::redo(None), &M::separator(), &M::cut(None), &M::copy(None), &M::paste(None), &M::select_all(None)]);
    for m in [app, edit].into_iter().flatten() {
        let _ = menu.append(&m);
    }
    menu.init_for_nsapp();
    menu
}
