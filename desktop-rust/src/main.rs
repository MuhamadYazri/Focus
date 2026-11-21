use focus_desktop::{
    data::{
        storage::DesktopStorage,
        sync_server::{start_sync_server, SyncServerState},
    },
    service::{audio::DesktopAudioEngine, timer::DesktopTimerEngine},
    ui::launch_focus_app,
};
use std::sync::Arc;
use tokio::sync::RwLock;

fn main() {
    println!("=======================================================");
    println!("   Focus-Native Desktop (GPUI + gpui-base Native)      ");
    println!("=======================================================");

    let rt = tokio::runtime::Runtime::new().expect("Failed to create Tokio runtime");
    let rt_handle = rt.handle().clone();
    let _rt_guard = rt.enter();

    let storage = Arc::new(RwLock::new(DesktopStorage::new()));
    let audio_engine = Arc::new(DesktopAudioEngine::new());
    let timer_engine = Arc::new(DesktopTimerEngine::new(
        storage.clone(),
        audio_engine.clone(),
    ));

    let port = 54321;
    let sync_state = Arc::new(SyncServerState::new(storage.clone(), port));

    println!("• Device Name: {}", sync_state.device_name);
    println!("• Device ID:   {}", sync_state.device_id);
    println!("• Token:       {}", sync_state.pairing_token);
    println!("• LAN IP:      {}", SyncServerState::get_lan_ip());
    println!("• Pairing URI: {}", sync_state.get_pairing_qr_payload());
    println!("=======================================================");

    let sync_state_clone = sync_state.clone();
    rt_handle.spawn(async move {
        if let Err(e) = start_sync_server(sync_state_clone).await {
            eprintln!("Sync server error: {}", e);
        }
    });

    launch_focus_app(storage, timer_engine, sync_state, audio_engine, rt_handle);
}
