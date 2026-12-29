# Development

## Layout

| Path | What |
|---|---|
| `crates/eql-core` | Shared types and parsers (inventory dumps, layouts) |
| `crates/eqld` | Daemon: watches the game folder, uploads, installs skins and the in-game social |
| `crates/eqls` | Server: ingest API, item DB, stat engine, serves the web UI |
| `web/` | SvelteKit UI (profile pages, layout designer, device logs), built to `web/build` |
| `fixtures/` | Sample game artifacts (skin XMLs, layout, ini, wiki pages, harvest and fight dumps) used by tests |
| `vendor/eql-log-reader` | The patch applied to the upstream log reader, and the commit it applies to |

## Checks

The checks are listed in `kihon.toml`: at a commit formatting and lint of staged files, at a push clippy, the tests and `svelte-check`. CI runs:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
scripts/with-test-db.sh cargo test --workspace
(cd web && npm ci && npm run check && npm test && npm run build)
vendor/eql-log-reader/apply.sh /tmp/eql-log-reader
```

The database tests of eqls fail without a database. `scripts/with-test-db.sh` starts a throwaway Postgres in Docker for
the command after it; `EQLS_TEST_DATABASE_URL` names a server of your own, and `EQLS_TEST_WITHOUT_DATABASE=1` skips them.

## UI text

Every UI string is a [Paraglide](https://inlang.com/m/gerre34r/library-inlang-paraglideJs) message in `web/messages/en.json`, compiled to `web/src/lib/paraglide` by `npm run paraglide` (also run by `check`, `test` and the build).

## Running eqls locally

eqls needs Postgres and two environment variables:

| Variable | Default | Effect |
|---|---|---|
| `DATABASE_URL` | required | Postgres connection string; migrations run at startup |
| `EQLS_UPLOAD_KEY` | required | The key `eqld` sends with its uploads, as a bearer token; it opens nothing on the web page |
| `LISTEN_ADDR` | `0.0.0.0:8080` | Address the HTTP server binds |
| `WEB_DIST` | `web/build` | Directory of the built web UI |
| `RUST_LOG` | `info` | Log filter |
| `EQLS_DEVICE_HEADER` | unset | Request header in which your reverse proxy names the device; see [Who may change things](#who-may-change-things) |
| `EQLS_PAGE_DEVICES` | empty | Values of that header that may change layouts and read device logs, one per line; empty means nobody |
| `EQLS_PUBLIC_URL` | unset | The page's own address, such as `https://eql.example.org`; required with `EQLS_DEVICE_HEADER` |
| `EQLS_HMM_ENDPOINT` | unset | Feedback panel endpoint served to the UI; the panel is hidden when unset |

Besides serving, the binary has three one-shot subcommands that fill the item database:

```sh
eqls scrape [--limit N] [--page <title>]   # item pages from the fan wiki
eqls reparse                               # re-run the wiki parser over stored pages
eqls item-dump [--url <url>] [--file <path>]  # icon ids from the quarmdb SQL dump
```

### Who may change things

Everybody who reaches the server may look at characters, items and layouts. Changing layouts in the web UI and reading
device logs is only for devices that a reverse proxy has identified, by a client certificate for example: name its
header in `EQLS_DEVICE_HEADER` and the devices in `EQLS_PAGE_DEVICES`. Without them the web UI is read-only. The browser
never gets a password or token.

Write each device on its own line, exactly as the proxy sends it. Some proxies encode special characters, so `Zoé` may
arrive as `Zo%C3%A9`. A name with other than visible ASCII characters can't arrive at all, and eqls refuses to start
with one. The page has to be opened under `EQLS_PUBLIC_URL`; under any other address it is read-only.

Only turn this on if the proxy removes that header from what clients send. Whoever reaches eqls without going through
the proxy can make the header up, and then change layouts and read device logs. So let nothing else reach eqls
directly, except `eqld`.

`eqld` uploads with `EQLS_UPLOAD_KEY`. That key opens the uploads and the saving of a layout, for `[skin] export`, and
nothing else.

## README screenshots

`scripts/readme-demo.sh up` starts a throwaway Postgres in Docker on port 5410, builds and runs eqls on
port 5411, and seeds one fake character (items, inventory, events, harvests, fights and a layout).
`scripts/readme-screenshots.mjs` then writes `docs/assets/{profile,designer}-{light,dark}.png`:

```sh
scripts/readme-demo.sh up
NODE_PATH=/path/to/node_modules node scripts/readme-screenshots.mjs
scripts/readme-demo.sh down
```

`NODE_PATH` points at any install of `playwright` 1.63 with Chromium downloaded.
