# Working on Pasteup

You need [Rust](https://rustup.rs), Node 22 or later and, on Linux, the packages listed in `.github/workflows/build.yml`.

```sh
npm install
npm run tauri dev       # the app
npm run site            # the web page and browser demo
npm test                # TypeScript tests
npm run check           # types
cargo test --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml -- --ignored   # talks to Pinterest and YouTube
```

Set `PASTEUP_HOME` to a scratch folder so testing never touches your own library. In debug builds `PASTEUP_DEBUG_PORT=9333` opens the wallpaper pages to a browser's developer tools.

A new effect goes in `src/player/effects.ts` and `src/app/pages/Effects.svelte`. A new theme is one entry in `src/shared/themes.json`. A new kind of link goes in `src-tauri/src/resolve.rs`, with a test.
