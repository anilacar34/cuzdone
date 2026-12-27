//! Reads, checks, writes and backs up data.json. The rules:
//! - No file is ever left half written: each goes to a temporary file, is flushed to disk, then moved into place.
//! - Data with a broken structure is neither written nor accepted as good.
//! - Every version goes to backups/ before it is overwritten. If the backup fails the save still happens and a warning is returned.
//! - A damaged file is not deleted, it is set aside as backups/damaged-….
//!
//! Backup names (times in UTC): daily-DAY before the first change of the day, previous-TIME before each save,
//! deleted-TIME before more than half of the rows of a wallet or a whole wallet went at once, damaged-TIME a file that could not be read.

use std::{
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use serde_json::{Map, Value};

/// Version of the file format. If the format changes, raise it and convert the old one in `open`. bridge.js writes it too.
pub const VERSION: u64 = 1;
const KEEP: [(&str, usize); 3] = [("daily-", 60), ("previous-", 20), ("deleted-", 20)];

#[derive(Debug, PartialEq)]
pub enum Flaw {
    Damaged(String),
    NewerVersion,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    pub name: String,
    pub expenses: usize,
    pub text: String,
}

#[derive(Debug, PartialEq)]
pub enum Opened {
    Ready(String),
    /// Nothing is written until the user chooses. Newest candidate first.
    Recover { reason: String, candidates: Vec<Candidate> },
    Stop(String),
}

pub struct Storage {
    dir: PathBuf,
}

/// Checks the structure against what the page expects and returns the number of expenses in all wallets.
pub fn check(text: &str) -> Result<usize, Flaw> {
    Ok(wallets(text)?.iter().map(|w| w.1).sum())
}

/// Every wallet with its number of expenses. The main wallet is under aylik_gider, the list aylik_gider_cuzdanlar names it
/// (the only entry without data) and holds the others whole.
fn wallets(text: &str) -> Result<Vec<(String, usize)>, Flaw> {
    let damaged = |m: &str| Flaw::Damaged(m.to_string());
    let root: Map<String, Value> = serde_json::from_str(text).map_err(|e| Flaw::Damaged(e.to_string()))?;
    match root.get("surum") {
        None => {}
        Some(s) => match s.as_u64() {
            Some(n) if n > VERSION => return Err(Flaw::NewerVersion),
            Some(n) if n > 0 => {}
            _ => return Err(damaged("sürüm numarası geçersiz")),
        },
    }
    let main = root.get("aylik_gider").map_or(Ok(0), count)?;
    let Some(list) = root.get("aylik_gider_cuzdanlar") else { return Ok(vec![("main".into(), main)]) };
    let mut all: Vec<(String, usize)> = Vec::new();
    let mut mains = 0;
    for w in list.as_array().ok_or_else(|| damaged("cüzdan listesi geçersiz"))? {
        let id = w["id"].as_str().filter(|id| w["name"].is_string() && w["who"].is_string() && all.iter().all(|a| a.0 != *id));
        let id = id.ok_or_else(|| damaged("geçersiz cüzdan var"))?;
        let expenses = if let Some(data) = w.get("data") { count(data)? } else { mains += 1; main };
        all.push((id.into(), expenses));
    }
    if mains == 1 { Ok(all) } else { Err(damaged("ana cüzdan yok")) }
}

fn count(record: &Value) -> Result<usize, Flaw> {
    let damaged = |m: &str| Flaw::Damaged(m.to_string());
    let months = record.get("aylar").and_then(Value::as_object).ok_or_else(|| damaged("aylar listesi yok"))?;
    let mut count = 0;
    for (month, list) in months {
        let list = list.as_array().filter(|_| is_month(month)).ok_or_else(|| damaged(&format!("{month} ayı geçersiz")))?;
        if !list.iter().all(is_expense) {
            return Err(damaged(&format!("{month} ayında geçersiz gider var")));
        }
        count += list.len();
    }
    Ok(count)
}

pub fn is_month(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 7
        && b[4] == b'-'
        && b[..4].iter().chain(&b[5..]).all(u8::is_ascii_digit)
        && matches!(&s[5..], "01" | "02" | "03" | "04" | "05" | "06" | "07" | "08" | "09" | "10" | "11" | "12")
}

fn is_expense(v: &Value) -> bool {
    ["kategori", "isim", "tutar", "taksit"].iter().all(|a| v.get(a).is_some_and(Value::is_string))
        && v.get("tarih").is_none_or(Value::is_string)
}

impl Storage {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    fn target(&self) -> PathBuf {
        self.dir.join("data.json")
    }

    pub fn backups(&self) -> PathBuf {
        self.dir.join("backups")
    }

    pub fn open(&self) -> Opened {
        let reason = match fs::read(self.target()) {
            Ok(b) => match String::from_utf8(b).map_err(|_| Flaw::Damaged("metin değil".into())).and_then(|m| check(&m).map(|_| m)) {
                Ok(m) => return Opened::Ready(m),
                Err(Flaw::NewerVersion) => {
                    return Opened::Stop("data.json bu uygulamadan daha yeni bir sürümle yazılmış. Dosyaya dokunulmadı, uygulamanın yeni sürümünü kur.".into());
                }
                Err(Flaw::Damaged(e)) => format!("data.json bozulmuş ({e})."),
            },
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                let candidates = self.candidates();
                if candidates.is_empty() {
                    return Opened::Ready("{}".into()); // first start
                }
                return Opened::Recover { reason: "data.json bulunamadı.".into(), candidates };
            }
            Err(e) => return Opened::Stop(format!("data.json okunamadı ({e}). Dosyaya dokunulmadı.")),
        };
        Opened::Recover { reason, candidates: self.candidates() }
    }

    /// Good backups that contain expenses, newest first, each content once.
    fn candidates(&self) -> Vec<Candidate> {
        let mut names = self.names("");
        // "daily-2027-01-08" < "previous-2027-01-08_14…": what follows the prefix sorts by time
        names.sort_by(|a, b| time_part(b).cmp(time_part(a)));
        let mut all: Vec<Candidate> = Vec::new();
        for name in names {
            if all.len() == 5 {
                break;
            }
            let Ok(text) = fs::read_to_string(self.backups().join(&name)) else { continue };
            if let Ok(expenses @ 1..) = check(&text)
                && !all.iter().any(|a| a.text == text)
            {
                all.push(Candidate { name, expenses, text });
            }
        }
        all
    }

    /// Files in backups/ written by this app (without the damaged ones and the user's own files)
    fn names(&self, prefix: &str) -> Vec<String> {
        let Ok(d) = fs::read_dir(self.backups()) else { return vec![] };
        d.flatten()
            .filter_map(|d| d.file_name().into_string().ok())
            .filter(|a| a.starts_with(prefix) && a.ends_with(".json") && KEEP.iter().any(|(o, _)| a.starts_with(o)))
            .collect()
    }

    /// Sets the damaged file aside and starts with the chosen content.
    pub fn recover(&self, text: &str) -> io::Result<()> {
        self.set_aside()?;
        replace_file(&self.target(), text)
    }

    fn set_aside(&self) -> io::Result<()> {
        if !self.target().exists() {
            return Ok(());
        }
        fs::create_dir_all(self.backups())?;
        fs::rename(self.target(), self.free_name("damaged-"))
    }

    /// Saves. Ok(Some(warning)): saved, but the backup failed.
    pub fn write(&self, text: &str) -> io::Result<Option<String>> {
        let new = wallets(text).map_err(|k| io::Error::new(io::ErrorKind::InvalidData, format!("veri geçersiz: {k:?}")))?;
        let warning = match fs::read(self.target()) {
            Ok(old) if old == text.as_bytes() => return Ok(None),
            Ok(old) => match std::str::from_utf8(&old).ok().and_then(|m| Some((m, wallets(m).ok()?))) {
                Some((m, before)) => self.back_up(m, &before, &new),
                None => self.set_aside(), // damaged from outside while the app was open
            },
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e),
        }
        .err()
        .map(|e| e.to_string());
        replace_file(&self.target(), text)?;
        Ok(warning)
    }

    fn back_up(&self, old: &str, before: &[(String, usize)], after: &[(String, usize)]) -> io::Result<()> {
        if before.iter().all(|w| w.1 == 0) {
            return Ok(());
        }
        fs::create_dir_all(self.backups())?;
        // A half written or damaged daily backup does not count, a new one is made
        let daily = self.backups().join(format!("daily-{}.json", &timestamp()[..10]));
        if !fs::read_to_string(&daily).is_ok_and(|m| check(&m).is_ok()) {
            replace_file(&daily, old)?;
        }
        replace_file(&self.free_name("previous-"), old)?;
        // A wallet that lost more than half of its rows, or went away with rows in it
        let lost = |(id, n): &(String, usize)| after.iter().find(|a| a.0 == *id).map_or(*n > 0, |a| *n >= 5 && a.1 * 2 < *n);
        if before.iter().any(lost) {
            replace_file(&self.free_name("deleted-"), old)?;
        }
        for (prefix, keep) in KEEP {
            let mut all = self.names(prefix);
            all.sort();
            for name in all.iter().take(all.len().saturating_sub(keep)) {
                fs::remove_file(self.backups().join(name))?;
            }
        }
        Ok(())
    }

    /// A name that does not overwrite an existing backup
    fn free_name(&self, prefix: &str) -> PathBuf {
        loop {
            let path = self.backups().join(format!("{prefix}{}.json", timestamp()));
            if !path.exists() {
                return path;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }
}

fn time_part(name: &str) -> &str {
    name.trim_end_matches(".json").split_once('-').map_or("", |(_, z)| z)
}

/// Writes to a temporary file, flushes it, then moves it into place. Even in a power cut either the old or the new version survives.
pub fn replace_file(target: &Path, text: &str) -> io::Result<()> {
    let folder = target.parent().unwrap();
    let temp = folder.join(format!(".{}.tmp", target.file_name().unwrap().to_string_lossy()));
    let result = (|| {
        let mut f = File::create(&temp)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        fs::rename(&temp, target)?;
        #[cfg(unix)]
        File::open(folder)?.sync_all()?; // flush the rename as well
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

/// Early versions gave the files Turkish names: moves them to the current ones. Nothing is overwritten,
/// and if it is cut short the next start goes on where it stopped.
pub fn rename_old_files(dir: &Path) -> io::Result<()> {
    let files = [("sifre.txt", "password.txt"), ("sohbet.json", "added.json"), ("yedek", "backups"), ("veri.json", "data.json")];
    let waiting = |(old, new): &(&str, &str)| dir.join(old).exists() && !dir.join(new).exists();
    if !files.iter().any(waiting) {
        return Ok(());
    }
    // An old version that is still open would go on writing the old files
    let lock = crate::platform::lock_file(dir)?;
    lock.try_lock().map_err(|_| io::Error::other("Cuzdone açık, önce onu kapat"))?;
    for file in ["veri-", "onceki-", "silme-", "bozuk-"].iter().zip(["daily-", "previous-", "deleted-", "damaged-"]) {
        for entry in fs::read_dir(dir.join("yedek")).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if let Some(rest) = name.strip_prefix(file.0) {
                fs::rename(entry.path(), entry.path().with_file_name(format!("{}{rest}", file.1)))?;
            }
        }
    }
    for (old, new) in files.iter().filter(|f| waiting(f)) {
        fs::rename(dir.join(old), dir.join(new))?;
    }
    let _ = fs::remove_file(dir.join(".sohbet.kilit"));
    Ok(())
}

/// Now, in UTC: 2027-01-08_143005-123
pub fn timestamp() -> String {
    let d = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    let s = d.as_secs();
    format!("{}_{:02}{:02}{:02}-{:03}", date((s / 86400) as i64), s / 3600 % 24, s / 60 % 60, s % 60, d.subsec_millis())
}

/// Turns days since 1970 into YYYY-MM-DD (UTC).
fn date(days: i64) -> String {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let g = z.rem_euclid(146_097);
    let y = (g - g / 1460 + g / 36_524 - g / 146_096) / 365;
    let yd = g - (365 * y + y / 4 - y / 100);
    let a = (5 * yd + 2) / 153;
    let month = if a < 10 { a + 3 } else { a - 9 };
    format!("{:04}-{month:02}-{:02}", y + era * 400 + i64::from(month <= 2), yd - (153 * a + 2) / 5 + 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        process::Command,
        sync::atomic::{AtomicU32, Ordering},
        thread::sleep,
        time::{Duration, Instant},
    };

    /// a record with n expenses; the tag makes contents differ
    fn data(n: usize, tag: &str) -> String {
        let l: Vec<_> = (0..n).map(|i| serde_json::json!({"kategori":"Ev","isim":format!("{tag}{i}"),"tutar":"1","taksit":""})).collect();
        serde_json::json!({"surum":1,"aylik_gider":{"aylar":{"2027-01":l}}}).to_string()
    }

    fn folder() -> (PathBuf, Storage) {
        static NO: AtomicU32 = AtomicU32::new(0);
        let d = std::env::temp_dir().join(format!("cuzdone-test-{}-{}", std::process::id(), NO.fetch_add(1, Ordering::Relaxed)));
        fs::create_dir_all(d.join("backups")).unwrap();
        (d.clone(), Storage::new(d))
    }

    fn count_files(d: &Path, prefix: &str) -> usize {
        fs::read_dir(d.join("backups")).unwrap().flatten().filter(|f| f.file_name().to_string_lossy().starts_with(prefix)).count()
    }

    #[test]
    fn wallets_are_checked_and_backed_up() {
        let (d, storage) = folder();
        let row = serde_json::json!({"kategori":"Ev","isim":"a","tutar":"1","taksit":""});
        let text = |main: usize, others: &[(&str, usize)]| {
            let mut list = vec![serde_json::json!({"id":"main","name":"","who":"self"})];
            list.extend(others.iter().map(|(id, n)| serde_json::json!({"id":id,"name":"Dede","who":"grandfather","data":{"aylar":{"2027-01":vec![&row; *n]}}})));
            serde_json::json!({"aylik_gider":{"aylar":{"2027-01":vec![&row; main]}},"aylik_gider_cuzdanlar":list}).to_string()
        };
        let all = text(20, &[("w1", 3), ("w2", 6)]);
        assert_eq!(check(&all), Ok(29));
        for bad in [all.replace("\"id\":\"w2\"", "\"id\":\"w1\""), all.replace("\"id\":\"main\"", "\"id\":\"main\",\"data\":{\"aylar\":{}}"), all.replace("2027-01", "2027-13")] {
            assert!(matches!(check(&bad), Err(Flaw::Damaged(_))), "{bad}");
        }
        storage.write(&all).unwrap();
        storage.write(&text(20, &[("w1", 2), ("w2", 6)])).unwrap();
        assert_eq!(count_files(&d, "deleted-"), 0);
        storage.write(&text(20, &[("w2", 6)])).unwrap(); // a small wallet deleted
        assert_eq!(count_files(&d, "deleted-"), 1);
        storage.write(&text(20, &[("w2", 0)])).unwrap(); // one emptied
        assert_eq!(count_files(&d, "deleted-"), 2);
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn old_names_are_moved() {
        let (d, storage) = folder();
        fs::remove_dir(d.join("backups")).unwrap();
        fs::create_dir(d.join("yedek")).unwrap();
        for (name, text) in [("sifre.txt", "s"), ("sohbet.json", "[]"), ("veri.json", &data(3, "a")), ("yedek/veri-2027-01-01.json", &data(2, "b")), ("yedek/bozuk-x.json", "x"), ("yedek/mine.json", "m")] {
            fs::write(d.join(name), text).unwrap();
        }
        // Not while an old version is open
        let lock = crate::platform::lock_file(&d).unwrap();
        lock.lock().unwrap();
        assert!(rename_old_files(&d).is_err() && d.join("veri.json").exists() && d.join("sifre.txt").exists());
        drop(lock);
        rename_old_files(&d).unwrap();
        rename_old_files(&d).unwrap();
        assert_eq!(storage.open(), Opened::Ready(data(3, "a")));
        assert_eq!(storage.candidates()[0].name, "daily-2027-01-01.json");
        assert_eq!((count_files(&d, "damaged-"), count_files(&d, "mine")), (1, 1));
        assert_eq!((fs::read_to_string(d.join("password.txt")).unwrap(), fs::read_to_string(d.join("added.json")).unwrap()), ("s".into(), "[]".into()));
        assert!(["sifre.txt", "sohbet.json", "yedek", "veri.json"].iter().all(|f| !d.join(f).exists()));
        // An existing new file is never overwritten
        fs::write(d.join("veri.json"), "old").unwrap();
        rename_old_files(&d).unwrap();
        assert_eq!(storage.open(), Opened::Ready(data(3, "a")));
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn dates_are_right() {
        assert_eq!((date(0), date(19_782), date(20_819)), ("1970-01-01".into(), "2024-02-29".into(), "2027-01-01".into()));
    }

    #[test]
    fn checks_structure() {
        assert_eq!(check("{}"), Ok(0));
        assert_eq!(check(r#"{"aylik_gider_tema":"cam"}"#), Ok(0));
        assert_eq!(check(&data(3, "a")), Ok(3));
        assert_eq!(check(r#"{"surum":2}"#), Err(Flaw::NewerVersion));
        for k in [
            "", "[1]", "{\"a\":", r#"{"surum":"x"}"#, r#"{"surum":0}"#, r#"{"aylik_gider":null}"#, r#"{"aylik_gider":{}}"#,
            r#"{"aylik_gider":{"aylar":[]}}"#, r#"{"aylik_gider":{"aylar":{"2027-13":[]}}}"#, r#"{"aylik_gider":{"aylar":{"2027-01":{}}}}"#,
            r#"{"aylik_gider":{"aylar":{"2027-01":[null]}}}"#, r#"{"aylik_gider":{"aylar":{"2027-01":[{"kategori":"Ev","isim":"a","tutar":5,"taksit":""}]}}}"#,
        ] {
            assert!(matches!(check(k), Err(Flaw::Damaged(_))), "{k}");
        }
    }

    #[test]
    fn backups_and_limits() {
        let (d, storage) = folder();
        for i in 10..80 {
            fs::write(d.join(format!("backups/daily-2000-01-{i}.json")), "{}").unwrap();
        }
        fs::write(d.join("backups/mine.json"), "{}").unwrap();
        for i in 0..30 {
            assert_eq!(storage.write(&data(10, &format!("s{i}-"))).unwrap(), None);
        }
        assert_eq!((count_files(&d, "daily-"), count_files(&d, "previous-"), count_files(&d, "deleted-"), count_files(&d, "mine")), (60, 20, 0, 1));
        // The daily backup is the first state of the day, the newest candidate is the previous save
        assert_eq!(fs::read_to_string(d.join(format!("backups/daily-{}.json", &timestamp()[..10]))).unwrap(), data(10, "s0-"));
        assert_eq!(storage.candidates()[0].text, data(10, "s28-"));
        // The same content is not written again, a mass deletion is kept separately
        storage.write(&data(10, "s29-")).unwrap();
        assert_eq!(storage.candidates()[0].text, data(10, "s28-"));
        storage.write(&data(4, "x")).unwrap();
        assert_eq!(count_files(&d, "deleted-"), 1);
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn invalid_data_is_not_written() {
        let (d, storage) = folder();
        storage.write(&data(2, "a")).unwrap();
        assert!(storage.write(r#"{"aylik_gider":{}}"#).is_err());
        assert_eq!(storage.open(), Opened::Ready(data(2, "a")));
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn half_written_daily_backup_is_replaced() {
        let (d, storage) = folder();
        let daily = d.join(format!("backups/daily-{}.json", &timestamp()[..10]));
        fs::write(&daily, "{\"aylik_").unwrap();
        storage.write(&data(1, "a")).unwrap();
        storage.write(&data(1, "b")).unwrap();
        assert_eq!(fs::read_to_string(daily).unwrap(), data(1, "a"));
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn saves_even_if_backup_fails() {
        let (d, storage) = folder();
        storage.write(&data(1, "a")).unwrap();
        fs::remove_dir(d.join("backups")).unwrap();
        fs::write(d.join("backups"), "not a folder").unwrap();
        assert!(storage.write(&data(1, "b")).unwrap().is_some());
        assert_eq!(fs::read_to_string(d.join("data.json")).unwrap(), data(1, "b"));
        fs::remove_dir_all(d).unwrap();
    }

    /// Every possible truncation of the file is noticed and recovered from a backup
    #[test]
    fn damage_deletion_and_recovery() {
        let (d, storage) = folder();
        assert_eq!(storage.open(), Opened::Ready("{}".into()));
        storage.write(&data(3, "a")).unwrap();
        storage.write(&data(3, "b")).unwrap();
        let full = data(3, "b");
        for n in 0..full.len() {
            fs::write(d.join("data.json"), &full[..n]).unwrap();
            assert!(matches!(storage.open(), Opened::Recover { ref candidates, .. } if candidates[0].text == data(3, "a")), "{n}");
        }
        fs::write(d.join("data.json"), vec![0u8; 4096]).unwrap(); // a file full of zeros after a crash
        let Opened::Recover { candidates, .. } = storage.open() else { panic!() };
        storage.recover(&candidates[0].text).unwrap();
        assert_eq!((storage.open(), count_files(&d, "damaged-")), (Opened::Ready(data(3, "a")), 1));
        fs::remove_file(d.join("data.json")).unwrap();
        assert!(matches!(storage.open(), Opened::Recover { .. }));
        storage.recover("{}").unwrap(); // start empty
        assert_eq!(storage.open(), Opened::Ready("{}".into()));
        // A file damaged from outside while the app is open is set aside
        fs::write(d.join("data.json"), "çöp").unwrap();
        assert_eq!(storage.write(&full).unwrap(), None);
        assert_eq!((storage.open(), count_files(&d, "damaged-")), (Opened::Ready(full), 2));
        // The file of a newer version is left alone
        fs::write(d.join("data.json"), r#"{"surum":99}"#).unwrap();
        assert!(matches!(storage.open(), Opened::Stop(_)));
        fs::remove_dir_all(d).unwrap();
    }

    /// Child process of the test below: writes until it is killed
    #[test]
    #[ignore]
    fn child_writes() {
        let Some(d) = std::env::var_os("CUZDONE_CHILD") else { return };
        let storage = Storage::new(d.into());
        for i in 0.. {
            // Each process writes its own content, otherwise it could match what the previous one left
            storage.write(&data(200 + i % 50, &format!("{}-{i}-", std::process::id()))).unwrap();
        }
    }

    #[test]
    fn file_survives_kill_while_writing() {
        let (d, storage) = folder();
        storage.write(&data(200, "ilk")).unwrap();
        let mut changed = 0;
        for i in 0..150u64 {
            let before = fs::read(d.join("data.json")).unwrap();
            let mut c = Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "storage::tests::child_writes", "--ignored"])
                .env("CUZDONE_CHILD", &d)
                .stdout(std::process::Stdio::null())
                .spawn()
                .unwrap();
            // Hit the middle of a write on slow machines too: wait for the first save, then a varying time
            let deadline = Instant::now() + Duration::from_secs(5);
            while fs::read(d.join("data.json")).is_ok_and(|m| m == before) && Instant::now() < deadline {
                sleep(Duration::from_millis(1));
            }
            sleep(Duration::from_micros(i * 397 % 30_000));
            c.kill().unwrap(); // SIGKILL
            c.wait().unwrap();
            let Opened::Ready(m) = storage.open() else { panic!("damaged by kill {i}") };
            changed += usize::from(m.as_bytes() != before);
            for name in storage.names("") {
                assert!(check(&fs::read_to_string(d.join("backups").join(&name)).unwrap()).is_ok(), "{name}");
            }
        }
        assert!(changed > 100, "the child could not write enough: {changed}");
        fs::remove_dir_all(d).unwrap();
    }

    /// CUZDONE_FULL: a small disk partition, prepared by the test script.
    #[test]
    #[ignore]
    fn full_disk_keeps_old_data() {
        let d = PathBuf::from(std::env::var_os("CUZDONE_FULL").expect("CUZDONE_FULL is not set"));
        let storage = Storage::new(d.clone());
        storage.write(&data(20, "a")).unwrap();
        let mut filler = File::create(d.join("filler")).unwrap();
        while filler.write_all(&[1; 512]).is_ok() {}
        assert!(storage.write(&data(200, "b")).is_err());
        assert_eq!(storage.open(), Opened::Ready(data(20, "a")));
        drop(filler);
        fs::remove_file(d.join("filler")).unwrap();
        assert_eq!(storage.write(&data(200, "b")).unwrap(), None);
        assert_eq!(storage.open(), Opened::Ready(data(200, "b")));
    }
}
