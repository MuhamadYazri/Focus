use std::{
    f64::consts::PI,
    io::Cursor,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Condvar, Mutex, OnceLock,
    },
    time::Duration,
};

pub struct DesktopAudioEngine {
    current_sound: Arc<Mutex<String>>,
    volume: Arc<Mutex<f32>>,
    active_process: Arc<Mutex<Option<(u64, Child)>>>,
    playback_epoch: Arc<AtomicU64>,
    epoch_signal: Arc<(Mutex<()>, Condvar)>,
    assets_dir: PathBuf,
}

impl Default for DesktopAudioEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl DesktopAudioEngine {
    pub fn new() -> Self {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|p| p.to_path_buf()))
            .unwrap_or_else(|| PathBuf::from("."));

        let candidates = [
            PathBuf::from("assets/audio"),
            PathBuf::from("desktop-rust/assets/audio"),
            PathBuf::from("../desktop-rust/assets/audio"),
            exe_dir.join("assets/audio"),
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/audio"),
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../desktop-rust/assets/audio"),
        ];

        let assets_dir = candidates
            .iter()
            .find(|p| p.exists())
            .cloned()
            .unwrap_or_else(|| PathBuf::from("assets/audio"));

        Self {
            current_sound: Arc::new(Mutex::new("none".to_string())),
            volume: Arc::new(Mutex::new(0.6)),
            active_process: Arc::new(Mutex::new(None)),
            playback_epoch: Arc::new(AtomicU64::new(0)),
            epoch_signal: Arc::new((Mutex::new(()), Condvar::new())),
            assets_dir,
        }
    }

    pub fn set_volume(&self, vol: f32) {
        let clamped = vol.clamp(0.0, 1.0);
        *self.volume.lock().unwrap() = clamped;
    }

    /// Updates volume and cleanly restarts the active ambient soundscape (e.g., on slider release).
    pub fn refresh_playing_volume(&self, vol: f32) {
        self.set_volume(vol);
        let active = self.current_sound.lock().unwrap().clone();
        if active != "none" && !active.is_empty() {
            self.play(&active, vol);
        }
    }

    fn kill_and_reap_async(mut child: Child) {
        std::thread::spawn(move || {
            let _ = child.kill();
            let _ = child.wait();
        });
    }

    pub fn stop(&self) {
        self.playback_epoch.fetch_add(1, Ordering::SeqCst);
        *self.current_sound.lock().unwrap() = "none".to_string();
        let taken = self.active_process.lock().unwrap().take();
        self.epoch_signal.1.notify_all();
        if let Some((_, child)) = taken {
            Self::kill_and_reap_async(child);
        }
    }

    fn spawn_loop_player(sound_file: &Path, vol: f32) -> std::io::Result<Child> {
        let vol_f = format!("{:.2}", vol.clamp(0.0, 1.0));
        let pa_vol = format!("{}", (vol.clamp(0.0, 1.0) * 65536.0).round() as u32);
        let ff_vol = format!("{}", (vol.clamp(0.0, 1.0) * 100.0).round() as u32);

        Command::new("pw-play")
            .arg("--volume")
            .arg(&vol_f)
            .arg(sound_file)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .or_else(|_| {
                Command::new("paplay")
                    .arg(format!("--volume={}", pa_vol))
                    .arg(sound_file)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
            })
            .or_else(|_| {
                Command::new("ffplay")
                    .args([
                        "-nodisp",
                        "-autoexit",
                        "-loglevel",
                        "quiet",
                        "-volume",
                        &ff_vol,
                    ])
                    .arg(sound_file)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
            })
    }

    pub fn play(&self, sound_type: &str, vol: f32) {
        self.stop();
        if sound_type == "none" || sound_type.is_empty() {
            return;
        }

        let clamped_vol = vol.clamp(0.0, 1.0);
        self.set_volume(clamped_vol);

        let sound_file = self.assets_dir.join(format!("{}.ogg", sound_type));
        if !sound_file.exists() {
            eprintln!("Audio file not found: {:?}", sound_file);
            return;
        }

        let my_epoch = self.playback_epoch.fetch_add(1, Ordering::SeqCst) + 1;
        *self.current_sound.lock().unwrap() = sound_type.to_string();
        self.epoch_signal.1.notify_all();

        let active_proc = self.active_process.clone();
        let epoch_ref = self.playback_epoch.clone();
        let signal_ref = self.epoch_signal.clone();
        let volume_ref = self.volume.clone();

        // Spawn ambient loop worker isolated by monotonic playback epoch
        std::thread::spawn(move || loop {
            if epoch_ref.load(Ordering::SeqCst) != my_epoch {
                return;
            }

            let cur_vol = *volume_ref.lock().unwrap();
            let Ok(mut child) = Self::spawn_loop_player(&sound_file, cur_vol) else {
                return;
            };

            {
                let mut guard = active_proc.lock().unwrap();
                if epoch_ref.load(Ordering::SeqCst) != my_epoch {
                    drop(guard);
                    let _ = child.kill();
                    let _ = child.wait();
                    return;
                }
                if let Some((_, stale)) = guard.take() {
                    Self::kill_and_reap_async(stale);
                }
                *guard = Some((my_epoch, child));
            }

            loop {
                {
                    let wait_guard = signal_ref.0.lock().unwrap();
                    let _ = signal_ref.1.wait_timeout_while(
                        wait_guard,
                        Duration::from_millis(250),
                        |_| epoch_ref.load(Ordering::SeqCst) == my_epoch,
                    );
                }
                if epoch_ref.load(Ordering::SeqCst) != my_epoch {
                    let owned_child = {
                        let mut guard = active_proc.lock().unwrap();
                        if guard.as_ref().is_some_and(|(e, _)| *e == my_epoch) {
                            guard.take().map(|(_, c)| c)
                        } else {
                            None
                        }
                    };
                    if let Some(mut c) = owned_child {
                        let _ = c.kill();
                        let _ = c.wait();
                    }
                    return;
                }

                let mut guard = active_proc.lock().unwrap();
                match guard.as_mut() {
                    Some((e, c)) if *e == my_epoch => match c.try_wait() {
                        Ok(Some(_)) | Err(_) => {
                            *guard = None;
                            break;
                        }
                        Ok(None) => {}
                    },
                    _ => return,
                }
            }
        });
    }

    pub fn play_chime(&self) {
        let vol = *self.volume.lock().unwrap();
        std::thread::spawn(move || {
            let wav_bytes = Self::generate_harmonic_chime_wav(vol);
            if wav_bytes.is_empty() {
                return;
            }

            if let Ok(mut child) = Command::new("pw-play")
                .arg("-")
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
            {
                if let Some(mut stdin) = child.stdin.take() {
                    use std::io::Write;
                    let _ = stdin.write_all(&wav_bytes);
                }
                let _ = child.wait();
            } else if let Ok(mut child) = Command::new("aplay")
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
            {
                if let Some(mut stdin) = child.stdin.take() {
                    use std::io::Write;
                    let _ = stdin.write_all(&wav_bytes);
                }
                let _ = child.wait();
            }
        });
    }

    fn normalized_chime_samples() -> &'static [f32] {
        static SAMPLES: OnceLock<Vec<f32>> = OnceLock::new();
        SAMPLES.get_or_init(|| {
            let sample_rate = 22050u32;
            let duration_secs = 4.5f64;
            let total_samples = (sample_rate as f64 * duration_secs) as usize;

            struct Note {
                freq: f64,
                start: f64,
                dur: f64,
            }

            let notes = [
                Note {
                    freq: 523.25,
                    start: 0.0,
                    dur: 2.2,
                }, // C5
                Note {
                    freq: 783.99,
                    start: 0.4,
                    dur: 2.2,
                }, // G5
                Note {
                    freq: 880.00,
                    start: 0.8,
                    dur: 2.2,
                }, // A5
                Note {
                    freq: 1318.51,
                    start: 1.3,
                    dur: 2.2,
                }, // E6
                Note {
                    freq: 1174.66,
                    start: 1.9,
                    dur: 2.2,
                }, // D6
                Note {
                    freq: 1046.50,
                    start: 2.5,
                    dur: 2.2,
                }, // C6
                Note {
                    freq: 880.00,
                    start: 3.1,
                    dur: 2.2,
                }, // A5
                Note {
                    freq: 1046.50,
                    start: 3.7,
                    dur: 1.3,
                }, // C6
                Note {
                    freq: 1567.98,
                    start: 3.7,
                    dur: 1.3,
                }, // G6
            ];

            let mut out = Vec::with_capacity(total_samples);
            for i in 0..total_samples {
                let t = i as f64 / sample_rate as f64;
                let mut mix = 0.0;
                for n in &notes {
                    if t >= n.start && t <= n.start + n.dur {
                        let local_t = t - n.start;
                        let attack = (local_t / 0.04).min(1.0);
                        let decay = (-local_t * 2.4).exp();
                        let fundamental =
                            (2.0 * PI * n.freq * local_t).sin() * attack * decay * 0.22;
                        let overtone = (2.0 * PI * (n.freq * 2.0) * local_t).sin()
                            * attack
                            * (-local_t * 4.0).exp()
                            * 0.06;
                        mix += fundamental + overtone;
                    }
                }
                out.push(mix as f32);
            }
            out
        })
    }

    pub fn generate_harmonic_chime_wav(volume: f32) -> Vec<u8> {
        let base_samples = Self::normalized_chime_samples();
        let gain_scale = volume.clamp(0.2, 1.0);
        let mut buffer = Vec::with_capacity(base_samples.len() * 2 + 44);
        let mut cursor = Cursor::new(&mut buffer);

        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: 22050,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };

        if let Ok(mut writer) = hound::WavWriter::new(&mut cursor, spec) {
            for &raw in base_samples {
                let clamped_sample = ((raw * gain_scale).clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
                let _ = writer.write_sample(clamped_sample);
            }
            let _ = writer.finalize();
        }

        buffer
    }
}

