import { useCallback, useEffect, useMemo, useState } from "react";
import { useApp } from "../context";
import { api, GeodeMod, IndexPage, CompatReport, ModVersion } from "../services/api";
import { Card, SectionTitle, Badge, Button, Loading, EmptyState, ErrorBox } from "../components/ui";
import {
  Search,
  Download,
  Star,
  ChevronLeft,
  ChevronDown,
  ExternalLink,
  Users,
  Tag,
  RefreshCw,
} from "lucide-react";
import { openUrl } from "@tauri-apps/plugin-opener";

// The Geode index caps responses at 10 items per page.
const PAGE_SIZE = 10;
const SEARCH_DEBOUNCE_MS = 300;

export function GeodePage() {
  const { toast, status, refreshStatus } = useApp();
  const [query, setQuery] = useState("");
  const [debouncedQuery, setDebouncedQuery] = useState("");
  const [featuredOnly, setFeaturedOnly] = useState(false);
  const [page, setPage] = useState<IndexPage | null>(null);
  const [pageNum, setPageNum] = useState(1);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [selected, setSelected] = useState<GeodeMod | null>(null);
  const [installed, setInstalled] = useState<Map<string, string>>(new Map());
  const [busy, setBusy] = useState<string | null>(null);

  useEffect(() => {
    const t = setTimeout(() => setDebouncedQuery(query.trim()), SEARCH_DEBOUNCE_MS);
    return () => clearTimeout(t);
  }, [query]);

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
    setPageNum(1);
  }, [debouncedQuery, featuredOnly]);

  useEffect(() => {
    load(debouncedQuery, featuredOnly, pageNum);
  }, [debouncedQuery, featuredOnly, pageNum, load]);

  useEffect(() => {
    api
      .listInstalledMods()
      .then((m) => setInstalled(new Map(m.map((x) => [x.id, x.version]))))
      .catch(() => {});
  }, [status]);

  const install = async (m: GeodeMod, version?: string) => {
    setBusy(`${m.id}:${version ?? "latest"}`);
    try {
      const inst = await api.installMod(m.id, version);
      toast(`Installed ${m.name} v${inst.version}`);
      setInstalled((s) => new Map(s).set(m.id, inst.version));
      refreshStatus();
      if (selected?.id === m.id) {
        // Refresh detail so version list reflects the new install.
        api.getIndexMod(m.id).then(setSelected).catch(() => {});
      }
    } catch (e) {
      toast(String(e), "err");
    } finally {
      setBusy(null);
    }
  };

  const openMod = async (id: string) => {
    try {
      setSelected(await api.getIndexMod(id));
    } catch (e) {
      toast(String(e), "err");
    }
  };

  if (selected) {
    return (
      <ModDetail
        mod={selected}
        installedVersion={installed.get(selected.id)}
        busy={busy}
        onBack={() => setSelected(null)}
        onInstall={(v) => install(selected, v)}
        onOpenMod={openMod}
      />
    );
  }

  const hasNext = page
    ? page.total != null
      ? pageNum * PAGE_SIZE < page.total
      : page.mods.length === PAGE_SIZE
    : false;

  return (
    <div>
      <SectionTitle
        title="Geode"
        subtitle={
          page?.total != null
            ? `Browse the Geode mod index · ${page.total.toLocaleString()} mods`
            : "Browse the Geode mod index"
        }
      />
      <div className="mb-4 flex flex-wrap items-center gap-2">
        <div className="relative min-w-52 flex-1">
          <Search className="absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-muted" />
          <input
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Search mods…"
            className="w-full rounded-lg border border-border bg-panel2 py-2 pl-9 pr-3 text-sm outline-none focus:border-accent"
          />
        </div>
        <Button
          variant={featuredOnly ? "primary" : "outline"}
          onClick={() => setFeaturedOnly(!featuredOnly)}
        >
          <Star className="h-4 w-4" /> Featured
        </Button>
        {loading && page && <RefreshCw className="h-4 w-4 animate-spin text-muted" />}
      </div>

      {error && <ErrorBox message={error} />}
      {loading && !page ? (
        <Loading label="Loading index…" />
      ) : page && page.mods.length === 0 ? (
        <EmptyState
          title="No mods found"
          body={debouncedQuery ? `Nothing matched “${debouncedQuery}”.` : "The index returned no mods."}
        />
      ) : (
        <div className="grid grid-cols-1 gap-3 md:grid-cols-2 xl:grid-cols-3">
          {page?.mods.map((m) => {
            const instVersion = installed.get(m.id);
            const latest = latestAccepted(m.versions);
            return (
              <Card key={m.id} className="flex flex-col">
                <div className="flex items-start justify-between gap-2">
                  <button
                    className="text-left font-medium hover:text-accent"
                    onClick={() => setSelected(m)}
                  >
                    {m.name}
                  </button>
                  <div className="flex shrink-0 gap-1">
                    {m.featured && <Badge tone="accent">Featured</Badge>}
                    {instVersion && <Badge tone="ok">v{instVersion}</Badge>}
                  </div>
                </div>
                <div className="mt-0.5 flex items-center gap-1 text-xs text-muted">
                  <Users className="h-3 w-3" />
                  {m.developers.map((d) => d.display_name || d.username).join(", ") || "unknown"}
                  <span className="ml-auto">{m.download_count.toLocaleString()} downloads</span>
                </div>
                {m.tags.length > 0 && (
                  <div className="mt-1.5 flex flex-wrap gap-1">
                    {m.tags.slice(0, 4).map((t) => (
                      <span key={t} className="inline-flex items-center gap-1 rounded bg-panel2 px-1.5 py-0.5 text-[11px] text-muted">
                        <Tag className="h-2.5 w-2.5" />
                        {t}
                      </span>
                    ))}
                  </div>
                )}
                <p className="mt-2 line-clamp-2 flex-1 text-sm text-muted">{m.description}</p>
                <div className="mt-3 flex items-center justify-between">
                  <span className="text-xs text-muted">
                    {latest ? `v${latest.version}` : "no release"}
                  </span>
                  <div className="flex gap-2">
                    <Button variant="outline" onClick={() => setSelected(m)}>
                      Details
                    </Button>
                    {!instVersion && latest && (
                      <Button
                        disabled={busy === `${m.id}:latest`}
                        onClick={() => install(m)}
                      >
                        <Download className="h-4 w-4" /> Install
                      </Button>
                    )}
                  </div>
                </div>
              </Card>
            );
          })}
        </div>
      )}

      {(pageNum > 1 || hasNext) && (
        <div className="mt-4 flex items-center justify-center gap-3">
          <Button variant="outline" disabled={pageNum === 1} onClick={() => setPageNum((p) => p - 1)}>
            Previous
          </Button>
          <span className="text-xs text-muted">Page {pageNum}</span>
          <Button variant="outline" disabled={!hasNext} onClick={() => setPageNum((p) => p + 1)}>
            Next
          </Button>
        </div>
      )}
    </div>
  );
}

