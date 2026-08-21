import ffi
import gleam/list

/// A saved account. `secret_enc` holds the base32-encoded AEAD ciphertext of
/// the plaintext secret bytes.
pub type Account {
  Account(
    name: String,
    issuer: String,
    secret_enc: String,
    digits: Int,
    period: Int,
    algorithm: String,
  )
}

/// The JSON storage file, one account per entry.
pub fn accounts_file() -> Result(String, String) {
  case ffi.home_dir() {
    Ok(home) -> Ok(home <> "/.glust-totp/accounts.json")
    Error(error) -> Error(error)
  }
}

pub fn to_tuple(account: Account) -> #(String, String, String, Int, Int, String) {
  #(
    account.name,
    account.issuer,
    account.secret_enc,
    account.digits,
    account.period,
    account.algorithm,
  )
}

pub fn from_tuple(tuple: #(String, String, String, Int, Int, String)) -> Account {
  case tuple {
    #(name, issuer, secret_enc, digits, period, algorithm) ->
      Account(name, issuer, secret_enc, digits, period, algorithm)
  }
}

/// Load accounts; an unreadable or missing file is an empty list.
pub fn load(path: String) -> List(Account) {
  case ffi.read_accounts(path) {
    Ok(accounts) -> list.map(accounts, from_tuple)
    Error(_) -> []
  }
}

pub fn save(path: String, accounts: List(Account)) -> Result(Nil, String) {
  ffi.write_accounts(path, list.map(accounts, to_tuple))
}

pub fn add(path: String, account: Account) -> Result(Nil, String) {
  save(path, list.append(load(path), [account]))
}

pub fn find(path: String, name: String) -> Result(Account, String) {
  case list.find(load(path), fn(account) { account.name == name }) {
    Ok(account) -> Ok(account)
    Error(_) -> Error("no account named " <> name)
  }
}

pub fn remove(path: String, name: String) -> Result(Nil, String) {
  save(path, list.filter(load(path), fn(account) { account.name != name }))
}