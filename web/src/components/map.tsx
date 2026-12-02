import { useEffect, useRef, useState } from "react";
import maplibregl, {
  type GeoJSONSource,
  type Map as MapType,
} from "maplibre-gl";
import { Crosshair, Layers2, Minus, Plus } from "lucide-react";
import type { FeatureCollection, Feature, Geometry, Polygon } from "geojson";
import type { Platform, Position } from "@/lib/types";
import { Button } from "@/components/ui/button";
import { Tip } from "@/components/ui/controls";
import "maplibre-gl/dist/maplibre-gl.css";

const nodes = [
  [111.839, 21.6942],
  [111.842, 21.6942],
  [111.845, 21.6942],
  [111.848, 21.6942],
  [111.839, 21.697],
  [111.842, 21.697],
  [111.845, 21.697],
  [111.848, 21.697],
  [111.839, 21.6998],
  [111.842, 21.6998],
  [111.845, 21.6998],
  [111.848, 21.6998],
];
const edges = [
  [0, 1],
  [1, 2],
  [2, 3],
  [4, 5],
  [5, 6],
  [6, 7],
  [8, 9],
  [9, 10],
  [10, 11],
  [0, 4],
  [4, 8],
  [1, 5],
  [5, 9],
  [2, 6],
  [6, 10],
  [3, 7],
  [7, 11],
];
const feature = (
  type: Geometry["type"],
  coordinates: unknown,
  properties = {},
): Feature => ({
  type: "Feature",
  geometry: { type, coordinates } as Geometry,
  properties,
});
const collection = (features: Feature[]): FeatureCollection => ({
  type: "FeatureCollection",
  features,
});
const roads = collection(
  edges.map(([a, b]) => feature("LineString", [nodes[a], nodes[b]])),
);
const buildings = collection(
  [
    [111.8394, 21.69465, 111.8414, 21.6964, "物流仓储 A"],
    [111.8425, 21.69465, 111.8445, 21.6964, "装卸作业区"],
    [111.8455, 21.69465, 111.8475, 21.6964, "东侧配送中心"],
    [111.8394, 21.6975, 111.8414, 21.69925, "综合仓储 B"],
    [111.8425, 21.6975, 111.8445, 21.69925, "设备维护中心"],
    [111.8455, 21.6975, 111.8475, 21.69925, "新能源场站"],
  ].map(([w, s, e, n, name], index) =>
    feature(
      "Polygon",
      [
        [
          [w, s],
          [e, s],
          [e, n],
          [w, n],
          [w, s],
        ],
      ],
      { name, index },
    ),
  ),
);
const water = collection([
  feature("Polygon", [
    [
      [111.8501, 21.691],
      [111.852, 21.691],
      [111.852, 21.703],
      [111.8508, 21.703],
      [111.8501, 21.691],
    ],
  ]),
]);
const labels = collection(
  buildings.features.map((f) => {
    const points = (f.geometry as Polygon).coordinates[0];
    return feature(
      "Point",
      [(points[0][0] + points[2][0]) / 2, (points[0][1] + points[2][1]) / 2],
      f.properties || {},
    );
  }),
);

function symbolImage(text: string, color: string) {
  const canvas = document.createElement("canvas");
  canvas.width = 300;
  canvas.height = 46;
  const ctx = canvas.getContext("2d")!;
  ctx.font = "500 20px system-ui, sans-serif";
  ctx.textAlign = "center";
  ctx.textBaseline = "middle";
  ctx.fillStyle = color;
  ctx.fillText(text, 150, 23);
  return ctx.getImageData(0, 0, 300, 46);
}

function vehicleImage() {
  const canvas = document.createElement("canvas");
  canvas.width = 64;
  canvas.height = 64;
  const ctx = canvas.getContext("2d")!;
  ctx.fillStyle = "#fff";
  ctx.beginPath();
  ctx.arc(32, 32, 28, 0, Math.PI * 2);
  ctx.fill();
  ctx.strokeStyle = "#147d64";
  ctx.lineWidth = 2;
  ctx.stroke();
  ctx.fillStyle = "#147d64";
  ctx.fillRect(17, 23, 22, 17);
  ctx.fillRect(39, 27, 8, 13);
  ctx.fillStyle = "#d9eee4";
  ctx.fillRect(40, 28, 6, 6);
  ctx.fillStyle = "#253b34";
  ctx.beginPath();
  ctx.arc(23, 42, 4, 0, Math.PI * 2);
  ctx.arc(41, 42, 4, 0, Math.PI * 2);
  ctx.fill();
  return ctx.getImageData(0, 0, 64, 64);
}

