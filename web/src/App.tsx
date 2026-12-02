import { useEffect, useState, type FormEvent, type ReactNode } from "react";
import {
  Activity,
  ArrowDownToLine,
  ArrowRight,
  ArrowUpRight,
  BatteryMedium,
  Box,
  Check,
  CheckCheck,
  CheckCircle2,
  ChevronRight,
  CircleDot,
  ClipboardList,
  Clock3,
  FileJson2,
  Eye,
  FlaskConical,
  GitBranch,
  LayoutDashboard,
  Link2,
  Loader2,
  Map,
  Menu,
  Navigation,
  Pause,
  Play,
  Plus,
  Radio,
  RefreshCw,
  Route,
  Search,
  ShieldCheck,
  Truck,
  Upload,
  Waypoints,
  Wifi,
  WifiOff,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input, Select, Switch, Tip } from "@/components/ui/controls";
import { Status } from "@/components/status";
import { FleetMap } from "@/components/fleet-map";
import { Odd } from "@/features/odd";
import { usePlatform } from "@/lib/api";
import { readLineString } from "@/lib/geojson";
import { meters, short, time } from "@/lib/utils";
import type {
  Command,
  CommandResult,
  Platform,
  Session,
  Vehicle,
} from "@/lib/types";

const navigation = [
  { id: "overview", label: "运营工作台", icon: LayoutDashboard },
  { id: "orders", label: "订单中心", icon: ClipboardList },
  { id: "sessions", label: "导航会话", icon: Route },
  { id: "odd", label: "ODD 与策略", icon: ShieldCheck },
  { id: "providers", label: "地图接入", icon: Link2 },
  { id: "simulation", label: "演练与审计", icon: FlaskConical },
];
type Page = (typeof navigation)[number]["id"];
type Run = (command: Command) => Promise<CommandResult>;
const ignoreError = () => undefined;

