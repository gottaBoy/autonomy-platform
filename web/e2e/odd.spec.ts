import { test, expect, type APIRequestContext } from "@playwright/test";
import type { Command, Platform } from "../src/lib/types";
import { polygonFeature } from "../src/lib/geojson";

const api = process.env.API_TEST_URL || "http://127.0.0.1:8091";
async function snapshot(request: APIRequestContext): Promise<Platform> {
  return (await request.get(api + "/api/v1/snapshot")).json();
}
async function command(request: APIRequestContext, body: Command) {
  const response = await request.post(api + "/api/v1/commands", {
    headers: {
      "X-Platform-Intent": "local-simulator",
      "Idempotency-Key": crypto.randomUUID(),
    },
    data: body,
  });
  expect(response.ok(), await response.text()).toBeTruthy();
  return response.json();
}

test("ODD editor rejects self-intersection, saves geometry, syncs and recovers original session", async ({
  page,
  request,
}) => {
  test.setTimeout(60000);
  const previous = await snapshot(request);
  const odd = previous.odd_versions.at(-1)!;
  let sessionId: string | undefined;
  await command(request, { type: "set_simulation", running: false });
  await command(request, {
    type: "set_faults",
    hold_ack: false,
    fail_routing: false,
  });
  if (!odd.synced)
    await command(request, { type: "sync_odd", version: odd.version });
  try {
    const idle = previous.vehicles.find((v) => !v.session_id)!;
    expect(idle).toBeTruthy();
    const destination = previous.stations.find((s) => s.node !== idle.node)!;
    const created = await command(request, {
      type: "create_order",
      vehicle_id: idle.id,
      destination: destination.id,
      cargo: "ODD 恢复验收",
      priority: "normal",
    });
    sessionId = created.entity_id;
    await command(request, { type: "dispatch", session_id: sessionId! });
    await page.goto("/#odd");
    await page.getByRole("button", { name: "编辑围栏", exact: true }).click();
    const dialog = page.getByRole("dialog");
    await expect(
      dialog.getByRole("button", { name: "保存围栏版本", exact: true }),
    ).toBeInViewport();
    await expect(
      dialog.getByRole("heading", { name: "编辑 ODD 围栏" }),
    ).toBeVisible();
    await dialog
      .getByLabel("顶点 1 经度", { exact: true })
      .fill(String(odd.boundary[0][0] - 0.00001));
    await dialog.getByRole("button", { name: "恢复草稿", exact: true }).click();
    await expect(dialog.getByLabel("顶点 1 经度", { exact: true })).toHaveValue(
      String(odd.boundary[0][0]),
    );
    await dialog.getByRole("button", { name: "GeoJSON", exact: true }).click();
    const invalid = {
      type: "Polygon",
      coordinates: [
        [
          [111.839, 21.694],
          [111.848, 21.7],
          [111.839, 21.7],
          [111.848, 21.694],
          [111.839, 21.694],
        ],
      ],
    };
    await dialog
      .getByLabel("GeoJSON Polygon", { exact: true })
      .fill(JSON.stringify(invalid));
    await dialog
      .getByRole("button", { name: "保存围栏版本", exact: true })
      .click();
    await expect(dialog.getByRole("alert")).toContainText("自相交");
    expect((await snapshot(request)).odd_versions.at(-1)!.version).toBe(
      odd.version,
    );
    const edited = odd.boundary.map((p) => [...p] as [number, number]);
    edited[1][0] += 0.00005;
    edited[2][0] += 0.00005;
    await dialog.getByLabel("导入围栏文件").setInputFiles({
      name: "edited-odd.geojson",
      mimeType: "application/geo+json",
      buffer: Buffer.from(JSON.stringify(polygonFeature(edited))),
    });
    await expect(
      dialog.getByText("edited-odd.geojson", { exact: true }),
    ).toBeVisible();
    await dialog
      .getByRole("button", { name: "保存围栏版本", exact: true })
      .click();
    await expect(dialog).toBeHidden();
    await expect
      .poll(async () => (await snapshot(request)).odd_versions.at(-1)!.version)
      .toBe(odd.version + 1);
    const persistedBoundary = (await snapshot(request)).odd_versions.at(
      -1,
    )!.boundary;
    expect(persistedBoundary).toHaveLength(edited.length);
    edited.forEach((p, i) =>
      p.forEach((n, axis) =>
        expect(persistedBoundary[i][axis]).toBeCloseTo(n, 10),
      ),
    );
    await page
      .getByRole("button", { name: `预览 ODD v${odd.version}`, exact: true })
      .click();
    await expect(page.locator(".odd-preview-bar")).toContainText(
      `v${odd.version}`,
    );
    await expect(page.locator(".map-top-label")).toContainText(
      `ODD v${odd.version}`,
    );
    await page.getByRole("button", { name: "查看最新", exact: true }).click();
    await page
      .getByRole("button", { name: "同步当前版本", exact: true })
      .click();
    await expect
      .poll(async () => (await snapshot(request)).odd_versions.at(-1)!.synced)
      .toBe(true);
    await page.getByRole("link", { name: "导航会话", exact: true }).click();
    await page
      .getByRole("button", {
        name: `查看会话 ${sessionId!.slice(-8).toUpperCase()}`,
      })
      .click();
    await expect(
      page
        .locator(".session-detail")
        .getByRole("button", { name: "重新规划", exact: true }),
    ).toBeEnabled();
    await page.getByRole("button", { name: "重新规划", exact: true }).click();
    await expect
      .poll(
        async () =>
          (await snapshot(request)).sessions.find((s) => s.id === sessionId)!
            .routes.length,
      )
      .toBe(2);
    const refreshed = await snapshot(request);
    const session = refreshed.sessions.find((s) => s.id === sessionId)!;
    expect(session.active_revision).toBeNull();
    expect(session.pending_revision).toBeNull();
    expect(session.routes.at(-1)!.odd_version).toBe(odd.version + 1);
    expect(refreshed.tasks.find((t) => t.session_id === sessionId)!.state).toBe(
      "superseded",
    );
    await page.getByRole("button", { name: "下发路线", exact: true }).click();
    await expect
      .poll(
        async () =>
          (await snapshot(request)).sessions.find((s) => s.id === sessionId)!
            .pending_revision,
      )
      .toBe(2);
    expect(
      await page.evaluate(
        () => document.documentElement.scrollWidth <= innerWidth,
      ),
    ).toBeTruthy();
  } finally {
    const current = await snapshot(request);
    const order = current.orders.find((o) => o.session_id === sessionId);
    if (
      order &&
      current.sessions.find((s) => s.id === sessionId)?.active_revision === null
    ) {
      await command(request, { type: "cancel_order", order_id: order.id });
    }
    const latest = (await snapshot(request)).odd_versions.at(-1)!;
    if (latest.version !== odd.version) {
      await command(request, {
        type: "save_odd",
        speed_limit: odd.speed_limit,
        boundary: odd.boundary,
        coordinate_system: "WGS84",
        base_version: latest.version,
      });
      await command(request, { type: "sync_odd", version: latest.version + 1 });
    }
    await command(request, {
      type: "set_faults",
      hold_ack: previous.hold_ack,
      fail_routing: previous.fail_routing,
    });
    await command(request, {
      type: "set_simulation",
      running: previous.running,
    });
  }
});

