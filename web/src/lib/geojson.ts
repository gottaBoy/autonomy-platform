import type { Position } from "./types";

function geometry(input: unknown): Record<string, unknown> {
  if (!input || typeof input !== "object")
    throw new Error("GeoJSON 须为 Geometry 或 Feature");
  const record = input as Record<string, unknown>;
  const properties = record.properties as Record<string, unknown> | undefined;
  if (
    record.crs !== undefined ||
    (properties?.coordinate_system !== undefined &&
      properties.coordinate_system !== "WGS84")
  ) {
    throw new Error("文件坐标声明不是 WGS84，不能覆盖或自动转换");
  }
  if (record.type === "Feature") return geometry(record.geometry);
  return record;
}

function positions(input: unknown, max: number): Position[] {
  if (
    !Array.isArray(input) ||
    input.length > max ||
    !input.every(
      (p) =>
        Array.isArray(p) &&
        p.length === 2 &&
        p.every((n) => typeof n === "number" && Number.isFinite(n)),
    )
  )
    throw new Error("坐标须为有限数值的二维经纬度");
  return input as Position[];
}

export function readPolygon(text: string): Position[] {
  const g = geometry(JSON.parse(text));
  if (
    g.type !== "Polygon" ||
    !Array.isArray(g.coordinates) ||
    g.coordinates.length !== 1
  ) {
    throw new Error("仅接受单环 GeoJSON Polygon，不支持孔洞或 MultiPolygon");
  }
  const ring = positions(g.coordinates[0], 257);
  if (
    ring.length < 4 ||
    ring[0][0] !== ring.at(-1)![0] ||
    ring[0][1] !== ring.at(-1)![1]
  ) {
    throw new Error("围栏须闭合，包含 3–256 个顶点");
  }
  return ring;
}

export function readLineString(text: string): Position[] {
  const g = geometry(JSON.parse(text));
  if (g.type !== "LineString")
    throw new Error("仅接受二维 GeoJSON LineString 或其 Feature");
  const points = positions(g.coordinates, 2000);
  if (points.length < 2) throw new Error("路线至少需要 2 个点");
  return points;
}

export function polygonFeature(boundary: Position[], version?: number) {
  return {
    type: "Feature",
    properties: {
      coordinate_system: "WGS84",
      ...(version === undefined ? {} : { version }),
    },
    geometry: { type: "Polygon", coordinates: [boundary] },
  };
}
