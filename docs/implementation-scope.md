# Implementation Scope

Updated: 2026-12-02

The project is an independent local simulation MVP of the supplied OEM cloud / autonomous-driving integration diagram. It is located at `autodrive/autonomy-platform`, not under `.github/apps`.

## Implemented

- Rust / Axum / Tokio API with a locally simulated vehicle fleet.
- DDD module boundaries with rich order/session/ODD/vehicle behavior, typed domain events and application errors; HTTP and SQLx are isolated behind application ports.
- Repository/UnitOfWork application service with atomic state/audit/task/receipt commit and validation of rehydrated cross-aggregate references.
- React / TypeScript / Vite console using adapted shadcn/ui components, Radix primitives, Tailwind CSS and Lucide.
- Local MapLibre scene with synthetic buildings, road graph, ODD boundary, routes, pending route revisions and moving vehicles. No external tiles, credentials or existing preview services.
- Shortest-path planning on a synthetic graph via petgraph; whole-segment ODD containment and polygon validity via geo.
- Order creation, single active vehicle reservation, dispatch, simulated ACK, navigation progress, deviation/replanning, arrival and separate fulfillment confirmation.
- Versioned ODD geometry and policy with explicit simulator sync; outdated pending ACKs are blocked.
- ODD vertex editor, GeoJSON Polygon file/paste import, live draft map, historical version preview/export, and draft conflict protection.
- Regenerating a not-yet-executing route in the original session; superseded tasks cannot later activate an old route. Failed regeneration preserves the existing plan and tasks.
- Active routes use their pinned ODD speed policy. Deviation plans retain the current simulated position as their first geometry point.
- Imported-route map preview with the ODD version recorded at import; legacy imports show an unknown historical ODD rather than assuming the latest version.
- Persistent delivery tasks, commands and audit events, with row-lock serialization and transactional idempotency receipts.
- Replay-safe mutation requests, API-origin protection, bounded input, import validation, SSE invalidation with polling fallback.
- Order, session, policy, provider, scenario and audit views. Export of route artifacts, orders, ODD and audit JSON.

## Explicit Limitations

- **Simulation only.** `PLATFORM_MODE` values other than `simulation` prevent API startup. The API listens only on loopback.
- This MVP has a local simulator operator, not production authentication/RBAC. There are no real vehicle credentials or real control commands.
- Baidu cloud and SDK adapters are not connected. SIM references are not valid Baidu SessionIDs or mrsl. SDK LD/Lite, route semantics, coordinate conversion and cross-provider matching are not implemented.
- Imported GeoJSON receives geometric validation only, not road-network or driving-safety approval.
- ODD editing supports a single closed WGS84 polygon with 3–256 vertices inside the simulator envelope (longitude 111.835–111.853, latitude 21.690–21.704). Holes, MultiPolygon, coordinate conversion and production ODD certification are not supported. Editing is through numeric vertices or GeoJSON, not on-map drag handles.
- ODD publication does not retroactively replace an active route. Existing routes retain their confirmed version; the latest synchronized ODD is required for new planning, regeneration and ACK activation.
- A MySQL JSON workspace snapshot is deliberately retained as a compatibility storage/read projection, not a domain aggregate. Commands, pending tasks, orders and audit are committed together. Aggregate rules and repository ports now exist, but storage is still workspace-scoped; there is not yet a normalized per-entity schema, general outbox infrastructure or horizontally scalable dispatcher.
- The browser SSE stream is an invalidation channel. Reconnect requests fetch the current snapshot, not a full durable SSE event replay.
- Simulated ACK delay advances with the simulation clock. Holding ACK is a fault-injection scenario; real delivery TTL, lease and reconciliation contracts are deferred.
- The simulator runs at 8x travel time. It pauses vehicle movement during replanning and does not model physics or send safety/actuation commands.
- There is no attachment to ZIOT, WDS, Mesh, TCP, existing remote-control code, production services or the earlier 9100/4201/4182 previews.

## Diagram Mapping

1. Orders and separate OEM fulfillment state: implemented.
2. ODD and routing: editable/versioned boundaries, boundary-aware graph planning and simulated provider sync.
3. Session and route delivery: durable local tasks and versioned references.
4. Navigation SDK: simulated ACK and feedback only.
5. Position / LD / Lite: simulated positions; no SDK map-element semantics.
6. Deviation: explicit operator-triggered simulator event.
7. Replanning: alternate graph link, version history, activation after ACK.
8. Other-provider route: GeoJSON LineString import with explicit WGS84, whole-segment containment, recorded ODD version and map preview.
9. Cross-source match: not connected; UI states this explicitly.

## Next Integration Gate

Confirm shadcn/ui versus Meta Astryx, then obtain the provider's signed documentation/license, supported SDK platform and ABI, SessionID/mrsl lifecycle, actual coordinate systems and vehicle event/command contract before implementing real adapters.
