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

`.githooks/pre-commit` checks formatting and lint of staged files, `.githooks/pre-push` runs clippy, the tests and `svelte-check`. CI runs:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
(cd web && npm ci && npm run check && npm test && npm run build)
vendor/eql-log-reader/apply.sh /tmp/eql-log-reader
```

## UI text

Every UI string is a [Paraglide](https://inlang.com/m/gerre34r/library-inlang-paraglideJs) message in `web/messages/en.json`, compiled to `web/src/lib/paraglide` by `npm run paraglide` (also run by `check`, `test` and the build).

## Running eqls locally

eqls needs Postgres and two environment variables:

| Variable | Default | Effect |
|---|---|---|
| `DATABASE_URL` | required | Postgres connection string; migrations run at startup |
| `EQLS_MACHINE_TOKEN` | required | Bearer token every write (and the device log reads) must carry |
| `LISTEN_ADDR` | `0.0.0.0:8080` | Address the HTTP server binds |
| `WEB_DIST` | `web/build` | Directory of the built web UI |
| `RUST_LOG` | `info` | Log filter |
| `EQLS_DEVICE_HEADER` | unset | Request header in which your reverse proxy names the device; see [Without the token in the browser](#without-the-token-in-the-browser) |
| `EQLS_PAGE_DEVICES` | empty | Values of that header that may use the page without the token, one per line; empty means nobody |
| `EQLS_PUBLIC_URL` | unset | The page's own address, such as `https://eql.example.org`; required with `EQLS_DEVICE_HEADER` |
| `EQLS_HMM_ENDPOINT` | unset | Feedback panel endpoint served to the UI; the panel is hidden when unset |

Besides serving, the binary has three one-shot subcommands that fill the item database:

```sh
eqls scrape [--limit N] [--page <title>]   # item pages from the fan wiki
eqls reparse                               # re-run the wiki parser over stored pages
eqls item-dump [--url <url>] [--file <path>]  # icon ids from the quarmdb SQL dump
```

### Without the token in the browser

Saving layouts and reading device logs in the web UI needs the machine token, which the browser then stores. If a
reverse proxy already proves which device is calling (a client certificate, for example), eqls can trust it instead:
name its header in `EQLS_DEVICE_HEADER` and the allowed devices in `EQLS_PAGE_DEVICES`. The token field disappears on
those devices and a stored token is deleted. Uploads from `eqld` always need the token.

Write each device on its own line, exactly as the proxy sends it. Some proxies encode special characters, so `Zoé` may
arrive as `Zo%C3%A9`. A name with other than visible ASCII characters can't arrive at all, and eqls refuses to start
with one. The page has to be opened under `EQLS_PUBLIC_URL`; under any other address it still asks for the token.

Only turn this on if the proxy removes that header from what clients send. Whoever reaches eqls without going through
the proxy can make the header up, and then change layouts and read device logs. So let nothing else reach eqls
directly, except programs you trust with the token anyway, such as `eqld`.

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
