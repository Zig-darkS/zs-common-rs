# zs-common

Code shared by [Geminika](https://github.com/Zig-darkS/zs-geminika-rs) and
[Sound-Router](https://github.com/Zig-darkS/zs-sr).

| Module | What it does |
| --- | --- |
| `menu_theme` | dark tray and popup menus |
| `autostart` | start at sign-in through the `Run` registry key |
| `console` | open or attach a console in a binary built for the GUI subsystem |
| `instance` | one running copy per user |
| `theme` | CSS themes for `egui` windows and the Themes settings tab (feature `theme`) |
| `path` | paths shown with forward slashes |

```toml
zs-common = { git = "https://github.com/Zig-darkS/zs-common-rs" }
```

The features exist on Windows; everything also compiles on Linux.

## License

[MIT](LICENSE)

## Application shell (`app` feature)

- `window::MainWindow` — start minimized, close to the tray, come back from it, one running copy
- `tray::Tray` — a tray icon with a menu the application describes
- `logview::Console` — "Show the console": a second window that prints the log and follows it
- `settings_ui::show` — the Startup, Window and Logs sections of a settings window
- `profiles` — named sets of settings, their export and the Profiles tab
