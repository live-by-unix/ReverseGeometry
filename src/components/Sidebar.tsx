import React from "react";
import {
  Home,
  Package,
  Wrench,
  Trophy,
  Save,
  User,
  Palette,
  Settings as SettingsIcon,
  Hexagon,
} from "lucide-react";
import { useApp, PageId } from "../context";

const ITEMS: { id: PageId; label: string; icon: React.ElementType }[] = [
  { id: "home", label: "Home", icon: Home },
  { id: "geode", label: "Geode", icon: Package },
  { id: "mods", label: "Mods", icon: Wrench },
  { id: "achievements", label: "Achievements", icon: Trophy },
  { id: "saves", label: "Saves", icon: Save },
  { id: "boomlings", label: "Boomlings Account", icon: User },
  { id: "appearance", label: "Appearance", icon: Palette },
  { id: "settings", label: "Settings", icon: SettingsIcon },
];

export function Sidebar() {
  const { page, navigate, settings, status } = useApp();
  const compact = settings?.sidebar_compact ?? false;

  return (
    <aside
      className={`flex flex-col border-r border-border bg-panel ${
        compact ? "w-16" : "w-56"
      } transition-all duration-200`}
    >
      <div className="flex items-center gap-2 px-4 py-4">
        <Hexagon className="h-6 w-6 text-accent shrink-0" />
        {!compact && (
          <div className="leading-tight">
            <div className="font-semibold text-sm">ReverseGeometry</div>
            <div className="text-[11px] text-muted">v{status?.app_version ?? "…"}</div>
          </div>
        )}
      </div>
      <nav className="flex-1 px-2 space-y-1">
        {ITEMS.map(({ id, label, icon: Icon }) => (
          <button
            key={id}
            onClick={() => navigate(id)}
            title={compact ? label : undefined}
            className={`flex w-full items-center gap-3 rounded-lg px-3 py-2 text-sm transition-colors ${
              page === id
                ? "bg-accent/15 text-accent"
                : "text-muted hover:bg-panel2 hover:text-text"
            }`}
          >
            <Icon className="h-4 w-4 shrink-0" />
            {!compact && <span>{label}</span>}
            {id === "mods" && status && status.update_count > 0 && !compact && (
              <span className="ml-auto rounded-full bg-warn/20 px-1.5 text-[10px] text-warn">
                {status.update_count}
              </span>
            )}
          </button>
        ))}
      </nav>
      {!compact && (
        <div className="px-4 py-3 text-[11px] text-muted border-t border-border">
          Steam App 322170
        </div>
      )}
    </aside>
  );
}
