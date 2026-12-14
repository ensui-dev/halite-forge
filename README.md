# Halite Forge

Git hosting for the Halite suite: repositories over SSH and HTTPS, code browsing, pull requests
with reviews and checks, releases, signed webhooks, a mirror to other Git hosts, CI with runners
from the major Git hosts, and a package registry.

Part of [Halite](https://github.com/ensui-dev/docs-halite) (MIT). The requirements, design and
roadmap live in docs-halite under `forge/`.

Work has just started: so far the server reads its configuration, connects to its database,
serves its health check at `/healthz`, and reports its compatibility with other Git hosts at
`/api/forge/v1/compatibility`, measured from what it actually serves (D147; see
`crates/halite-forge/src/compat.rs`). Forge's own API will be at `/api/forge/v1`, described by
`web/lib/api/openapi.json`, and the Gitea-compatible API at `/api/v1` (decision D135).

## Build and check

```sh
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo deny --locked check advisories bans licenses sources
```

Rust 1.100.1 (pinned in `rust-toolchain.toml`). The shared crates come from
[halite-common](https://github.com/ensui-dev/halite-common). The tests start their own
throwaway PostgreSQL (`halite_db::testing`).

## Run locally

```sh
cat > /tmp/halite-forge.toml <<'TOML'
database_url = "postgres:///halite_forge?host=/tmp"
[web]
listen = "127.0.0.1:8082"
public_url = "http://localhost:8082"
TOML
cargo run -p halite-forge -- serve --config /tmp/halite-forge.toml
```

## AI usage

Halite is built with AI assistance, and every change is reviewed by a person before it is merged. See [AI_USAGE.md](AI_USAGE.md).
