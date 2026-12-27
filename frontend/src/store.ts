import { create } from "zustand";

export type StreamRow = {
  config: Record<string, unknown>;
  metrics: Record<string, unknown>;
};

type Store = {
  theme: "dark" | "light";
  streams: StreamRow[];
  setTheme: (theme: "dark" | "light") => void;
  setStreams: (streams: StreamRow[]) => void;
};

export const useAppStore = create<Store>((set) => ({
  theme: "dark",
  streams: [],
  setTheme: (theme) => set({ theme }),
  setStreams: (streams) => set({ streams })
}));
