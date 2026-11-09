use std::{
    f64::consts::PI,
    io::Cursor,
    path::PathBuf,
    process::{Child, Command},
    sync::{Arc, Mutex},
};

pub struct DesktopAudioEngine {
    current_sound: Arc<Mutex<String>>,
    volume: Arc<Mutex<f32>>,
    current_process: Arc<Mutex<Option<Child>>>,
    assets_dir: PathBuf,
}

impl DesktopAudioEngine {
    pub fn new() -> Self {
        // Resolve assets directory
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|p| p.to_path_buf()))
            .unwrap_or_else(|| PathBuf::from("."));

        let candidates = [
            PathBuf::from("assets/audio"),
            PathBuf::from("../desktop-rust/assets/audio"),
            exe_dir.join("assets/audio"),
            PathBuf::from("/home/muhamad-yazri/Project/Focus-Native/desktop-rust/assets/audio"),
        ];

        let assets_dir = candidates
            .iter()
            .find(|p| p.exists())
            .cloned()
            .unwrap_or_else(|| PathBuf::from("assets/audio"));

        Self {
            current_sound: Arc::new(Mutex::new("none".to_string())),
            volume: Arc::new(Mutex::new(0.6)),
            current_process: Arc::new(Mutex::new(None)),
            assets_dir,
        }
    }

    pub fn set_volume(&self, vol: f32) {
        let clamped = vol.clamp(0.0, 1.0);
        *self.volume.lock().unwrap() = clamped;
    }

    pub fn stop(&self) {
        *self.current_sound.lock().unwrap() = "none".to_string();
        let mut proc_guard = self.current_process.lock().unwrap();
        if let Some(mut child) = proc_guard.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    pub fn play(&self, sound_type: &str, vol: f32) {
        self.stop();
        if sound_type == "none" || sound_type.is_empty() {
            return;
        }

        self.set_volume(vol);
        *self.current_sound.lock().unwrap() = sound_type.to_string();

        let sound_file = self.assets_dir.join(format!("{}.ogg", sound_type));
        if !sound_file.exists() {
            eprintln!("Audio file not found: {:?}", sound_file);
            return;
        }

        let volume_str = format!("{:.2}", vol);
        let current_proc = self.current_process.clone();
        let sound_name = sound_type.to_string();
        let sound_flag = self.current_sound.clone();

        // Spawn ambient loop worker
        std::thread::spawn(move || {
            loop {
                {
                    let active = sound_flag.lock().unwrap();
                    if *active != sound_name {
                        break;
                    }
                }

                let mut cmd = Command::new("pw-play");
                cmd.arg("--volume").arg(&volume_str).arg(&sound_file);
                let spawn_res = cmd.spawn().or_else(|_| Command::new("paplay").arg(&sound_file).spawn());
                if let Ok(child) = spawn_res {
                    {
                        let mut guard = current_proc.lock().unwrap();
                        *guard = Some(child);
                    }

                    // Poll try_wait so stop() or mode change terminates immediately
                    loop {
                        std::thread::sleep(std::time::Duration::from_millis(50));
                        {
                            let active = sound_flag.lock().unwrap();
                            if *active != sound_name {
                                let mut guard = current_proc.lock().unwrap();
                                if let Some(mut c) = guard.take() {
                                    let _ = c.kill();
                                    let _ = c.wait();
                                }
                                return;
                            }
                        }

                        let mut guard = current_proc.lock().unwrap();
                        if let Some(c) = guard.as_mut() {
                            match c.try_wait() {
                                Ok(Some(_)) => {
                                    // Finished playing one loop of the track
                                    *guard = None;
                                    break;
                                }
                                Ok(None) => {
                                    // Still playing
                                }
                                Err(_) => {
                                    *guard = None;
                                    break;
                                }
                            }
                        } else {
                            // Process was killed and taken by stop()
                            return;
                        }
                    }
                } else {
                    break;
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

            // Pipe WAV bytes to aplay or pw-play via stdin
            if let Ok(mut child) = Command::new("pw-play")
                .arg("-")
                .stdin(std::process::Stdio::piped())
                .spawn()
            {
                if let Some(mut stdin) = child.stdin.take() {
                    use std::io::Write;
                    let _ = stdin.write_all(&wav_bytes);
                }
                let _ = child.wait();
            } else if let Ok(mut child) = Command::new("aplay")
                .stdin(std::process::Stdio::piped())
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

    pub fn generate_harmonic_chime_wav(volume: f32) -> Vec<u8> {
        let sample_rate = 22050u32;
        let duration_secs = 4.5f64;
        let total_samples = (sample_rate as f64 * duration_secs) as usize;

        struct Note {
            freq: f64,
            start: f64,
            dur: f64,
        }

        let notes = [
            Note { freq: 523.25, start: 0.0, dur: 2.2 }, // C5
            Note { freq: 783.99, start: 0.4, dur: 2.2 }, // G5
            Note { freq: 880.00, start: 0.8, dur: 2.2 }, // A5
            Note { freq: 1318.51, start: 1.3, dur: 2.2 }, // E6
            Note { freq: 1174.66, start: 1.9, dur: 2.2 }, // D6
            Note { freq: 1046.50, start: 2.5, dur: 2.2 }, // C6
            Note { freq: 880.00, start: 3.1, dur: 2.2 }, // A5
            Note { freq: 1046.50, start: 3.7, dur: 1.3 }, // C6
            Note { freq: 1567.98, start: 3.7, dur: 1.3 }, // G6
        ];

        let gain_scale = (volume as f64).clamp(0.2, 1.0);
        let mut buffer = Vec::with_capacity(total_samples * 2 + 44);
        let mut cursor = Cursor::new(&mut buffer);

        let spec = hound::WavSpec {
            channels: 1,
            sample_rate,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };

        if let Ok(mut writer) = hound::WavWriter::new(&mut cursor, spec) {
            for i in 0..total_samples {
                let t = i as f64 / sample_rate as f64;
                let mut mix = 0.0;

                for n in &notes {
                    if t >= n.start && t <= n.start + n.dur {
                        let local_t = t - n.start;
                        let attack = (local_t / 0.04).min(1.0);
                        let decay = (-local_t * 2.4).exp();
                        let fundamental = (2.0 * PI * n.freq * local_t).sin() * attack * decay * 0.22;
                        let overtone = (2.0 * PI * (n.freq * 2.0) * local_t).sin() * attack * (-local_t * 4.0).exp() * 0.06;
                        mix += (fundamental + overtone) * gain_scale;
                    }
                }

                let clamped_sample = (mix.clamp(-1.0, 1.0) * i16::MAX as f64) as i16;
                let _ = writer.write_sample(clamped_sample);
            }
            let _ = writer.finalize();
        }

        buffer
    }
}
