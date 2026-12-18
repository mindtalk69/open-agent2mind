// PROTOTYPE Variant A — "Profile cards": profiles first, projects pick one below.
import { useState } from "react"
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { PROFILES, type Project, pairText, pairVerdict, projectVerdict } from "./data"
import { Pill, ScoreBar, trialText } from "./bits"
import { Alerts, Header, useWaiver } from "./common"
export const name = "Profile cards"
export function VariantA({ projects: init, editable }: { projects: Project[]; editable: boolean }) {
  const [projects, setProjects] = useState(init); const w = useWaiver()
  const pick = (pr: Project, id: string) => {
    const next = { ...pr, profile: id, waiver: undefined }
    const v = projectVerdict(next)
    if (v === "not-allowed" || v === "unknown") w.ask({ project: pr.name, profile: id, onOk: () => setProjects(ps => ps.map(p => p.name === pr.name ? { ...next, waiver: { by: "you", at: "now", rev: 5, text: "Accepted in prototype." } } : p)) })
    else setProjects(ps => ps.map(p => p.name === pr.name ? next : p))
  }
  return <div className="mx-auto max-w-6xl p-6">
    <Header editable={editable} /><Alerts projects={projects} />
    <h2 className="mb-2 text-sm font-medium text-muted-foreground">Profiles</h2>
    <div className="grid grid-cols-4 gap-3">
      {PROFILES.map(p => { const used = projects.filter(x => x.profile === p.id)
        return <Card key={p.id} className={p.builtin ? "opacity-80" : ""}>
          <CardHeader><CardTitle className="flex items-center justify-between">{p.name}<span className="text-xs font-normal text-muted-foreground">for {p.tier}</span></CardTitle>
            <CardDescription>{p.blurb}</CardDescription></CardHeader>
          <CardContent className="grid gap-3 text-sm">
            <div><div className="font-medium">{pairText(p.primary)}</div><div className="text-xs text-muted-foreground">{p.primary.tool} · {trialText(p.primary.trial)}</div></div>
            <ScoreBar pair={p.primary} tier={p.tier} />
            <Pill v={pairVerdict(p.primary, p.tier)} />
            {p.fallback.map(f => <div key={f.model} className="text-xs text-muted-foreground">fallback: {pairText(f)} · {f.score} · {trialText(f.trial)}</div>)}
            <div className="text-xs text-muted-foreground">{used.length ? `used by ${used.map(u => u.name).join(", ")}` : "not used"}</div>
          </CardContent></Card> })}
    </div>
    <h2 className="mt-6 mb-2 text-sm font-medium text-muted-foreground">Projects</h2>
    <div className="grid gap-2">
      {projects.map(pr => <div key={pr.name} className="flex items-center gap-4 rounded-lg border bg-card px-4 py-3">
        <div className="w-40 font-medium">{pr.name}</div>
        <div className="w-28 text-xs text-muted-foreground">template {pr.tier}</div>
        <div className="flex gap-1">{PROFILES.map(p => <button key={p.id} disabled={!editable} onClick={() => pick(pr, p.id)}
          className={`rounded-md border px-2.5 py-1 text-xs ${pr.profile === p.id ? "border-[var(--selection)] bg-[var(--selection-soft)] text-foreground" : "text-muted-foreground"} disabled:cursor-default`}>{p.name}</button>)}</div>
        <div className="ml-auto"><Pill v={projectVerdict(pr)} /></div>
      </div>)}
    </div>{w.modal}
  </div>
}
