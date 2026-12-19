import { useCallback, useEffect, useState } from "react";
import { useApp } from "../context";
import { api, GeodeMod, IndexPage, CompatReport } from "../services/api";
import { Card, SectionTitle, Badge, Button, Loading, EmptyState, ErrorBox } from "../components/ui";
import { Search, Download, Star, ChevronLeft, ExternalLink } from "lucide-react";
import { openUrl } from "@tauri-apps/plugin-opener";

// The Geode index caps responses at 10 items per page.
const PAGE_SIZE = 10;

export function GeodePage() {
  const { toast, status, refreshStatus } = useApp();
  const [query, setQuery] = useState("");
  const [featuredOnly, setFeaturedOnly] = useState(false);
  const [page, setPage] = useState<IndexPage | null>(null);
  const [pageNum, setPageNum] = useState(1);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [selected, setSelected] = useState<GeodeMod | null>(null);
  const [installedIds, setInstalledIds] = useState<Set<string>>(new Set());
  const [busy, setBusy] = useState<string | null>(null);

  const load = useCallback(async (q: string, featured: boolean, pg: number) => {
    setLoading(true);
    setError(null);
    try {
      setPage(await api.listIndexMods(q || undefined, featured, pg));
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    load(query, featuredOnly, pageNum);
  }, [query, featuredOnly, pageNum, load]);

  useEffect(() => {
    api
      .listInstalledMods()
      .then((m) => setInstalledIds(new Set(m.map((x) => x.id))))
      .catch(() => {});
  }, [status]);

  const install = async (m: GeodeMod, version?: string) => {
    setBusy(m.id);
    try {
      await api.installMod(m.id, version);
      toast(`Installed ${m.name}`);
      setInstalledIds((s) => new Set(s).add(m.id));
      refreshStatus();
    } catch (e) {
      toast(String(e), "err");
    } finally {
      setBusy(null);
    }
  };

  if (selected) {
    return (
      <ModDetail
        mod={selected}
        installed={installedIds.has(selected.id)}
        busy={busy === selected.id}
        onBack={() => setSelected(null)}
        onInstall={(v) => install(selected, v)}
      />
    );
  }

  return (
    <div>
      <SectionTitle title="Geode" subtitle="Browse the Geode mod index" />
      <div className="mb-4 flex flex-wrap items-center gap-2">
        <div className="relative flex-1 min-w-52">
          <Search className="absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-muted" />
          <input
            value={query}
            onChange={(e) => {
              setQuery(e.target.value);
              setPageNum(1);
            }}
            placeholder="Search mods…"
            className="w-full rounded-lg border border-border bg-panel2 py-2 pl-9 pr-3 text-sm outline-none focus:border-accent"
          />
        </div>
        <Button
          variant={featuredOnly ? "primary" : "outline"}
          onClick={() => {
            setFeaturedOnly(!featuredOnly);
            setPageNum(1);
          }}
        >
          <Star className="h-4 w-4" /> Featured
        </Button>
      </div>

      {error && <ErrorBox message={error} />}
      {loading && !page ? (
        <Loading label="Loading index…" />
      ) : page && page.mods.length === 0 ? (
        <EmptyState title="No mods found" body="Try a different search." />
      ) : (
        <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
          {page?.mods.map((m) => (
            <Card key={m.id} className="flex flex-col">
              <div className="flex items-start justify-between gap-2">
                <button
                  className="text-left font-medium hover:text-accent"
                  onClick={() => setSelected(m)}
                >
                  {m.name}
                </button>
                <div className="flex gap-1">
                  {m.featured && <Badge tone="accent">Featured</Badge>}
                  {installedIds.has(m.id) && <Badge tone="ok">Installed</Badge>}
                </div>
              </div>
              <div className="mt-0.5 text-xs text-muted">
                by {m.developers.map((d) => d.display_name || d.username).join(", ") || "unknown"} ·{" "}
                {m.download_count.toLocaleString()} downloads
              </div>
              <p className="mt-2 line-clamp-2 flex-1 text-sm text-muted">{m.description}</p>
              <div className="mt-3 flex items-center justify-between">
                <span className="text-xs text-muted">
                  v{m.versions.find((v) => v.status === "accepted")?.version ?? m.versions[0]?.version ?? "?"}
                </span>
                <div className="flex gap-2">
                  <Button variant="outline" onClick={() => setSelected(m)}>
                    Details
                  </Button>
                  {!installedIds.has(m.id) && (
                    <Button
                      disabled={busy === m.id}
                      onClick={() => install(m)}
                    >
                      <Download className="h-4 w-4" /> Install
                    </Button>
                  )}
                </div>
              </div>
            </Card>
          ))}
        </div>
      )}

      {page &&
        (pageNum > 1 ||
          (page.total != null
            ? pageNum * PAGE_SIZE < page.total
            : page.mods.length === PAGE_SIZE)) && (
        <div className="mt-4 flex justify-center gap-2">
          <Button variant="outline" disabled={pageNum === 1} onClick={() => setPageNum((p) => p - 1)}>
            Previous
          </Button>
          <span className="self-center text-xs text-muted">Page {pageNum}</span>
          <Button
            variant="outline"
            disabled={
              page.total != null
                ? pageNum * PAGE_SIZE >= page.total
                : page.mods.length < PAGE_SIZE
            }
            onClick={() => setPageNum((p) => p + 1)}
          >
            Next
          </Button>
        </div>
      )}
    </div>
  );
}

function ModDetail({
  mod,
  installed,
  busy,
  onBack,
  onInstall,
}: {
  mod: GeodeMod;
  installed: boolean;
  busy: boolean;
  onBack: () => void;
  onInstall: (version?: string) => void;
}) {
  const { status } = useApp();
  const [compat, setCompat] = useState<CompatReport | null>(null);
  const latest = mod.versions.find((v) => v.status === "accepted") ?? mod.versions[0];

  useEffect(() => {
    api
      .checkModCompat(mod.id)
      .then(setCompat)
      .catch(() => setCompat(null));
  }, [mod.id]);

  return (
    <div>
      <Button variant="ghost" onClick={onBack} className="mb-4">
        <ChevronLeft className="h-4 w-4" /> Back to index
      </Button>
      <Card>
        <div className="flex flex-wrap items-start justify-between gap-3">
          <div>
            <h1 className="text-xl font-semibold">{mod.name}</h1>
            <div className="mt-1 text-sm text-muted">
              {mod.developers.map((d) => d.display_name || d.username).join(", ")}
            </div>
          </div>
          <div className="flex gap-2">
            {mod.links.homepage && (
              <Button variant="outline" onClick={() => openUrl(mod.links.homepage!)}>
                <ExternalLink className="h-4 w-4" /> Homepage
              </Button>
            )}
            {mod.links.source && (
              <Button variant="outline" onClick={() => openUrl(mod.links.source!)}>
                <ExternalLink className="h-4 w-4" /> Source
              </Button>
            )}
            {!installed && latest && (
              <Button disabled={busy} onClick={() => onInstall(latest.version)}>
                <Download className="h-4 w-4" /> Install v{latest.version}
              </Button>
            )}
            {installed && <Badge tone="ok">Installed</Badge>}
          </div>
        </div>
        <p className="mt-3 text-sm">{mod.description}</p>
        {mod.about && (
          <details className="mt-3">
            <summary className="cursor-pointer text-sm text-accent">About</summary>
            <p className="mt-2 whitespace-pre-wrap text-sm text-muted">{mod.about}</p>
          </details>
        )}

        {compat && (
          <div className={`mt-4 rounded-lg border px-3 py-2 text-sm ${compat.compatible ? "border-ok/40 bg-ok/10" : "border-warn/40 bg-warn/10"}`}>
            {compat.compatible ? (
              <span className="text-ok">Compatible with your GD {status?.game?.gd_version ?? ""} / Geode {status?.game?.geode_version ?? ""} install.</span>
            ) : (
              <div>
                <div className="font-medium text-warn">Compatibility issues</div>
                {compat.problems.map((p, i) => (
                  <div key={i} className="text-muted">{p}</div>
                ))}
              </div>
            )}
          </div>
        )}

        <h2 className="mt-5 mb-2 font-semibold">Versions</h2>
        <div className="space-y-2">
          {mod.versions.slice(0, 10).map((v) => (
            <div key={v.version} className="flex items-center justify-between rounded-lg border border-border px-3 py-2 text-sm">
              <div>
                <span className="font-medium">v{v.version}</span>
                <span className="ml-2 text-xs text-muted">
                  Geode {v.geode ?? "?"} · GD {typeof v.gd === "object" ? JSON.stringify(v.gd) : v.gd}
                </span>
                {v.status !== "accepted" && <Badge tone="warn">{v.status}</Badge>}
              </div>
              {!installed && v.status === "accepted" && (
                <Button variant="outline" disabled={busy} onClick={() => onInstall(v.version)}>
                  Install
                </Button>
              )}
            </div>
          ))}
        </div>

        {latest?.dependencies && latest.dependencies.length > 0 && (
          <>
            <h2 className="mt-5 mb-2 font-semibold">Dependencies</h2>
            <div className="flex flex-wrap gap-2">
              {latest.dependencies.map((d) => (
                <Badge key={d.id} tone="muted">{d.id}{d.version ? ` ${d.version}` : ""}</Badge>
              ))}
            </div>
          </>
        )}
      </Card>
    </div>
  );
}