impl Drop for DesktopAudioEngine {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_audio_rapid_switch_and_stop_isolation() {
        let engine = DesktopAudioEngine::new();
        let sounds = ["rain", "forest", "waves", "cafe", "clock"];
        for s in sounds {
            engine.play(s, 0.0);
        }
        assert_eq!(*engine.current_sound.lock().unwrap(), "clock");

        // Rapidly switch again & verify epoch monotonic increment prevents stale survival
        let epoch_during_clock = engine.playback_epoch.load(Ordering::SeqCst);
        engine.play("rain", 0.0);
        let epoch_during_rain = engine.playback_epoch.load(Ordering::SeqCst);
        assert!(epoch_during_rain > epoch_during_clock);
        assert_eq!(*engine.current_sound.lock().unwrap(), "rain");

        engine.stop();
        assert_eq!(*engine.current_sound.lock().unwrap(), "none");
        assert!(engine.active_process.lock().unwrap().is_none());
    }

    #[test]
    fn test_stale_worker_cannot_evict_newer_epoch_process() {
        let engine = DesktopAudioEngine::new();
        // Simulate an active newer child on epoch 2 while an old worker checks epoch 1
        let dummy = Command::new("sleep")
            .arg("5")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn sleep");
        engine.playback_epoch.store(2, Ordering::SeqCst);
        *engine.active_process.lock().unwrap() = Some((2, dummy));

        let stale_epoch = 1;
        {
            let mut guard = engine.active_process.lock().unwrap();
            if guard.as_ref().is_some_and(|(e, _)| *e == stale_epoch) {
                guard.take();
            }
        }

        // Epoch 2's active process must remain untouched until explicit stop()
        assert!(engine
            .active_process
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|(e, _)| *e == 2));
        engine.stop();
        assert!(engine.active_process.lock().unwrap().is_none());
    }
}
