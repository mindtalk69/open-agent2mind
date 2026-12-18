// PROTOTYPE Variant C — "Plain-language guide": answer "how demanding is this project?", get a recommendation.
import { useState } from "react"
import { Button } from "@/components/ui/button"
import { FLOOR, PROFILES, type Project, type Tier, pairText, pairVerdict, projectVerdict } from "./data"
import { Pill, trialText } from "./bits"
import { Alerts, Header, useWaiver } from "./common"
export const name = "Plain-language guide"
const LEVELS: { tier: Tier; title: string; text: string }[] = [
  { tier: "Solo", title: "Small and low-risk", text: "Docs, landing pages, scripts. One agent plans and works; tests are the gate." },
  { tier: "Standard", title: "Normal product work", text: "Features and fixes across a few files, with workers and a gate." },
  { tier: "Full", title: "Hard or risky", text: "Architecture, security, data, many lanes. Hermes, JEV and an independent reviewer." },
]
export function VariantC({ projects: init, editable }: { projects: Project[]; editable: boolean }) {
  const [projects, setProjects] = useState(init); const [i, setI] = useState(0); const w = useWaiver()
  const pr = projects[i]; const upd = (n: Project) => setProjects(ps => ps.map((p, k) => k === i ? n : p))
  const ranked = PROFILES.filter(p => !p.builtin).map(p => ({ p, v: pairVerdict(p.primary, pr.tier) }))
  const rec = ranked.find(r => r.v === "allowed" && r.p.tier === pr.tier) ?? ranked.find(r => r.p.tier === pr.tier) ?? ranked.find(r => r.v === "allowed")
  const choose = (id: string) => { const n = { ...pr, profile: id, waiver: undefined }; const v = projectVerdict(n)
    if (v === "not-allowed" || v === "unknown") w.ask({ project: pr.name, profile: id, onOk: () => upd({ ...n, waiver: { by: "you", at: "now", rev: 5, text: "Accepted in prototype." } }) }); else upd(n) }
  return <div className="mx-auto max-w-3xl p-6">
    <Header editable={editable} /><Alerts projects={projects} />
    <div className="mb-4 flex flex-wrap gap-1">{projects.map((p, k) => <button key={p.name} onClick={() => setI(k)}
      className={`rounded-full border px-3 py-1 text-xs ${k === i ? "border-[var(--selection)] text-foreground" : "text-muted-foreground"}`}>{p.name} <Pill v={projectVerdict(p)} /></button>)}</div>
    <div className="rounded-xl border bg-card p-5">
      <div className="text-sm text-muted-foreground">Step 1</div>
      <h2 className="text-lg font-semibold">How demanding is <span className="text-[var(--selection)]">{pr.name}</span>?</h2>
      <div className="mt-3 grid grid-cols-3 gap-2">{LEVELS.map(l => <button key={l.tier} disabled={!editable} onClick={() => upd({ ...pr, tier: l.tier })}
        className={`rounded-lg border p-3 text-left ${pr.tier === l.tier ? "border-[var(--selection)] bg-[var(--selection-soft)]" : ""}`}>
        <div className="font-medium">{l.title}</div><div className="mt-1 text-xs text-muted-foreground">{l.text}</div>
        <div className="mt-2 text-xs">needs score ≥ {FLOOR[l.tier] ?? "to decide"}</div></button>)}</div>
    </div>
    <div className="mt-4 rounded-xl border bg-card p-5">
      <div className="text-sm text-muted-foreground">Step 2</div>
      <h2 className="text-lg font-semibold">Orchestrator</h2>
      {rec && <div className="mt-3 rounded-lg border border-[var(--status-completed-border)] bg-[var(--status-completed-bg)] p-3">
        <div className="text-xs text-[var(--status-completed-fg)]">Recommended for this level</div>
        <div className="font-medium">{rec.p.name}: {pairText(rec.p.primary)}</div>
        <ul className="mt-2 text-sm text-muted-foreground"><li>{rec.v === "allowed" ? "✓" : "!"} score {rec.p.primary.score} {rec.v === "allowed" ? "meets the floor" : "(this level's floor is still to decide)"}</li><li>✓ {trialText(rec.p.primary.trial)}</li><li>✓ runs in {rec.p.primary.tool} with MCP, shell and the instruction file</li></ul>
        {pr.profile !== rec.p.id && <Button className="mt-3" size="sm" disabled={!editable} onClick={() => choose(rec.p.id)}>Use {rec.p.name}</Button>}
      </div>}
      <div className="mt-3 text-sm">Currently: <b>{PROFILES.find(p => p.id === pr.profile)!.name}</b> <Pill v={projectVerdict(pr)} /></div>
      <details className="mt-3 text-sm"><summary className="cursor-pointer text-muted-foreground">Other profiles</summary>
        <div className="mt-2 grid gap-1">{ranked.map(r => <div key={r.p.id} className="flex items-center justify-between rounded-md border px-3 py-2">
          <span>{r.p.name} · {pairText(r.p.primary)}</span><span className="flex items-center gap-2"><Pill v={r.v} />
          <Button size="sm" variant="outline" disabled={!editable || pr.profile === r.p.id} onClick={() => choose(r.p.id)}>Use</Button></span></div>)}</div></details>
    </div>{w.modal}
  </div>
}