function download(name: string, data: unknown) {
  const url = URL.createObjectURL(
    new Blob([JSON.stringify(data, null, 2)], { type: "application/json" }),
  );
  const a = document.createElement("a");
  a.href = url;
  a.download = name;
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

function Empty({ children }: { children: ReactNode }) {
  return (
    <div className="empty-state">
      <Box size={24} />
      <span>{children}</span>
    </div>
  );
}

function SessionDetail({
  state,
  vehicle,
  run,
  busy,
  session: historicalSession,
}: {
  state: Platform;
  vehicle?: Vehicle;
  run: Run;
  busy: boolean;
  session?: Session;
}) {
  if (!vehicle) return <Empty>选择车辆查看导航会话</Empty>;
  const session =
    historicalSession ||
    state.sessions.find((s) => s.id === vehicle.session_id);
  const order = state.orders.find((o) => o.id === session?.order_id);
  const route = session?.routes.at(-1);
  return (
    <aside className="session-detail">
      <div className="panel-heading">
        <span>
          <CircleDot size={15} />
          当前会话
        </span>
        <span className="mini-label">SIMULATOR</span>
      </div>
      <div className="detail-vehicle">
        <div className="truck-thumbnail">
          <Truck size={30} strokeWidth={1.5} />
        </div>
        <div>
          <h3>{vehicle.id}</h3>
          <p>{vehicle.name}</p>
        </div>
        <Status value={vehicle.state} />
      </div>
      <div className="vehicle-readings">
        <div>
          <span>车速</span>
          <strong>
            {vehicle.speed.toFixed(0)}
            <small>km/h</small>
          </strong>
        </div>
        <div>
          <span>电量</span>
          <strong>
            {vehicle.battery}
            <small>%</small>
          </strong>
        </div>
        <div>
          <span>定位</span>
          <strong className="reading-text">
            {state.running ? "模拟更新" : "时钟暂停"}
          </strong>
        </div>
      </div>
      {session && order && route ? (
        <>
          <div className="detail-section">
            <div className="section-label">
              运输任务 <span className="mono">{short(order.id)}</span>
            </div>
            <div className="journey">
              <div>
                <i className="origin-dot" />
                <span>{order.origin}</span>
              </div>
              <div>
                <i className="destination-dot" />
                <strong>{order.destination}</strong>
              </div>
            </div>
            <p className="cargo">
              <Box size={13} />
              {order.cargo}
            </p>
          </div>
          <div className="detail-section">
            <div className="section-label">
              导航状态 <Status value={session.state} />
            </div>
            <div className="progress-track">
              <div style={{ width: `${session.progress * 100}%` }} />
            </div>
            <div className="progress-meta">
              <span>已行驶 {(session.progress * 100).toFixed(0)}%</span>
              <span>{meters(route.distance_m)}</span>
            </div>
            <dl className="detail-dl">
              <div>
                <dt>会话</dt>
                <dd className="mono" title={session.id}>
                  {short(session.id)}
                </dd>
              </div>
              <div>
                <dt>执行 / 待确认</dt>
                <dd>
                  v{session.active_revision ?? "—"} /{" "}
                  {session.pending_revision
                    ? `v${session.pending_revision}`
                    : "—"}
                </dd>
              </div>
              <div>
                <dt>ODD 版本</dt>
                <dd>v{route.odd_version}</dd>
              </div>
              <div>
                <dt>偏航重算</dt>
                <dd>{session.deviation_count} / 3 次</dd>
              </div>
            </dl>
          </div>
          <div className="detail-actions">
            {session.active_revision === null &&
              ["planned", "waiting_ack"].includes(session.state) && (
                <Button
                  variant="outline"
                  disabled={busy || !state.odd_versions.at(-1)!.synced}
                  onClick={() => {
                    void run({
                      type: "refresh_route",
                      session_id: session.id,
                    }).catch(ignoreError);
                  }}
                >
                  <RefreshCw />
                  重新规划
                </Button>
              )}
            {session.state === "planned" && (
              <Button
                disabled={busy}
                onClick={() => {
                  void run({ type: "dispatch", session_id: session.id }).catch(
                    ignoreError,
                  );
                }}
              >
                <Navigation />
                下发路线
              </Button>
            )}
            {session.state === "active" && (
              <Button
                variant="outline"
                disabled={busy || session.deviation_count >= 3}
                onClick={() => {
                  void run({ type: "deviation", session_id: session.id }).catch(
                    ignoreError,
                  );
                }}
              >
                <GitBranch />
                模拟偏航重算
              </Button>
            )}
            {["waiting_ack", "replanning"].includes(session.state) && (
              <div className="ack-notice">
                <Clock3 size={14} />
                {state.hold_ack
                  ? "ACK 故障已注入"
                  : state.running
                    ? "等待模拟车端确认"
                    : "启动演练后处理 ACK"}
              </div>
            )}
          </div>
        </>
      ) : (
        <div className="idle-detail">
          <CheckCircle2 size={26} />
          <strong>车辆可接受任务</strong>
          <p>当前无活动导航会话</p>
        </div>
      )}
      <div className="detail-footer">
        <Radio size={12} />
        <span>本地模拟车端 · {time(vehicle.observed_at)}</span>
      </div>
    </aside>
  );
}

function EventList({
  state,
  limit = 5,
  vehicle,
}: {
  state: Platform;
  limit?: number;
  vehicle?: Vehicle;
}) {
  const events = state.events
    .filter(
      (e) =>
        !vehicle ||
        e.entity === vehicle.session_id ||
        e.entity === "platform" ||
        state.orders.some(
          (o) => o.vehicle_id === vehicle.id && o.id === e.entity,
        ),
    )
    .slice(0, limit);
  return (
    <div className="event-list">
      {events.map((e) => (
        <div key={e.id} className={`event-row ${e.level}`}>
          <span className="event-dot" />
          <time>{time(e.at)}</time>
          <span className="event-message">{e.message}</span>
          <span className="event-source">模拟</span>
        </div>
      ))}
    </div>
  );
}

function OrderDialog({
  state,
  open,
  setOpen,
  run,
  busy,
  onCreated,
}: {
  state: Platform;
  open: boolean;
  setOpen: (v: boolean) => void;
  run: Run;
  busy: boolean;
  onCreated: (id: string) => void;
}) {
  const [vehicle, setVehicle] = useState("");
  const [destination, setDestination] = useState("");
  const [cargo, setCargo] = useState("");
  const [priority, setPriority] = useState("normal");
  const [error, setError] = useState("");
  const idle = state.vehicles.filter((v) => !v.session_id);
  const selected = idle.find((v) => v.id === vehicle);
  const odd = state.odd_versions.at(-1)!;
  useEffect(() => {
    if (open) {
      setVehicle("");
      setDestination("");
      setCargo("");
      setPriority("normal");
      setError("");
    }
  }, [open]);
  async function submit(event: FormEvent) {
    event.preventDefault();
    setError("");
    try {
      const result = await run({
        type: "create_order",
        vehicle_id: vehicle,
        destination,
        cargo,
        priority,
      });
      setOpen(false);
      if (result.entity_id) onCreated(vehicle);
    } catch (e) {
      setError((e as Error).message);
    }
  }
  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogContent>
        <div className="dialog-icon">
          <ClipboardList size={22} />
        </div>
        <DialogTitle className="dialog-title">创建运输订单</DialogTitle>
        <DialogDescription className="dialog-description">
          阳江园区 · 本地模拟环境
        </DialogDescription>
        <form onSubmit={submit} className="order-form">
          <label>
            指派车辆
            <Select
              required
              value={vehicle}
              onChange={(e) => {
                setVehicle(e.target.value);
                setDestination("");
              }}
            >
              <option value="" disabled>
                选择空闲车辆
              </option>
              {idle.map((v) => (
                <option key={v.id} value={v.id}>
                  {v.id} · {v.name} · {v.battery}%
                </option>
              ))}
            </Select>
          </label>
          <label>
            目的站点
            <Select
              required
              value={destination}
              onChange={(e) => setDestination(e.target.value)}
            >
              <option value="" disabled>
                选择目的站点
              </option>
              {state.stations
                .filter((s) => s.node !== selected?.node)
                .map((s) => (
                  <option key={s.id} value={s.id}>
                    {s.name}
                  </option>
                ))}
            </Select>
          </label>
          <label>
            货物说明
            <Input
              required
              maxLength={100}
              placeholder="例如：备件配送 · 80 kg"
              value={cargo}
              onChange={(e) => setCargo(e.target.value)}
            />
          </label>
          <label>
            优先级
            <Select
              value={priority}
              onChange={(e) => setPriority(e.target.value)}
            >
              <option value="normal">常规运输</option>
              <option value="urgent">优先运输</option>
            </Select>
          </label>
          <div className={`form-context ${!odd.synced ? "warning" : ""}`}>
            <ShieldCheck size={16} />
            ODD v{odd.version} ·{" "}
            {odd.synced ? "已获模拟供应商确认" : "未同步，暂不可算路"}
          </div>
          {idle.length === 0 && (
            <p role="alert" className="form-error">
              所有车辆均有活动会话，暂无可指派车辆。
            </p>
          )}
          {error && (
            <p role="alert" className="form-error">
              {error}
            </p>
          )}
          <div className="dialog-footer">
            <Button
              type="button"
              variant="outline"
              onClick={() => setOpen(false)}
            >
              取消
            </Button>
            <Button
              type="submit"
              disabled={busy || !odd.synced || !idle.length}
            >
              {busy ? <Loader2 className="spin" /> : <Route />}创建并规划路线
            </Button>
          </div>
        </form>
      </DialogContent>
    </Dialog>
  );
}

