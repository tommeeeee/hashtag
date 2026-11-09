//! Password hashing adapter using Argon2id.
use crate::{
    application::ports::Passwords,
    domain::error::{AppError, ErrorKind},
};
use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use async_trait::async_trait;
use std::collections::HashMap;

pub struct ArgonPasswords;
#[async_trait]
impl Passwords for ArgonPasswords {
    async fn hash(&self, password: String) -> Result<String, AppError> {
        static CACHE: std::sync::OnceLock<std::sync::Mutex<HashMap<String, String>>> =
            std::sync::OnceLock::new();
        let demo = std::env::var("DEMO_MODE").as_deref() == Ok("true");
        if demo {
            if let Ok(guard) = CACHE
                .get_or_init(|| std::sync::Mutex::new(HashMap::new()))
                .lock()
            {
                if let Some(cached) = guard.get(&password) {
                    return Ok(cached.clone());
                }
            }
        }
        let pw_clone = password.clone();
        let hashed = tokio::task::spawn_blocking(move || {
            Argon2::default()
                .hash_password(pw_clone.as_bytes(), &SaltString::generate(&mut OsRng))
                .map(|h| h.to_string())
        })
        .await
        .map_err(|_| AppError(ErrorKind::Internal, "Password hashing failed".into()))?
        .map_err(|_| AppError(ErrorKind::Internal, "Password hashing failed".into()))?;
        if demo {
            if let Ok(mut guard) = CACHE
                .get_or_init(|| std::sync::Mutex::new(HashMap::new()))
                .lock()
            {
                guard.insert(password, hashed.clone());
            }
        }
        Ok(hashed)
    }
    async fn verify(&self, password: String, encoded: String) -> Result<bool, AppError> {
        static VERIFY_CACHE: std::sync::OnceLock<
            std::sync::Mutex<HashMap<(String, String), bool>>,
        > = std::sync::OnceLock::new();
        let demo = std::env::var("DEMO_MODE").as_deref() == Ok("true");
        if demo {
            if let Ok(guard) = VERIFY_CACHE
                .get_or_init(|| std::sync::Mutex::new(HashMap::new()))
                .lock()
            {
                if let Some(&res) = guard.get(&(password.clone(), encoded.clone())) {
                    return Ok(res);
                }
            }
        }
        let pw_clone = password.clone();
        let enc_clone = encoded.clone();
        let valid = tokio::task::spawn_blocking(move || {
            PasswordHash::new(&enc_clone)
                .map(|h| {
                    Argon2::default()
                        .verify_password(pw_clone.as_bytes(), &h)
                        .is_ok()
                })
                .unwrap_or(false)
        })
        .await
        .map_err(|_| AppError(ErrorKind::Internal, "Password verification failed".into()))?;
        if demo {
            if let Ok(mut guard) = VERIFY_CACHE
                .get_or_init(|| std::sync::Mutex::new(HashMap::new()))
                .lock()
            {
                guard.insert((password, encoded), valid);
            }
        }
        Ok(valid)
    }
}