/** Newest accepted version (the index returns versions newest-first). */
function latestAccepted(versions: ModVersion[]): ModVersion | undefined {
  return versions.find((v) => v.status === "accepted" || v.status === "");
}

/** Compact GD requirement label for a version's `gd` field. */
function gdReqLabel(gd: unknown): string {
  if (gd == null) return "any";
  if (typeof gd === "string") return gd === "*" ? "any" : gd;
  if (typeof gd === "object") {
    const o = gd as Record<string, unknown>;
    for (const k of ["win", "mac-arm", "mac-intel", "android64", "*"]) {
      const v = o[k];
      if (typeof v === "string") return v === "*" ? "any" : v;
    }
    return "platform";
  }
  return String(gd);
}

function ModDetail({
  mod,
  installedVersion,
  busy,
  onBack,
  onInstall,
  onOpenMod,
}: {
  mod: GeodeMod;
  installedVersion?: string;
  busy: string | null;
  onBack: () => void;
  onInstall: (version?: string) => void;
  onOpenMod: (id: string) => void;
}) {
  const { status } = useApp();
  const [compat, setCompat] = useState<CompatReport | null>(null);
  const [showAllVersions, setShowAllVersions] = useState(false);
  const [tab, setTab] = useState<"about" | "changelog">("about");
  const latest = latestAccepted(mod.versions);
  const versions = useMemo(
    () => (showAllVersions ? mod.versions : mod.versions.slice(0, 15)),
    [mod.versions, showAllVersions]
  );

  useEffect(() => {
    setCompat(null);
    api
      .checkModCompat(mod.id)
      .then(setCompat)
      .catch(() => setCompat(null));
  }, [mod.id]);

  const links = [
    mod.links.homepage && { label: "Homepage", url: mod.links.homepage },
    mod.links.source && { label: "Source", url: mod.links.source },
    mod.links.community && { label: "Community", url: mod.links.community },
  ].filter(Boolean) as { label: string; url: string }[];

  return (
    <div>
      <Button variant="ghost" onClick={onBack} className="mb-4">
        <ChevronLeft className="h-4 w-4" /> Back to index
      </Button>
      <Card>
        <div className="flex flex-wrap items-start justify-between gap-3">
          <div className="min-w-0">
            <div className="flex flex-wrap items-center gap-2">
              <h1 className="text-xl font-semibold">{mod.name}</h1>
              {mod.featured && <Badge tone="accent">Featured</Badge>}
              {installedVersion && <Badge tone="ok">Installed v{installedVersion}</Badge>}
            </div>
            <div className="mt-1 text-sm text-muted">
              {mod.developers.map((d) => d.display_name || d.username).join(", ") || "unknown"}
              <span className="mx-1.5">·</span>
              {mod.id}
              <span className="mx-1.5">·</span>
              {mod.download_count.toLocaleString()} downloads
            </div>
            {mod.tags.length > 0 && (
              <div className="mt-2 flex flex-wrap gap-1">
                {mod.tags.map((t) => (
                  <Badge key={t} tone="muted">{t}</Badge>
                ))}
              </div>
            )}
          </div>
          <div className="flex flex-wrap gap-2">
            {links.map((l) => (
              <Button key={l.label} variant="outline" onClick={() => openUrl(l.url)}>
                <ExternalLink className="h-4 w-4" /> {l.label}
              </Button>
            ))}
            {latest && (
              <Button
                disabled={busy === `${mod.id}:${latest.version}`}
                onClick={() => onInstall(latest.version)}
              >
                <Download className="h-4 w-4" />
                {installedVersion ? `Install v${latest.version}` : `Install v${latest.version}`}
              </Button>
            )}
          </div>
        </div>

        {mod.description && (
          <p className="mt-3 text-sm leading-relaxed">{mod.description}</p>
        )}

        {(mod.about || mod.changelog) && (
          <div className="mt-4">
            <div className="mb-2 flex gap-1 border-b border-border">
              {(["about", "changelog"] as const).map((t) => (
                <button
                  key={t}
                  onClick={() => setTab(t)}
                  className={`px-3 py-1.5 text-sm capitalize ${
                    tab === t ? "border-b-2 border-accent text-accent" : "text-muted hover:text-fg"
                  }`}
                >
                  {t}
                </button>
              ))}
            </div>
            <div className="max-h-72 overflow-y-auto whitespace-pre-wrap text-sm text-muted">
              {tab === "about" ? mod.about || "No about text." : mod.changelog || "No changelog."}
            </div>
          </div>
        )}

        {compat && (
          <div
            className={`mt-4 rounded-lg border px-3 py-2 text-sm ${
              compat.compatible
                ? "border-ok/40 bg-ok/10"
                : "border-warn/40 bg-warn/10"
            }`}
          >
            {compat.compatible ? (
              <span className="text-ok">
                Compatible with your GD {status?.game?.gd_version ?? ""} / Geode{" "}
                {status?.game?.geode_version ?? ""} install.
              </span>
            ) : (
              <div>
                <div className="font-medium text-warn">Compatibility issues</div>
                {compat.problems.map((p, i) => (
                  <div key={i} className="text-muted">
                    {p}
                  </div>
                ))}
              </div>
            )}
          </div>
        )}

        {latest?.dependencies && latest.dependencies.length > 0 && (
          <>
            <h2 className="mt-5 mb-2 font-semibold">Dependencies</h2>
            <div className="flex flex-wrap gap-2">
              {latest.dependencies.map((d) => (
                <button
                  key={d.id}
                  onClick={() => onOpenMod(d.id)}
                  className="rounded-full border border-border px-2.5 py-1 text-xs text-muted hover:border-accent hover:text-accent"
                  title="Open mod"
                >
                  {d.id}
                  {d.version ? ` ${d.version}` : ""}
                </button>
              ))}
            </div>
            <p className="mt-1.5 text-xs text-muted">
              Missing dependencies are installed automatically.
            </p>
          </>
        )}

        <div className="mt-5 mb-2 flex items-center justify-between">
          <h2 className="font-semibold">
            Versions <span className="text-sm font-normal text-muted">({mod.versions.length})</span>
          </h2>
          {mod.versions.length > 15 && (
            <Button variant="ghost" onClick={() => setShowAllVersions(!showAllVersions)}>
              {showAllVersions ? "Show less" : `Show all ${mod.versions.length}`}
              <ChevronDown className={`h-4 w-4 transition-transform ${showAllVersions ? "rotate-180" : ""}`} />
            </Button>
          )}
        </div>
        <div className="max-h-96 space-y-1.5 overflow-y-auto">
          {versions.map((v) => {
            const isInstalled = installedVersion === v.version;
            return (
              <div
                key={v.version}
                className="flex items-center justify-between gap-2 rounded-lg border border-border px-3 py-2 text-sm"
              >
                <div className="min-w-0">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="font-medium">v{v.version}</span>
                    {isInstalled && <Badge tone="ok">Installed</Badge>}
                    {v.status !== "accepted" && <Badge tone="warn">{v.status}</Badge>}
                    {v.early_load && <Badge tone="muted">early load</Badge>}
                    {v.api && <Badge tone="muted">API</Badge>}
                  </div>
                  <div className="mt-0.5 text-xs text-muted">
                    Geode {v.geode ?? "?"} · GD {gdReqLabel(v.gd)}
                    {v.requires_patching && " · requires patching"}
                  </div>
                </div>
                {(v.status === "accepted" || v.status === "") && (
                  <Button
                    variant="outline"
                    disabled={busy === `${mod.id}:${v.version}`}
                    onClick={() => onInstall(v.version)}
                  >
                    {isInstalled ? "Reinstall" : "Install"}
                  </Button>
                )}
              </div>
            );
          })}
        </div>
      </Card>
    </div>
  );
}