function Overview({
  state,
  selected,
  setSelected,
  run,
  busy,
  connected,
}: {
  state: Platform;
  selected: string;
  setSelected: (v: string) => void;
  run: Run;
  busy: boolean;
  connected: boolean;
}) {
  const [search, setSearch] = useState("");
  const [filter, setFilter] = useState("all");
  const vehicle = state.vehicles.find((v) => v.id === selected);
  const shown = state.vehicles.filter(
    (v) =>
      `${v.id} ${v.plate} ${v.name}`
        .toLowerCase()
        .includes(search.toLowerCase()) &&
      (filter === "all" ||
        (filter === "idle" ? v.state === "idle" : v.state !== "idle")),
  );
  return (
    <>
      <div className="metric-band">
        <Metric
          icon={<Truck />}
          label="接入车辆"
          value={state.vehicles.length}
          suffix="辆"
          note="本地模拟车端"
        />
        <Metric
          icon={<Navigation />}
          label="执行中"
          value={state.sessions.filter((s) => s.state === "active").length}
          suffix="辆"
          note={state.running ? "演练时钟运行中" : "演练时钟已暂停"}
          green
        />
        <Metric
          icon={<Clock3 />}
          label="待确认路线"
          value={state.tasks.filter((t) => t.state === "pending").length}
          suffix="条"
          note="以车端 ACK 为准"
        />
        <Metric
          icon={<CheckCheck />}
          label="已履约订单"
          value={state.orders.filter((o) => o.state === "completed").length}
          suffix="单"
          note={`${state.orders.filter((o) => o.state === "arrived").length} 单到达待确认`}
        />
      </div>
      <div className="workspace-heading">
        <h2>
          车队运行视图 <span>{state.vehicles.length} 辆</span>
        </h2>
        <div>
          <span className={`connection-label ${connected ? "connected" : ""}`}>
            <i />
            {connected ? "事件流已连接" : "事件流重连中"}
          </span>
          <span className="divider-v" />
          <span>合成场景</span>
        </div>
      </div>
      <div className="fleet-workspace">
        <aside className="fleet-directory">
          <div className="vehicle-search">
            <Search size={15} />
            <input
              aria-label="搜索车辆"
              placeholder="搜索车辆 / 编号"
              value={search}
              onChange={(e) => setSearch(e.target.value)}
            />
          </div>
          <div className="filter-tabs" role="group" aria-label="车辆筛选">
            {[
              ["all", "全部"],
              ["working", "任务中"],
              ["idle", "空闲"],
            ].map(([id, label]) => (
              <button
                key={id}
                aria-pressed={filter === id}
                className={filter === id ? "selected" : ""}
                onClick={() => setFilter(id)}
              >
                {label}
              </button>
            ))}
          </div>
          <div className="vehicle-list">
            {shown.length ? (
              shown.map((v) => {
                const session = state.sessions.find(
                  (s) => s.id === v.session_id,
                );
                const order = state.orders.find(
                  (o) => o.id === session?.order_id,
                );
                return (
                  <button
                    key={v.id}
                    className={`vehicle-item ${selected === v.id ? "selected" : ""}`}
                    onClick={() => setSelected(v.id)}
                    aria-label={`查看车辆 ${v.id}`}
                  >
                    <div className="vehicle-item-top">
                      <strong>{v.id}</strong>
                      <Status value={v.state} />
                    </div>
                    <span className="vehicle-name">
                      {v.name} <span>· {v.plate}</span>
                    </span>
                    <div className="vehicle-item-bottom">
                      <span className="vehicle-task">
                        {order?.destination || "暂无运输任务"}
                      </span>
                      <span>
                        <BatteryMedium size={14} />
                        {v.battery}%
                      </span>
                    </div>
                    {session && (
                      <div className="vehicle-progress">
                        <i
                          style={{
                            width: `${Math.max(3, session.progress * 100)}%`,
                          }}
                        />
                      </div>
                    )}
                  </button>
                );
              })
            ) : (
              <Empty>没有匹配车辆</Empty>
            )}
          </div>
          <div className="directory-footer">
            <ShieldCheck size={13} />
            仅显示模拟环境车辆
          </div>
        </aside>
        <FleetMap state={state} selected={selected} onSelect={setSelected} />
        <SessionDetail state={state} vehicle={vehicle} run={run} busy={busy} />
      </div>
      <section className="activity-section">
        <div className="section-title">
          <h2>
            <Activity size={16} />
            最近事件
          </h2>
          <span className="mini-label">最近 5 条 · 持久化审计</span>
        </div>
        <EventList state={state} />
      </section>
    </>
  );
}

function Metric({
  icon,
  label,
  value,
  suffix,
  note,
  green,
}: {
  icon: ReactNode;
  label: string;
  value: number;
  suffix: string;
  note: string;
  green?: boolean;
}) {
  return (
    <div className={`metric ${green ? "green" : ""}`}>
      <div className="metric-label">
        {icon}
        {label}
      </div>
      <div className="metric-value">
        {value}
        <span>{suffix}</span>
      </div>
      <p>{note}</p>
    </div>
  );
}

