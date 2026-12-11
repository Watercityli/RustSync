//! Arayüzden gelen bayt verisi için yardımcılar.

/// Tauri'nin yedek IPC yolunda (`postMessage`) `Uint8Array`, `[1,2,...]` ya da `{"0":1,...}` olarak gelir.
/// Bayt olmayan bir değer varsa `None` (sessizce kırpılmaz).
pub fn json_bytes(v: &serde_json::Value) -> Option<Vec<u8>> {
    let byte = |x: &serde_json::Value| x.as_u64().filter(|n| *n <= 255).map(|n| n as u8);
    match v {
        serde_json::Value::Array(a) => a.iter().map(byte).collect(),
        serde_json::Value::Object(o) => {
            let mut out = vec![0u8; o.len()];
            for (k, x) in o {
                let i: usize = k.parse().ok()?;
                *out.get_mut(i)? = byte(x)?;
            }
            Some(out)
        }
        _ => None,
    }
}
