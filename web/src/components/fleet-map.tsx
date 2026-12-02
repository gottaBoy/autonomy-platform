import { lazy, Suspense } from "react";
import { Loader2 } from "lucide-react";
import type { FleetMapProps } from "./map";

const Map = lazy(() =>
  import("./map").then((module) => ({ default: module.FleetMap })),
);

export function FleetMap(props: FleetMapProps) {
  return (
    <Suspense
      fallback={
        <div className={`fleet-map ${props.compact ? "compact-map" : ""}`}>
          <div className="loading-state">
            <Loader2 className="spin" />
            正在加载园区
          </div>
        </div>
      }
    >
      <Map {...props} />
    </Suspense>
  );
}
