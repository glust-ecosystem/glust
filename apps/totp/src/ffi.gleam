// Port bindings. Every function is `@external(erlang, MODULE, FN)`: Glust
// emits a wrapper calling `MODULE::FN` (the hand-written Rust port modules in
// `apps/totp/ports/`).

@external(erlang, "ports_os", "unix_time_seconds")
pub fn unix_time_seconds() -> Int

@external(erlang, "ports_os", "args")
pub fn args() -> List(String)

@external(erlang, "ports_os", "home_dir")
pub fn home_dir() -> Result(String, String)

@external(erlang, "ports_os", "env_var")
pub fn env_var(name: String) -> Result(String, String)

@external(erlang, "ports_os", "read_line")
pub fn read_line(prompt: String) -> String

@external(erlang, "ports_os", "parse_int")
pub fn parse_int(string: String) -> Result(Int, String)

@external(erlang, "ports_os", "percent_decode")
pub fn percent_decode(string: String) -> String

@external(erlang, "ports_crypto", "totp")
pub fn totp(secret: BitArray, counter: Int, digits: Int) -> String

@external(erlang, "ports_crypto", "base32_decode")
pub fn base32_decode(encoded: String) -> Result(BitArray, String)

@external(erlang, "ports_crypto", "base32_encode")
pub fn base32_encode(data: BitArray) -> String

@external(erlang, "ports_crypto", "sha256")
pub fn sha256(data: BitArray) -> BitArray

@external(erlang, "ports_crypto", "encrypt")
pub fn encrypt(key: BitArray, plaintext: BitArray) -> Result(BitArray, String)

@external(erlang, "ports_crypto", "decrypt")
pub fn decrypt(key: BitArray, ciphertext: BitArray) -> Result(BitArray, String)

@external(erlang, "ports_fs", "read_text")
pub fn read_text(path: String) -> Result(String, String)

@external(erlang, "ports_fs", "write_text")
pub fn write_text(path: String, contents: String) -> Result(Nil, String)

@external(erlang, "ports_fs", "exists")
pub fn exists(path: String) -> Bool

@external(erlang, "ports_json", "read_accounts")
pub fn read_accounts(
  path: String,
) -> Result(List(#(String, String, String, Int, Int, String)), String)

@external(erlang, "ports_json", "write_accounts")
pub fn write_accounts(
  path: String,
  accounts: List(#(String, String, String, Int, Int, String)),
) -> Result(Nil, String)