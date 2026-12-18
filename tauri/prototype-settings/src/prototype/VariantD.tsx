// PROTOTYPE Variant D — chosen design: A's profile cards + C's "how demanding?" question, built with cult-ui.
// Motion rules (each animation says what changed):
//  - level change: the floor marker slides to the new floor; the bar fill turns the verdict colour.
//  - verdict change: the status slides out/in and the row border flashes once in the new verdict colour.
//  - profile change: the old model slides up and out, the new one in; the score counts to the new value.
//  - the glowing button appears only when the project needs action (blocked or unknown).
//  - Projects <-> Profiles: tabs slide in the direction you move. Reduced-motion users get instant changes.
import { useState } from "react"
import { AnimatePresence, motion } from "motion/react"
import { TextureCard, TextureCardContent, TextureCardDescription, TextureCardHeader, TextureCardTitle, TextureSeparator } from "@/components/ui/texture-card"
import { RollingNumber } from "@/components/ui/rolling-number"
import { DirectionAwareTabs } from "@/components/ui/direction-aware-tabs"
import { BorderBeamButton } from "@/components/ui/border-beam-button"
import { Button } from "@/components/ui/button"
import { GradientHeading } from "@/components/ui/gradient-heading"
import { useTheme } from "@/components/theme-provider"
import { FLOOR, FLOOR_REF, PROFILES, type Pair, type Project, type Tier, VERDICT_TEXT, pairText, pairVerdict, projectVerdict } from "./data"
import { Pill, trialText } from "./bits"
import { Alerts, useWaiver } from "./common"
import { BASE, SLOW, TONE_VAR } from "./motion"
export const name = "Polished (cult-ui)"
const LEVELS: { tier: Tier; title: string }[] = [{ tier: "Solo", title: "Small" }, { tier: "Standard", title: "Normal" }, { tier: "Full", title: "Hard" }]
const pct = (n: number) => `${Math.max(0, Math.min(100, ((n - 40) / 30) * 100))}%`

function LiveScoreBar({ pair, tier, tone }: { pair: Pair; tier: Tier; tone: keyof typeof TONE_VAR }) {
  const floor = FLOOR[tier]
  return <div className="w-full">
    <div className="relative h-2 rounded-full bg-[var(--surface-2)]">
      <motion.div className="absolute inset-y-0 left-0 rounded-full" initial={false}
        animate={{ width: pair.score != null ? pct(pair.score) : "0%", backgroundColor: `var(${TONE_VAR[tone]})` }} transition={SLOW} />
      <AnimatePresence>{floor != null && <motion.div key="floor" className="absolute -top-1 h-4 w-0.5 rounded bg-[var(--text-primary)]"
        initial={{ opacity: 0 }} animate={{ left: pct(floor), opacity: 1 }} exit={{ opacity: 0 }} transition={SLOW} />}</AnimatePresence>
    </div>
    <div className="mt-1 flex justify-between text-[11px] text-muted-foreground">
      <span>score {pair.score ?? "unknown"}</span>
      <AnimatePresence mode="wait"><motion.span key={tier} initial={{ opacity: 0, y: 3 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, y: -3 }} transition={BASE}>
        {floor != null ? `floor ${floor}` : "floor to decide"}</motion.span></AnimatePresence>
    </div>
  </div>
}

