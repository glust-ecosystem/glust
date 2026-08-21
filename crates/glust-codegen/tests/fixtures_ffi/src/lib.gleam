import gleam/io
import gleam/int

@external(erlang, "ports_crypto", "xor_encrypt")
pub fn xor_encrypt(key: String, data: String) -> String

@external(erlang, "ports_os", "unix_time_seconds")
pub fn unix_time_seconds() -> Int

pub fn main() {
  let now = unix_time_seconds()
  let secret = xor_encrypt("hunter2", "JBSWY3DPEHPK3PXP")
  io.println(int.to_string(now) <> ":" <> secret)
}