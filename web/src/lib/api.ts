import { useEffect, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { toast } from "sonner";
import type { Command, CommandResult, Platform } from "./types";

async function json<T>(path: string, init?: RequestInit): Promise<T> {
  const response = await fetch(`/api/v1/${path}`, init);
  let body;
  try {
    body = await response.json();
  } catch {
    throw new Error(`服务响应不可用 (${response.status})，请检查 Rust API`);
  }
  if (!response.ok)
    throw new Error(body.error || `请求失败 (${response.status})`);
  return body as T;
}
export function usePlatform() {
  const client = useQueryClient();
  const [connected, setConnected] = useState(false);
  const query = useQuery({
    queryKey: ["platform"],
    queryFn: () => json<Platform>("snapshot"),
    refetchInterval: 5000,
    retry: 1,
  });
  useEffect(() => {
    const events = new EventSource("/api/v1/events");
    events.onopen = () => setConnected(true);
    events.onerror = () => setConnected(false);
    events.addEventListener("revision", () => {
      void client.invalidateQueries({ queryKey: ["platform"] });
    });
    return () => events.close();
  }, [client]);
  const mutation = useMutation({
    mutationFn: (command: Command) =>
      json<CommandResult>("commands", {
        method: "POST",
        headers: {
          "Content-Type": "application/json",
          "X-Platform-Intent": "local-simulator",
          "Idempotency-Key": crypto.randomUUID(),
        },
        body: JSON.stringify(command),
      }),
    onSuccess: (result) => {
      toast.success(result.message);
      void client.invalidateQueries({ queryKey: ["platform"] });
    },
    onError: (error) => toast.error(error.message),
  });
  return {
    ...query,
    connected,
    command: mutation.mutateAsync,
    busy: mutation.isPending,
  };
}