test("mobile ODD draft handles concurrent version changes without overwriting", async ({
  page,
  request,
}) => {
  const before = await snapshot(request);
  const odd = before.odd_versions.at(-1)!;
  try {
    await page.setViewportSize({ width: 390, height: 844 });
    await page.goto("/#odd");
    await page.getByRole("button", { name: "编辑围栏", exact: true }).click();
    const dialog = page.getByRole("dialog");
    await expect(
      dialog.getByRole("button", { name: "保存围栏版本", exact: true }),
    ).toBeInViewport();
    await dialog
      .getByLabel("顶点 1 经度", { exact: true })
      .fill(String(odd.boundary[0][0] - 0.00001));
    await command(request, {
      type: "save_odd",
      speed_limit: odd.speed_limit,
      base_version: odd.version,
    });
    await expect(dialog.getByRole("alert")).toContainText("已更新");
    await expect(
      dialog.getByRole("button", { name: "保存围栏版本", exact: true }),
    ).toBeDisabled();
    await expect(dialog.getByLabel("顶点 1 经度", { exact: true })).toHaveValue(
      String(odd.boundary[0][0] - 0.00001),
    );
    await dialog
      .getByRole("button", { name: "加载最新版本", exact: true })
      .click();
    await expect(dialog.getByLabel("顶点 1 经度", { exact: true })).toHaveValue(
      String(odd.boundary[0][0]),
    );
    await expect(
      dialog.getByRole("button", { name: "保存围栏版本", exact: true }),
    ).toBeEnabled();
    expect(
      await dialog.evaluate((el) => el.scrollWidth <= el.clientWidth),
    ).toBeTruthy();
    await dialog.getByRole("button", { name: "取消", exact: true }).click();
  } finally {
    const latest = (await snapshot(request)).odd_versions.at(-1)!;
    if (!latest.synced)
      await command(request, { type: "sync_odd", version: latest.version });
  }
});
