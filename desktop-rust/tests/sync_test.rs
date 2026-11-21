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
    let storage = std::sync::Arc::new(tokio::sync::RwLock::new(
        focus_desktop::data::storage::DesktopStorage::with_dir(
            std::env::temp_dir().join("focus_test_qr"),
        ),
    ));
    let mut state = SyncServerState::new(storage, 54321);
    state.device_id = "test-device-id".to_string();
    state.device_name = "Test-PC (linux)".to_string();
    state.pairing_token = "654321".to_string();

    let payload = state.get_pairing_qr_payload();
    assert!(payload.starts_with("focus://pair?ip="));
    assert!(payload.contains("&port=54321"));
    assert!(payload.contains("&token=654321"));
    assert!(payload.contains("&name="));
    assert!(payload.contains("&id=test-device-id"));
}

#[test]
fn test_sync_server_health_and_error_seq() {
    let storage = std::sync::Arc::new(tokio::sync::RwLock::new(
        focus_desktop::data::storage::DesktopStorage::with_dir(
            std::env::temp_dir().join("focus_test_health"),
        ),
    ));
    let state = SyncServerState::new(storage, 0);
    assert!(!state.is_listening());
    assert_eq!(state.error_seq(), 0);
    assert!(state.last_error().is_none());

    state.report_error("bind failed");
    assert!(!state.is_listening());
    assert_eq!(state.error_seq(), 1);
    assert_eq!(state.last_error().as_deref(), Some("bind failed"));

    state.set_listening(true);
    assert!(state.is_listening());
    assert!(state.last_error().is_none());
    assert_eq!(state.error_seq(), 1);
}
