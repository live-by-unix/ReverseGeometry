import React, { createContext, useContext, useEffect, useState, useCallback } from "react";
import { api, Settings, StatusReport } from "./services/api";

interface AppContextValue {
  settings: Settings | null;
  updateSettings: (s: Partial<Settings>) => Promise<void>;
  status: StatusReport | null;
  refreshStatus: () => Promise<void>;
  navigate: (page: PageId) => void;
  page: PageId;
  toast: (msg: string, kind?: "ok" | "err" | "warn") => void;
  toasts: Toast[];
}

export type PageId =
  | "home"
  | "geode"
  | "mods"
  | "achievements"
  | "saves"
  | "boomlings"
  | "appearance"
  | "settings";

export interface Toast {
  id: number;
  msg: string;
  kind: "ok" | "err" | "warn";
}

const Ctx = createContext<AppContextValue | null>(null);

export function useApp(): AppContextValue {
  const v = useContext(Ctx);
  if (!v) throw new Error("useApp outside provider");
  return v;
}

function applyTheme(s: Settings) {
  const root = document.documentElement;
  let theme = s.theme;
  if (theme === "system") {
    theme = window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
  }
  root.setAttribute("data-theme", theme);
  root.style.setProperty("--accent", hexToRgb(s.accent));
  root.setAttribute("data-density", s.density);
  root.setAttribute("data-reduced-motion", String(s.reduced_motion || !s.animations));
}

function hexToRgb(hex: string): string {
  const m = hex.replace("#", "");
  const n = parseInt(m.length === 3 ? m.split("").map((c) => c + c).join("") : m, 16);
  if (Number.isNaN(n)) return "124 92 255";
  return `${(n >> 16) & 255} ${(n >> 8) & 255} ${n & 255}`;
}

export function AppProvider({ children }: { children: React.ReactNode }) {
  const [settings, setSettings] = useState<Settings | null>(null);
  const [status, setStatus] = useState<StatusReport | null>(null);
  const [page, setPage] = useState<PageId>("home");
  const [toasts, setToasts] = useState<Toast[]>([]);

  const toast = useCallback((msg: string, kind: "ok" | "err" | "warn" = "ok") => {
    const id = Date.now() + Math.random();
    setToasts((t) => [...t, { id, msg, kind }]);
    setTimeout(() => setToasts((t) => t.filter((x) => x.id !== id)), 5000);
  }, []);

  const refreshStatus = useCallback(async () => {
    try {
      setStatus(await api.getStatus());
    } catch {
      /* backend may be unavailable in browser dev */
    }
  }, []);

  useEffect(() => {
    api
      .getSettings()
      .then((s) => {
        setSettings(s);
        applyTheme(s);
        if (s.startup_page && s.startup_page !== "home") {
          setPage(s.startup_page as PageId);
        }
      })
      .catch(() => setSettings(null));
    refreshStatus();
  }, [refreshStatus]);

  const updateSettings = useCallback(
    async (patch: Partial<Settings>) => {
      setSettings((prev) => {
        const next = { ...(prev ?? ({} as Settings)), ...patch } as Settings;
        applyTheme(next);
        api.saveSettings(next).catch(() => {});
        return next;
      });
    },
    []
  );

  const value: AppContextValue = {
    settings,
    updateSettings,
    status,
    refreshStatus,
    navigate: setPage,
    page,
    toast,
    toasts,
  };
  return <Ctx.Provider value={value}>{children}</Ctx.Provider>;
}
