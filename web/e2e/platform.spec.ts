import { test, expect, type APIRequestContext } from "@playwright/test";
import { PNG } from "pngjs";

const api = process.env.API_TEST_URL || "http://127.0.0.1:8091";
async function command(request: APIRequestContext, body: object) {
  const response = await request.post(api + "/api/v1/commands", {
    headers: {
      "X-Platform-Intent": "local-simulator",
      "Idempotency-Key": crypto.randomUUID(),
    },
    data: body,
  });
  expect(response.ok()).toBeTruthy();
  return response.json();
}
test.describe.configure({ mode: "serial" });

test("desktop map, navigation, order form, dispatch and cancel", async ({
  page,
  request,
}) => {
  const previous = await (await request.get(api + "/api/v1/snapshot")).json();
  await command(request, { type: "set_simulation", running: false });
  await command(request, {
    type: "set_faults",
    hold_ack: false,
    fail_routing: false,
  });
  if (!previous.odd_versions.at(-1).synced)
    await command(request, { type: "sync_odd" });
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  const external: string[] = [];
  page.on("request", (request) => {
    const url = new URL(request.url());
    if (
      ["http:", "https:"].includes(url.protocol) &&
      !url.hostname.match(/^(127\.0\.0\.1|localhost)$/)
    )
      external.push(request.url());
  });
  let orderId: string | undefined;
  try {
    await page.goto("/");
    await expect(
      page.getByRole("heading", { name: "运营工作台", exact: true }),
    ).toBeVisible();
    await expect(page.locator(".maplibregl-canvas")).toBeVisible();
    await expect(page.locator(".map-error")).toHaveCount(0);
    await expect
      .poll(async () => {
        const image = PNG.sync.read(
          await page.locator(".maplibregl-canvas").screenshot(),
        );
        const colors = new Set<string>();
        for (let i = 0; i < image.data.length; i += 32)
          colors.add(image.data.subarray(i, i + 3).toString("hex"));
        return colors.size;
      })
      .toBeGreaterThan(25);
    await expect(page.getByText("事件流已连接", { exact: true })).toBeVisible();
    expect(
      await page.evaluate(
        () => document.documentElement.scrollWidth <= innerWidth,
      ),
    ).toBeTruthy();
    const idle = previous.vehicles.find(
      (v: { session_id: string | null }) => !v.session_id,
    );
    expect(idle).toBeTruthy();
    const target = previous.stations.find(
      (s: { node: number }) => s.node !== idle.node,
    );
    await page.getByRole("button", { name: "新建订单", exact: true }).click();
    const dialog = page.getByRole("dialog");
    await dialog.getByLabel("指派车辆").selectOption(idle.id);
    await dialog.getByLabel("目的站点").selectOption(target.id);
    await dialog.getByLabel("货物说明").fill("浏览器验收 · 20 kg");
    await dialog.getByRole("button", { name: "创建并规划路线" }).click();
    await expect(dialog).toBeHidden();
    await expect(
      page.getByRole("heading", { name: "导航会话", exact: true }),
    ).toBeVisible();
    const state = await (await request.get(api + "/api/v1/snapshot")).json();
    const order = state.orders.find(
      (o: { cargo: string }) => o.cargo === "浏览器验收 · 20 kg",
    );
    orderId = order.id;
    await expect(
      page.locator(".session-detail").getByRole("heading", { name: idle.id }),
    ).toBeVisible();
    await page.getByRole("button", { name: "下发路线", exact: true }).click();
    await expect(
      page.locator(".session-detail").getByText("等待 ACK", { exact: true }),
    ).toBeVisible();
    await page.getByRole("link", { name: "订单中心" }).click();
    await page.getByRole("textbox", { name: "搜索订单" }).fill("浏览器验收");
    await page.getByRole("button", { name: "取消订单", exact: true }).click();
    await expect(
      page.locator("tbody").getByText("已取消", { exact: true }).first(),
    ).toBeVisible();
    for (const title of ["ODD 与策略", "地图接入", "演练与审计"]) {
      await page.getByRole("link", { name: title, exact: true }).click();
      await expect(
        page.getByRole("heading", { name: title, exact: true }),
      ).toBeVisible();
    }
    await page.getByRole("link", { name: "地图接入", exact: true }).click();
    await page.getByRole("button", { name: "导入路线", exact: true }).click();
    await page.getByLabel("路线名称").fill("browser-route");
    await page.getByLabel("GeoJSON", { exact: true }).fill(
      JSON.stringify({
        type: "LineString",
        coordinates: [
          [0, 0],
          [1, 1],
        ],
      }),
    );
    await page.getByRole("button", { name: "校验并导入" }).click();
    await expect(page.getByRole("dialog").getByRole("alert")).toContainText(
      "超出 ODD",
    );
    await page.getByLabel("GeoJSON", { exact: true }).fill(
      JSON.stringify({
        type: "LineString",
        coordinates: [
          [111.839, 21.6942],
          [111.842, 21.6942],
        ],
      }),
    );
    await page.getByRole("button", { name: "校验并导入" }).click();
    await expect(page.getByRole("dialog")).toBeHidden();
    await expect(
      page.getByText("几何校验通过", { exact: true }).first(),
    ).toBeVisible();
    await page
      .getByRole("button", { name: "预览路线 browser-route", exact: true })
      .first()
      .click();
    await expect(
      page
        .getByRole("dialog")
        .getByRole("heading", { name: "browser-route", exact: true }),
    ).toBeVisible();
    await expect(
      page.getByRole("dialog").locator(".maplibregl-canvas"),
    ).toBeVisible();
    await expect(
      page
        .getByRole("dialog")
        .getByText("未执行供应商语义匹配", { exact: false }),
    ).toBeVisible();
    await page
      .getByRole("dialog")
      .getByRole("button", { name: "关闭", exact: true })
      .click();
    expect(errors).toEqual([]);
    expect(external).toEqual([]);
  } finally {
    if (orderId) {
      const state = await (await request.get(api + "/api/v1/snapshot")).json();
      if (
        state.orders.find(
          (o: { id: string; state: string }) => o.id === orderId,
        )?.state === "planned"
      ) {
        await command(request, { type: "cancel_order", order_id: orderId });
      }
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

test("simulated ACK, deviation revision and separate fulfillment complete end to end", async ({
  page,
  request,
}) => {
  test.setTimeout(90000);
  const previous = await (await request.get(api + "/api/v1/snapshot")).json();
  await command(request, { type: "set_simulation", running: false });
  await command(request, {
    type: "set_faults",
    hold_ack: true,
    fail_routing: false,
  });
  if (!previous.odd_versions.at(-1).synced)
    await command(request, { type: "sync_odd" });
  const idle = previous.vehicles.find(
    (v: { session_id: string | null }) => !v.session_id,
  );
  expect(idle).toBeTruthy();
  const stations = previous.stations.filter(
    (s: { node: number }) => s.node !== idle.node,
  );
  stations.sort(
    (a: { position: number[] }, b: { position: number[] }) =>
      Math.hypot(
        a.position[0] - idle.position[0],
        a.position[1] - idle.position[1],
      ) -
      Math.hypot(
        b.position[0] - idle.position[0],
        b.position[1] - idle.position[1],
      ),
  );
  const cargo = `闭环验收-${crypto.randomUUID().slice(0, 8)}`;
  const created = await command(request, {
    type: "create_order",
    vehicle_id: idle.id,
    destination: stations[0].id,
    cargo,
    priority: "normal",
  });
  const sessionId = created.entity_id;
  const read = async () => (await request.get(api + "/api/v1/snapshot")).json();
  try {
    await page.goto("/#sessions");
    await page
      .getByRole("button", {
        name: `查看会话 ${sessionId.slice(-8).toUpperCase()}`,
      })
      .click();
    await page.getByRole("button", { name: "下发路线", exact: true }).click();
    await page.getByRole("button", { name: "启动演练", exact: true }).click();
    await expect(
      page.locator(".session-detail").getByText("ACK 故障已注入"),
    ).toBeVisible();
    await command(request, {
      type: "set_faults",
      hold_ack: false,
      fail_routing: false,
    });
    await expect(
      page.locator(".session-detail").getByText("执行中", { exact: true }),
    ).toBeVisible();
    await command(request, { type: "set_simulation", running: false });
    await command(request, {
      type: "set_faults",
      hold_ack: true,
      fail_routing: false,
    });
    await page
      .getByRole("button", { name: "模拟偏航重算", exact: true })
      .click();
    await expect
      .poll(
        async () =>
          (await read()).sessions.find(
            (s: { id: string }) => s.id === sessionId,
          ).pending_revision,
      )
      .toBe(2);
    const pending = (await read()).sessions.find(
      (s: { id: string }) => s.id === sessionId,
    );
    expect(pending.active_revision).toBe(1);
    expect(pending.pending_revision).toBe(2);
    await expect(
      page.locator(".session-detail").getByText("v1 / v2", { exact: true }),
    ).toBeVisible();
    await command(request, {
      type: "set_faults",
      hold_ack: false,
      fail_routing: false,
    });
    await page.getByRole("button", { name: "启动演练", exact: true }).click();
    await expect
      .poll(
        async () =>
          (await read()).sessions.find(
            (s: { id: string }) => s.id === sessionId,
          ).active_revision,
      )
      .toBe(2);
    await expect
      .poll(
        async () =>
          (await read()).sessions.find(
            (s: { id: string }) => s.id === sessionId,
          ).state,
        { timeout: 60000, intervals: [1000] },
      )
      .toBe("arrived");
    const arrived = await read();
    expect(
      arrived.orders.find(
        (o: { session_id: string }) => o.session_id === sessionId,
      ).state,
    ).toBe("arrived");
    await command(request, { type: "set_simulation", running: false });
    await page.getByRole("link", { name: "订单中心", exact: true }).click();
    await page.getByRole("textbox", { name: "搜索订单" }).fill(cargo);
    await page.getByRole("button", { name: "确认履约", exact: true }).click();
    await expect(
      page.locator("tbody").getByText("已履约", { exact: true }),
    ).toBeVisible();
  } finally {
    await command(request, { type: "set_simulation", running: false });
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

test("mobile layout and all views remain accessible", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/");
  await expect(
    page.getByRole("heading", { name: "运营工作台", exact: true }),
  ).toBeVisible();
  expect(
    await page.evaluate(
      () => document.documentElement.scrollWidth <= innerWidth,
    ),
  ).toBeTruthy();
  for (const title of [
    "订单中心",
    "导航会话",
    "ODD 与策略",
    "地图接入",
    "演练与审计",
    "运营工作台",
  ]) {
    await page.getByRole("button", { name: "打开导航" }).click();
    await page.getByRole("link", { name: title, exact: true }).click();
    await expect(
      page.getByRole("heading", { name: title, exact: true }),
    ).toBeVisible();
    expect(
      await page.evaluate(
        () => document.documentElement.scrollWidth <= innerWidth,
      ),
    ).toBeTruthy();
  }
});

test("API failure is explicit, without fixture fallback", async ({ page }) => {
  await page.route("**/api/v1/snapshot", (route) =>
    route.fulfill({
      status: 503,
      contentType: "application/json",
      body: JSON.stringify({ error: "test database unavailable" }),
    }),
  );
  await page.goto("/");
  await expect(page.getByRole("alert").getByText("服务连接失败")).toBeVisible();
  await expect(page.getByText("AV-01", { exact: true })).toHaveCount(0);
});