export function VariantD({ projects: init, editable }: { projects: Project[]; editable: boolean }) {
  const [projects, setProjects] = useState(init); const w = useWaiver(); const { theme } = useTheme()
  const upd = (n: Project) => setProjects(ps => ps.map(p => p.name === n.name ? n : p))
  const choose = (pr: Project, id: string) => { const n = { ...pr, profile: id, waiver: undefined }; const v = projectVerdict(n)
    if (v === "not-allowed" || v === "unknown") w.ask({ project: pr.name, profile: id, onOk: () => upd({ ...n, waiver: { by: "you", at: "now", rev: 5, text: "Accepted in prototype." } }) }); else upd(n) }

  const projectsTab = <div className="grid gap-3 p-4">{projects.map(pr => {
    const prof = PROFILES.find(p => p.id === pr.profile)!; const v = projectVerdict(pr); const tone = VERDICT_TEXT[v].tone
    const rec = PROFILES.find(p => !p.builtin && p.tier === pr.tier && pairVerdict(p.primary, pr.tier) !== "not-allowed")
    const needsAction = v === "not-allowed" || v === "unknown" || v === "mismatch"
    return <motion.div layout key={pr.name} transition={BASE} className="relative rounded-xl border bg-[var(--surface-2)] p-4">
      {/* verdict flash: one pulse in the new verdict colour, so the change is noticed */}
      <motion.div key={v} aria-hidden className="pointer-events-none absolute inset-0 rounded-xl border-2" initial={{ opacity: 0.9, borderColor: `var(${TONE_VAR[tone]})` }}
        animate={{ opacity: 0 }} transition={{ duration: 0.9, ease: "easeOut" }} />
      <div className="flex items-center gap-3"><div className="text-base font-semibold">{pr.name}</div>
        <AnimatePresence mode="wait" initial={false}><motion.span key={v} initial={{ opacity: 0, x: 8 }} animate={{ opacity: 1, x: 0 }} exit={{ opacity: 0, x: -8 }} transition={BASE} className="ml-auto"><Pill v={v} /></motion.span></AnimatePresence></div>
      <div className="mt-3 flex flex-wrap items-center gap-6">
        <div><div className="mb-1 text-xs text-muted-foreground">How demanding?</div>
          <div className="relative flex rounded-full border p-0.5">{LEVELS.map(l => <button key={l.tier} disabled={!editable} onClick={() => upd({ ...pr, tier: l.tier })}
            title={`needs score ${FLOOR[l.tier] != null ? `≥ ${FLOOR[l.tier]}` : "(floor to decide)"}`}
            className={`relative z-10 px-3 py-1 text-xs transition-colors ${pr.tier === l.tier ? "text-[var(--text-primary)]" : "text-[var(--text-secondary)]"}`}>
            {pr.tier === l.tier && <motion.span layoutId={`lvl-${pr.name}`} transition={BASE} className="absolute inset-0 -z-10 rounded-full bg-[var(--selection-soft)] ring-1 ring-[var(--selection)]" />}{l.title}</button>)}</div></div>
        <div className="min-w-56 overflow-hidden"><div className="mb-1 text-xs text-muted-foreground">Orchestrator</div>
          <AnimatePresence mode="wait" initial={false}><motion.div key={prof.id} initial={{ opacity: 0, y: 10 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, y: -10 }} transition={BASE} className="text-sm font-medium">
            {prof.name} · {pairText(prof.primary)}</motion.div></AnimatePresence></div>
        <div className="w-56"><LiveScoreBar pair={prof.primary} tier={pr.tier} tone={tone} /></div>
        {rec && rec.id !== pr.profile && (needsAction
          ? <BorderBeamButton size="sm" theme={theme === "light" ? "light" : "dark"} disabled={!editable} onClick={() => choose(pr, rec.id)}>Use {rec.name}</BorderBeamButton>
          : <Button size="sm" variant="outline" disabled={!editable} onClick={() => choose(pr, rec.id)}>Use {rec.name}</Button>)}
      </div>
      <AnimatePresence mode="wait" initial={false}><motion.p key={v} initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} transition={BASE} className="mt-2 text-xs text-muted-foreground">{VERDICT_TEXT[v].why}</motion.p></AnimatePresence>
    </motion.div> })}</div>

  const profilesTab = <div className="grid grid-cols-2 items-start gap-4 p-4 lg:grid-cols-4">{PROFILES.map(p => { const used = projects.filter(x => x.profile === p.id); const v = pairVerdict(p.primary, p.tier)
    return <TextureCard key={p.id}><TextureCardHeader className="px-4 pt-4">
      <TextureCardTitle className="flex items-center justify-between text-base">{p.name}<span className="text-xs font-normal text-muted-foreground">for {LEVELS.find(l => l.tier === p.tier)!.title}</span></TextureCardTitle>
      <TextureCardDescription>{p.blurb}</TextureCardDescription></TextureCardHeader><TextureSeparator />
      <TextureCardContent className="grid gap-3 px-4 pb-4 text-sm">
        <div className="flex items-end gap-2"><span className="text-4xl font-semibold text-[var(--text-primary)] tabular-nums">{p.primary.score != null ? <RollingNumber value={p.primary.score} /> : "?"}</span>
          <span className="pb-1 text-xs text-muted-foreground">score · floor {FLOOR[p.tier] ?? "to decide"}</span></div>
        <div><div className="font-medium text-[var(--text-primary)]">{pairText(p.primary)}</div><div className="text-xs text-muted-foreground">{p.primary.tool} · {trialText(p.primary.trial)}</div></div>
        <Pill v={v} />
        {p.fallback.map(f => <div key={f.model} className="text-xs text-muted-foreground">fallback: {pairText(f)} · {f.score}</div>)}
        <motion.div layout className="flex flex-wrap gap-1 text-xs">{used.length ? <AnimatePresence initial={false}>{used.map(u =>
          <motion.span key={u.name} layout initial={{ opacity: 0, scale: 0.9 }} animate={{ opacity: 1, scale: 1 }} exit={{ opacity: 0, scale: 0.9 }} transition={BASE}
            className="rounded-full border px-2 py-0.5 text-[var(--text-secondary)]">{u.name}</motion.span>)}</AnimatePresence> : <span className="text-muted-foreground">not used</span>}</motion.div>
      </TextureCardContent></TextureCard> })}</div>

  return <div className="mx-auto max-w-6xl p-6">
    <div className="mb-3 flex items-end justify-between">
      <div><GradientHeading size="sm" weight="semi">Orchestrator settings</GradientHeading>
        <p className="mt-1 text-sm text-muted-foreground">Who plans and dispatches each project's work. Floor reference: {FLOOR_REF} (58).</p></div>
      <span className="rounded-full border px-2.5 py-1 text-xs text-muted-foreground">{editable ? "Editing" : "Read-only · editing after scoped tokens"}</span>
    </div>
    <Alerts projects={projects} />
    <DirectionAwareTabs className="mb-2" tabs={[{ id: 0, label: "Projects", content: projectsTab }, { id: 1, label: "Profiles", content: profilesTab }]} />
    {w.modal}
  </div>
}