function Orders({
  state,
  run,
  busy,
  onSession,
}: {
  state: Platform;
  run: Run;
  busy: boolean;
  onSession: (id: string) => void;
}) {
  const [filter, setFilter] = useState("all");
  const [search, setSearch] = useState("");
  const shown = state.orders.filter(
    (o) =>
      (filter === "all" || o.state === filter) &&
      `${o.id} ${o.vehicle_id} ${o.cargo} ${o.destination}`
        .toLowerCase()
        .includes(search.toLowerCase()),
  );
  return (
    <section className="table-page">
      <div className="page-toolbar">
        <div className="inline-search">
          <Search size={16} />
          <input
            aria-label="搜索订单"
            placeholder="搜索订单、车辆或货物"
            value={search}
            onChange={(e) => setSearch(e.target.value)}
          />
        </div>
        <Select
          aria-label="订单状态"
          value={filter}
          onChange={(e) => setFilter(e.target.value)}
        >
          <option value="all">全部状态</option>
          {[
            ["planned", "待下发"],
            ["executing", "运输中"],
            ["arrived", "待确认履约"],
            ["completed", "已履约"],
            ["cancelled", "已取消"],
          ].map(([v, n]) => (
            <option key={v} value={v}>
              {n}
            </option>
          ))}
        </Select>
        <span className="toolbar-spacer" />
        <Button
          variant="outline"
          size="sm"
          onClick={() => download("autonomy-orders.json", shown)}
        >
          <ArrowDownToLine />
          导出
        </Button>
      </div>
      <div className="table-scroll">
        <table>
          <thead>
            <tr>
              <th>订单 / 创建时间</th>
              <th>运输任务</th>
              <th>车辆</th>
              <th>优先级</th>
              <th>状态</th>
              <th className="align-right">操作</th>
            </tr>
          </thead>
          <tbody>
            {shown.map((o) => (
              <tr key={o.id}>
                <td>
                  <strong className="mono">{short(o.id)}</strong>
                  <small>{time(o.created_at)}</small>
                </td>
                <td>
                  <strong>
                    {o.origin} <ArrowRight size={12} className="inline-arrow" />{" "}
                    {o.destination}
                  </strong>
                  <small>{o.cargo}</small>
                </td>
                <td className="mono">{o.vehicle_id}</td>
                <td>
                  {o.priority === "urgent" ? (
                    <span className="priority">优先</span>
                  ) : (
                    "常规"
                  )}
                </td>
                <td>
                  <Status value={o.state} />
                </td>
                <td>
                  <div className="table-actions">
                    {o.state === "arrived" && (
                      <Button
                        size="sm"
                        disabled={busy}
                        onClick={() => {
                          void run({
                            type: "complete_order",
                            order_id: o.id,
                          }).catch(ignoreError);
                        }}
                      >
                        <CheckCheck />
                        确认履约
                      </Button>
                    )}
                    {o.state === "planned" && (
                      <Button
                        size="sm"
                        variant="outline"
                        disabled={busy}
                        onClick={() => {
                          void run({
                            type: "cancel_order",
                            order_id: o.id,
                          }).catch(ignoreError);
                        }}
                      >
                        取消订单
                      </Button>
                    )}
                    <Tip label="查看导航会话">
                      <Button
                        size="icon-sm"
                        variant="ghost"
                        aria-label={`查看订单 ${short(o.id)} 的会话`}
                        onClick={() => onSession(o.vehicle_id)}
                      >
                        <ArrowUpRight />
                      </Button>
                    </Tip>
                  </div>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      {!shown.length && <Empty>暂无匹配的订单</Empty>}
      <div className="table-footer">
        共 {shown.length} 单<span>到达与履约状态独立记录</span>
      </div>
    </section>
  );
}

function Sessions({
  state,
  run,
  busy,
  selected,
  setSelected,
}: {
  state: Platform;
  run: Run;
  busy: boolean;
  selected: string;
  setSelected: (v: string) => void;
}) {
  const [chosenId, setChosenId] = useState("");
  const chosen =
    state.sessions.find((s) => s.id === chosenId) ||
    state.sessions.find((s) => s.vehicle_id === selected) ||
    state.sessions[0];
  const selectSession = (s: Session) => {
    setChosenId(s.id);
    setSelected(s.vehicle_id);
  };
  return (
    <div className="session-page">
      <div>
        <div className="table-scroll">
          <table>
            <thead>
              <tr>
                <th>会话</th>
                <th>车辆 / 任务</th>
                <th>执行版本</th>
                <th>状态</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {state.sessions.map((s) => (
                <tr
                  key={s.id}
                  className={chosen?.id === s.id ? "selected-row" : ""}
                >
                  <td>
                    <strong className="mono">{short(s.id)}</strong>
                    <small>{time(s.created_at)}</small>
                  </td>
                  <td>
                    <strong>{s.vehicle_id}</strong>
                    <small>
                      {
                        state.orders.find((o) => o.id === s.order_id)
                          ?.destination
                      }
                    </small>
                  </td>
                  <td>
                    v{s.active_revision ?? "—"}{" "}
                    {s.pending_revision && (
                      <span className="text-amber">
                        → v{s.pending_revision}
                      </span>
                    )}
                  </td>
                  <td>
                    <Status value={s.state} />
                  </td>
                  <td>
                    <Button
                      variant="ghost"
                      size="icon-sm"
                      aria-label={`查看会话 ${short(s.id)}`}
                      onClick={() => selectSession(s)}
                    >
                      <ChevronRight />
                    </Button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
        {chosen ? (
          <div className="route-history">
            <div className="section-title">
              <h2>路线版本记录</h2>
              <span className="mono">{short(chosen.id)}</span>
            </div>
            {chosen.routes
              .slice()
              .reverse()
              .map((r) => (
                <div className="route-version" key={r.revision}>
                  <div className="version-mark">
                    <GitBranch size={16} />v{r.revision}
                  </div>
                  <div>
                    <strong>
                      {meters(r.distance_m)}{" "}
                      <span className="muted">· ODD v{r.odd_version}</span>
                    </strong>
                    <p className="mono">{r.route_reference}</p>
                  </div>
                  <span className="toolbar-spacer" />
                  <Status
                    value={
                      chosen.active_revision === r.revision
                        ? chosen.state === "arrived"
                          ? "arrived"
                          : "active"
                        : chosen.pending_revision === r.revision
                          ? "pending"
                          : chosen.state === "planned" &&
                              r.revision === chosen.routes.at(-1)?.revision
                            ? "planned"
                            : "stale"
                    }
                  />
                  <Tip label="导出路线制品">
                    <Button
                      variant="ghost"
                      size="icon-sm"
                      aria-label={`导出路线 v${r.revision}`}
                      onClick={() =>
                        download(`${chosen.id}-v${r.revision}.json`, r)
                      }
                    >
                      <ArrowDownToLine />
                    </Button>
                  </Tip>
                </div>
              ))}
            <div className="provider-disclaimer">
              <ShieldCheck size={15} />
              来源 local-graph-simulator · SIM 标识不等于百度 SessionID / mrsl
            </div>
          </div>
        ) : (
          <Empty>暂无导航会话</Empty>
        )}
        <section className="activity-section">
          <div className="section-title">
            <h2>会话事件</h2>
          </div>
          <EventList
            state={state}
            vehicle={state.vehicles.find((v) => v.id === chosen?.vehicle_id)}
            limit={8}
          />
        </section>
      </div>
      <SessionDetail
        state={state}
        vehicle={state.vehicles.find((v) => v.id === chosen?.vehicle_id)}
        session={chosen}
        run={run}
        busy={busy}
      />
    </div>
  );
}

function Providers({
  state,
  run,
  busy,
}: {
  state: Platform;
  run: Run;
  busy: boolean;
}) {
  const [open, setOpen] = useState(false);
  const [name, setName] = useState("");
  const [text, setText] = useState("");
  const [crs, setCrs] = useState("WGS84");
  const [error, setError] = useState("");
  const [filename, setFilename] = useState("");
  const [previewId, setPreviewId] = useState<string | null>(null);
  const preview = state.imports.find((route) => route.id === previewId);
  async function importRoute(e: FormEvent) {
    e.preventDefault();
    setError("");
    try {
      await run({
        type: "import_route",
        name,
        coordinates: readLineString(text),
        coordinate_system: crs,
      });
      setOpen(false);
      setText("");
      setName("");
      setFilename("");
    } catch (e) {
      setError((e as Error).message);
    }
  }
  return (
    <div className="providers-page">
      <div className="section-title">
        <h2>地图与导航供应商</h2>
        <span className="plain-badge">环境隔离 · SIMULATION</span>
      </div>
      <div className="provider-grid">
        {[
          {
            title: "本地模拟路网",
            code: "local-graph-simulator",
            icon: Waypoints,
            state: "已接入",
            description: "合成园区 · A* 算路 · WGS84",
            available: true,
          },
          {
            title: "百度开放平台",
            code: "baidu-cloud-adapter",
            icon: Map,
            state: "待正式接入",
            description: "慧图 / 算路 API · 待接口与授权",
            available: false,
          },
          {
            title: "百度驾图 SDK",
            code: "baidu-sdk-bridge",
            icon: Navigation,
            state: "待车端桥接",
            description: "导航 For 驾 / LD · Lite / 异源匹配",
            available: false,
          },
        ].map((p) => (
          <article className="provider-item" key={p.code}>
            <div className="provider-icon">
              <p.icon size={23} />
            </div>
            <span className={`plain-badge ${p.available ? "green" : ""}`}>
              {p.state}
            </span>
            <h3>{p.title}</h3>
            <p>{p.description}</p>
            <code>{p.code}</code>
            <div className="provider-status">
              <i className={p.available ? "online-dot" : "offline-dot"} />
              {p.available
                ? "仅本地数据，无外部网络调用"
                : "未加载密钥 · 无真实服务调用"}
            </div>
          </article>
        ))}
      </div>
      <div className="section-title spaced">
        <div>
          <h2>第三方路线</h2>
          <p>来源与坐标系显式保留，不等同于供应商异源匹配。</p>
        </div>
        <Button
          variant="outline"
          onClick={() => {
            setOpen(true);
            setError("");
          }}
        >
          <Upload />
          导入路线
        </Button>
      </div>
      <div className="table-scroll">
        <table>
          <thead>
            <tr>
              <th>路线</th>
              <th>坐标系</th>
              <th>点数 / 距离</th>
              <th>校验结果</th>
              <th>语义匹配</th>
              <th />
            </tr>
          </thead>
          <tbody>
            {state.imports.map((r) => (
              <tr key={r.id}>
                <td>
                  <strong>{r.name}</strong>
                  <small>{time(r.created_at)}</small>
                </td>
                <td>WGS84</td>
                <td>
                  {r.point_count} 点 · {meters(r.distance_m)}
                </td>
                <td>
                  <span className="plain-badge green">几何校验通过</span>
                  <small>
                    {r.odd_version
                      ? `导入时 ODD v${r.odd_version}`
                      : "历史 ODD 版本未记录"}
                  </small>
                </td>
                <td className="muted">未接入</td>
                <td>
                  <Tip label="预览路线">
                    <Button
                      variant="ghost"
                      size="icon-sm"
                      aria-label={`预览路线 ${r.name}`}
                      onClick={() => setPreviewId(r.id)}
                    >
                      <Eye />
                    </Button>
                  </Tip>
                  <Tip label="导出原始路线">
                    <Button
                      variant="ghost"
                      size="icon-sm"
                      aria-label={`导出 ${r.name}`}
                      onClick={() =>
                        download(`${r.name}.geojson`, {
                          type: "LineString",
                          coordinates: r.geometry,
                        })
                      }
                    >
                      <ArrowDownToLine />
                    </Button>
                  </Tip>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      {!state.imports.length && <Empty>暂无导入路线</Empty>}
      <div className="provider-disclaimer">
        <ShieldCheck size={16} />
        此环境没有百度服务凭据。供应商不可用时不会自动替换为模拟成功结果。
      </div>
      <Dialog
        open={!!preview}
        onOpenChange={(open) => {
          if (!open) setPreviewId(null);
        }}
      >
        <DialogContent className="route-preview-content">
          <DialogTitle className="dialog-title">{preview?.name}</DialogTitle>
          <DialogDescription className="dialog-description">
            WGS84 ·{" "}
            {preview?.odd_version
              ? `导入时 ODD v${preview.odd_version}`
              : "历史 ODD 版本未记录"}{" "}
            · 未执行供应商语义匹配
          </DialogDescription>
          {preview && (
            <>
              <div className="route-preview-map">
                <FleetMap
                  state={state}
                  selected=""
                  onSelect={() => undefined}
                  compact
                  routePreview={preview.geometry}
                  boundary={
                    state.odd_versions.find(
                      (v) => v.version === preview.odd_version,
                    )?.boundary
                  }
                  boundaryLabel={
                    preview.odd_version
                      ? `导入路线 / ODD v${preview.odd_version}`
                      : "导入路线 / 最新 ODD 参考"
                  }
                />
              </div>
              <dl className="inline-properties">
                <div>
                  <dt>路线长度</dt>
                  <dd>{meters(preview.distance_m)}</dd>
                </div>
                <div>
                  <dt>点数</dt>
                  <dd>{preview.point_count}</dd>
                </div>
                <div>
                  <dt>导入时间</dt>
                  <dd>{time(preview.created_at)}</dd>
                </div>
              </dl>
            </>
          )}
        </DialogContent>
      </Dialog>
      <Dialog open={open} onOpenChange={setOpen}>
        <DialogContent>
          <div className="dialog-icon">
            <FileJson2 size={22} />
          </div>
          <DialogTitle className="dialog-title">导入第三方路线</DialogTitle>
          <DialogDescription className="dialog-description">
            GeoJSON LineString · 2–2000 点 · 当前 ODD 范围内
          </DialogDescription>
          <form className="order-form" onSubmit={importRoute}>
            <label>
              路线名称
              <Input
                required
                maxLength={80}
                value={name}
                onChange={(e) => setName(e.target.value)}
              />
            </label>
            <label>
              坐标系
              <Select value={crs} onChange={(e) => setCrs(e.target.value)}>
                <option value="WGS84">WGS84</option>
                <option value="GCJ02">GCJ-02（当前不支持转换）</option>
              </Select>
            </label>
            <label className="file-upload">
              <Upload size={17} />
              <span>{filename || "选择 GeoJSON 文件"}</span>
              <input
                aria-label="选择 GeoJSON 文件"
                type="file"
                accept=".json,.geojson,application/json"
                onChange={(e) => {
                  const file = e.target.files?.[0];
                  if (!file) return;
                  if (file.size > 200000) {
                    setError("文件不能超过 200 KB");
                    return;
                  }
                  setFilename(file.name);
                  void file
                    .text()
                    .then(setText)
                    .catch(() => setError("文件读取失败"));
                }}
              />
            </label>
            <div className="form-textarea">
              <label htmlFor="route-geojson">GeoJSON</label>
              <textarea
                id="route-geojson"
                required
                rows={5}
                maxLength={200000}
                value={text}
                onChange={(e) => setText(e.target.value)}
                placeholder='{"type":"LineString","coordinates":[...]}'
              />
            </div>
            {error && (
              <p className="form-error" role="alert">
                {error}
              </p>
            )}
            <div className="dialog-footer">
              <Button
                type="button"
                variant="outline"
                onClick={() => setOpen(false)}
              >
                取消
              </Button>
              <Button type="submit" disabled={busy}>
                <Check />
                校验并导入
              </Button>
            </div>
          </form>
        </DialogContent>
      </Dialog>
    </div>
  );
}

function Simulation({
  state,
  run,
  busy,
}: {
  state: Platform;
  run: Run;
  busy: boolean;
}) {
  const [filter, setFilter] = useState("all");
  const [search, setSearch] = useState("");
  const events = state.events.filter(
    (e) =>
      (filter === "all" || e.level === filter) &&
      `${e.message} ${e.entity} ${e.kind}`
        .toLowerCase()
        .includes(search.toLowerCase()),
  );
  return (
    <div className="simulation-page">
      <div className="section-title">
        <h2>演练控制</h2>
        <span className="mini-label">本地模拟 · 8× 路程时间</span>
      </div>
      <div className="simulation-controls">
        <div>
          <div className="simulation-icon">
            <FlaskConical size={22} />
          </div>
          <div>
            <h3>园区运输演练</h3>
            <p>
              {state.running ? "演练时钟运行中" : "演练时钟已暂停"} · 单次 tick
              = 1 s
            </p>
          </div>
          <Button
            variant={state.running ? "outline" : "default"}
            disabled={busy}
            onClick={() => {
              void run({
                type: "set_simulation",
                running: !state.running,
              }).catch(ignoreError);
            }}
          >
            {state.running ? <Pause /> : <Play />}
            {state.running ? "暂停" : "启动演练"}
          </Button>
        </div>
        <div>
          <div>
            <h3>暂停车端 ACK</h3>
            <p>路线保持待确认，不切换执行版本</p>
          </div>
          <Switch
            aria-label="暂停车端 ACK"
            checked={state.hold_ack}
            disabled={busy}
            onCheckedChange={(v) => {
              void run({
                type: "set_faults",
                hold_ack: v,
                fail_routing: state.fail_routing,
              }).catch(ignoreError);
            }}
          />
        </div>
        <div>
          <div>
            <h3>注入算路故障</h3>
            <p>新订单阻断，重算失败保留原路线</p>
          </div>
          <Switch
            aria-label="注入算路故障"
            checked={state.fail_routing}
            disabled={busy}
            onCheckedChange={(v) => {
              void run({
                type: "set_faults",
                hold_ack: state.hold_ack,
                fail_routing: v,
              }).catch(ignoreError);
            }}
          />
        </div>
      </div>
      <div className="section-title spaced">
        <h2>投递队列</h2>
        <span>
          持久化任务 · {state.tasks.filter((t) => t.state === "pending").length}{" "}
          条待确认
        </span>
      </div>
      <div className="table-scroll">
        <table>
          <thead>
            <tr>
              <th>任务</th>
              <th>会话</th>
              <th>路线版本</th>
              <th>状态</th>
              <th>创建时间</th>
            </tr>
          </thead>
          <tbody>
            {state.tasks
              .slice()
              .reverse()
              .map((t) => (
                <tr key={t.id}>
                  <td className="mono">{short(t.id)}</td>
                  <td className="mono">{short(t.session_id)}</td>
                  <td>v{t.revision}</td>
                  <td>
                    <Status value={t.state} />
                  </td>
                  <td>{time(t.created_at)}</td>
                </tr>
              ))}
          </tbody>
        </table>
      </div>
      {!state.tasks.length && <Empty>暂无投递任务</Empty>}
      <div className="section-title spaced">
        <h2>事件审计</h2>
        <Button
          size="sm"
          variant="outline"
          onClick={() => download("autonomy-audit.json", events)}
        >
          <ArrowDownToLine />
          导出
        </Button>
      </div>
      <div className="page-toolbar">
        <div className="inline-search">
          <Search size={15} />
          <input
            aria-label="搜索审计"
            placeholder="搜索事件、会话 ID"
            value={search}
            onChange={(e) => setSearch(e.target.value)}
          />
        </div>
        <Select
          aria-label="审计级别"
          value={filter}
          onChange={(e) => setFilter(e.target.value)}
        >
          <option value="all">全部级别</option>
          <option value="info">信息</option>
          <option value="warning">警告</option>
          <option value="error">错误</option>
        </Select>
        <span className="toolbar-spacer" />
        <span className="muted">{events.length} 条</span>
      </div>
      <div className="audit-rows">
        {events.slice(0, 100).map((e) => (
          <div className={`audit-row ${e.level}`} key={e.id}>
            <time>{time(e.at)}</time>
            <span className="audit-level">{e.level.toUpperCase()}</span>
            <div>
              <p>{e.message}</p>
              <small className="mono">
                {e.kind} · {e.entity}
              </small>
            </div>
            <span className="event-source">模拟车端 / 本地调度</span>
          </div>
        ))}
      </div>
      {!events.length && <Empty>暂无匹配的审计事件</Empty>}
    </div>
  );
}

export default function App() {
  const hashPage = (): Page =>
    navigation.some((n) => n.id === location.hash.slice(1))
      ? location.hash.slice(1)
      : "overview";
  const [page, setPage] = useState<Page>(hashPage);
  const [mobileNav, setMobileNav] = useState(false);
  const [selected, setSelected] = useState("AV-01");
  const [orderOpen, setOrderOpen] = useState(false);
  const {
    data: state,
    error,
    isPending,
    refetch,
    connected,
    command: run,
    busy,
    isFetching,
  } = usePlatform();
  useEffect(() => {
    const listener = () => {
      setPage(hashPage());
      setMobileNav(false);
    };
    window.addEventListener("hashchange", listener);
    return () => window.removeEventListener("hashchange", listener);
  }, []);
  const go = (id: string) => {
    location.hash = id;
    setPage(id);
    setMobileNav(false);
  };
  const title = navigation.find((n) => n.id === page)?.label || "运营工作台";
  const descriptions: Record<string, string> = {
    overview: "车辆、任务与导航状态",
    orders: "运输任务与履约记录",
    sessions: "路线投递、确认与版本追踪",
    odd: "运行范围、版本与同步确认",
    providers: "地图服务、车端桥接与路线来源",
    simulation: "故障注入、投递队列与审计事件",
  };
  return (
    <div className="app-shell">
      {mobileNav && (
        <button
          className="mobile-scrim"
          aria-label="收起导航"
          onClick={() => setMobileNav(false)}
        />
      )}
      <aside className={`sidebar ${mobileNav ? "open" : ""}`}>
        <a className="brand" href="#overview" aria-label="Autonomy 工作台">
          <span className="brand-symbol">
            <Navigation size={22} strokeWidth={2} />
          </span>
          <span>
            Autonomy<small>无人车运营平台</small>
          </span>
        </a>
        <div className="workspace-label">
          <span className="workspace-icon">Z</span>
          <div>
            <strong>ZERON WORKSPACE</strong>
            <span>阳江园区</span>
          </div>
          <ShieldCheck size={15} />
        </div>
        <span className="nav-group-label">运行管理</span>
        <nav>
          {navigation.map((n) => (
            <a
              key={n.id}
              href={`#${n.id}`}
              aria-label={n.label}
              aria-current={page === n.id ? "page" : undefined}
              className={page === n.id ? "active" : ""}
            >
              <n.icon size={18} />
              <span>{n.label}</span>
              {n.id === "sessions" &&
                !!state?.tasks.filter((t) => t.state === "pending").length && (
                  <span className="nav-count">
                    {state.tasks.filter((t) => t.state === "pending").length}
                  </span>
                )}
            </a>
          ))}
        </nav>
        <div className="sidebar-bottom">
          <div className="environment">
            <span className="environment-icon">
              <FlaskConical size={16} />
            </span>
            <div>
              <strong>本地模拟环境</strong>
              <span>实车连接已禁用</span>
            </div>
            <i />
          </div>
          <div className="operator">
            <span className="avatar">调</span>
            <div>
              <strong>本地调度员</strong>
              <span>Simulator operator</span>
            </div>
          </div>
        </div>
      </aside>
      <div className="app-main">
        <header className="topbar">
          <Button
            className="mobile-menu"
            size="icon-sm"
            variant="ghost"
            aria-label="打开导航"
            onClick={() => setMobileNav(true)}
          >
            <Menu />
          </Button>
          <div className="breadcrumbs">
            <span>运行管理</span>
            <ChevronRight size={13} />
            <strong>{title}</strong>
          </div>
          <div className="topbar-right">
            <span className="simulation-badge">
              <FlaskConical size={12} />
              SIMULATION
            </span>
            <span className="topbar-status">
              {connected ? <Wifi size={14} /> : <WifiOff size={14} />}
              {connected ? "本地连接" : "连接中断"}
            </span>
            <span className="avatar small">调</span>
          </div>
        </header>
        <main>
          <div className="page-heading">
            <div>
              <div className="eyebrow">AUTONOMY / {page.toUpperCase()}</div>
              <h1>{title}</h1>
              <p>{descriptions[page]}</p>
            </div>
            <div className="heading-actions">
              <Tip label="刷新数据">
                <Button
                  size="icon"
                  variant="outline"
                  aria-label="刷新数据"
                  onClick={() => {
                    void refetch();
                  }}
                >
                  <RefreshCw className={isFetching ? "spin" : ""} />
                </Button>
              </Tip>
              {state && (
                <>
                  <Button
                    className="simulation-run"
                    variant="outline"
                    disabled={busy}
                    onClick={() => {
                      void run({
                        type: "set_simulation",
                        running: !state.running,
                      }).catch(ignoreError);
                    }}
                  >
                    {state.running ? <Pause /> : <Play />}
                    {state.running ? "暂停演练" : "启动演练"}
                  </Button>
                  <Button disabled={busy} onClick={() => setOrderOpen(true)}>
                    <Plus />
                    新建订单
                  </Button>
                </>
              )}
            </div>
          </div>
          {error && (
            <div className="connection-error" role="alert">
              <WifiOff size={18} />
              <div>
                <strong>服务连接失败</strong>
                <p>
                  未加载任何替代演示数据。请检查 Rust API 与独立 MySQL 服务。
                </p>
              </div>
              <Button
                variant="outline"
                onClick={() => {
                  void refetch();
                }}
              >
                重试
              </Button>
            </div>
          )}
          {isPending ? (
            <div className="loading-state">
              <Loader2 className="spin" />
              正在读取模拟环境
            </div>
          ) : !state ? (
            <Empty>当前无法读取平台状态</Empty>
          ) : (
            <>
              {page === "overview" && (
                <Overview
                  state={state}
                  selected={selected}
                  setSelected={setSelected}
                  run={run}
                  busy={busy}
                  connected={connected}
                />
              )}
              {page === "orders" && (
                <Orders
                  state={state}
                  run={run}
                  busy={busy}
                  onSession={(v) => {
                    setSelected(v);
                    go("sessions");
                  }}
                />
              )}
              {page === "sessions" && (
                <Sessions
                  key={selected}
                  state={state}
                  run={run}
                  busy={busy}
                  selected={selected}
                  setSelected={setSelected}
                />
              )}
              {page === "odd" && <Odd state={state} run={run} busy={busy} />}
              {page === "providers" && (
                <Providers state={state} run={run} busy={busy} />
              )}
              {page === "simulation" && (
                <Simulation state={state} run={run} busy={busy} />
              )}
              <OrderDialog
                state={state}
                open={orderOpen}
                setOpen={setOrderOpen}
                run={run}
                busy={busy}
                onCreated={(vehicle) => {
                  setSelected(vehicle);
                  go("sessions");
                }}
              />
            </>
          )}
          <footer className="app-footer">
            <span>
              <ShieldCheck size={12} />
              模拟数据 · 未连接实车 / 生产服务
            </span>
            <span>
              RUST API <i />
              {state ? `REV ${state.revision}` : "OFFLINE"}
            </span>
          </footer>
        </main>
      </div>
    </div>
  );
}
