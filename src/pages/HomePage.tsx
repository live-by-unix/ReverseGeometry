import { useEffect, useState } from "react";
import { useApp } from "../context";
import { api } from "../services/api";
import { Card, SectionTitle, Badge, Button, Loading, InfoRow } from "../components/ui";
import { Play, RefreshCw, AlertTriangle, Download } from "lucide-react";
import { openUrl } from "@tauri-apps/plugin-opener";

export function HomePage() {
  const { status, refreshStatus, toast, navigate } = useApp();
  const [busy, setBusy] = useState(false);
  const [update, setUpdate] = useState<Record<string, string> | null>(null);

  useEffect(() => {
    refreshStatus();
    api
      .checkAppUpdate()
      .then(setUpdate)
      .catch(() => {});
  }, [refreshStatus]);

  const launch = async () => {
    setBusy(true);
    try {
      await api.launchGame();
      toast("Launch requested via Steam");
      setTimeout(refreshStatus, 3000);
    } catch (e) {
      toast(String(e), "err");
    } finally {
      setBusy(false);
    }
  };

  if (!status) return <Loading label="Detecting installation…" />;

  const g = status.game;
  const warnings: string[] = [];
  if (!status.steam) warnings.push("Steam installation not detected.");
  else if (!status.steam_running) warnings.push("Steam client is not running.");
  if (!g) warnings.push("Geometry Dash installation not found.");
  else {
    if (g.running) warnings.push("Geometry Dash is currently running.");
    if (!g.geode_installed) warnings.push("Geode is not installed in the game directory.");
    if (status.update_count > 0)
      warnings.push(`${status.update_count} mod update(s) available.`);
  }

  return (
    <div className="space-y-6">
      <SectionTitle
        title="Home"
        subtitle="Geometry Dash companion dashboard"
        action={
          <Button variant="outline" onClick={refreshStatus}>
            <RefreshCw className="h-4 w-4" /> Rescan
          </Button>
        }
      />

      {update?.tag && update.tag !== `v${status.app_version}` && (
        <Card className="border-accent/40">
          <div className="flex items-center gap-3">
            <Download className="h-5 w-5 text-accent" />
            <div className="flex-1">
              <div className="font-medium">Update available: {update.tag}</div>
              <div className="text-sm text-muted">{update.name}</div>
            </div>
            <Button variant="outline" onClick={() => openUrl(update.html_url ?? "")}>
              View release
            </Button>
          </div>
        </Card>
      )}

      {warnings.length > 0 && (
        <Card className="border-warn/40">
          <div className="space-y-1">
            {warnings.map((w, i) => (
              <div key={i} className="flex items-center gap-2 text-sm text-warn">
                <AlertTriangle className="h-4 w-4 shrink-0" /> {w}
              </div>
            ))}
          </div>
        </Card>
      )}

      <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
        <Card>
          <div className="mb-3 flex items-center justify-between">
            <h2 className="font-semibold">Geometry Dash</h2>
            {g ? (
              g.running ? <Badge tone="warn">Running</Badge> : <Badge tone="ok">Installed</Badge>
            ) : (
              <Badge tone="err">Not found</Badge>
            )}
          </div>
          {g ? (
            <>
              <InfoRow label="Version" value={g.gd_version ?? g.install.build_id ?? "unknown"} />
              <InfoRow label="Version source" value={g.version_source ?? "—"} />
              <InfoRow label="Install dir" value={<span className="font-mono text-xs">{g.install.game_dir}</span>} />
              <InfoRow label="Steam build" value={g.install.build_id ?? "—"} />
              <InfoRow label="Library" value={<span className="font-mono text-xs">{g.install.library_path}</span>} />
              <InfoRow label="Size" value={g.install.size_on_disk ? `${(g.install.size_on_disk / 1e9).toFixed(2)} GB` : "—"} />
            </>
          ) : (
            <p className="text-sm text-muted">
              Geometry Dash was not found in any Steam library. Check Settings → paths.
            </p>
          )}
        </Card>

        <Card>
          <div className="mb-3 flex items-center justify-between">
            <h2 className="font-semibold">Steam</h2>
            {status.steam ? (
              status.steam_running ? (
                <Badge tone="ok">Running</Badge>
              ) : (
                <Badge tone="muted">Installed</Badge>
              )
            ) : (
              <Badge tone="err">Not found</Badge>
            )}
          </div>
          {status.steam ? (
            <>
              <InfoRow label="Root" value={<span className="font-mono text-xs">{status.steam.root}</span>} />
              <InfoRow label="Client" value={status.steam.client_type} />
            </>
          ) : (
            <p className="text-sm text-muted">Steam installation not detected.</p>
          )}
          <div className="mt-4">
            <Button onClick={launch} disabled={busy || !status.steam_running || !g || g.running} className="w-full">
              {busy ? <RefreshCw className="h-4 w-4 animate-spin" /> : <Play className="h-4 w-4" />}
              Launch Geometry Dash
            </Button>
            {status.steam && !status.steam_running && (
              <p className="mt-2 text-xs text-muted">Start the Steam client first.</p>
            )}
          </div>
        </Card>
      </div>

      <div className="grid grid-cols-2 gap-4 md:grid-cols-4">
        <Card className="text-center">
          <div className="text-2xl font-bold">{status.installed_mod_count}</div>
          <div className="text-xs text-muted">Installed mods</div>
        </Card>
        <Card className="text-center">
          <div className={`text-2xl font-bold ${status.update_count ? "text-warn" : ""}`}>
            {status.update_count}
          </div>
          <div className="text-xs text-muted">Mod updates</div>
        </Card>
        <Card className="text-center">
          <div className="text-2xl font-bold">
            {g?.geode_installed ? (g.geode_version ?? "yes") : "—"}
          </div>
          <div className="text-xs text-muted">Geode</div>
        </Card>
        <Card className="text-center">
          <div className="text-2xl font-bold">{status.backup_count}</div>
          <div className="text-xs text-muted">Backups</div>
        </Card>
      </div>

      <Card>
        <h2 className="mb-2 font-semibold">Quick actions</h2>
        <div className="flex flex-wrap gap-2">
          <Button variant="outline" onClick={() => navigate("geode")}>Browse mods</Button>
          <Button variant="outline" onClick={() => navigate("saves")}>Manage saves</Button>
          <Button variant="outline" onClick={() => navigate("achievements")}>Achievements</Button>
        </div>
      </Card>
    </div>
  );
}
