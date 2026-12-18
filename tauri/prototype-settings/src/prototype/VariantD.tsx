// PROTOTYPE Variant D — "Polished (cult-ui)": A's profile cards + C's "how demanding?" question,
// built with cult-ui components (TextureCard, RollingNumber, DirectionAwareTabs, BorderBeamButton, GradientHeading).
import { useState } from "react"
import { AnimatePresence, motion } from "motion/react"
import { TextureCard, TextureCardContent, TextureCardDescription, TextureCardHeader, TextureCardTitle, TextureSeparator } from "@/components/ui/texture-card"
import { RollingNumber } from "@/components/ui/rolling-number"
import { DirectionAwareTabs } from "@/components/ui/direction-aware-tabs"
import { BorderBeamButton } from "@/components/ui/border-beam-button"
import { GradientHeading } from "@/components/ui/gradient-heading"
import { FLOOR, FLOOR_REF, PROFILES, type Project, type Tier, VERDICT_TEXT, pairText, pairVerdict, projectVerdict } from "./data"
import { Pill, ScoreBar, trialText } from "./bits"
import { Alerts, useWaiver } from "./common"
export const name = "Polished (cult-ui)"
const LEVELS: { tier: Tier; title: string }[] = [{ tier: "Solo", title: "Small" }, { tier: "Standard", title: "Normal" }, { tier: "Full", title: "Hard" }]

export function VariantD({ projects: init, editable }: { projects: Project[]; editable: boolean }) {
  const [projects, setProjects] = useState(init); const w = useWaiver()
  const upd = (n: Project) => setProjects(ps => ps.map(p => p.name === n.name ? n : p))
  const choose = (pr: Project, id: string) => { const n = { ...pr, profile: id, waiver: undefined }; const v = projectVerdict(n)
    if (v === "not-allowed" || v === "unknown") w.ask({ project: pr.name, profile: id, onOk: () => upd({ ...n, waiver: { by: "you", at: "now", rev: 5, text: "Accepted in prototype." } }) }); else upd(n) }

  const projectsTab = <div className="grid gap-3 p-4">{projects.map(pr => { const prof = PROFILES.find(p => p.id === pr.profile)!; const v = projectVerdict(pr)
    const rec = PROFILES.find(p => !p.builtin && p.tier === pr.tier)
    return <motion.div layout key={pr.name} className="rounded-xl border bg-[var(--surface-2)] p-4">
      <div className="flex items-center gap-3"><div className="text-base font-semibold">{pr.name}</div>
        <AnimatePresence mode="wait"><motion.span key={v} initial={{ opacity: 0, y: -4 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, y: 4 }} className="ml-auto"><Pill v={v} /></motion.span></AnimatePresence></div>
      <div className="mt-3 flex flex-wrap items-center gap-6">
        <div><div className="mb-1 text-xs text-muted-foreground">How demanding?</div>
          <div className="relative flex rounded-full border p-0.5">{LEVELS.map(l => <button key={l.tier} disabled={!editable} onClick={() => upd({ ...pr, tier: l.tier })}
            className="relative z-10 px-3 py-1 text-xs">{pr.tier === l.tier && <motion.span layoutId={`lvl-${pr.name}`} className="absolute inset-0 -z-10 rounded-full bg-[var(--selection-soft)] ring-1 ring-[var(--selection)]" />}{l.title}</button>)}</div></div>
        <div className="min-w-56"><div className="mb-1 text-xs text-muted-foreground">Orchestrator</div><div className="text-sm font-medium">{prof.name} · {pairText(prof.primary)}</div></div>
        <div className="w-56"><ScoreBar pair={prof.primary} tier={pr.tier} /></div>
        {rec && rec.id !== pr.profile && <BorderBeamButton size="sm" disabled={!editable} onClick={() => choose(pr, rec.id)}>Use {rec.name}</BorderBeamButton>}
      </div>
      <p className="mt-2 text-xs text-muted-foreground">{VERDICT_TEXT[v].why}</p>
    </motion.div> })}</div>

  const profilesTab = <div className="grid grid-cols-2 items-start gap-4 p-4 lg:grid-cols-4">{PROFILES.map(p => { const used = projects.filter(x => x.profile === p.id); const v = pairVerdict(p.primary, p.tier)
    return <TextureCard key={p.id}><TextureCardHeader className="px-4 pt-4">
      <TextureCardTitle className="flex items-center justify-between text-base">{p.name}<span className="text-xs font-normal text-muted-foreground">for {p.tier}</span></TextureCardTitle>
      <TextureCardDescription>{p.blurb}</TextureCardDescription></TextureCardHeader><TextureSeparator />
      <TextureCardContent className="grid gap-3 px-4 pb-4 text-sm">
        <div className="flex items-end gap-2"><span className="text-4xl font-semibold tabular-nums">{p.primary.score != null ? <RollingNumber value={p.primary.score} /> : "?"}</span>
          <span className="pb-1 text-xs text-muted-foreground">score · floor {FLOOR[p.tier] ?? "to decide"}</span></div>
        <div><div className="font-medium">{pairText(p.primary)}</div><div className="text-xs text-muted-foreground">{p.primary.tool} · {trialText(p.primary.trial)}</div></div>
        <Pill v={v} />
        {p.fallback.map(f => <div key={f.model} className="text-xs text-muted-foreground">fallback: {pairText(f)} · {f.score}</div>)}
        <div className="text-xs text-muted-foreground">{used.length ? `used by ${used.map(u => u.name).join(", ")}` : "not used"}</div>
      </TextureCardContent></TextureCard> })}</div>

  return <div className="mx-auto max-w-6xl p-6">
    <div className="mb-2 flex items-end justify-between">
      <div><GradientHeading size="sm" weight="semi">Orchestrator settings</GradientHeading>
        <p className="mt-1 text-sm text-muted-foreground">Who plans and dispatches each project's work. Floor reference: {FLOOR_REF} (58).</p></div>
      <span className="rounded-full border px-2.5 py-1 text-xs text-muted-foreground">{editable ? "Editing" : "Read-only · editing after scoped tokens"}</span>
    </div>
    <Alerts projects={projects} />
    <DirectionAwareTabs className="mb-2" tabs={[{ id: 0, label: "Projects", content: projectsTab }, { id: 1, label: "Profiles", content: profilesTab }]} />
    {w.modal}
  </div>
}
