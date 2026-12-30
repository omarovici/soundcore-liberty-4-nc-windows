# Contributing to Soundcore Liberty 4 NC Driver & Control Center

Thank you for contributing! This project is structured so anyone can easily **add support for new earbud models**, **customize or redesign the UI**, or **improve the Windows LDAC kernel driver**.

---

## 1. Adding a New Earbud Model (e.g., Liberty 4 Pro, Space Q45, Space One, P40i)

Model-specific code lives in a few places:
- `app/src-tauri/src/protocol.rs` — The `Model` enum (name, RFCOMM service, battery steps, abilities), packet framing, and the Liberty 4 NC
- `app/src-tauri/src/d1202c.rs` (R60i NC) and `a3028.rs` (Life Q30) — One file per other model, with its state layout and commands. **Copy one of these to start.**
- `app/src-tauri/src/bluetooth.rs` — The `Snapshot` enum passes each setting to the right model, or refuses it
- `app/src/data.ts` — `MODELS` lists what each model can do. The interface shows nothing a model does not have

### Steps to Add a Model
1. **Find the RFCOMM Service UUID**:
   - Pair your earbuds on Windows and run in PowerShell:
     ```powershell
     Get-PnpDevice | Where-Object { $_.InstanceId -match "BTHENUM" } | Format-Table FriendlyName, InstanceId -AutoSize
     ```
   - Many Soundcore devices use `0CF12D31-FAC3-4553-BD80-D6832E7xxxxx`, where the end matches the model ID (`B3947` for the Liberty 4 NC, `1202C` for the R60i NC). Older ones, such as the Life Q30, use the standard serial port service `00001101-0000-1000-8000-00805F9B34FB`.
2. **Verify Packet Opcodes & State Layout**:
   - Look up the model in [OpenSCQ30](https://github.com/Oppzippy/OpenSCQ30), or log incoming bytes via `[L4NC RFCOMM RX]` in `bluetooth.rs` on Windows. OpenSCQ30 is GPL and this project is MIT, so use its findings but do not copy its code.
   - Add the model to `Model` and `Snapshot`, and to `Model` and `MODELS` in the interface.
   - Refuse states that do not look like your model (see `parse`), and keep bytes you do not know when writing.
3. **Add a Unit Test**:
   - Test reading a real state and every packet you send (`cargo test`). Replace serial numbers and Bluetooth addresses in captures with zeros.

---

## 2. Customizing or Redesigning the UI

The entire UI is a standard **React + TypeScript + Vite** app in `app/src/`:
- `app/src/atmosphere.ts` — Colours, words and wave height for each noise mode. **Start here to change the look.**
- `app/src/styles.css` — Layout and components, drawn with two CSS variables: `--sky` (background) and `--ink` (text and shapes)
- `app/src/pages.tsx` — The Noise, Sound, Touch and Settings pages
- `app/src/Panel.tsx` — The small panel that opens from the tray icon
- `app/src/useEarbuds.ts` — State management and all `invoke(...)` calls to Rust
- `docs/brand/` — Logo files and how to use them

Run `cd app && npm run tauri dev` for instant Hot Module Replacement (HMR) on UI changes.

**No earbuds at hand?** Run `cd app && npm run dev` and open these in a browser. Simulated earbuds stand in for the Rust side (development only, never part of a build):
- <http://localhost:1420/> — main window
- <http://localhost:1420/?panel> — tray panel
- Add `?r60i` or `?q30` for those models, `?two` for a second device, and `?mac` for what macOS shows
- Add `?away`, `?nodriver` or `?fail` to see those states
- Combine them with `&`, for example `?panel&r60i&mac`

Please check UI changes at 420 px and 1920 px wide, and keep text contrast at 4.5:1 or better in every noise mode.

---

## 3. Working on the Windows LDAC Kernel Driver (`driver/`)

- Shared IOCTL definitions live in `shared/include/l4nc_ioctl.h` (keep `app/src-tauri/src/driver_ipc.rs` in sync).
- Fetch AOSP `libldac` via `.\scripts\fetch_libldac.ps1`.
- Compile with `.\scripts\build_driver.ps1` (uses MSVC + WDK 10.0.26100.0 + KMDF 1.33 directly).

---

## Pull Request Checklist
- `cargo test` passes in `app/src-tauri/`
- `npm run build` (`tsc && vite build`) passes with zero errors in `app/`
- If modifying `driver/`, `.\scripts\build_driver.ps1` compiles cleanly
