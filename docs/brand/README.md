# Logo

Noise comes in wavy on the left and leaves calm on the right.

| File | Use |
|---|---|
| `app-icon.svg` | App icon, 32 px and larger |
| `mark-teal.svg`, `mark-black.svg`, `mark-white.svg` | The symbol alone, 32 px and larger |
| `mark-small.svg` | Below 32 px: wider gaps and simpler waves. Used for the tray icon |

- **Colours:** teal `#0D5259`, mint `#ECFFFC`, tray teal `#1593A0` (visible on light and dark taskbars)
- **Clear space:** keep the height of one wave gap free on every side
- **Do not** rotate or mirror it (calm must be on the right), stretch it, or add outlines and shadows

This is an unofficial community project. The logo is not related to Anker or soundcore, and should not be combined with their logos.

`app/src-tauri/icons/icon.ico` contains 16, 20, 24, 32, 40, 48, 64 and 256 px versions; 24 px and below use the small mark.

On macOS, `icon.icns` is the app icon and `menubar.png` the menu bar icon. The menu bar icon is black with transparency, because macOS colours it. Its mark is 36 of 44 px, so it is as large as the system's own icons.
