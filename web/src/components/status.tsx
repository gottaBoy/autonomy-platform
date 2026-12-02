import { cn } from "@/lib/utils";
const names: Record<string, string> = {
  idle: "空闲",
  assigned: "已指派",
  driving: "自动行驶",
  planned: "待下发",
  waiting_ack: "等待 ACK",
  active: "执行中",
  replanning: "重算待确认",
  arrived: "已到达",
  completed: "已履约",
  cancelled: "已取消",
  executing: "运输中",
  pending: "待确认",
  acked: "已确认",
  stale: "旧版本已拒绝",
  blocked: "ODD 阻断",
  superseded: "旧任务已撤销",
};
export function Status({ value }: { value: string }) {
  return (
    <span
      className={cn("status", {
        green: ["idle", "active", "driving", "acked", "completed"].includes(
          value,
        ),
        amber: ["waiting_ack", "replanning", "pending", "blocked"].includes(
          value,
        ),
      })}
    >
      <span />
      {names[value] || value}
    </span>
  );
}
