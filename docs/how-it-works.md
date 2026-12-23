# How it works

```
src-tauri/   Rust: library, link reading, cache, schedule, tray, everything that touches the system
src/player/  The wallpaper page: pictures, video, YouTube, drawn scenes, effects, clocks (plain TypeScript, WebGL 2)
src/app/     The settings window (Svelte), using the same player for its previews
src/shared/  Defaults, built-in themes and types, read by both sides
site/        This project's web page, browser demo and starter collections
```

**One page per monitor.** Each monitor gets a borderless web view placed behind the desktop icons. On Windows it is a child of the desktop window (`Progman`, or `WorkerW` on older builds). On Linux it is a layer-shell surface on Wayland and a desktop-type window on X11.

**A private local server.** The pages are served from `127.0.0.1` under a random path that changes every start. YouTube refuses to play inside pages without a web origin, and the water effects need to read the picture's pixels, which browsers only allow for the page's own files.

**Drawing only when needed.** There is no permanent frame loop. A still picture with a clock wakes up once a minute. Effects and moving scenes run at the frame rate you set and stop when a window covers the monitor or the screen locks. The settings window is destroyed when closed.

**Giving memory back.** On Windows, monitors share one page process when the browser engine allows it, which saves about 30 MB. A wallpaper that has been covered or locked away for `performance.releaseAfter` minutes is closed, and when the last one goes so does the browser engine, leaving only the Rust side. A page that stops listening for 40 seconds is taken to have crashed and is replaced.

**Putting things back.** Before changing a taskbar or colour setting for the first time, Pasteup notes the original in `before.json`. Choosing "Leave as it is", or quitting, restores it.

**Configuration** is one readable file, `pasteup.json`, holding only what differs from `src/shared/defaults.json`. Set `PASTEUP_HOME` to keep everything in one folder, for example on a USB stick or for testing.
