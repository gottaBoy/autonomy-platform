import { clsx, type ClassValue } from "clsx";
import { twMerge } from "tailwind-merge";

export const cn = (...inputs: ClassValue[]) => twMerge(clsx(inputs));
export const time = (at: string) =>
  new Date(at).toLocaleTimeString("zh-CN", { hour12: false });
export const short = (id: string) => id.slice(-8).toUpperCase();
export const meters = (distance: number) =>
  distance >= 1000 ? `${(distance / 1000).toFixed(2)} km` : `${distance} m`;
