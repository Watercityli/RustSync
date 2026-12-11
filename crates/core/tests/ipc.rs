use rustsync_core::ipc::json_bytes;
use serde_json::json;

#[test]
fn json_fallback_bytes_decode() {
    // Tauri'nin yedek IPC yolu Uint8Array'i sayı dizisine çevirir.
    assert_eq!(json_bytes(&json!([0, 1, 255])), Some(vec![0, 1, 255]));
    assert_eq!(json_bytes(&json!({"1": 7, "0": 9})), Some(vec![9, 7]));
    assert_eq!(json_bytes(&json!([])), Some(vec![]));
    // Bayt olmayan değerler reddedilir, sessizce kırpılmaz.
    assert_eq!(json_bytes(&json!([256])), None);
    assert_eq!(json_bytes(&json!(["a"])), None);
    assert_eq!(json_bytes(&json!({"5": 1})), None);
    assert_eq!(json_bytes(&json!("metin")), None);
}
