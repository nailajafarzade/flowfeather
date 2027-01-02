# Flowfeather

Flowfeather is a desktop focus and activity tracker. It records how long you spend in each app, shows it on a colorful dashboard, and calls you back with the sound of a corella flock when you leave your seat.

## Features

- **Activity tracking (Windows):** reads the active window and idle time, and stores events in a local SQLite database.
- **Dashboard:** active time per app for today or for a custom date range.
- **Focus guard:** uses the camera to detect your face. If you are not visible for 3 minutes (also 5 or 10), an alarm plays until you return.
- **Mobile web version:** the Focus guard on your phone, using the front camera.
- **Study mode (Windows desktop app):** choose up to 2 allowed tabs or programs. If you stay elsewhere for more than 5 seconds, the corella alarm plays.
- **Strict mode:** minimizes other programs immediately, and a browser after 5 seconds on a tab that is not allowed.
- **Themes:** light, dark or system.

Face detection runs on your device. Camera video is not saved or uploaded.

## Tech stack

Rust, Tauri 2, SQLite, React, TypeScript, Vite, Tailwind CSS and face-api.

## Project structure

```
shared_types/        Types shared by the Rust modules
activity_tracker/    Active window and idle detection
event_aggregator/    Batches events and writes them to SQLite
focus_engine/        Study Mode rules
backend_api/         Local HTTP API for the dashboard
app/src-tauri/       Desktop shell that starts all modules
app/flowfeather/     React dashboard and Focus guard
```

## Requirements

- Windows 10 or 11 for activity tracking
- [Node.js](https://nodejs.org) 20.19+ or 22.12+
- [Rust](https://rustup.rs) (stable) and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/)
- A webcam for the Focus guard

## Run the desktop app

Create `app/flowfeather/.env` with this line:

```
VITE_USE_MOCK=false
```

Start the dashboard in the first terminal:

```powershell
cd app/flowfeather
npm install
npm run dev
```

Start the desktop app in a second terminal, from the project root:

```powershell
cargo install tauri-cli --version "^2"   # first time only
cargo tauri dev
```

The first build can take several minutes. The database is created at `%APPDATA%\Flowfeather\flowfeather.db`.

To preview the dashboard without the Rust backend, set `VITE_USE_MOCK=true` and run only `npm run dev`.

## Use the Focus guard

1. Click **Start camera** and allow camera access.
2. Choose how long you may be away. Use **15 seconds (test)** to try it.
3. Click **Test sound** to hear the alarm.

The built-in alarm is a synthesized imitation. To use a real recording that you have the right to use, save it as `app/flowfeather/public/sounds/corella.mp3`.

## Use Study mode

1. Click **+**, then switch to the tab or program within 5 seconds.
2. Add a second one if you need it.
3. Tick **Strict mode** if other windows should be minimized.
4. Click **Start studying**.

Known sites such as YouTube or GitHub are allowed as a whole. Other tabs are matched by their title.

## Build the Windows installer

From the project root:

```powershell
cd app/flowfeather
npm install
npm run build
cd ../..
cargo tauri build
```

The installer is created in `target\release\bundle\nsis`.

## Run on a phone

Connect the computer and phone to the same Wi-Fi network, then run:

```powershell
cd app/flowfeather
npm install
npm run dev:mobile
```

Open the **Network** address (`https://...:5173`) on your phone. The certificate is self-signed, so the browser shows a warning; continue only for your own computer's address. Allow camera access. You can then add the page to your home screen.

## Limitations

- The Focus guard only checks whether a face is visible. It cannot tell whether you are paying attention.
- Low light or turning your head away can trigger a false alarm.
- The camera and alarm may pause when the window is minimized, the phone is locked or you switch apps.
- The mobile version does not track app usage and needs the computer's dev server running.
- Study mode only warns, and Strict mode only minimizes windows. Neither blocks websites or closes programs, and both can be stopped by closing Flowfeather.
