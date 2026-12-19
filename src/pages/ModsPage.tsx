import { useCallback, useEffect, useState } from "react";
import { useApp } from "../context";
import { api, InstalledMod, ModVersion } from "../services/api";
import { Card, SectionTitle, Badge, Button, Loading, EmptyState, ErrorBox } from "../components/ui";
import { Search, Power, Trash2, ArrowUpCircle, PackageX, Store } from "lucide-react";

export function ModsPage() {
  const { toast, status, refreshStatus, navigate } = useApp();
  const [mods, setMods] = useState<InstalledMod[] | null>(null);
  const [updates, setUpdates] = useState<Map<string, ModVersion>>(new Map());
  const [query, setQuery] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);

  const load = useCallback(async () => {
    try {
      const list = await api.listInstalledMods();
      setMods(list);
      setError(null);
      api
        .listModUpdates()
        .then((ups) => setUpdates(new Map(ups.filter((u) => u[1]).map((u) => [u[0].id, u[1]!]))))
        .catch(() => {});
    } catch (e) {
      setError(String(e));
      setMods([]);
    }
  }, []);

  useEffect(() => {
    load();
  }, [load, status]);

  const act = async (id: string, fn: () => Promise<unknown>, okMsg: string) => {
    setBusy(id);
    try {
      await fn();
      toast(okMsg);
      await load();
      refreshStatus();
    } catch (e) {
      toast(String(e), "err");
    } finally {
      setBusy(null);
    }
  };

  const filtered = (mods ?? []).filter(
    (m) =>
      !query ||
      m.name.toLowerCase().includes(query.toLowerCase()) ||
      m.id.toLowerCase().includes(query.toLowerCase()) ||
      m.author.toLowerCase().includes(query.toLowerCase())
  );

  return (
    <div>
      <SectionTitle
        title="Mods"
        subtitle="Installed Geode mods"
        action={
          <div className="flex items-center gap-2">
            <Button variant="outline" onClick={() => navigate("geode")}>
              <Store className="h-4 w-4" /> Browse index
            </Button>
            <div className="relative w-64">
              <Search className="absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-muted" />
              <input
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                placeholder="Filter…"
                className="w-full rounded-lg border border-border bg-panel2 py-2 pl-9 pr-3 text-sm outline-none focus:border-accent"
              />
            </div>
          </div>
        }
      />

      {error && <ErrorBox message={error} />}
      {!mods ? (
        <Loading />
      ) : filtered.length === 0 ? (
        <EmptyState
          icon={<PackageX className="h-10 w-10" />}
          title={mods.length === 0 ? "No mods installed" : "No matches"}
          body={
            mods.length === 0
              ? "Install mods from the Geode browser."
              : undefined
          }
        />
      ) : (
        <div className="space-y-2">
          {filtered.map((m) => {
            const disabled = !m.enabled;
            const upd = updates.get(m.id);
            return (
              <Card key={m.id} className="py-3">
                <div className="flex flex-wrap items-center gap-3">
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-2">
                      <span className="font-medium">{m.name}</span>
                      {disabled ? <Badge tone="warn">Disabled</Badge> : <Badge tone="ok">Enabled</Badge>}
                      {upd && <Badge tone="accent">Update v{upd.version}</Badge>}
                    </div>
                    <div className="text-xs text-muted">
                      {m.id} · v{m.version} · by {m.author || "unknown"} · {(m.size_bytes / 1024).toFixed(0)} KB
                    </div>
                    {m.description && (
                      <p className="mt-1 line-clamp-1 text-sm text-muted">{m.description}</p>
                    )}
                  </div>
                  <div className="flex gap-1.5">
                    {upd && (
                      <Button
                        variant="outline"
                        disabled={busy === m.id}
                        onClick={() => act(m.id, () => api.updateMod(m.id), `Updated ${m.name}`)}
                      >
                        <ArrowUpCircle className="h-4 w-4" /> Update
                      </Button>
                    )}
                    <Button
                      variant="ghost"
                      disabled={busy === m.id}
                      title={disabled ? "Enable" : "Disable"}
                      onClick={() =>
                        act(m.id, () => api.setModEnabled(m.id, disabled), disabled ? "Enabled" : "Disabled")
                      }
                    >
                      <Power className="h-4 w-4" />
                    </Button>
                    <Button
                      variant="danger"
                      disabled={busy === m.id}
                      onClick={() => {
                        if (window.confirm(`Uninstall ${m.name}?`)) {
                          act(m.id, () => api.uninstallMod(m.id), `Uninstalled ${m.name}`);
                        }
                      }}
                    >
                      <Trash2 className="h-4 w-4" />
                    </Button>
                  </div>
                </div>
              </Card>
            );
          })}
        </div>
      )}
    </div>
  );
}
