# Flowfeather — inteqrasiya olunmuş workspace

Bu, bütün modulların (Tracker, Aggregator, Focus Engine, Backend, Dashboard) BİR yerə
yığıldığı versiyadır. Tək bir `shared_types` var, hamısı ona işarə edir.

## Qovluq strukturu

```
flowfeather-app/
  Cargo.toml              <- workspace kökü
  shared_types/            <- ActivityEvent, FocusSignal, BlockDecision (TEK nüsxə)
  activity_tracker/
  event_aggregator/        <- flush-timer düzəlişi tətbiq olunub
  focus_engine/
  backend_api/
  app/
    src-tauri/              <- Tauri qabığı, main.rs (bütün modulları işə salır)
    flowfeather/            <- Dashboard (React/Vite), .env-də VITE_USE_MOCK=false
```

## RustRover-də açmaq

1. RustRover-i aç → **Open** → `flowfeather-app` qovluğunu seç (içindəki alt-qovluğu yox,
   `Cargo.toml` olan əsas qovluğu).
2. RustRover workspace-i tanıyıb bütün 6 member-i sol paneldə göstərəcək.
3. Tauri CLI lazımdır, bir dəfə terminalda:
   ```
   cargo install tauri-cli --version "^2"
   ```

## İlk dəfə işə salmaq

Terminalda (RustRover-in aşağı paneli və ya PowerShell) **iki addım**:

```powershell
cd app/flowfeather
npm install
cd ../..
cargo tauri dev
```

`cargo tauri dev` avtomatik olaraq Vite dev server-i başladır (port 5173) və
Tauri pəncərəsini açır. Pəncərə açılanda arxada Backend, Focus Engine, Aggregator
və Tracker də işə düşür (sıra `app/src-tauri/src/main.rs`-də yazılıb).

İlk dəfə `cargo tauri dev` neçə dəqiqə çəkə bilər (hər şey compile olunur).

## Yoxlama addımları

1. Pəncərə açılandan sonra 1 dəqiqə gözlə, fərqli proqramlar aç/bağla (Chrome, Notepad və s.)
2. Dashboard-da "Bu gün" səhifəsi 30 saniyədən bir yenilənir, orada həmin proqramları görməlisən.
3. `%APPDATA%\Flowfeather\flowfeather.db` faylı yaranmalıdır (SQLite, WAL rejimində —
   yanında `-wal` və `-shm` faylları da olacaq, bu normaldır).

## Study Mode-u sınamaq (əllə, UI hələ yoxdur)

MVP v0-da Pet UI yoxdur, ona görə Study Mode-u DB-dən əllə aktivləşdirmək olar.
Tətbiqi bağla, sonra məs. [DB Browser for SQLite] ilə `flowfeather.db`-ni aç və:

```sql
UPDATE study_mode_config
SET is_active = 1, blocked_processes = '["chrome.exe"]'
WHERE id = 1;
```

Tətbiqi yenidən aç, chrome.exe-ni aktiv et — konsolda (RustRover-in Run panelində)
`block-decision` event-inin emit olunduğunu görməlisən (tracing log sətri kimi).

## Qalan iş

- Build-i bitirəndə (`cargo tauri build`) ikona faylları lazımdır:
  `app/src-tauri/icons/` altında. `cargo tauri icon <şəkil.png>` əmri ilə
  avtomatik yaradıla bilər — Corella-nın bir şəklini ver, qalanını özü düzəldəcək.
- Pet UI, kamera, LLM — hamısı sonrakı mərhələdir, bu zipdə yoxdur.
