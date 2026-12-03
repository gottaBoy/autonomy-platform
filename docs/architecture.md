# DDD Modular Monolith

Status: implemented first-stage refactor, 2026-12-02.

## Decisions

Keep Axum, SQLx and the existing wire/storage shapes. Introduce explicit aggregate behavior, application services and persistence ports without introducing event sourcing, a message broker, separate services or a data migration.

This is a gradual DDD implementation for a local simulator. Logical domain boundaries are not yet independent database/transaction boundaries. The workspace JSON remains a compatibility storage envelope and read projection, not a newly declared "Platform aggregate."

## Source Layout

```text
server/src/
  main.rs                       # composition, config, simulation clock, server
  interfaces/
    http.rs                     # Axum DTO parsing, origin checks, status codes, SSE
  application/
    contracts.rs                # existing command/result wire contracts
    ports.rs                    # WorkspaceRepository, UnitOfWork, typed errors
    service.rs                  # command transaction, receipt, revision, commit
    workflows.rs                # cross-aggregate command and simulation use cases
    snapshot.rs                 # compatibility read/storage projection and validation
    tests.rs                    # retained scenario regressions
    memory_tests.rs             # in-memory transaction/HTTP tests
  domain/
    orders.rs                   # fulfillment state transitions
    navigation.rs               # session, route revisions and delivery tasks
    odd.rs                      # ODD version, boundary and speed-limit values
    fleet.rs                    # vehicle reservation and observations
    mapping.rs                  # imported-route validation/evidence
    events.rs                   # typed events and compatibility audit representation
    geometry.rs                 # pure geometry/local-graph calculations
    shared.rs                   # domain errors and shared primitive helpers
    tests.rs                    # aggregate tests without repositories
  infrastructure/
    mysql.rs                    # SQLx repository and transaction implementation
    seed.rs                     # explicit local simulator fixture only
```

## Dependency Direction

- Domain modules do not import Axum, SQLx, Tokio, application code, environment variables, files or infrastructure.
- Application code depends on domain behavior and declares the repository/transaction ports.
- The HTTP adapter is generic over the repository port and cannot bypass the application service.
- MySQL implements application ports. It does not invoke domain workflows.
- `main.rs` wires concrete adapters into the generic application service and HTTP router.
- Architecture tests check these source dependency constraints. Test-only scenario fixtures may import the local seed.

Serde remains on the domain records for backward-compatible snapshot serialization. ID/time helpers still use UUID/Chrono; fully injected clocks and IDs are not part of this refactor.

## Domain Boundaries

### Order Fulfillment

`Order` owns planned/executing/arrived/completed/cancelled transitions. Arrival and fulfillment remain separate. Completion is only legal after arrival. Navigation activity must permit cancellation before an order can be cancelled.

`Vehicle` owns the single navigation reservation. Only the owning session may start or release it. The application use case coordinates vehicle reservation, order creation and navigation-session creation in one transaction.

### Navigation

`Session` owns route history, consecutive revisions, pending/active version selection, cancellation and simulated progress.

ACK must match the current pending version. Duplicate/old ACKs are rejected; queuing an already active revision is rejected. Refreshing a not-yet-executing plan does not dispatch it. Deviation retains the old active version until confirmation.

`RoutePlan` is a versioned route artifact. `DeliveryTask` is a navigation-owned delivery entity, not an independently deployable service or a general message bus. It preserves its existing serialized top-level location for compatibility.

### ODD

`OddVersion` owns immutable revision creation and version-targeted confirmation. `OddBoundary` and `SpeedLimit` are validated values used by creation/revision. Input errors cannot publish a partial version.

The local graph and complete-line containment remain pure functions. New planning and ACK validation use the latest confirmed ODD; active navigation retains the ODD version pinned to its route.

### Map Imports

Imported routes retain their source, geometry and ODD evidence. Validation is not road-network matching, SDK compatibility or driving-safety certification. This module does not claim that Baidu is integrated.

## Command Transaction

1. The HTTP adapter validates request metadata and deserializes the existing command.
2. `PlatformService` computes the unchanged canonical command hash.
3. `WorkspaceRepository.begin()` obtains a unit of work with an isolated, locked state.
4. The application checks persisted cross-aggregate invariants and looks up the receipt.
5. A matching receipt returns read-only replay. A different payload with the same key returns a typed conflict.
6. The workflow coordinates aggregate methods and records resulting domain events.
7. The application increments the revision and validates the resulting envelope.
8. State, delivery tasks, audit projection and idempotency receipt commit together.
9. Only a successful commit results in an SSE revision notification.

The MySQL unit of work uses the existing `platform_state.id=1 FOR UPDATE` lock. Dropping an uncommitted SQLx transaction rolls it back. Memory tests implement the same port with staged state and injected commit/receipt failures.

Simulation ticks use the same unit-of-work boundary. A paused clock returns without writing a snapshot. Failed aggregate rules, missing references, failed receipts or failed commits never persist partial updates.

## Domain Events

Order fulfillment/cancellation, route acknowledgment and ODD confirmation produce typed events. Arrival is coordinated across navigation, fleet and fulfillment and produces an arrival event. Diagnostics use typed event kinds/levels.

Events are projected into the existing audit array inside the command transaction. They are **not** an event store or externally published integration events, and the application cannot rebuild its business state from that capped audit history. No exactly-once distributed delivery is claimed.

## Compatibility

- Existing REST paths, command discriminators, snapshot fields, SSE event name and frontend contracts remain unchanged.
- Existing JSON tables and data are read without schema changes or reset.
- Optional command fields retain their serialization rules so historical idempotency hashes remain valid.
- Typed application errors map domain/idempotency conflicts to HTTP 409 and infrastructure/invalid-snapshot errors to 503. Error envelopes remain JSON.
- Deserialized state is checked before use. An inconsistent persisted workspace is reported, not silently replaced by fixtures.

## Remaining Storage Work

The current repository deliberately remains workspace-scoped and serializes writes. This limits concurrency and requires loading the JSON document. It is not an independent repository per domain aggregate.

A future storage change must separately design schema migration, aggregate versions, vehicle-reservation uniqueness, per-entity repository ports and an outbox before removing the shared transaction. That work must preserve cancellation, ACK ordering, reservation and audit/idempotency atomicity; splitting files alone does not solve it.

Production authentication/RBAC, external SDK adapters and real-vehicle protocols remain outside this refactor.
