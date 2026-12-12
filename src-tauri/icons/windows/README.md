# Windows app icon tile

Windows draws app icons exactly as they are. The white logo that macOS tints
would vanish on a light background, so the Windows app icon puts it on a dark
squircle tile.

`tile.json` defines the tile:

- `top` and `bottom`: the vertical gradient's colours.
- `exponent`: the superellipse exponent, |x|^n + |y|^n = 1. Higher is squarer.
- `artworkScale`: the logo's size as a fraction of the tile.

`bun run windows-icon` (`scripts/export-windows-icon.mjs`) draws the logo from
`static/logo.svg` on the tile and writes `../icon.ico` with the Tauri CLI. The
window, taskbar, Start menu and installer use that file. Commit the regenerated
`icon.ico` after changing the tile or the logo; builds do not regenerate it.
macOS uses `icon.icns` and `icon.png`, which this does not touch.

The tray icon does not use the tile. Like other Windows tray icons, it is the
logo alone, recoloured white or black to match the taskbar theme by
`src-tauri/src/tray_activity.rs`.
