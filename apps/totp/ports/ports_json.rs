// Account storage as a JSON file via serde_json.
// Account tuples are `(name, issuer, encrypted_secret, digits, period, algorithm)`.

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct Account {
    name: String,
    issuer: String,
    secret: String,
    digits: i64,
    period: i64,
    algorithm: String,
}

pub fn write_accounts(
    path: String,
    accounts: Vec<(String, String, String, i64, i64, String)>,
) -> Result<(), String> {
    let accounts: Vec<Account> = accounts
        .into_iter()
        .map(
            |(name, issuer, secret, digits, period, algorithm)| Account {
                name,
                issuer,
                secret,
                digits,
                period,
                algorithm,
            },
        )
        .collect();
    let json = serde_json::to_string_pretty(&accounts).map_err(|e| format!("serialize: {e}"))?;
    if let Some(parent) = std::path::Path::new(&path).parent() {
        if !parent.as_os_str().is_empty() {
            let _ = std::fs::create_dir_all(parent);
        }
    }
    std::fs::write(&path, json).map_err(|e| format!("{path}: {e}"))
}

pub fn read_accounts(
    path: String,
) -> Result<Vec<(String, String, String, i64, i64, String)>, String> {
    let json = std::fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))?;
    let accounts: Vec<Account> =
        serde_json::from_str(&json).map_err(|e| format!("parse {path}: {e}"))?;
    Ok(accounts
        .into_iter()
        .map(|a| (a.name, a.issuer, a.secret, a.digits, a.period, a.algorithm))
        .collect())
}