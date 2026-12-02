let currentAudio: HTMLAudioElement | null = null;
let currentId = "none";

const SOUND_URLS: Record<string, string> = {
  forest: "./audio/forest.ogg",
  rain: "./audio/rain.ogg",
  waves: "./audio/waves.ogg",
  cafe: "./audio/cafe.ogg",
  clock: "./audio/clock.ogg",
};

export function syncSoundscapeAudio(soundscape: string, volume: number): void {
  const clampedVol = Math.max(0, Math.min(1, volume));
  const url = SOUND_URLS[soundscape];
  if (!url || soundscape === "none") {
    if (currentAudio) {
      currentAudio.pause();
      currentAudio.src = "";
      currentAudio = null;
    }
    currentId = "none";
    return;
  }

  if (currentAudio && currentId === soundscape) {
    currentAudio.volume = clampedVol;
    if (currentAudio.paused) {
      void currentAudio.play().catch(() => {});
    }
    return;
  }

  if (currentAudio) {
    currentAudio.pause();
    currentAudio.src = "";
  }
  const audio = new Audio(url);
  audio.loop = true;
  audio.volume = clampedVol;
  currentAudio = audio;
  currentId = soundscape;
  void audio.play().catch(() => {});
}

export function playCompletionChime(volume = 0.5): void {
  try {
    const AudioCtx =
      window.AudioContext ||
      (window as unknown as { webkitAudioContext: typeof AudioContext })
        .webkitAudioContext;
    if (!AudioCtx) return;
    const ctx = new AudioCtx();
    const now = ctx.currentTime;
    const freqs = [523.25, 659.25, 783.99];
    freqs.forEach((f, idx) => {
      const osc = ctx.createOscillator();
      const gain = ctx.createGain();
      osc.type = "sine";
      osc.frequency.setValueAtTime(f, now + idx * 0.11);
      gain.gain.setValueAtTime(0.0001, now + idx * 0.11);
      gain.gain.exponentialRampToValueAtTime(
        Math.max(0.05, volume * 0.25),
        now + idx * 0.11 + 0.03,
      );
      gain.gain.exponentialRampToValueAtTime(0.0001, now + idx * 0.11 + 0.7);
      osc.connect(gain);
      gain.connect(ctx.destination);
      osc.start(now + idx * 0.11);
      osc.stop(now + idx * 0.11 + 0.75);
    });
  } catch {
    // Ignore audio context errors when headless/muted
  }
}
