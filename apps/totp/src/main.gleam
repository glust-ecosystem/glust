import ffi
import gleam/bit_array
import gleam/io
import gleam/int
import gleam/list
import otpauth
import storage

/// CLI entrypoint for the TOTP manager.
///
/// Usage:
///   totp add "otpauth://totp/..."
///   totp list
///   totp code <name>
///   totp remove <name>
///   totp help
pub fn main() {
  let args = ffi.args()
  case args {
    ["add", uri] -> add_command(uri)
    ["list"] -> list_command()
    ["code", name] -> code_command(name)
    ["remove", name] -> remove_command(name)
    ["help"] -> help()
    _ -> help()
  }
}

/// The passphrase used to derive the storage key. Override with the
/// `GLUST_TOTP_PASSPHRASE` environment variable.
fn key() -> BitArray {
  case ffi.env_var("GLUST_TOTP_PASSPHRASE") {
    Ok(value) -> ffi.sha256(bit_array.from_string(value))
    Error(_) -> ffi.sha256(bit_array.from_string("insecure-demo-passphrase"))
  }
}

fn account_path() -> Result(String, String) {
  storage.accounts_file()
}

fn add_command(uri: String) -> Nil {
  case otpauth.parse(uri) {
    Error(error) -> {
      io.println("failed to parse URI: " <> error)
    }
    Ok(auth) -> {
      case add_account(auth) {
        Error(error) -> io.println("failed to add account: " <> error)
        Ok(Nil) -> io.println("added account: " <> auth.account)
      }
    }
  }
}

fn add_account(auth: otpauth.OtpAuth) -> Result(Nil, String) {
  case ffi.base32_decode(auth.secret) {
    Error(error) -> Error(error)
    Ok(secret_bytes) -> {
      case ffi.encrypt(key(), secret_bytes) {
        Error(error) -> Error(error)
        Ok(ciphertext) -> {
          let account = storage.Account(
            name: auth.account,
            issuer: auth.issuer,
            secret_enc: ffi.base32_encode(ciphertext),
            digits: auth.digits,
            period: auth.period,
            algorithm: auth.algorithm,
          )
          case account_path() {
            Error(error) -> Error(error)
            Ok(path) -> storage.add(path, account)
          }
        }
      }
    }
  }
}

fn list_command() -> Nil {
  case account_path() {
    Error(error) -> io.println("error: " <> error)
    Ok(path) -> {
      let accounts = storage.load(path)
      case accounts {
        [] -> io.println("no accounts stored")
        _ -> {
          list.each(accounts, fn(account) {
            io.println(
              account.issuer
                <> ": "
                <> account.name
                <> " (digits "
                <> int.to_string(account.digits)
                <> ", period "
                <> int.to_string(account.period)
                <> ")",
            )
          })
        }
      }
    }
  }
}

fn code_command(name: String) -> Nil {
  case account_path() {
    Error(error) -> io.println("error: " <> error)
    Ok(path) -> {
      case storage.find(path, name) {
        Error(error) -> io.println("error: " <> error)
        Ok(account) -> {
          case ffi.base32_decode(account.secret_enc) {
            Error(error) -> io.println("error: cannot decode stored secret: " <> error)
            Ok(ciphertext) -> {
              case ffi.decrypt(key(), ciphertext) {
                Error(error) -> io.println("error: cannot decrypt stored secret: " <> error)
                Ok(secret_bytes) -> {
                  let now = ffi.unix_time_seconds()
                  let counter = now / account.period
                  let code = ffi.totp(secret_bytes, counter, account.digits)
                  io.println(
                    account.issuer
                      <> ": "
                      <> account.name
                      <> " code: "
                      <> code,
                  )
                }
              }
            }
          }
        }
      }
    }
  }
}

fn remove_command(name: String) -> Nil {
  case account_path() {
    Error(error) -> io.println("error: " <> error)
    Ok(path) -> {
      case storage.remove(path, name) {
        Ok(Nil) -> io.println("removed account: " <> name)
        Error(error) -> io.println("error: " <> error)
      }
    }
  }
}

fn help() -> Nil {
  io.println("Glust TOTP manager")
  io.println("usage: totp add <otpauth:// uri> | list | code <name> | remove <name> | help")
  io.println(
    "set GLUST_TOTP_PASSPHRASE to choose a storage passphrase (default: insecure-demo-passphrase)",
  )
}