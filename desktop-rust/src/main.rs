use std::sync::Arc;
use tokio::sync::RwLock;
use focus_desktop::{
    data::{
        storage::DesktopStorage,
        sync_server::{start_sync_server, SyncServerState},
    },
    service::{audio::DesktopAudioEngine, timer::DesktopTimerEngine},
    ui::FocusDesktopApp,
};

fn main() -> eframe::Result<()> {
    println!("=======================================================");
    println!("   Focus-Native Desktop (Featherweight Native Rust)   ");
    println!("=======================================================");

    // Parse optional CLI arguments for automated screenshot tour
    let args: Vec<String> = std::env::args().collect();
    if let Some(pos) = args.iter().position(|a| a == "--screenshots") {
        if let Some(dir) = args.get(pos + 1) {
            std::env::set_var("FOCUS_SCREENSHOT_DIR", dir);
        }
    }

    // Initialize multi-threaded Tokio runtime for background sync server & drift timer
    let rt = tokio::runtime::Runtime::new().expect("Failed to create Tokio runtime");
    let rt_handle = rt.handle().clone();
    let _rt_guard = rt.enter();

    let storage = Arc::new(RwLock::new(DesktopStorage::new()));
    let audio_engine = Arc::new(DesktopAudioEngine::new());
    let timer_engine = Arc::new(DesktopTimerEngine::new(storage.clone(), audio_engine.clone()));

    let port = 54321;
    let sync_state = Arc::new(SyncServerState::new(storage.clone(), port));

    println!("• Device Name: {}", sync_state.device_name);
    println!("• Device ID:   {}", sync_state.device_id);
    println!("• Token:       {}", sync_state.pairing_token);
    println!("• LAN IP:      {}", SyncServerState::get_lan_ip());
    println!("• Pairing URI: {}", sync_state.get_pairing_qr_payload());
    println!("=======================================================");

    // Spawn Sync Server on Tokio background task
    let sync_state_clone = sync_state.clone();
    rt_handle.spawn(async move {
        if let Err(e) = start_sync_server(sync_state_clone).await {
            eprintln!("Sync server error: {}", e);
        }
    });

    // Native Window Options (matching Apple macOS FigCraft specs 1120x740)
    let native_options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1120.0, 740.0])
            .with_min_inner_size([400.0, 256.0])
            .with_title("Focus"),
        ..Default::default()
    };

    eframe::run_native(
        "Focus",
        native_options,
        Box::new(move |cc| {
            Ok(Box::new(FocusDesktopApp::new(
                cc,
                storage,
                timer_engine,
                sync_state,
                audio_engine,
                rt_handle,
            )))
        }),
    )
}