export interface FleetMapProps {
  state: Platform;
  selected: string;
  onSelect: (id: string) => void;
  compact?: boolean;
  boundary?: Position[];
  draftBoundary?: Position[];
  routePreview?: Position[];
  boundaryLabel?: string;
}
export function FleetMap({
  state,
  selected,
  onSelect,
  compact,
  boundary,
  draftBoundary,
  routePreview,
  boundaryLabel,
}: FleetMapProps) {
  const container = useRef<HTMLDivElement>(null);
  const map = useRef<MapType | null>(null);
  const select = useRef(onSelect);
  select.current = onSelect;
  const [ready, setReady] = useState(false);
  const [error, setError] = useState(false);
  const [routesVisible, setRoutesVisible] = useState(true);

  useEffect(() => {
    if (!container.current) return;
    const m = new maplibregl.Map({
      container: container.current,
      center: [111.8434, 21.697],
      zoom: 15.95,
      minZoom: 13.7,
      maxZoom: 18.5,
      attributionControl: false,
      style: {
        version: 8,
        sources: {},
        layers: [
          {
            id: "background",
            type: "background",
            paint: { "background-color": "#f0f2ef" },
          },
        ],
      },
    });
    map.current = m;
    m.on("error", () => setError(true));
    m.on("load", () => {
      m.fitBounds(
        [
          [111.8371, 21.6925],
          [111.8501, 21.7015],
        ],
        { padding: 32, duration: 0 },
      );
      const add = (id: string, data: FeatureCollection) =>
        m.addSource(id, { type: "geojson", data });
      add("water", water);
      add("roads", roads);
      add("buildings", buildings);
      add("labels", labels);
      for (const id of [
        "odd",
        "draft",
        "vertices",
        "preview",
        "routes",
        "pending",
        "stations",
        "vehicles",
      ])
        add(id, collection([]));
      m.addLayer({
        id: "water",
        type: "fill",
        source: "water",
        paint: { "fill-color": "#ccdee2" },
      });
      m.addLayer({
        id: "odd-fill",
        type: "fill",
        source: "odd",
        paint: { "fill-color": "#cce5d8", "fill-opacity": 0.14 },
      });
      m.addLayer({
        id: "odd-line",
        type: "line",
        source: "odd",
        paint: {
          "line-color": "#6ca88e",
          "line-width": 1.5,
          "line-dasharray": [4, 4],
        },
      });
      m.addLayer({
        id: "building-fill",
        type: "fill",
        source: "buildings",
        paint: {
          "fill-color": ["match", ["get", "index"], 4, "#dce6df", "#e0e4e2"],
          "fill-outline-color": "#d0d7d3",
        },
      });
      m.addLayer({
        id: "road-casing",
        type: "line",
        source: "roads",
        paint: { "line-color": "#d3d9d5", "line-width": 20 },
        layout: { "line-cap": "round", "line-join": "round" },
      });
      m.addLayer({
        id: "road-fill",
        type: "line",
        source: "roads",
        paint: { "line-color": "#fff", "line-width": 16 },
        layout: { "line-cap": "round", "line-join": "round" },
      });
      m.addLayer({
        id: "road-dash",
        type: "line",
        source: "roads",
        paint: {
          "line-color": "#d8dcd9",
          "line-width": 1,
          "line-dasharray": [4, 6],
        },
      });
      m.addLayer({
        id: "route-shadow",
        type: "line",
        source: "routes",
        paint: { "line-color": "#fff", "line-width": 8 },
        layout: { "line-cap": "round", "line-join": "round" },
      });
      m.addLayer({
        id: "routes",
        type: "line",
        source: "routes",
        paint: {
          "line-color": ["case", ["get", "selected"], "#147d64", "#78b1aa"],
          "line-width": ["case", ["get", "selected"], 5, 3],
          "line-opacity": 0.95,
        },
        layout: { "line-cap": "round", "line-join": "round" },
      });
      m.addLayer({
        id: "pending",
        type: "line",
        source: "pending",
        paint: {
          "line-color": "#d39138",
          "line-width": 4,
          "line-dasharray": [2, 2],
        },
      });
      m.addLayer({
        id: "stations",
        type: "circle",
        source: "stations",
        paint: {
          "circle-radius": 5,
          "circle-color": "#fff",
          "circle-stroke-color": "#748b7e",
          "circle-stroke-width": 2,
        },
      });
      m.addImage("vehicle", vehicleImage(), { pixelRatio: 2 });
      buildings.features.forEach((f) => {
        const name = String(f.properties?.name);
        m.addImage(name, symbolImage(name, "#8c9890"), { pixelRatio: 2 });
      });
      m.addLayer({
        id: "labels",
        type: "symbol",
        source: "labels",
        layout: {
          "icon-image": ["get", "name"],
          "icon-size": 0.85,
          "icon-allow-overlap": true,
        },
      });
      m.addLayer({
        id: "vehicles",
        type: "symbol",
        source: "vehicles",
        layout: {
          "icon-image": "vehicle",
          "icon-size": ["case", ["get", "selected"], 1.15, 0.9],
          "icon-allow-overlap": true,
        },
      });
      m.addLayer({
        id: "draft-line",
        type: "line",
        source: "draft",
        paint: {
          "line-color": "#bb8a38",
          "line-width": 2.5,
          "line-dasharray": [3, 2],
        },
      });
      m.addLayer({
        id: "draft-vertices",
        type: "circle",
        source: "vertices",
        paint: {
          "circle-radius": 4,
          "circle-color": "#fff",
          "circle-stroke-color": "#bb8a38",
          "circle-stroke-width": 2,
        },
      });
      m.addLayer({
        id: "route-preview",
        type: "line",
        source: "preview",
        paint: {
          "line-color": "#4c80b1",
          "line-width": 5,
          "line-opacity": 0.9,
        },
        layout: { "line-cap": "round", "line-join": "round" },
      });
      m.on("click", "vehicles", (event) => {
        const id = event.features?.[0]?.properties?.id;
        if (typeof id === "string") select.current(id);
      });
      m.on("mouseenter", "vehicles", () => {
        m.getCanvas().style.cursor = "pointer";
      });
      m.on("mouseleave", "vehicles", () => {
        m.getCanvas().style.cursor = "";
      });
      setReady(true);
    });
    const observer = new ResizeObserver(() => m.resize());
    observer.observe(container.current);
    return () => {
      observer.disconnect();
      m.remove();
      map.current = null;
    };
  }, []);
  useEffect(() => {
    const m = map.current;
    if (!ready || !m) return;
    const data = (id: string, features: Feature[]) =>
      (m.getSource(id) as GeoJSONSource).setData(collection(features));
    const odd = state.odd_versions.at(-1)!;
    data("odd", [feature("Polygon", [boundary ?? odd.boundary])]);
    data("draft", draftBoundary ? [feature("LineString", draftBoundary)] : []);
    data(
      "vertices",
      draftBoundary
        ? draftBoundary.slice(0, -1).map((p) => feature("Point", p))
        : [],
    );
    data(
      "preview",
      routesVisible && routePreview
        ? [feature("LineString", routePreview)]
        : [],
    );
    data(
      "stations",
      state.stations.map((s) => feature("Point", s.position)),
    );
    data(
      "vehicles",
      state.vehicles.map((v) =>
        feature("Point", v.position, { id: v.id, selected: v.id === selected }),
      ),
    );
    const current =
      routePreview || draftBoundary
        ? []
        : state.sessions.filter(
            (s) => !["arrived", "cancelled"].includes(s.state),
          );
    data(
      "routes",
      routesVisible
        ? current.flatMap((s) => {
            if (s.active_revision === null) return [];
            const route = s.routes.find(
              (r) => r.revision === s.active_revision,
            );
            return route
              ? [
                  feature("LineString", route.geometry, {
                    selected: s.vehicle_id === selected,
                  }),
                ]
              : [];
          })
        : [],
    );
    data(
      "pending",
      routesVisible
        ? current.flatMap((s) =>
            s.pending_revision || s.active_revision === null
              ? [
                  feature(
                    "LineString",
                    s.routes.find(
                      (r) =>
                        r.revision ===
                        (s.pending_revision ?? s.routes.at(-1)!.revision),
                    )!.geometry,
                  ),
                ]
              : [],
          )
        : [],
    );
  }, [
    state,
    selected,
    ready,
    routesVisible,
    boundary,
    draftBoundary,
    routePreview,
  ]);
  return (
    <div
      className={`fleet-map ${compact ? "compact-map" : ""}`}
      data-testid="fleet-map"
    >
      <div ref={container} className="map-canvas" />
      <div className="map-top-label">
        <span className="map-site-dot" />
        {boundaryLabel || "阳江 · 园区演练场"} <span>WGS84</span>
      </div>
      <div className="map-controls">
        <Tip label="放大">
          <Button
            variant="outline"
            size="icon-sm"
            aria-label="放大"
            onClick={() => map.current?.zoomIn()}
          >
            <Plus />
          </Button>
        </Tip>
        <Tip label="缩小">
          <Button
            variant="outline"
            size="icon-sm"
            aria-label="缩小"
            onClick={() => map.current?.zoomOut()}
          >
            <Minus />
          </Button>
        </Tip>
        <Tip label="复位视野">
          <Button
            variant="outline"
            size="icon-sm"
            aria-label="复位视野"
            onClick={() =>
              map.current?.fitBounds(
                [
                  [111.837, 21.6925],
                  [111.85, 21.7015],
                ],
                { padding: 36, duration: 600 },
              )
            }
          >
            <Crosshair />
          </Button>
        </Tip>
        <Tip label={routesVisible ? "隐藏路线" : "显示路线"}>
          <Button
            variant="outline"
            size="icon-sm"
            aria-label="切换路线显示"
            aria-pressed={routesVisible}
            onClick={() => setRoutesVisible((v) => !v)}
          >
            <Layers2 />
          </Button>
        </Tip>
      </div>
      <div className="map-legend">
        {!draftBoundary && (
          <span>
            <i className={routePreview ? "legend-preview" : "legend-route"} />
            {routePreview ? "导入路线" : "执行路线"}
          </span>
        )}
        {!routePreview && (
          <span>
            <i className="legend-pending" />
            {draftBoundary ? "围栏草稿" : "规划 / 待确认"}
          </span>
        )}
        <span>
          <i className="legend-odd" />
          ODD 边界
        </span>
      </div>
      <div className="map-attribution">
        本地合成场景 · 非真实道路 / 非导航底图
      </div>
      {error && (
        <div className="map-error" role="alert">
          地图渲染不可用，车辆与会话仍可在列表查看。
        </div>
      )}
    </div>
  );
}
