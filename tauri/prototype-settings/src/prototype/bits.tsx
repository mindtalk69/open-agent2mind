// PROTOTYPE shared bits (status pill, score bar). Not a layout.
import { FLOOR, type Tier, type Verdict, VERDICT_TEXT, type Pair } from "./data"
const TONE = {
  ok: "text-[var(--status-completed-fg)] bg-[var(--status-completed-bg)] border-[var(--status-completed-border)]",
  bad: "text-[var(--status-failed-fg)] bg-[var(--status-failed-bg)] border-[var(--status-failed-border)]",
  warn: "text-[var(--status-waiting-fg)] bg-[var(--status-waiting-bg)] border-[var(--status-waiting-border)]",
  dim: "text-[var(--status-idle-fg)] bg-[var(--status-idle-bg)] border-[var(--status-idle-border)]",
}
export function Pill({ v, title }: { v: Verdict; title?: boolean }) {
  const t = VERDICT_TEXT[v]
  return <span title={title ? undefined : t.why} className={`inline-flex items-center gap-1 rounded-full border px-2 py-0.5 text-xs font-medium ${TONE[t.tone]}`}>
    {t.tone === "ok" ? "✓" : t.tone === "warn" ? "!" : "✗"} {t.label}</span>
}
export function ScoreBar({ pair, tier }: { pair: Pair; tier: Tier }) {
  const floor = FLOOR[tier]; const pct = (n: number) => `${Math.max(0, Math.min(100, ((n - 40) / 30) * 100))}%`
  return <div className="w-full">
    <div className="relative h-2 rounded-full bg-[var(--surface-2)]">
      {pair.score != null && <div className="absolute inset-y-0 left-0 rounded-full bg-[var(--selection)]" style={{ width: pct(pair.score) }} />}
      {floor != null && <div className="absolute -top-1 h-4 w-0.5 bg-[var(--warning)]" style={{ left: pct(floor) }} title={`floor ${floor}`} />}
    </div>
    <div className="mt-1 flex justify-between text-[11px] text-muted-foreground">
      <span>score {pair.score ?? "unknown"}</span><span>{floor != null ? `floor ${floor} (${tier})` : `${tier} floor to decide`}</span>
    </div>
  </div>
}
export const trialText = (t: Pair["trial"]) => ({ passed: "trial passed", pending: "trial pending", failed: "trial failed", none: "no trial" })[t]
