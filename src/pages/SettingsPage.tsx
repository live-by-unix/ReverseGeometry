import { useEffect, useState } from "react";
import { useApp } from "../context";
import { api, OperationRow, ProtonTool } from "../services/api";
import { Card, SectionTitle, Badge, Button, Loading, InfoRow } from "../components/ui";
import { FolderOpen, Download, RefreshCw, ExternalLink } from "lucide-react";
import { open } from "@tauri-apps/plugin-dialog";
import { revealItemInDir, openUrl } from "@tauri-apps/plugin-opener";

const isLinux = navigator.userAgent.toLowerCase().includes("linux");

export function SettingsPage() {
  const { settings, updateSettings, toast, status, refreshStatus } = useApp();
  const [history, setHistory] = useState<OperationRow[]>([]);
  const [proton, setProton] = useState<ProtonTool[] | null>(null);
  const [protonBusy, setProtonBusy] = useState(false);

  useEffect(() => {
    api.getOperationHistory(50).then(setHistory).catch(() => {});
    if (isLinux) api.listProtonTools().then(setProton).catch(() => setProton([]));
  }, []);

  if (!settings) return <Loading />;

  const pickDir = async (key: "steam_path_override" | "game_path_override") => {
    const p = await open({ directory: true });
    if (p && !Array.isArray(p)) updateSettings({ [key]: p } as never);
  };

  const installProton = async () => {
    setProtonBusy(true);
    try {
      const name = await api.installGeProton();
      toast(`Installed ${name} — restart Steam for it to appear`);
      setProton(await api.listProtonTools());
    } catch (e) {
      toast(String(e), "err");
    } finally {
      setProtonBusy(false);
    }
  };

  const selectProton = async (name: string | null) => {
    try {
      await api.selectProtonTool(name);
      toast(name ? `Compat tool set to ${name}` : "Restored Steam default");
      setProton(await api.listProtonTools());
      refreshStatus();
    } catch (e) {
      toast(String(e), "err");
    }
  };

  return (
    <div className="max-w-2xl space-y-4">
      <SectionTitle title="Settings" subtitle="Application configuration" />

      <Card>
        <h2 className="mb-3 font-semibold">General</h2>
        <div className="space-y-3">
          <label className="flex items-center justify-between text-sm">
            <span>Check for updates on startup</span>
            <input type="checkbox" checked={settings.check_updates} onChange={(e) => updateSettings({ check_updates: e.target.checked })} className="h-4 w-4 accent-[rgb(var(--accent))]" />
          </label>
          <div>
            <div className="mb-1 text-sm">Log level</div>
            <select value={settings.log_level} onChange={(e) => updateSettings({ log_level: e.target.value })} className="w-full rounded-lg border border-border bg-panel2 px-3 py-2 text-sm outline-none focus:border-accent">
              <option value="error">Error</option>
              <option value="warn">Warn</option>
              <option value="info">Info</option>
              <option value="debug">Debug</option>
            </select>
          </div>
        </div>
      </Card>

      <Card>
        <h2 className="mb-3 font-semibold">Paths</h2>
        <div className="space-y-3">
          <div>
            <div className="mb-1 text-sm">Steam installation override</div>
            <div className="flex gap-2">
              <input readOnly value={settings.steam_path_override ?? status?.steam?.root ?? ""} className="flex-1 rounded-lg border border-border bg-panel2 px-3 py-2 font-mono text-xs outline-none" />
              <Button variant="outline" onClick={() => pickDir("steam_path_override")}><FolderOpen className="h-4 w-4" /></Button>
              {settings.steam_path_override && (
                <Button variant="ghost" onClick={() => updateSettings({ steam_path_override: null })}>Clear</Button>
              )}
            </div>
            <p className="mt-1 text-xs text-muted">Auto-detected: {status?.steam?.root ?? "not found"}</p>
          </div>
          <div>
            <div className="mb-1 text-sm">Geometry Dash directory override</div>
            <div className="flex gap-2">
              <input readOnly value={settings.game_path_override ?? status?.game?.install.game_dir ?? ""} className="flex-1 rounded-lg border border-border bg-panel2 px-3 py-2 font-mono text-xs outline-none" />
              <Button variant="outline" onClick={() => pickDir("game_path_override")}><FolderOpen className="h-4 w-4" /></Button>
              {settings.game_path_override && (
                <Button variant="ghost" onClick={() => updateSettings({ game_path_override: null })}>Clear</Button>
              )}
            </div>
          </div>
        </div>
      </Card>

      <Card>
        <h2 className="mb-3 font-semibold">Save backups</h2>
        <div className="space-y-3">
          <label className="flex items-center justify-between text-sm">
            <span>Automatic backups</span>
            <input type="checkbox" checked={settings.auto_backup} onChange={(e) => updateSettings({ auto_backup: e.target.checked })} className="h-4 w-4 accent-[rgb(var(--accent))]" />
          </label>
          {settings.auto_backup && (
            <>
              <div>
                <div className="mb-1 text-sm">Interval (hours)</div>
                <input
                  type="number"
                  min={1}
                  value={settings.auto_backup_interval_hours}
                  onChange={(e) => updateSettings({ auto_backup_interval_hours: Math.max(1, parseInt(e.target.value) || 24) })}
                  className="w-28 rounded-lg border border-border bg-panel2 px-3 py-2 text-sm outline-none focus:border-accent"
                />
              </div>
              <div>
                <div className="mb-1 text-sm">Keep last N auto backups</div>
                <input
                  type="number"
                  min={1}
                  value={settings.backup_count_keep}
                  onChange={(e) => updateSettings({ backup_count_keep: Math.max(1, parseInt(e.target.value) || 10) })}
                  className="w-28 rounded-lg border border-border bg-panel2 px-3 py-2 text-sm outline-none focus:border-accent"
                />
              </div>
            </>
          )}
        </div>
      </Card>

      {isLinux && (
        <Card>
          <h2 className="mb-1 font-semibold">Proton / compatibility tools</h2>
          <p className="mb-3 text-xs text-muted">
            Tools installed here are managed in Steam's compatibilitytools.d. Valve Proton updates
            through Steam itself. New tools may require a Steam restart to appear.
          </p>
          {proton === null ? (
            <Loading label="Detecting tools…" />
          ) : proton.length === 0 ? (
            <p className="text-sm text-muted">No compatibility tools detected.</p>
          ) : (
            <div className="space-y-1.5">
              {proton.map((t) => (
                <div key={t.path} className="flex items-center justify-between rounded-lg border border-border px-3 py-2 text-sm">
                  <div>
                    <span className="font-medium">{t.name}</span>
                    <span className="ml-2 text-xs text-muted">{t.source}</span>
                  </div>
                  {t.selected ? (
                    <Badge tone="ok">Selected</Badge>
                  ) : (
                    <Button variant="outline" onClick={() => selectProton(t.name)}>Select</Button>
                  )}
                </div>
              ))}
            </div>
          )}
          <div className="mt-3 flex gap-2">
            <Button variant="outline" onClick={installProton} disabled={protonBusy}>
              {protonBusy ? <RefreshCw className="h-4 w-4 animate-spin" /> : <Download className="h-4 w-4" />}
              Install GE-Proton (latest)
            </Button>
            {status?.proton_selected && (
              <Button variant="ghost" onClick={() => selectProton(null)}>Restore Steam default</Button>
            )}
          </div>
        </Card>
      )}

      <Card>
        <h2 className="mb-3 font-semibold">Updates & diagnostics</h2>
        <div className="flex flex-wrap gap-2">
          <Button
            variant="outline"
            onClick={async () => {
              try {
                const u = await api.checkAppUpdate();
                toast(`Latest release: ${u.tag ?? "none"}`);
                if (u.html_url) openUrl(u.html_url);
              } catch (e) {
                toast(String(e), "err");
              }
            }}
          >
            <ExternalLink className="h-4 w-4" /> Check for updates
          </Button>
          <Button
            variant="outline"
            onClick={async () => {
              try {
                const p = await api.exportDiagnostics();
                toast(`Diagnostics written to ${p}`);
                revealItemInDir(p).catch(() => {});
              } catch (e) {
                toast(String(e), "err");
              }
            }}
          >
            <Download className="h-4 w-4" /> Export diagnostics
          </Button>
        </div>
        <p className="mt-2 text-xs text-muted">
          Diagnostics never include passwords, tokens, or other secrets.
        </p>
      </Card>

      <Card>
        <h2 className="mb-3 font-semibold">About</h2>
        <InfoRow label="Version" value={status?.app_version ?? "—"} />
        <InfoRow label="License" value="BSD 3-Clause" />
        <p className="mt-2 text-xs text-muted">
          ReverseGeometry is an independent companion app and is not affiliated with RobTop Games,
          Steam, or the Geode team.
        </p>
      </Card>

      <Card>
        <h2 className="mb-3 font-semibold">Recent operations</h2>
        {history.length === 0 ? (
          <p className="text-sm text-muted">No operations recorded yet.</p>
        ) : (
          <div className="space-y-1">
            {history.slice(0, 20).map((h, i) => (
              <div key={i} className="flex items-center justify-between text-xs">
                <span className="font-mono">{h.operation}{h.target ? ` · ${h.target}` : ""}</span>
                <span className="text-muted">{new Date(h.created_at * 1000).toLocaleString()}</span>
              </div>
            ))}
          </div>
        )}
      </Card>
    </div>
  );
}
