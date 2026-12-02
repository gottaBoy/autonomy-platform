import { test, expect } from "@playwright/test";
import {
  readLineString,
  readPolygon,
  polygonFeature,
} from "../src/lib/geojson";
import type { Position } from "../src/lib/types";

const ring: Position[] = [
  [111.8375, 21.6928],
  [111.8495, 21.6928],
  [111.8495, 21.7012],
  [111.8375, 21.7012],
  [111.8375, 21.6928],
];

test("GeoJSON polygon round trip preserves explicit version and coordinates", () => {
  expect(readPolygon(JSON.stringify(polygonFeature(ring, 7)))).toEqual(ring);
  expect(
    readLineString(
      JSON.stringify({ type: "LineString", coordinates: ring.slice(0, 2) }),
    ),
  ).toEqual(ring.slice(0, 2));
});
test("GeoJSON rejects holes, unclosed rings, wrong CRS and non-2D coordinates", () => {
  for (const value of [
    { type: "Polygon", coordinates: [ring, ring] },
    { type: "Polygon", coordinates: [ring.slice(0, -1)] },
    { ...polygonFeature(ring), properties: { coordinate_system: "GCJ02" } },
    { type: "Polygon", coordinates: [ring.map((p) => [...p, 1])] },
    { type: "MultiPolygon", coordinates: [[ring]] },
    {
      type: "Polygon",
      coordinates: [ring],
      crs: { type: "name", properties: { name: "EPSG:3857" } },
    },
  ])
    expect(() => readPolygon(JSON.stringify(value))).toThrow();
  for (const value of [
    null,
    {},
    { type: "LineString", coordinates: [[1, 2]] },
    {
      type: "LineString",
      coordinates: [
        [1, 2, 3],
        [1, 3, 4],
      ],
    },
  ]) {
    expect(() => readLineString(JSON.stringify(value))).toThrow();
  }
});
