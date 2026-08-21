import ffi
import gleam/int
import gleam/list
import gleam/string

/// A parsed `otpauth://totp/...` URI.
pub type OtpAuth {
  OtpAuth(
    issuer: String,
    account: String,
    secret: String,
    digits: Int,
    period: Int,
    algorithm: String,
  )
}

/// Internal accumulator for query parameters, with Gleam's defaults.
type Params {
  Params(secret: String, issuer: String, digits: Int, period: Int, algorithm: String)
}

/// Parse an `otpauth://totp/{label}?{query}` URI into an `OtpAuth`.
pub fn parse(uri: String) -> Result(OtpAuth, String) {
  case string.split(uri, "://") {
    ["otpauth", rest] -> parse_rest(rest)
    _ -> Error("not an otpauth URI: " <> uri)
  }
}

fn parse_rest(rest: String) -> Result(OtpAuth, String) {
  case string.split(rest, "?") {
    [path, query] -> {
      case parse_params(query) {
        Error(error) -> Error(error)
        Ok(params) -> {
          case string.split(path, "/") {
            ["totp", label] -> {
              let #(label_issuer, account) = split_label(ffi.percent_decode(label))
              let issuer = case params.issuer {
                "" -> label_issuer
                _ -> ffi.percent_decode(params.issuer)
              }
              case account {
                "" -> Error("otpauth URI has an empty account label")
                _ -> Ok(OtpAuth(
                  issuer,
                  account,
                  params.secret,
                  params.digits,
                  params.period,
                  string.uppercase(params.algorithm),
                ))
              }
            }
            _ -> Error("unsupported otpauth type (only totp is supported)")
          }
        }
      }
    }
    _ -> Error("otpauth URI is missing query parameters")
  }
}

/// `issuer:account` or just `account`.
fn split_label(label: String) -> #(String, String) {
  case string.split(label, ":") {
    [issuer, account] -> #(issuer, account)
    [account] -> #("", account)
    _ -> #("", label)
  }
}

fn parse_params(query: String) -> Result(Params, String) {
  let pairs = list.map(string.split(query, "&"), fn(part) {
    case string.split(part, "=") {
      [key, value] -> #(key, value)
      _ -> #("", "")
    }
  })
  let params = Params(secret: "", issuer: "", digits: 6, period: 30, algorithm: "SHA1")
  case list.fold(pairs, Ok(params), apply_pair) {
    Error(error) -> Error(error)
    Ok(parsed) -> case parsed.secret {
      "" -> Error("otpauth URI is missing the required `secret` parameter")
      _ -> Ok(parsed)
    }
  }
}

fn apply_pair(acc: Result(Params, String), pair: #(String, String)) -> Result(Params, String) {
  case acc {
    Error(_) -> acc
    Ok(params) -> {
      case pair {
        #("secret", value) -> Ok(Params(..params, secret: value))
        #("issuer", value) -> Ok(Params(..params, issuer: value))
        #("digits", value) -> {
          case ffi.parse_int(value) {
            Ok(digits) -> Ok(Params(..params, digits: digits))
            Error(_) -> Error("invalid `digits` value: " <> value)
          }
        }
        #("period", value) -> {
          case ffi.parse_int(value) {
            Ok(period) -> Ok(Params(..params, period: period))
            Error(_) -> Error("invalid `period` value: " <> value)
          }
        }
        #("algorithm", value) -> Ok(Params(..params, algorithm: value))
        _ -> Ok(params)
      }
    }
  }
}

/// Rebuild an `otpauth://` URI from an account and its plaintext base32 secret.
pub fn build(
  issuer: String,
  account: String,
  secret: String,
  digits: Int,
  period: Int,
  algorithm: String,
) -> String {
  "otpauth://totp/"
    <> issuer
    <> ":"
    <> account
    <> "?secret="
    <> secret
    <> "&issuer="
    <> issuer
    <> "&digits="
    <> int.to_string(digits)
    <> "&period="
    <> int.to_string(period)
    <> "&algorithm="
    <> algorithm
}