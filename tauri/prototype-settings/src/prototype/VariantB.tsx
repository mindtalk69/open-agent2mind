// PROTOTYPE Variant B — "Project table + explain panel": projects first, profiles live in the detail panel.
import { useState } from "react"
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table"
import { FLOOR, PROFILES, type Project, VERDICT_TEXT, pairText, pairVerdict, projectVerdict } from "./data"
import { Pill, ScoreBar, trialText } from "./bits"
import { Alerts, Header, useWaiver } from "./common"
export const name = "Project table + explain"
export function VariantB({ projects: init, editable }: { projects: Project[]; editable: boolean }) {
  const [projects, setProjects] = useState(init); const [sel, setSel] = useState(init[0].name); const w = useWaiver()
  const pr = projects.find(p => p.name === sel)!; const prof = PROFILES.find(p => p.id === pr.profile)!
  const set = (id: string) => { const next = { ...pr, profile: id, waiver: undefined }; const v = projectVerdict(next)
    const apply = (n: Project) => setProjects(ps => ps.map(p => p.name === pr.name ? n : p))
    if (v === "not-allowed" || v === "unknown") w.ask({ project: pr.name, profile: id, onOk: () => apply({ ...next, waiver: { by: "you", at: "now", rev: 5, text: "Accepted in prototype." } }) }); else apply(next) }
  return <div className="mx-auto max-w-6xl p-6">
    <Header editable={editable} /><Alerts projects={projects} />
    <div className="grid grid-cols-[1fr_380px] gap-4">
      <div className="rounded-lg border bg-card"><Table><TableHeader><TableRow>
        <TableHead>Project</TableHead><TableHead>Template</TableHead><TableHead>Orchestrator</TableHead><TableHead>Status</TableHead></TableRow></TableHeader>
        <TableBody>{projects.map(p => { const pf = PROFILES.find(x => x.id === p.profile)!
          return <TableRow key={p.name} onClick={() => setSel(p.name)} className={`cursor-pointer ${p.name === sel ? "bg-[var(--selection-soft)]" : ""}`}>
            <TableCell className="font-medium">{p.name}</TableCell><TableCell>{p.tier}</TableCell>
            <TableCell><div>{pf.name}</div><div className="text-xs text-muted-foreground">{pairText(pf.primary)}</div></TableCell>
            <TableCell><Pill v={projectVerdict(p)} /></TableCell></TableRow> })}</TableBody></Table></div>
      <div className="rounded-lg border bg-card p-4 text-sm">
        <div className="text-xs text-muted-foreground">Selected project</div>
        <div className="text-lg font-semibold">{pr.name}</div>
        <p className="mt-2">Template <b>{pr.tier}</b> needs an orchestrator scoring at least <b>{FLOOR[pr.tier] ?? "— (to decide)"}</b> that has passed the trial.</p>
        <div className="mt-4 rounded-md border p-3">
          <div className="flex items-center justify-between"><b>{prof.name}</b><Pill v={projectVerdict(pr)} /></div>
          <div className="mt-1 text-muted-foreground">{pairText(prof.primary)} · {prof.primary.tool} · {trialText(prof.primary.trial)}</div>
          <div className="mt-3"><ScoreBar pair={prof.primary} tier={pr.tier} /></div>
          <p className="mt-2 text-xs text-muted-foreground">{VERDICT_TEXT[projectVerdict(pr)].why}</p>
        </div>
        <label className="mt-4 block text-xs text-muted-foreground">Change profile</label>
        <select disabled={!editable} value={pr.profile} onChange={e => set(e.target.value)} className="mt-1 w-full rounded-md border bg-[var(--input-bg)] px-2 py-1.5 disabled:opacity-60">
          {PROFILES.map(p => <option key={p.id} value={p.id}>{p.name} — {pairText(p.primary)} ({VERDICT_TEXT[pairVerdict(p.primary, pr.tier)].label})</option>)}
        </select>
        {prof.fallback.length > 0 && <div className="mt-4 text-xs"><div className="text-muted-foreground">If the main model is down</div>
          {prof.fallback.map(f => <div key={f.model} className="mt-1 flex justify-between"><span>{pairText(f)}</span><Pill v={pairVerdict(f, pr.tier)} /></div>)}</div>}
      </div>
    </div>{w.modal}
  </div>
}
