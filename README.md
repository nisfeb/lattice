# Rune Wasm32 web UI runtime for lattice, 1.0.62

These are the packed Rune Wasm32 browser runtime files that a lattice ship fetches automatically on startup (or on first visit to `/apps/lattice/rune`) to serve the rewritten Lattice UI by default. Lattice verifies every file's byte length and SHA-256 against the pin in `code/nex/lattice/app.hoon` before keeping it under `/rune/*`.

They are kept on this standalone branch, apart from lattice's main history, because a ship fetches them by a plain address at a fixed commit. A GitHub Release asset address redirects to a signed URL that a ship's HTTP client cannot follow.

Built from `rune-ui` at version 1.0.62 with `sh rune-ui/scripts/web/build.sh` and packed with `node scripts/build-rune-web.mjs --pack`.

Do not change a file here. A new runtime is a new branch and a new pin in lattice.
