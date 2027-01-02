// Plays public/sounds/corella.mp3 if you add one; otherwise synthesizes a screeching flock.
let ctx: AudioContext | null = null;
let timer: number | undefined;
let recording: HTMLAudioElement | null = null;
let playing = false;

/** Must be called from a click, or the browser will keep audio muted. */
export function unlockAudio() {
  ctx ??= new AudioContext();
  void ctx.resume();
}

function screech(audio: AudioContext) {
  const start = audio.currentTime + Math.random() * 0.4;
  const length = 0.2 + Math.random() * 0.35;
  const pitch = 1100 + Math.random() * 900;
  const osc = audio.createOscillator();
  const rasp = audio.createOscillator();
  const depth = audio.createGain();
  const filter = audio.createBiquadFilter();
  const gain = audio.createGain();

  osc.type = "sawtooth";
  osc.frequency.setValueAtTime(pitch, start);
  osc.frequency.linearRampToValueAtTime(pitch * 1.5, start + length * 0.3);
  osc.frequency.linearRampToValueAtTime(pitch * 0.8, start + length);
  rasp.frequency.value = 60 + Math.random() * 60;
  depth.gain.value = 350;
  rasp.connect(depth).connect(osc.frequency);
  filter.type = "bandpass";
  filter.frequency.value = 2400;
  filter.Q.value = 1.2;
  gain.gain.setValueAtTime(0, start);
  gain.gain.linearRampToValueAtTime(0.18, start + 0.03);
  gain.gain.linearRampToValueAtTime(0, start + length);
  osc.connect(filter).connect(gain).connect(audio.destination);
  for (const node of [osc, rasp]) {
    node.start(start);
    node.stop(start + length);
  }
}

function synthFlock() {
  const burst = () => {
    if (ctx) for (let i = 0; i < 5; i++) screech(ctx);
  };
  burst();
  timer = window.setInterval(burst, 350);
}

// The alarm plays while any source still asks for it.
const sources = new Set<string>();

export function startFlock(source = "guard") {
  sources.add(source);
  if (playing) return;
  playing = true;
  recording = new Audio("/sounds/corella.mp3");
  recording.loop = true;
  recording.play().catch(() => {
    if (playing) synthFlock();
  });
}

export function stopFlock(source = "guard") {
  sources.delete(source);
  if (sources.size > 0) return;
  playing = false;
  recording?.pause();
  recording = null;
  window.clearInterval(timer);
}
