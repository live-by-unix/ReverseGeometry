import { useEffect, useMemo, useState } from "react";
import { useApp } from "../context";
import { api, GameSaveInfo } from "../services/api";
import { Card, SectionTitle, Badge, Button, Loading, EmptyState, ErrorBox, InfoRow } from "../components/ui";
import { Trophy, Search } from "lucide-react";

export function AchievementsPage() {
  const { status } = useApp();
  const [info, setInfo] = useState<GameSaveInfo | null | undefined>(undefined);
  const [error, setError] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [onlyCompleted, setOnlyCompleted] = useState(false);

  useEffect(() => {
    api
      .getAchievements()
      .then(setInfo)
      .catch((e) => {
        setError(String(e));
        setInfo(null);
      });
  }, [status]);

  const filtered = useMemo(() => {
    if (!info) return [];
    return info.achievements.filter(
      (a) =>
        (!onlyCompleted || a.completed || a.progress > 0) &&
        (!query ||
          a.name.toLowerCase().includes(query.toLowerCase()) ||
          a.id.toLowerCase().includes(query.toLowerCase()) ||
          a.description.toLowerCase().includes(query.toLowerCase()))
    );
  }, [info, query, onlyCompleted]);

  return (
    <div>
      <SectionTitle
        title="Achievements"
        subtitle="In-game achievements read from your local save file"
      />

      {error && <ErrorBox message={error} />}
      {info === undefined ? (
        <Loading label="Reading save data…" />
      ) : info === null ? (
        <EmptyState
          icon={<Trophy className="h-10 w-10" />}
          title="No save data found"
          body="Achievements are read from CCGameManager.dat. Make sure Geometry Dash has been launched at least once."
        />
      ) : (
        <>
          <Card className="mb-4">
            <div className="flex flex-wrap items-center gap-6">
              <div>
                <div className="text-2xl font-bold">
                  {info.achievements_completed}
                  <span className="text-base font-normal text-muted"> / {info.achievements.length || info.achievements_total} reported</span>
                </div>
                <div className="text-xs text-muted">Achievements with progress</div>
              </div>
              {info.profile.player_name && (
                <InfoRow label="Player" value={info.profile.player_name} />
              )}
              {info.profile.player_user_id && (
                <InfoRow label="User ID" value={info.profile.player_user_id} />
              )}
              <InfoRow label="Save size" value={`${(info.raw_size / 1024).toFixed(0)} KB`} />
            </div>
            <p className="mt-3 text-xs text-muted">
              Steam achievement unlocks are managed by Steam/Steamworks inside the game process and
              are not readable by third-party apps. This view shows the game's own achievement
              progress stored in your local save. Progress of 100% means completed in-game.
            </p>
          </Card>

          <div className="mb-4 flex flex-wrap items-center gap-2">
            <div className="relative flex-1 min-w-52">
              <Search className="absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-muted" />
              <input
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                placeholder="Search achievements…"
                className="w-full rounded-lg border border-border bg-panel2 py-2 pl-9 pr-3 text-sm outline-none focus:border-accent"
              />
            </div>
            <Button
              variant={onlyCompleted ? "primary" : "outline"}
              onClick={() => setOnlyCompleted(!onlyCompleted)}
            >
              With progress only
            </Button>
          </div>

          <div className="space-y-1.5">
            {filtered.map((a) => (
              <Card key={a.id} className="py-2.5">
                <div className="flex items-center gap-3">
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-2">
                      <span className="font-medium">{a.name}</span>
                      {a.completed ? (
                        <Badge tone="ok">Completed</Badge>
                      ) : a.progress > 0 ? (
                        <Badge tone="accent">{a.progress}%</Badge>
                      ) : null}
                    </div>
                    {a.description && a.description !== a.name && (
                      <div className="text-xs text-muted">{a.description}</div>
                    )}
                  </div>
                  <div className="w-24">
                    <div className="h-1.5 rounded-full bg-panel2 overflow-hidden">
                      <div
                        className={`h-full ${a.completed ? "bg-ok" : "bg-accent"}`}
                        style={{ width: `${Math.min(100, a.progress)}%` }}
                      />
                    </div>
                  </div>
                </div>
              </Card>
            ))}
            {filtered.length === 0 && (
              <EmptyState title="No achievements match" />
            )}
          </div>
        </>
      )}
    </div>
  );
}
