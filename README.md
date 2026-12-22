# UpGuardian

UpGuardian is a small uptime monitor. Signed-in users register **sites** (a
domain) and **pages** (a path on that domain); a background cron enqueues a
checkin for every page each minute, and each checkin records the HTTP status,
outcome (`success` / `failure` / `error`) and response time. Site and page views
show success rate, average response time and response-time graphs.

Built with [axum](https://github.com/tokio-rs/axum), [maud](https://maud.lambda.xyz/)
templates, Postgres via [sqlx](https://github.com/launchbadge/sqlx), and
[`cja`](https://github.com/coreyja/cja) for the job queue, cron, cookies and tracing setup.

## Layout

| Path | Purpose |
| --- | --- |
| `src/main.rs` | Starts the HTTP server (port 3001), the job worker and the cron worker |
| `src/routes/` | HTTP handlers (`/`, `/login`, `/my/sites/...`) |
| `src/jobs/` | Background jobs (`CreateCheckin`, `BulkEnqueueCheckins`, `Hello`) |
| `src/cron.rs` | Cron schedule for recurring jobs |
| `src/session.rs` | Cookie-backed database sessions |
| `migrations/` | sqlx migrations, run automatically on startup |
| `.sqlx/` | Offline query metadata for `SQLX_OFFLINE=true` builds |
| `frontend/` | TypeScript bundled by `bun` from `build.rs` into `public/frontend/` |
| `e2e/` | Playwright end-to-end tests |

## Configuration

| Variable | Required | Notes |
| --- | --- | --- |
| `DATABASE_URL` | yes | Postgres connection string; migrations run on boot |
| `FONT_AWESOME_KIT_ID` | yes | Font Awesome kit used by the templates |
| `AUTH_PRIVATE_KEY` | for login | RSA PEM used to sign the login claim sent to the IdP |
| `COREYJA_IDP_URL` | no | Identity provider base URL, defaults to `https://coreyja.com` |
| `COOKIE_KEY` | no | Base64-encoded cookie key material; a random key is generated if unset (sessions won't survive restarts) |

## Development

The Tailwind stylesheet is embedded at compile time from `target/tailwind.css`,
so generate it before building:

```sh
tailwindcss -i src/tailwind.css -o target/tailwind.css
cargo run
```

The `Procfile` runs both (`cargo watch -x run` plus Tailwind in watch mode).
`bun` is optional locally; without it `build.rs` skips the frontend bundle.

CI (`.github/workflows/ci.yml`) runs:

```sh
cargo fmt --all -- --check
SQLX_OFFLINE=true cargo clippy --all-targets --all-features -- -D warnings
```

plus the Playwright suite in `e2e/` against a build with `--features e2e-testing`,
which adds test-only login/reset routes. Unit and property tests run with
`SQLX_OFFLINE=true cargo test`.

After changing any `sqlx::query!` macro, regenerate `.sqlx/` with
`cargo sqlx prepare` against a development database.

## Deployment

Pushes to `main` deploy to Fly.io (`fly.toml`, `Dockerfile`).
