import { useEffect, useRef, useState } from "react";
import { Camera, CameraOff, Volume2 } from "lucide-react";
import { startFlock, stopFlock, unlockAudio } from "../corella";

const CHECK_MS = 1000;

export function FocusGuard() {
  const videoRef = useRef<HTMLVideoElement>(null);
  const [active, setActive] = useState(false);
  const [minutes, setMinutes] = useState(3);
  const [message, setMessage] = useState("Camera is off.");
  const [alarm, setAlarm] = useState(false);

  useEffect(() => {
    if (!active) return;
    let cancelled = false;
    let busy = false;
    let stream: MediaStream | null = null;
    let worker: Worker | null = null;
    let lastSeen = Date.now();
    let lastCheck = Date.now();
    let focusedMs = 0;
    let wakeLock: WakeLockSentinel | null = null;

    // Keep the phone screen on; the lock is dropped whenever the page is hidden.
    async function keepAwake() {
      if (document.visibilityState !== "visible") return;
      try {
        const lock = await navigator.wakeLock?.request("screen");
        if (cancelled) await lock?.release();
        else wakeLock = lock ?? null;
      } catch {
        // Not supported or refused: the camera still works while the screen is on.
      }
    }
    document.addEventListener("visibilitychange", keepAwake);
    void keepAwake();

    function fail(text: string) {
      stopFlock();
      setAlarm(false);
      setMessage(text);
      setActive(false);
    }

    async function start() {
      setMessage("Starting camera…");
      const faceapi = await import("@vladmandic/face-api");
      await faceapi.nets.tinyFaceDetector.loadFromUri("/models");
      const media = await navigator.mediaDevices.getUserMedia({ video: { width: 640, height: 480, facingMode: "user" } });
      const video = videoRef.current;
      if (cancelled || !video) {
        media.getTracks().forEach((track) => track.stop());
        return;
      }
      stream = media;
      media.getVideoTracks()[0].onended = () => fail("Camera disconnected.");
      video.srcObject = media;
      await video.play();
      if (cancelled) return;

      const options = new faceapi.TinyFaceDetectorOptions({ inputSize: 320, scoreThreshold: 0.4 });
      lastSeen = Date.now();

      async function check() {
        if (busy || cancelled || !video) return;
        busy = true;
        try {
          const face = await faceapi.detectSingleFace(video, options);
          if (cancelled) return;
          const now = Date.now();
          if (face) {
            lastSeen = now;
            focusedMs += Math.min(now - lastCheck, 2 * CHECK_MS);
          }
          lastCheck = now;
          const away = Math.floor((Date.now() - lastSeen) / 1000);
          const tooLong = away >= minutes * 60;
          if (tooLong) startFlock();
          else stopFlock();
          setAlarm(tooLong);
          setMessage(face ? `You are here. Focused for ${Math.floor(focusedMs / 60000)} min.` : `Not visible for ${away} s.`);
        } catch {
          fail("Face detection failed.");
        } finally {
          busy = false;
        }
      }

      // A worker timer is not slowed down as much when the window is in the background.
      const url = URL.createObjectURL(
        new Blob([`setInterval(() => postMessage(0), ${CHECK_MS})`], { type: "text/javascript" }),
      );
      worker = new Worker(url);
      URL.revokeObjectURL(url);
      worker.onmessage = () => void check();
    }

    start().catch(() => {
      if (!cancelled) fail("Could not start the camera. Check the camera permission.");
    });

    return () => {
      cancelled = true;
      worker?.terminate();
      document.removeEventListener("visibilitychange", keepAwake);
      void wakeLock?.release();
      stream?.getTracks().forEach((track) => track.stop());
      stopFlock();
      setAlarm(false);
    };
  }, [active, minutes]);

  function toggle() {
    unlockAudio();
    if (active) setMessage("Camera is off.");
    setActive(!active);
  }

  function testSound() {
    unlockAudio();
    startFlock("test");
    window.setTimeout(() => stopFlock("test"), 3000);
  }

  const button = "inline-flex h-12 items-center justify-center gap-2 rounded-full px-5 max-sm:w-full text-sm font-semibold";

  return (
    <section
      className={`mb-8 rounded-3xl border-2 p-5 ${alarm ? "border-danger bg-danger-soft" : "border-line bg-panel"}`}
    >
      <div className="flex flex-wrap items-center gap-4">
        <video
          ref={videoRef}
          muted
          playsInline
          aria-label="Camera preview"
          className={active ? "aspect-[4/3] w-full rounded-2xl bg-track object-cover sm:h-24 sm:w-32" : "hidden"}
        />
        <div className="min-w-48 flex-1">
          <h2 className="text-lg font-semibold text-ink">Focus guard</h2>
          <p className="text-sm text-muted" role="status">
            {alarm ? "Come back! The corellas are calling." : message}
          </p>
          <p className="text-sm text-faint">Video stays on this device.</p>
        </div>
        <label className="flex items-center gap-2 text-sm text-ink max-sm:w-full max-sm:justify-between">
          Alarm after
          <select
            value={minutes}
            onChange={(event) => setMinutes(Number(event.target.value))}
            className="h-11 rounded-lg border border-line bg-canvas px-2"
          >
            <option value={0.25}>15 seconds (test)</option>
            <option value={3}>3 minutes</option>
            <option value={5}>5 minutes</option>
            <option value={10}>10 minutes</option>
          </select>
        </label>
        <button type="button" onClick={toggle} className={`${button} bg-accent text-accent-ink`}>
          {active ? <CameraOff className="size-4" /> : <Camera className="size-4" />}
          {active ? "Stop camera" : "Start camera"}
        </button>
        <button type="button" onClick={testSound} className={`${button} border border-line text-ink`}>
          <Volume2 className="size-4" />
          Test sound
        </button>
      </div>
    </section>
  );
}
