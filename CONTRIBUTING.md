# Contributing

When you report a bug, include your system version, the macro settings and what happened.

To change the code:

1. Fork the repository and create a branch.
2. Make sure `cd src-tauri && cargo test` passes.
3. Open a pull request that says what changed and which system you tested on.

Where things are: the interface is in `src/`, timing in `src-tauri/src/engine.rs` and system events in `src-tauri/src/input/`.

To add a language or fix a translation, edit `src/i18n.js`.

After changing dependencies, update the license list:

```sh
cd src-tauri && cargo about generate about.hbs -o ../THIRD_PARTY_LICENSES.md
```
