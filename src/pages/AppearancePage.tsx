import React from "react";
import { useApp } from "../context";
import { Card, SectionTitle, Badge } from "../components/ui";
import { Sun, Moon, Monitor } from "lucide-react";

const ACCENTS = ["#7c5cff", "#3b82f6", "#10b981", "#f59e0b", "#ef4444", "#ec4899", "#14b8a6", "#f97316"];

export function AppearancePage() {
  const { settings, updateSettings } = useApp();
  if (!settings) return null;

  const themeBtn = (v: string, label: string, icon: React.ReactNode) => (
    <button
      onClick={() => updateSettings({ theme: v })}
      className={`flex flex-1 items-center justify-center gap-2 rounded-lg border px-3 py-2 text-sm ${
        settings.theme === v ? "border-accent bg-accent/10 text-accent" : "border-border text-muted hover:bg-panel2"
      }`}
    >
      {icon} {label}
    </button>
  );

  return (
    <div className="max-w-2xl">
      <SectionTitle title="Appearance" subtitle="Theme and interface customization" />

      <Card className="mb-4">
        <h2 className="mb-3 font-semibold">Theme</h2>
        <div className="flex gap-2">
          {themeBtn("dark", "Dark", <Moon className="h-4 w-4" />)}
          {themeBtn("light", "Light", <Sun className="h-4 w-4" />)}
          {themeBtn("system", "System", <Monitor className="h-4 w-4" />)}
        </div>
      </Card>

      <Card className="mb-4">
        <h2 className="mb-3 font-semibold">Accent color</h2>
        <div className="flex flex-wrap gap-2">
          {ACCENTS.map((c) => (
            <button
              key={c}
              onClick={() => updateSettings({ accent: c })}
              className={`h-8 w-8 rounded-full border-2 transition-transform ${
                settings.accent === c ? "border-text scale-110" : "border-transparent hover:scale-105"
              }`}
              style={{ backgroundColor: c }}
              title={c}
            />
          ))}
          <input
            type="color"
            value={settings.accent}
            onChange={(e) => updateSettings({ accent: e.target.value })}
            className="h-8 w-10 cursor-pointer rounded border border-border bg-panel2"
            title="Custom color"
          />
        </div>
      </Card>

      <Card className="mb-4">
        <h2 className="mb-3 font-semibold">Layout</h2>
        <div className="space-y-3">
          <label className="flex items-center justify-between text-sm">
            <span>Compact sidebar</span>
            <input
              type="checkbox"
              checked={settings.sidebar_compact}
              onChange={(e) => updateSettings({ sidebar_compact: e.target.checked })}
              className="h-4 w-4 accent-[rgb(var(--accent))]"
            />
          </label>
          <div>
            <div className="mb-1 text-sm">Interface density</div>
            <div className="flex gap-2">
              {["comfortable", "compact"].map((d) => (
                <button
                  key={d}
                  onClick={() => updateSettings({ density: d })}
                  className={`flex-1 rounded-lg border px-3 py-1.5 text-sm capitalize ${
                    settings.density === d ? "border-accent bg-accent/10 text-accent" : "border-border text-muted"
                  }`}
                >
                  {d}
                </button>
              ))}
            </div>
          </div>
        </div>
      </Card>

      <Card className="mb-4">
        <h2 className="mb-3 font-semibold">Motion</h2>
        <div className="space-y-3">
          <label className="flex items-center justify-between text-sm">
            <span>Animations</span>
            <input
              type="checkbox"
              checked={settings.animations}
              onChange={(e) => updateSettings({ animations: e.target.checked })}
              className="h-4 w-4 accent-[rgb(var(--accent))]"
            />
          </label>
          <label className="flex items-center justify-between text-sm">
            <span className="flex items-center gap-2">
              Reduced motion <Badge tone="muted">Accessibility</Badge>
            </span>
            <input
              type="checkbox"
              checked={settings.reduced_motion}
              onChange={(e) => updateSettings({ reduced_motion: e.target.checked })}
              className="h-4 w-4 accent-[rgb(var(--accent))]"
            />
          </label>
        </div>
      </Card>

      <Card>
        <h2 className="mb-3 font-semibold">Startup page</h2>
        <select
          value={settings.startup_page}
          onChange={(e) => updateSettings({ startup_page: e.target.value })}
          className="w-full rounded-lg border border-border bg-panel2 px-3 py-2 text-sm outline-none focus:border-accent"
        >
          <option value="home">Home</option>
          <option value="geode">Geode</option>
          <option value="mods">Mods</option>
          <option value="achievements">Achievements</option>
          <option value="saves">Saves</option>
          <option value="boomlings">Boomlings Account</option>
          <option value="appearance">Appearance</option>
          <option value="settings">Settings</option>
        </select>
      </Card>
    </div>
  );
}
