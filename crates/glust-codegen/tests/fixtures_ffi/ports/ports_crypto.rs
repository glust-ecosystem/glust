pub fn xor_encrypt(key: String, data: String) -> String {
    let key = key.as_bytes();
    let data = data.as_bytes();
    data.iter()
        .enumerate()
        .map(|(i, b)| (b ^ key[i % key.len()]) as char)
        .collect()
}