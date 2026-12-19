import { useEffect, useState } from "react";
import { useApp } from "../context";
import { api, BoomlingsStatus } from "../services/api";
import { Card, SectionTitle, Badge, Button, Loading, InfoRow } from "../components/ui";
import { User, LogIn, LogOut, CloudDownload, CloudUpload } from "lucide-react";

export function BoomlingsPage() {
  const { toast, status, refreshStatus } = useApp();
  const [st, setSt] = useState<BoomlingsStatus | null>(null);
  const [loading, setLoading] = useState(true);
  const [user, setUser] = useState("");
  const [pass, setPass] = useState("");
  const [busy, setBusy] = useState(false);

  const load = () =>
    api
      .boomlingsStatus()
      .then(setSt)
      .catch((e) => toast(String(e), "err"))
      .finally(() => setLoading(false));

  useEffect(() => {
    load();
  }, []);

  const login = async () => {
    setBusy(true);
    try {
      const s = await api.boomlingsLogin(user, pass);
      setSt(s);
      setPass("");
      toast("Logged in");
    } catch (e) {
      toast(String(e), "err");
    } finally {
      setBusy(false);
    }
  };

  const logout = async () => {
    try {
      await api.boomlingsLogout();
      setSt(await api.boomlingsStatus());
      toast("Logged out");
    } catch (e) {
      toast(String(e), "err");
    }
  };

  const download = async () => {
    setBusy(true);
    try {
      const r = await api.boomlingsDownloadSave();
      toast(r.message);
      refreshStatus();
    } catch (e) {
      toast(String(e), "err");
    } finally {
      setBusy(false);
    }
  };

  const upload = async () => {
    if (!window.confirm("Upload your local save to your Boomlings account? This overwrites the account save.")) return;
    setBusy(true);
    try {
      const msg = await api.boomlingsUploadSave();
      toast(msg);
    } catch (e) {
      toast(String(e), "err");
    } finally {
      setBusy(false);
    }
  };

  if (loading) return <Loading />;

  return (
    <div className="max-w-2xl">
      <SectionTitle
        title="Boomlings Account"
        subtitle="Geometry Dash account integration"
      />

      <Card className="mb-4">
        <div className="mb-3 flex items-center justify-between">
          <h2 className="flex items-center gap-2 font-semibold">
            <User className="h-4 w-4" /> Account
          </h2>
          {st?.logged_in ? <Badge tone="ok">Connected</Badge> : <Badge tone="muted">Not logged in</Badge>}
        </div>

        {st?.logged_in ? (
          <>
            <InfoRow label="Username" value={st.username ?? "—"} />
            <InfoRow label="Account ID" value={st.account_id ?? "—"} />
            <InfoRow label="Player ID" value={st.player_id ?? "—"} />
            <InfoRow label="Credential store" value={st.credential_backend} />
            <div className="mt-4 flex gap-2">
              <Button variant="outline" onClick={logout}>
                <LogOut className="h-4 w-4" /> Log out
              </Button>
            </div>
          </>
        ) : (
          <>
            <p className="mb-3 text-sm text-muted">
              Log in with your Geometry Dash account to download or upload your account save.
              Your password is stored only in your OS credential store (keychain / credential
              manager) and is never written to disk or logs.
            </p>
            <div className="space-y-2">
              <input
                value={user}
                onChange={(e) => setUser(e.target.value)}
                placeholder="Username"
                className="w-full rounded-lg border border-border bg-panel2 px-3 py-2 text-sm outline-none focus:border-accent"
              />
              <input
                type="password"
                value={pass}
                onChange={(e) => setPass(e.target.value)}
                onKeyDown={(e) => e.key === "Enter" && login()}
                placeholder="Password"
                className="w-full rounded-lg border border-border bg-panel2 px-3 py-2 text-sm outline-none focus:border-accent"
              />
              <Button onClick={login} disabled={busy || !user || !pass}>
                <LogIn className="h-4 w-4" /> Log in
              </Button>
            </div>
          </>
        )}
      </Card>

      {st?.logged_in && (
        <Card>
          <h2 className="mb-2 font-semibold">Save sync</h2>
          <p className="mb-3 text-sm text-muted">
            Downloads replace your local CCGameManager.dat and CCLocalLevels.dat.
            Always create a local backup first (Saves page).
          </p>
          <div className="flex flex-wrap gap-2">
            <Button variant="outline" onClick={download} disabled={busy || !!status?.game?.running}>
              <CloudDownload className="h-4 w-4" /> Download account save
            </Button>
            <Button variant="outline" onClick={upload} disabled={busy || !!status?.game?.running}>
              <CloudUpload className="h-4 w-4" /> Upload local save
            </Button>
          </div>
          {status?.game?.running && (
            <p className="mt-2 text-xs text-warn">Close Geometry Dash first.</p>
          )}
        </Card>
      )}

      <Card className="mt-4">
        <h2 className="mb-2 font-semibold">About this integration</h2>
        <p className="text-sm text-muted">
          Boomlings does not publish an official API. ReverseGeometry uses the same endpoints the
          Geometry Dash client uses, as documented by the community GD Docs project
          (boomlings.dev). These are undocumented and may change; errors from the server are shown
          verbatim. Steam Cloud synchronization is separate and handled by Steam itself.
        </p>
      </Card>
    </div>
  );
}
