# Autonomy Platform

Rust cloud orchestration and a React/shadcn operations console for a **local autonomous-vehicle simulator**.

- Default web URL: `http://127.0.0.1:5178`
- Default API URL: `http://127.0.0.1:8091`
- Independent MySQL port: `127.0.0.1:13316`

## Run

Requires Node 20.19+ (or a compatible Node 22+), pnpm 8+, Docker Compose and the pinned Rust toolchain. `cargo` must be on PATH; the local launcher also checks `~/.cargo/bin`.

```sh
pnpm install
pnpm start:local
```

The launcher starts this project's independent MySQL container and the API/web processes, chooses another API/web port when necessary, and prints the actual URL. Process metadata and logs are in `.local/process.json` and `.local/dev.log`.

```sh
pnpm stop:local
```

Stopping API/web preserves MySQL data. `docker compose stop` stops only this project's database. Avoid `docker compose down -v` unless you deliberately want to delete simulator records.

For foreground development:

```sh
pnpm dev
```

For separately managed terminals:

```sh
docker compose up -d --wait
cargo run -p autonomy-server
pnpm --filter @autonomy/web dev
```

`.env.example` documents configuration. Rust and the Node launcher read exported environment variables; they do not automatically load a `.env` file. Compose uses its normal `.env` behavior. Set `DATABASE_URL` if database credentials or ports change.

The checked-in database passwords are **local simulator-only defaults**, not production secrets. API and DB bind loopback. This application has no production login/RBAC and must not be exposed publicly.

## First Workflow

The initial persisted fixture has four explicitly simulated vehicles, one executing route and one pending route.

1. Start the simulation clock to receive the pending simulated ACK and move vehicles.
2. Select an executing vehicle and trigger simulated deviation; the old route revision stays active until the new revision is acknowledged.
3. Create an order for an idle vehicle, inspect its route in Navigation Sessions, and dispatch it.
4. After arrival, confirm fulfillment in Orders. Arrival alone never completes fulfillment.
5. Use Simulation & Audit to hold ACK or fail routing; use ODD to save and synchronize a new version.
6. In ODD, edit vertices or import a single-ring GeoJSON Polygon, inspect the live draft, save, then synchronize. Historical versions can be previewed and exported without publishing them.
7. If a not-yet-executing route belongs to an older ODD, use **重新规划** in the existing session. This creates a new planned revision, retires old pending tasks and leaves explicit dispatch/ACK as separate steps.
8. Preview imported routes in Map Integrations. Their geometry validation is tied to the ODD version at import, not automatically reassessed against later versions.

## Checks

```sh
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test
pnpm build
pnpm test:api
pnpm test:web
```

API/browser integration tests require the local services. Defaults are ports 8091/5178; override `API_TEST_URL` / `WEB_TEST_URL` if the launcher selected other ports. Integration tests change only local simulator records and restore clock/fault settings. Geometry tests restore the prior boundary/policy by creating and synchronizing another version; test orders, imported routes, ODD history and audit remain visible. Run API and browser tests sequentially on this shared simulator.

## API

- `GET /healthz`
- `GET /api/v1/snapshot`
- `GET /api/v1/events`: SSE revision notifications; clients refetch snapshots.
- `POST /api/v1/commands`: discriminated JSON command. Requires `X-Platform-Intent: local-simulator` and a 16–128-character `Idempotency-Key`. Reusing a key with different content is rejected.

Commands are defined in `server/src/application/contracts.rs` and mirrored in `web/src/lib/types.ts`. This MVP does not yet generate OpenAPI bindings.

Geometry writes use `save_odd` with `boundary`, `coordinate_system: "WGS84"` and `base_version`. Browser drafts always include the version they were based on; stale drafts are rejected. Omitting `boundary` preserves the latest geometry for legacy speed-only clients. `sync_odd` accepts an optional target `version`; the console supplies it. `refresh_route` accepts a `session_id` and never implicitly dispatches a new route.

Production/supplier capabilities are deliberately not claimed. See [implementation scope](docs/implementation-scope.md) for diagram mapping and remaining integration gates.

Completed checks and the tested local workflow are recorded in [validation](docs/validation.md).

## Architecture

The server is a DDD modular monolith: `domain` owns aggregate rules, `application` coordinates use cases and transaction ports, `infrastructure` supplies MySQL persistence, and `interfaces` exposes HTTP/SSE. The existing JSON workspace remains a compatibility read/storage projection, not a single domain aggregate. See [architecture](docs/architecture.md) for aggregate boundaries, transaction semantics and the remaining storage limitations.
