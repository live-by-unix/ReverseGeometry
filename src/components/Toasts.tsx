import { useApp } from "../context";
import { CheckCircle2, AlertTriangle, XCircle } from "lucide-react";

export function Toasts() {
  const { toasts } = useApp();
  return (
    <div className="fixed bottom-4 right-4 z-50 space-y-2 w-80">
      {toasts.map((t) => (
        <ToastItem key={t.id} msg={t.msg} kind={t.kind} />
      ))}
    </div>
  );
}

function ToastItem({ msg, kind }: { msg: string; kind: string }) {
  const icon =
    kind === "ok" ? (
      <CheckCircle2 className="h-4 w-4 text-ok" />
    ) : kind === "warn" ? (
      <AlertTriangle className="h-4 w-4 text-warn" />
    ) : (
      <XCircle className="h-4 w-4 text-err" />
    );
  return (
    <div className="flex items-start gap-2 rounded-lg border border-border bg-panel2 px-3 py-2 text-sm shadow-lg animate-fade-in">
      {icon}
      <span className="flex-1">{msg}</span>
    </div>
  );
}
