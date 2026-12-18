// PROTOTYPE shared header + alerts + waiver modal (shared by all variants; layout is not shared).
import { useState } from "react"
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert"
import { Button } from "@/components/ui/button"
import { FLOOR_REF, PROFILES, type Project, pairText, projectVerdict } from "./data"

export function Header({ editable }: { editable: boolean }) {
  return <div className="mb-5 flex items-end justify-between gap-4">
    <div>
      <h1 className="text-xl font-semibold">Orchestrator settings</h1>
      <p className="text-sm text-muted-foreground">Which model plans and dispatches the work in each project. Floor reference: {FLOOR_REF} (58).</p>
    </div>
    <span className="rounded-full border px-2.5 py-1 text-xs text-muted-foreground">{editable ? "Editing" : "Read-only · editing after scoped tokens"}</span>
  </div>
}

export function Alerts({ projects }: { projects: Project[] }) {
  const out = []
  for (const p of projects) {
    const v = projectVerdict(p); const prof = PROFILES.find(x => x.id === p.profile)!
    if (p.profile === "default" && projects.length === 1) out.push(<Alert key={p.name} className="border-[var(--status-waiting-border)]"><AlertTitle>Finish setup: choose an orchestrator</AlertTitle>
      <AlertDescription>The built-in default ({pairText(prof.primary)}) has no score or effort level, so it is not allowed. Pick a profile below, or confirm a waiver.</AlertDescription></Alert>)
    else if (v === "not-allowed" || v === "unknown") out.push(<Alert key={p.name} variant="destructive"><AlertTitle>{p.name}: dispatch is blocked</AlertTitle>
      <AlertDescription>{prof.name} ({pairText(prof.primary)}, score {prof.primary.score ?? "unknown"}) is below the {p.tier} floor. Choose a stronger profile, move the project to a lighter template, or confirm a waiver.</AlertDescription></Alert>)
    else if (v === "waived") out.push(<Alert key={p.name} className="border-[var(--status-waiting-border)]"><AlertTitle>{p.name}: weaker orchestrator (waived)</AlertTitle>
      <AlertDescription>Confirmed by {p.waiver!.by} at {p.waiver!.at}, orchestration revision {p.waiver!.rev}: “{p.waiver!.text}”</AlertDescription></Alert>)
    else if (v === "mismatch") out.push(<Alert key={p.name} variant="destructive"><AlertTitle>{p.name}: the session runs a different setup</AlertTitle>
      <AlertDescription>Settings say {pairText(prof.primary)}; the orchestrator session reported {p.reported}. Fix the tool’s effort setting, or confirm a waiver.</AlertDescription></Alert>)
  }
  return out.length ? <div className="mb-5 grid gap-2">{out}</div> : null
}

export function useWaiver() {
  const [ask, setAsk] = useState<null | { project: string; profile: string; onOk: () => void }>(null)
  const modal = ask && <div className="fixed inset-0 z-40 grid place-items-center bg-[var(--scrim)]">
    <div className="w-[440px] rounded-xl border bg-card p-5 shadow-xl">
      <h2 className="font-semibold">Use a weaker orchestrator for {ask.project}?</h2>
      <p className="mt-2 text-sm text-muted-foreground">{PROFILES.find(p => p.id === ask.profile)!.name} is below this project’s floor. Plans, briefs and routing may be worse. This waiver covers only this model and effort, and only this revision; any change asks again.</p>
      <div className="mt-4 flex justify-end gap-2">
        <Button variant="outline" onClick={() => setAsk(null)}>Cancel</Button>
        <Button variant="destructive" onClick={() => { ask.onOk(); setAsk(null) }}>I accept the risk</Button>
      </div>
    </div></div>
  return { modal, ask: setAsk }
}
