import { useEffect, useState, type FormEvent } from "react";
import {
  ArrowDownToLine,
  Eye,
  Loader2,
  Pentagon,
  Plus,
  RefreshCw,
  Save,
  Settings2,
  ShieldCheck,
  Trash2,
  Undo2,
  Upload,
} from "lucide-react";
import { FleetMap } from "@/components/fleet-map";
import { Status } from "@/components/status";
import { Button } from "@/components/ui/button";
import { Input, Select, Tip } from "@/components/ui/controls";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogTitle,
} from "@/components/ui/dialog";
import { polygonFeature, readPolygon } from "@/lib/geojson";
import { time } from "@/lib/utils";
import type { Command, CommandResult, Platform, Position } from "@/lib/types";

type OddVersion = Platform["odd_versions"][number];
type Run = (command: Command) => Promise<CommandResult>;

function exportBoundary(version: OddVersion) {
  const url = URL.createObjectURL(
    new Blob(
      [
        JSON.stringify(
          polygonFeature(version.boundary, version.version),
          null,
          2,
        ),
      ],
      { type: "application/geo+json" },
    ),
  );
  const a = document.createElement("a");
  a.href = url;
  a.download = `odd-v${version.version}.geojson`;
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

function OddEditor({
  state,
  run,
  busy,
  close,
}: {
  state: Platform;
  run: Run;
  busy: boolean;
  close: () => void;
}) {
  const latest = state.odd_versions.at(-1)!;
  const [base, setBase] = useState(latest);
  const [limit, setLimit] = useState(base.speed_limit);
  const [vertices, setVertices] = useState(() =>
    base.boundary.slice(0, -1).map((p) => p.map(String)),
  );
  const [text, setText] = useState(() =>
    JSON.stringify(polygonFeature(base.boundary), null, 2),
  );
  const [mode, setMode] = useState<"vertices" | "geojson">("vertices");
  const [crs, setCrs] = useState("WGS84");
  const [error, setError] = useState("");
  const [file, setFile] = useState("");
  function draft(): Position[] {
    if (mode === "geojson") return readPolygon(text);
    const points = vertices.map(
      (p) => p.map((n) => (n.trim() === "" ? NaN : Number(n))) as Position,
    );
    if (points.length < 3 || !points.every((p) => p.every(Number.isFinite)))
      throw new Error("至少需要 3 个顶点，坐标不能为空");
    return [...points, points[0]];
  }
  let preview: Position[] | undefined;
  try {
    preview = draft();
  } catch {
    /* Invalid drafts stay editable; the server owns geometric validation. */
  }
  function reset(source: OddVersion) {
    setBase(source);
    setLimit(source.speed_limit);
    setVertices(source.boundary.slice(0, -1).map((p) => p.map(String)));
    setText(JSON.stringify(polygonFeature(source.boundary), null, 2));
    setCrs("WGS84");
    setError("");
    setFile("");
  }
  function switchMode(next: typeof mode) {
    if (next === mode) return;
    try {
      const ring = draft();
      if (next === "geojson")
        setText(JSON.stringify(polygonFeature(ring), null, 2));
      else setVertices(ring.slice(0, -1).map((p) => p.map(String)));
      setMode(next);
      setError("");
    } catch (e) {
      setError((e as Error).message);
    }
  }
  async function save(e: FormEvent) {
    e.preventDefault();
    setError("");
    try {
      await run({
        type: "save_odd",
        speed_limit: limit,
        boundary: draft(),
        coordinate_system: crs,
        base_version: base.version,
      });
      close();
    } catch (e) {
      setError((e as Error).message);
    }
  }
  return (
    <Dialog
      open
      onOpenChange={(open) => {
        if (!open && !busy) close();
      }}
    >
      <DialogContent className="odd-editor-content">
        <DialogTitle className="dialog-title">编辑 ODD 围栏</DialogTitle>
        <DialogDescription className="dialog-description">
          基于 v{base.version} · 单环 Polygon · 保存后等待模拟同步
        </DialogDescription>
        {base.version !== latest.version && (
          <div className="draft-conflict" role="alert">
            <span>ODD 已更新至 v{latest.version}，当前草稿基于旧版本。</span>
            <Button variant="outline" size="sm" onClick={() => reset(latest)}>
              <RefreshCw />
              加载最新版本
            </Button>
          </div>
        )}
        <form onSubmit={save}>
          <div className="odd-editor-grid">
            <div className="odd-editor-preview">
              <FleetMap
                state={state}
                selected=""
                onSelect={() => undefined}
                compact
                boundary={base.boundary}
                draftBoundary={preview}
                boundaryLabel={`ODD v${base.version} / 草稿`}
              />
              <div className="odd-draft-meta">
                <span>
                  {preview ? `${preview.length - 1} 个顶点` : "坐标未完整"}
                </span>
                <span>虚线：未保存草稿</span>
              </div>
            </div>
            <div className="odd-editor-fields">
              <div className="odd-editor-settings">
                <label htmlFor="odd-crs">
                  坐标系
                  <Select
                    id="odd-crs"
                    value={crs}
                    onChange={(e) => setCrs(e.target.value)}
                  >
                    <option value="WGS84">WGS84</option>
                    <option value="GCJ02">GCJ-02（不支持）</option>
                  </Select>
                </label>
                <label htmlFor="odd-limit">
                  限速 (km/h)
                  <Input
                    id="odd-limit"
                    type="number"
                    min={5}
                    max={25}
                    required
                    value={limit}
                    onChange={(e) => setLimit(Number(e.target.value))}
                  />
                </label>
              </div>
              <div className="odd-draft-toolbar">
                <div
                  className="filter-tabs"
                  role="group"
                  aria-label="围栏输入模式"
                >
                  <button
                    type="button"
                    aria-pressed={mode === "vertices"}
                    className={mode === "vertices" ? "selected" : ""}
                    onClick={() => switchMode("vertices")}
                  >
                    顶点
                  </button>
                  <button
                    type="button"
                    aria-pressed={mode === "geojson"}
                    className={mode === "geojson" ? "selected" : ""}
                    onClick={() => switchMode("geojson")}
                  >
                    GeoJSON
                  </button>
                </div>
                <div className="odd-draft-tools">
                  <Tip label="恢复草稿">
                    <Button
                      type="button"
                      variant="ghost"
                      size="icon-sm"
                      aria-label="恢复草稿"
                      onClick={() => reset(base)}
                    >
                      <Undo2 />
                    </Button>
                  </Tip>
                  <label className="odd-upload" title="导入围栏文件">
                    <Upload size={16} />
                    <input
                      aria-label="导入围栏文件"
                      type="file"
                      accept=".geojson,.json"
                      onChange={async (e) => {
                        const input = e.target;
                        const f = input.files?.[0];
                        if (!f) return;
                        try {
                          if (f.size > 100000)
                            throw new Error("围栏文件不能超过 100 KB");
                          const content = await f.text();
                          readPolygon(content);
                          setText(content);
                          setMode("geojson");
                          setFile(f.name);
                          setError("");
                        } catch (error) {
                          setError((error as Error).message);
                        } finally {
                          input.value = "";
                        }
                      }}
                    />
                  </label>
                </div>
              </div>
              {file && <p className="odd-import-name">{file}</p>}
              {mode === "vertices" ? (
                <div className="odd-vertex-editor">
                  <div className="odd-vertex-header">
                    <span>#</span>
                    <span>经度</span>
                    <span>纬度</span>
                    <span />
                  </div>
                  <div className="odd-vertex-list">
                    {vertices.map((point, i) => (
                      <div className="odd-vertex-row" key={i}>
                        <span>{i + 1}</span>
                        {point.map((value, axis) => (
                          <Input
                            key={axis}
                            type="number"
                            step="any"
                            required
                            aria-label={`顶点 ${i + 1} ${axis === 0 ? "经度" : "纬度"}`}
                            value={value}
                            onChange={(e) =>
                              setVertices((old) =>
                                old.map((p, j) =>
                                  j === i
                                    ? p.map((n, a) =>
                                        a === axis ? e.target.value : n,
                                      )
                                    : p,
                                ),
                              )
                            }
                          />
                        ))}
                        <Tip label="删除顶点">
                          <Button
                            type="button"
                            variant="ghost"
                            size="icon-sm"
                            aria-label={`删除顶点 ${i + 1}`}
                            disabled={vertices.length <= 3}
                            onClick={() =>
                              setVertices((old) =>
                                old.filter((_, j) => i !== j),
                              )
                            }
                          >
                            <Trash2 />
                          </Button>
                        </Tip>
                      </div>
                    ))}
                  </div>
                  <Button
                    type="button"
                    variant="ghost"
                    size="sm"
                    disabled={vertices.length >= 256}
                    onClick={() => {
                      const a = vertices.at(-1)!;
                      const b = vertices[0];
                      setVertices([
                        ...vertices,
                        a.map((n, axis) =>
                          String((Number(n) + Number(b[axis])) / 2),
                        ),
                      ]);
                    }}
                  >
                    <Plus />
                    添加顶点
                  </Button>
                </div>
              ) : (
                <div className="form-textarea">
                  <label htmlFor="odd-geojson">GeoJSON Polygon</label>
                  <textarea
                    id="odd-geojson"
                    rows={10}
                    maxLength={100000}
                    value={text}
                    onChange={(e) => setText(e.target.value)}
                    required
                  />
                </div>
              )}
            </div>
          </div>
          {error && (
            <p className="form-error odd-editor-error" role="alert">
              {error}
            </p>
          )}
          <div className="dialog-footer">
            <Button
              type="button"
              variant="outline"
              disabled={busy}
              onClick={close}
            >
              取消
            </Button>
            <Button
              type="submit"
              disabled={busy || base.version !== latest.version}
            >
              {busy ? <Loader2 className="spin" /> : <Save />}保存围栏版本
            </Button>
          </div>
        </form>
      </DialogContent>
    </Dialog>
  );
}

export function Odd({
  state,
  run,
  busy,
}: {
  state: Platform;
  run: Run;
  busy: boolean;
}) {
  const current = state.odd_versions.at(-1)!;
  const [previewVersion, setPreviewVersion] = useState<number | null>(null);
  const viewed =
    state.odd_versions.find((v) => v.version === previewVersion) || current;
  const [limit, setLimit] = useState(current.speed_limit);
  const [editing, setEditing] = useState(false);
  useEffect(
    () => setLimit(current.speed_limit),
    [current.version, current.speed_limit],
  );
  return (
    <div className="settings-page">
      <section>
        <div className="settings-heading">
          <div>
            <h2>阳江园区 ODD</h2>
            <p>版本化围栏与运行策略</p>
          </div>
          <span className={`plain-badge ${current.synced ? "green" : "amber"}`}>
            v{current.version} ·{" "}
            {current.synced ? "模拟同步已确认" : "等待同步"}
          </span>
        </div>
        <div className="odd-preview-bar">
          <span>
            当前预览 <strong>v{viewed.version}</strong> ·{" "}
            {viewed.boundary.length - 1} 个顶点
          </span>
          {viewed.version !== current.version && (
            <Button
              variant="ghost"
              size="sm"
              onClick={() => setPreviewVersion(null)}
            >
              <RefreshCw />
              查看最新
            </Button>
          )}
          <Button variant="outline" size="sm" onClick={() => setEditing(true)}>
            <Pentagon />
            编辑围栏
          </Button>
        </div>
        <div className="odd-map">
          <FleetMap
            state={state}
            selected=""
            onSelect={() => undefined}
            compact
            boundary={viewed.boundary}
            boundaryLabel={`阳江 · ODD v${viewed.version}`}
          />
        </div>
        <dl className="inline-properties">
          <div>
            <dt>坐标系</dt>
            <dd>WGS84</dd>
          </div>
          <div>
            <dt>预览限速</dt>
            <dd>{viewed.speed_limit} km/h</dd>
          </div>
          <div>
            <dt>运行条件</dt>
            <dd>封闭园区演练</dd>
          </div>
        </dl>
        <div className="section-title">
          <h2>版本历史</h2>
          <span>{state.odd_versions.length} 个版本</span>
        </div>
        <div className="table-scroll">
          <table>
            <thead>
              <tr>
                <th>版本</th>
                <th>顶点 / 限速</th>
                <th>供应商确认</th>
                <th>创建时间</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {state.odd_versions
                .slice()
                .reverse()
                .map((v) => (
                  <tr
                    key={v.version}
                    className={
                      viewed.version === v.version ? "selected-row" : ""
                    }
                  >
                    <td>
                      v{v.version}
                      {v.version === current.version && (
                        <span className="current-tag">最新</span>
                      )}
                    </td>
                    <td>
                      {v.boundary.length - 1} 点 · {v.speed_limit} km/h
                    </td>
                    <td>
                      <Status value={v.synced ? "acked" : "pending"} />
                    </td>
                    <td>{time(v.created_at)}</td>
                    <td>
                      <div className="table-actions">
                        <Tip label="预览版本">
                          <Button
                            variant="ghost"
                            size="icon-sm"
                            aria-label={`预览 ODD v${v.version}`}
                            onClick={() => setPreviewVersion(v.version)}
                          >
                            <Eye />
                          </Button>
                        </Tip>
                        <Tip label="导出围栏">
                          <Button
                            variant="ghost"
                            size="icon-sm"
                            aria-label={`导出 ODD v${v.version}`}
                            onClick={() => exportBoundary(v)}
                          >
                            <ArrowDownToLine />
                          </Button>
                        </Tip>
                      </div>
                    </td>
                  </tr>
                ))}
            </tbody>
          </table>
        </div>
      </section>
      <aside className="policy-panel">
        <div className="panel-heading">
          <span>
            <Settings2 size={15} />
            运行策略
          </span>
        </div>
        <form
          onSubmit={(e) => {
            e.preventDefault();
            void run({
              type: "save_odd",
              speed_limit: limit,
              base_version: current.version,
            }).catch(() => undefined);
          }}
        >
          <label>
            园区限速
            <div className="number-input">
              <Input
                aria-label="园区限速"
                type="number"
                min={5}
                max={25}
                step={1}
                value={limit}
                onChange={(e) => setLimit(Number(e.target.value))}
                required
              />
              <span>km/h</span>
            </div>
          </label>
          <dl className="detail-dl">
            <div>
              <dt>车辆类型</dt>
              <dd>无人运输车</dd>
            </div>
            <div>
              <dt>单车活动会话</dt>
              <dd>最多 1 个</dd>
            </div>
            <div>
              <dt>偏航重算上限</dt>
              <dd>3 次 / 会话</dd>
            </div>
          </dl>
          <Button disabled={busy} type="submit">
            <Plus />
            保存新版本
          </Button>
        </form>
        <div className="sync-section">
          <h3>供应商同步</h3>
          <p>local-graph-simulator</p>
          <Status value={current.synced ? "acked" : "pending"} />
          <Button
            variant="outline"
            disabled={busy || current.synced}
            onClick={() => {
              void run({ type: "sync_odd", version: current.version }).catch(
                () => undefined,
              );
            }}
          >
            <RefreshCw />
            同步当前版本
          </Button>
        </div>
        <p className="policy-note">
          <ShieldCheck size={15} />
          执行路线绑定原 ODD 版本；新围栏不会自动替换已确认路线。
        </p>
        <Button
          variant="ghost"
          size="sm"
          onClick={() => exportBoundary(viewed)}
        >
          <ArrowDownToLine />
          导出预览围栏
        </Button>
      </aside>
      {editing && (
        <OddEditor
          state={state}
          run={run}
          busy={busy}
          close={() => setEditing(false)}
        />
      )}
    </div>
  );
}
