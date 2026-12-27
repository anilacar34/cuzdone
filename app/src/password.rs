//! Startup password: keeps expenses off the screen if the app is opened by accident. It does not encrypt data.json.
//! `password.txt` holds a salted argon2 hash, not the password. No file means no password;
//! if it is unreadable or damaged the app stays locked. Forgotten: cuzdone --no-password

use std::{fs, io, path::Path};

use argon2::{
    Argon2,
    password_hash::{Error, PasswordHash, PasswordHasher, PasswordVerifier, SaltString, rand_core::OsRng},
};

use crate::storage::replace_file;

const FILE: &str = "password.txt";

pub fn is_set(dir: &Path) -> bool {
    !matches!(fs::symlink_metadata(dir.join(FILE)), Err(e) if e.kind() == io::ErrorKind::NotFound)
}

pub fn set(dir: &Path, password: &str) -> Result<(), String> {
    if password.is_empty() {
        return Err("Şifre boş olamaz.".into());
    }
    let salt = SaltString::generate(&mut OsRng);
    let hash = Argon2::default().hash_password(password.as_bytes(), &salt).map_err(|e| e.to_string())?;
    replace_file(&dir.join(FILE), &format!("{hash}\n")).map_err(|e| format!("Şifre kaydedilemedi: {e}"))
}

pub fn remove(dir: &Path) -> Result<(), String> {
    match fs::remove_file(dir.join(FILE)) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(format!("Şifre kaldırılamadı: {e}")),
        _ => Ok(()),
    }
}

/// Is the password right. Err: the file cannot be read, no password can open it.
pub fn verify(dir: &Path, password: &str) -> Result<bool, String> {
    let damaged = |e: String| format!("Şifre dosyası okunamadı ({e}). Terminalden --no-password ile açıp şifreyi yeniden koy.");
    let text = fs::read_to_string(dir.join(FILE)).map_err(|e| damaged(e.to_string()))?;
    let hash = PasswordHash::new(text.trim()).map_err(|e| damaged(e.to_string()))?;
    match Argon2::default().verify_password(password.as_bytes(), &hash) {
        Ok(()) => Ok(true),
        Err(Error::Password) => Ok(false),
        Err(e) => Err(damaged(e.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_verify_remove() {
        let d = std::env::temp_dir().join(format!("cuzdone-password-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        assert!(!is_set(&d));
        assert!(set(&d, "").is_err() && !is_set(&d));
        set(&d, "çay:1").unwrap();
        assert!(is_set(&d));
        assert_eq!(verify(&d, "çay:1"), Ok(true));
        assert_eq!(verify(&d, "çay"), Ok(false));
        assert_eq!(verify(&d, ""), Ok(false));
        assert!(!fs::read_to_string(d.join(FILE)).unwrap().contains("çay"));
        // A damaged or empty file does not open the lock
        for m in ["", "çöp"] {
            fs::write(d.join(FILE), m).unwrap();
            assert!(is_set(&d) && verify(&d, "çay:1").is_err());
        }
        remove(&d).unwrap();
        remove(&d).unwrap();
        assert!(!is_set(&d));
        fs::remove_dir_all(&d).unwrap();
    }
}
