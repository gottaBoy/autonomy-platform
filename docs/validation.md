# Local Validation

Date: 2026-12-02

Target: the independent `autodrive/autonomy-platform` repository, with its own MySQL Compose service. No production, ZIOT, WDS, Mesh or real-vehicle endpoint was used.

## Results

- `cargo fmt --all --check`: passed.
- `cargo clippy --all-targets -- -D warnings`: passed.
- `cargo test`: 20 domain/geometry/compatibility tests passed.
- `pnpm build`: TypeScript and production build passed. MapLibre is loaded separately; Vite reports the expected large map-engine chunk warning.
- `pnpm test:api`: all 7 integration scenarios passed against MySQL (8 TAP entries including the parent test).
- `pnpm test:web`: all 8 Playwright checks passed (2 GeoJSON parser checks and 6 Chromium workflows).
- Restart: stopping and starting API/web preserved the entire paused MySQL snapshot byte-for-byte after JSON serialization. A previously submitted idempotency key still returned its original receipt after restart.
- The expanded ODD history, imported-route version metadata and a pending route task also survived the restart; the task remained unacknowledged until normal simulation processing, and replaying its dispatch receipt did not enqueue another task.
- Live-mode guard: launching with `PLATFORM_MODE=live` exited with an explicit refusal before serving requests.

## Tested Behaviors

- Origin and local-intent restrictions.
- Idempotent replay, payload mismatch, and eight simultaneous retries producing a single committed result.
- Invalid fields, invalid policy limits, unknown coordinates and out-of-ODD imports.
- Single active vehicle reservation and duplicate dispatch rejection.
- Current route remains active until the pending revision is acknowledged.
- Stale ODD versions prevent pending route activation.
- Routing failure does not replace an active route.
- Arrival does not mark the order fulfilled.
- Order creation, dispatch, cancellation, GeoJSON rejection and successful geometric import through the UI.
- Full simulated workflow: dispatch -> held ACK -> execution -> deviation -> pending v2 -> ACK -> v2 execution -> arrival -> explicit fulfillment.
- All six pages remain accessible on a 390px viewport.
- API failure is shown explicitly, without fixture fallback.
- Browser workflow made no external HTTP requests.
- ODD vertex editing, draft reset, GeoJSON file import, self-intersection rejection and historical boundary preview.
- Optimistic draft versions: a concurrent publish does not discard local input or overwrite the newer version; reloading the latest base is explicit.
- Closed, nondegenerate, bounded WGS84 polygons; holes, MultiPolygon, legacy CRS declarations and invalid coordinates are rejected.
- Whole-line containment: routes with individually valid vertices but segments crossing a concave ODD are rejected; the graph can find a valid detour inside the boundary.
- Regenerating a pending route preserves the original session/order, retires old tasks and requires a separate dispatch.
- Failed regeneration leaves the previous route and pending tasks intact.
- Existing active routes keep their confirmed ODD speed policy rather than silently adopting an unsynchronized latest policy.
- Import version evidence is retained; legacy imports without ODD evidence remain explicitly unknown.
- Legacy speed-only ODD and sync command serialization remains byte-identical for existing idempotency payload hashes.

## Visual Checks

Playwright screenshots and direct canvas-PNG pixel checks were completed at:

- Desktop: 1440 x 1000.
- Mobile: 390 x 844.
- Wide desktop: 2160 x 1100.

All three had nonblank maps and no document-level horizontal overflow. The tested canvas screenshots contained hundreds of distinct sampled RGB colors rather than a blank background. The map view was fitted to the synthetic ODD and included the vehicle positions and route layers.

The ODD editor was also checked at all three sizes for a nonblank draft map, no dialog/document horizontal overflow and no browser runtime errors. Its action bar remains visible while the long editor content scrolls on mobile. Imported routes have a separate map preview; they are not labeled as provider-matched navigation routes.

Screenshots are generated under `.local/` and deliberately excluded from Git. Browser failure traces, if any, are in `web/test-results/` and are also ignored.

## Remaining Gates

These checks validate a local simulator, not road safety, production authentication, supplier SDK compatibility, actual map matching or live vehicle behavior. See `implementation-scope.md` before adding a real integration.
