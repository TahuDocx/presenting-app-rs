# remote-web

Source of the phone page that the wireless remote serves. The built page is in `resources/remote`; the app reads only that.

- Copied on 2026-12-29 from `../presenting-app` (`src/remote`, `src/shared/types.ts`, `src/renderer/tokens.css`). An unchanged
  build gave the same files as React's page, byte for byte.
- Differences from React since then: the row `MESSAGE` with a button to show and hide the last message (M14).
- The page and the server share only the JSON of the WebSocket. A new command also needs `RemoteCommand` in
  `crates/core/src/remote_model.rs` and `crates/remote-server/src/protocol.rs`.

## Build

This folder has no packages of its own: the build takes Vite, React and the icons from `../presenting-app/node_modules`.

```sh
node remote-web/build.mjs
node ../presenting-app/node_modules/typescript/bin/tsc -p remote-web/tsconfig.json
```

The first command writes `resources/remote` anew; the second one only checks the types.
