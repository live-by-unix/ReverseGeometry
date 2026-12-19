import { useCallback, useEffect, useState } from "react";
import { useApp } from "../context";
import { api, BackupRow } from "../services/api";
import { Card, SectionTitle, Badge, Button, Loading, EmptyState, ErrorBox, fmtBytes, fmtDate } from "../components/ui";
import { Save, Plus, Upload, Download, Trash2, RotateCcw, ShieldCheck, FolderOpen } from "lucide-react";
import { open } from "@tauri-apps/plugin-dialog";
import { revealItemInDir } from "@tauri-apps/plugin-opener";

export function SavesPage() {
  const { toast, status, refreshStatus } = useApp();
  const [backups, setBackups] = useState<BackupRow[] | null>(null);
  const [saveFiles, setSaveFiles] = useState<string[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const load = useCallback(async () => {
    try {
      setBackups(await api.listBackups());
      setSaveFiles(await api.listSaveFiles().catch(() => []));
      setError(null);
    } catch (e) {
      setError(String(e));
      setBackups([]);
    }
  }, []);

  useEffect(() => {
    load();
  }, [load, status]);

  const create = async () => {
    setBusy(true);
    try {
      await api.createBackup();
      toast("Backup created");
      await load();
      refreshStatus();
    } catch (e) {
      toast(String(e), "err");
    } finally {
      setBusy(false);
    }
  };

  const restore = async (b: BackupRow) => {
    if (!window.confirm(`Restore "${b.name}"?\n\nA snapshot of your current saves will be created automatically first.`)) return;
    setBusy(true);
    try {
      const written = await api.restoreBackup(b.id, true);
      toast(`Restored ${written.length} file(s)`);
    } catch (e) {
      toast(String(e), "err");
    } finally {
      setBusy(false);
    }
  };

  const del = async (b: BackupRow) => {
    if (!window.confirm(`Delete backup "${b.name}"?`)) return;
    try {
      await api.deleteBackup(b.id, true);
      toast("Backup deleted");
      await load();
      refreshStatus();
    } catch (e) {
      toast(String(e), "err");
    }
  };

  const verify = async (b: BackupRow) => {
    try {
      await api.verifyBackup(b.id);
      toast("Backup verified OK");
    } catch (e) {
      toast(`Verification failed: ${e}`, "err");
    }
  };

  const doImport = async () => {
    const path = await open({
      multiple: false,
      filters: [{ name: "RG Backup", extensions: ["rgbackup"] }],
    });
    if (!path || Array.isArray(path)) return;
    try {
      await api.importBackup(path);
      toast("Backup imported");
      await load();
      refreshStatus();
    } catch (e) {
      toast(String(e), "err");
    }
  };

  const doExport = async (b: BackupRow) => {
    const dest = await open({
      directory: true,
      defaultPath: `${b.name}.rgbackup`,
    });
    if (!dest || Array.isArray(dest)) return;
    try {
      const out = await api.exportBackup(b.id, `${dest}/${b.name}.rgbackup`);
      toast(`Exported to ${out}`);
    } catch (e) {
      toast(String(e), "err");
    }
  };

  return (
    <div>
      <SectionTitle
        title="Saves"
        subtitle="Back up and restore your Geometry Dash save files (.rgbackup)"
        action={
          <div className="flex gap-2">
            <Button variant="outline" onClick={doImport}>
              <Upload className="h-4 w-4" /> Import
            </Button>
            <Button onClick={create} disabled={busy || status?.game?.running}>
              <Plus className="h-4 w-4" /> New backup
            </Button>
          </div>
        }
      />

      {status?.game?.running && (
        <ErrorBox message="Geometry Dash is running. Close the game before creating or restoring backups." />
      )}
      {error && <ErrorBox message={error} />}

      <Card className="mb-4">
        <h2 className="mb-2 flex items-center gap-2 font-semibold">
          <Save className="h-4 w-4" /> Detected save files
        </h2>
        {saveFiles.length === 0 ? (
          <p className="text-sm text-muted">No save directory detected.</p>
        ) : (
          <div className="space-y-1">
            {saveFiles.map((f) => (
              <div key={f} className="flex items-center justify-between text-sm">
                <span className="font-mono text-xs">{f}</span>
                <Button variant="ghost" onClick={() => revealItemInDir(f).catch(() => {})} title="Reveal">
                  <FolderOpen className="h-4 w-4" />
                </Button>
              </div>
            ))}
          </div>
        )}
        <p className="mt-3 text-xs text-muted">
          Save location:{" "}
          <span className="font-mono">{status?.game?.save_dir ?? "unknown"}</span>
        </p>
      </Card>

      {!backups ? (
        <Loading />
      ) : backups.length === 0 ? (
        <EmptyState
          icon={<Save className="h-10 w-10" />}
          title="No backups yet"
          body="Create your first backup to protect your progress."
        />
      ) : (
        <div className="space-y-2">
          {backups.map((b) => (
            <Card key={b.id} className="py-3">
              <div className="flex flex-wrap items-center gap-3">
                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-2">
                    <span className="font-medium">{b.name}</span>
                    <Badge tone={b.kind === "auto" ? "accent" : "muted"}>{b.kind}</Badge>
                  </div>
                  <div className="text-xs text-muted">
                    {fmtDate(b.created_at)} · {b.file_count} files · {fmtBytes(b.total_bytes)}
                    {b.game_version ? ` · GD ${b.game_version}` : ""}
                  </div>
                </div>
                <div className="flex gap-1.5">
                  <Button variant="ghost" title="Verify" onClick={() => verify(b)}>
                    <ShieldCheck className="h-4 w-4" />
                  </Button>
                  <Button variant="outline" onClick={() => doExport(b)}>
                    <Download className="h-4 w-4" />
                  </Button>
                  <Button variant="outline" disabled={busy || !!status?.game?.running} onClick={() => restore(b)}>
                    <RotateCcw className="h-4 w-4" /> Restore
                  </Button>
                  <Button variant="danger" onClick={() => del(b)}>
                    <Trash2 className="h-4 w-4" />
                  </Button>
                </div>
              </div>
            </Card>
          ))}
        </div>
      )}
    </div>
  );
}
