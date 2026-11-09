use focus_desktop::data::sync_server::SyncServerState;
use qrcode::QrCode;

#[test]
fn test_qr_encoding() {
    let payload = "focus://pair?ip=192.168.18.112&port=54321&token=382910&name=Host&id=123";
    let code = QrCode::new(payload.as_bytes()).expect("Failed to encode QR");
    assert!(code.width() > 0);
}

#[test]
fn test_sync_server_pairing_qr_payload_format() {
    let state = SyncServerState {
        port: 54321,
        device_id: "test-device-id".to_string(),
        device_name: "Test-PC (linux)".to_string(),
        pairing_token: "654321".to_string(),
        storage: std::sync::Arc::new(tokio::sync::RwLock::new(focus_desktop::data::storage::DesktopStorage::with_dir(
            std::env::temp_dir().join("focus_test_qr"),
        ))),
        sse_tx: tokio::sync::broadcast::channel(10).0,
    };

    let payload = state.get_pairing_qr_payload();
    assert!(payload.starts_with("focus://pair?ip="));
    assert!(payload.contains("&port=54321"));
    assert!(payload.contains("&token=654321"));
    assert!(payload.contains("&name="));
    assert!(payload.contains("&id=test-device-id"));
}
