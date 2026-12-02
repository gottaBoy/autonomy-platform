export type Position = [number, number];
export interface Vehicle {
  id: string;
  name: string;
  plate: string;
  state: string;
  battery: number;
  position: Position;
  node: number;
  speed: number;
  session_id: string | null;
  observed_at: string;
}
export interface Order {
  id: string;
  vehicle_id: string;
  origin: string;
  destination: string;
  cargo: string;
  priority: string;
  state: string;
  created_at: string;
  session_id: string;
}
export interface RoutePlan {
  revision: number;
  odd_version: number;
  geometry: Position[];
  nodes: number[];
  distance_m: number;
  provider: string;
  session_reference: string;
  route_reference: string;
}
export interface Session {
  id: string;
  order_id: string;
  vehicle_id: string;
  state: string;
  routes: RoutePlan[];
  active_revision: number | null;
  pending_revision: number | null;
  progress: number;
  deviation_count: number;
  created_at: string;
}
export interface AuditEvent {
  id: string;
  at: string;
  kind: string;
  level: string;
  entity: string;
  message: string;
  source: string;
}
export interface Platform {
  revision: number;
  mode: "simulation";
  running: boolean;
  hold_ack: boolean;
  fail_routing: boolean;
  vehicles: Vehicle[];
  orders: Order[];
  sessions: Session[];
  tasks: {
    id: string;
    session_id: string;
    revision: number;
    state: string;
    ticks_remaining: number;
    created_at: string;
  }[];
  odd_versions: {
    version: number;
    speed_limit: number;
    synced: boolean;
    boundary: Position[];
    created_at: string;
  }[];
  events: AuditEvent[];
  imports: {
    id: string;
    name: string;
    geometry: Position[];
    point_count: number;
    distance_m: number;
    created_at: string;
    source: string;
    odd_version: number | null;
  }[];
  stations: { id: string; name: string; node: number; position: Position }[];
}
export type Command =
  | {
      type: "create_order";
      vehicle_id: string;
      destination: string;
      cargo: string;
      priority: string;
    }
  | { type: "dispatch" | "deviation" | "refresh_route"; session_id: string }
  | { type: "complete_order" | "cancel_order"; order_id: string }
  | { type: "set_simulation"; running: boolean }
  | { type: "set_faults"; hold_ack: boolean; fail_routing: boolean }
  | {
      type: "save_odd";
      speed_limit: number;
      boundary?: Position[];
      coordinate_system?: string;
      base_version?: number;
    }
  | { type: "sync_odd"; version?: number }
  | {
      type: "import_route";
      name: string;
      coordinates: Position[];
      coordinate_system: string;
    };
export interface CommandResult {
  revision: number;
  message: string;
  entity_id: string | null;
  replayed: boolean;
}
