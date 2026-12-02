import { test } from "node:test";
import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";

const base = process.env.API_TEST_URL || "http://127.0.0.1:8091";
if (!["localhost", "127.0.0.1"].includes(new URL(base).hostname))
  throw new Error("Tests only target loopback");
const snapshot = () =>
  fetch(base + "/api/v1/snapshot").then((r) => {
    assert.equal(r.status, 200);
    return r.json();
  });
async function command(body, key = randomUUID(), extra = {}) {
  const response = await fetch(base + "/api/v1/commands", {
    method: "POST",
    headers: {
      "Content-Type": "application/json",
      "X-Platform-Intent": "local-simulator",
      "Idempotency-Key": key,
      ...extra,
    },
    body: JSON.stringify(body),
  });
  return { status: response.status, body: await response.json() };
}

test("local simulator API: persistence, validation, idempotency and version safety", async (t) => {
  const before = await snapshot();
  assert.equal(before.mode, "simulation");
  assert.equal(before.vehicles.length, 4);
  await command({ type: "set_simulation", running: false });
  await command({ type: "set_faults", hold_ack: false, fail_routing: false });
  try {
    await t.test("write origin and intent checks", async () => {
      const bad = await command(
        { type: "set_simulation", running: false },
        randomUUID(),
        { Origin: "https://untrusted.example" },
      );
      assert.equal(bad.status, 403);
      const missing = await fetch(base + "/api/v1/commands", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ type: "sync_odd" }),
      });
      assert.equal(missing.status, 403);
    });
    await t.test("idempotent replay and conflicting payload", async () => {
      const key = randomUUID();
      const first = await command(
        { type: "set_simulation", running: false },
        key,
      );
      const again = await command(
        { type: "set_simulation", running: false },
        key,
      );
      assert.equal(first.status, 200);
      assert.equal(again.status, 200);
      assert.equal(again.body.replayed, true);
      assert.equal(first.body.revision, again.body.revision);
      const conflict = await command(
        { type: "set_simulation", running: true },
        key,
      );
      assert.equal(conflict.status, 409);
    });
    await t.test("parallel retries produce one committed event", async () => {
      const key = randomUUID();
      const results = await Promise.all(
        Array.from({ length: 8 }, () =>
          command(
            { type: "set_faults", hold_ack: true, fail_routing: false },
            key,
          ),
        ),
      );
      assert.ok(results.every((r) => r.status === 200));
      assert.equal(results.filter((r) => !r.body.replayed).length, 1);
      assert.equal(new Set(results.map((r) => r.body.revision)).size, 1);
      await command({
        type: "set_faults",
        hold_ack: false,
        fail_routing: false,
      });
    });
    await t.test("malformed and unknown fields rejected", async () => {
      const bad = await command({ type: "save_odd", speed_limit: 100 });
      assert.equal(bad.status, 409);
      const unknown = await command({
        type: "set_simulation",
        running: false,
        untrusted: true,
      });
      assert.equal(unknown.status, 422);
    });
    await t.test("unknown CRS and outside geometry never import", async () => {
      const unknown = await command({
        type: "import_route",
        name: "test",
        coordinate_system: "GCJ02",
        coordinates: [
          [111.839, 21.6942],
          [111.842, 21.6942],
        ],
      });
      assert.equal(unknown.status, 409);
      const outside = await command({
        type: "import_route",
        name: "test",
        coordinate_system: "WGS84",
        coordinates: [
          [0, 0],
          [1, 1],
        ],
      });
      assert.equal(outside.status, 409);
    });
    await t.test(
      "ODD geometry rejects invalid rings and stale base versions without mutation",
      async () => {
        const current = await snapshot();
        const odd = current.odd_versions.at(-1);
        const selfIntersecting = [
          [111.839, 21.694],
          [111.848, 21.7],
          [111.839, 21.7],
          [111.848, 21.694],
          [111.839, 21.694],
        ];
        for (const payload of [
          {
            boundary: selfIntersecting,
            coordinate_system: "WGS84",
            base_version: odd.version,
          },
          {
            boundary: odd.boundary,
            coordinate_system: "GCJ02",
            base_version: odd.version,
          },
          {
            boundary: odd.boundary,
            coordinate_system: "WGS84",
            base_version: odd.version - 1,
          },
          {
            boundary: odd.boundary.slice(0, -1),
            coordinate_system: "WGS84",
            base_version: odd.version,
          },
        ]) {
          assert.equal(
            (
              await command({
                type: "save_odd",
                speed_limit: odd.speed_limit,
                ...payload,
              })
            ).status,
            409,
          );
        }
        assert.deepEqual((await snapshot()).odd_versions, current.odd_versions);
        assert.equal(
          (await command({ type: "sync_odd", version: odd.version - 1 }))
            .status,
          409,
        );
      },
    );
    await t.test(
      "single-vehicle reservation and duplicate dispatch",
      async () => {
        const current = await snapshot();
        const idle = current.vehicles.find((v) => !v.session_id);
        assert.ok(idle, "At least one idle simulator vehicle is required");
        const station = current.stations.find((s) => s.node !== idle.node);
        if (!current.odd_versions.at(-1).synced)
          await command({ type: "sync_odd" });
        const create = {
          type: "create_order",
          vehicle_id: idle.id,
          destination: station.id,
          cargo: "API test cargo",
          priority: "normal",
        };
        const key = randomUUID();
        const first = await command(create, key);
        assert.equal(first.status, 200);
        assert.equal((await command(create, key)).body.replayed, true);
        assert.equal((await command(create)).status, 409);
        const session_id = first.body.entity_id;
        try {
          assert.equal(
            (await command({ type: "dispatch", session_id })).status,
            200,
          );
          assert.equal(
            (await command({ type: "dispatch", session_id })).status,
            409,
          );
          const state = await snapshot();
          const session = state.sessions.find((s) => s.id === session_id);
          assert.equal(session.active_revision, null);
          assert.equal(session.pending_revision, 1);
          assert.equal(
            state.tasks.filter((t) => t.session_id === session_id).length,
            1,
          );
        } finally {
          const state = await snapshot();
          const order = state.orders.find((o) => o.session_id === session_id);
          if (order)
            assert.equal(
              (await command({ type: "cancel_order", order_id: order.id }))
                .status,
              200,
            );
        }
      },
    );
  } finally {
    await command({
      type: "set_faults",
      hold_ack: before.hold_ack,
      fail_routing: before.fail_routing,
    });
    await command({ type: "set_simulation", running: before.running });
  }
});
