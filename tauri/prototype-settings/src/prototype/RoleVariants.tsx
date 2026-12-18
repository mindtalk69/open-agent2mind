// PROTOTYPE — three layouts of the chosen page (variant D) carrying all four roles (ticket 26).
//  E "Role rows": each project card lists its active roles as rows (ticket 25's proposal).
//  F "Matrix": projects × roles grid; click a cell to open its detail panel.
//  G "Role focus": pick one role at the top; the page below is variant D for that role only.
import { useState } from "react"
import { AnimatePresence, motion } from "motion/react"
import { DirectionAwareTabs } from "@/components/ui/direction-aware-tabs"
import { GradientHeading } from "@/components/ui/gradient-heading"
import { TextureCard, TextureCardContent, TextureCardHeader, TextureCardTitle, TextureSeparator } from "@/components/ui/texture-card"
import { FLOOR, FLOOR_REF, type Project, type Tier, VERDICT_TEXT } from "./data"
import { Pill } from "./bits"
import { Alerts } from "./common"
import { BASE } from "./motion"
import { ROLES, ROLE_PROFILES, type RoleId, roleState } from "./roles"
const LEVELS: { tier: Tier; title: string }[] = [{ tier: "Solo", title: "Small" }, { tier: "Standard", title: "Normal" }, { tier: "Full", title: "Hard" }]

function useProjects(init: Project[]) {
  const [projects, setProjects] = useState(init); const [assist, setAssist] = useState<Record<string, boolean>>({})
  return { projects, assist, setTier: (n: string, tier: Tier) => setProjects(ps => ps.map(p => p.name === n ? { ...p, tier } : p)),
    toggle: (n: string) => setAssist(a => ({ ...a, [n]: !a[n] })) }
}
function Head({ editable }: { editable: boolean }) {
  return <div className="mb-3 flex items-end justify-between"><div><GradientHeading size="sm" weight="semi">Settings</GradientHeading>
    <p className="mt-1 text-sm text-muted-foreground">Who does each job in each project. Orchestrator floor: {FLOOR_REF} (58); other roles' floors to decide.</p></div>
    <span className="rounded-full border px-2.5 py-1 text-xs text-muted-foreground">{editable ? "Editing" : "Read-only · editing after scoped tokens"}</span></div>
}
function Level({ pr, editable, set }: { pr: Project; editable: boolean; set: (t: Tier) => void }) {
  return <div className="relative flex rounded-full border p-0.5">{LEVELS.map(l => <button key={l.tier} disabled={!editable} onClick={() => set(l.tier)}
    className={`relative z-10 px-3 py-1 text-xs ${pr.tier === l.tier ? "text-[var(--text-primary)]" : "text-[var(--text-secondary)]"}`}>
    {pr.tier === l.tier && <motion.span layoutId={`lvl-${pr.name}`} transition={BASE} className="absolute inset-0 -z-10 rounded-full bg-[var(--selection-soft)] ring-1 ring-[var(--selection)]" />}{l.title}</button>)}</div>
}
function Status({ v }: { v: ReturnType<typeof roleState>["verdict"] }) {
  return <AnimatePresence mode="wait" initial={false}><motion.span key={v} initial={{ opacity: 0, x: 6 }} animate={{ opacity: 1, x: 0 }} exit={{ opacity: 0, x: -6 }} transition={BASE}>
    {v === "off" ? <span className="rounded-full border px-2 py-0.5 text-xs text-muted-foreground">off</span> : <Pill v={v} />}</motion.span></AnimatePresence>
}
function Toggle({ on, disabled, onClick }: { on: boolean; disabled: boolean; onClick: () => void }) {
  return <button disabled={disabled} onClick={onClick} aria-pressed={on} className={`relative h-5 w-9 rounded-full border transition-colors ${on ? "bg-[var(--selection-soft)] border-[var(--selection)]" : "bg-[var(--surface-2)]"}`}>
    <motion.span layout transition={BASE} className={`absolute top-0.5 h-3.5 w-3.5 rounded-full ${on ? "right-0.5 bg-[var(--selection)]" : "left-0.5 bg-[var(--text-secondary)]"}`} /></button>
}

export const nameE = "Roles: rows per project"
export function VariantE({ projects: init, editable }: { projects: Project[]; editable: boolean }) {
  const s = useProjects(init)
  return <div className="mx-auto max-w-6xl p-6"><Head editable={editable} /><Alerts projects={s.projects} />
    <div className="grid gap-3">{s.projects.map(pr => <motion.div layout key={pr.name} transition={BASE} className="rounded-xl border bg-[var(--surface-2)] p-4">
      <div className="flex items-center gap-4"><div className="text-base font-semibold">{pr.name}</div>
        <div className="flex items-center gap-2 text-xs text-muted-foreground">How demanding? <Level pr={pr} editable={editable} set={t => s.setTier(pr.name, t)} /></div></div>
      <div className="mt-3 grid gap-1">{ROLES.map(r => { const st = roleState(pr, r.id, !!s.assist[pr.name])
        return <motion.div layout key={r.id} transition={BASE} className={`grid grid-cols-[180px_1fr_auto_auto] items-center gap-4 rounded-lg px-3 py-2 ${st.on ? "bg-[var(--surface)]" : "opacity-60"}`}>
          <div><div className="text-sm font-medium">{r.label}</div><div className="text-[11px] text-muted-foreground">{st.why}</div></div>
          <AnimatePresence mode="wait" initial={false}><motion.div key={st.title + st.detail} initial={{ opacity: 0, y: 6 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, y: -6 }} transition={BASE} className="text-sm">
            <span className="font-medium">{st.title}</span> <span className="text-muted-foreground">· {st.detail}</span>
            {st.extra && <div className="text-[11px] text-[var(--hermes-fg)]">+ {st.extra}</div>}</motion.div></AnimatePresence>
          <div>{st.optional ? <Toggle on={st.on} disabled={!editable} onClick={() => s.toggle(pr.name)} /> : r.id === "reviewer" ? <span title="editable in a later phase" className="text-xs text-muted-foreground">read-only · later</span> : null}</div>
          <Status v={st.verdict} /></motion.div> })}</div>
    </motion.div>)}</div></div>
}

export const nameF = "Roles: matrix"
export function VariantF({ projects: init, editable }: { projects: Project[]; editable: boolean }) {
  const s = useProjects(init); const [sel, setSel] = useState<{ p: string; r: RoleId }>({ p: init[0].name, r: "orchestrator" })
  const pr = s.projects.find(p => p.name === sel.p)!; const st = roleState(pr, sel.r, !!s.assist[pr.name]); const role = ROLES.find(r => r.id === sel.r)!
  return <div className="mx-auto max-w-6xl p-6"><Head editable={editable} /><Alerts projects={s.projects} />
    <div className="grid grid-cols-[1fr_340px] gap-4">
      <div className="overflow-hidden rounded-xl border"><div className="grid grid-cols-[200px_repeat(4,1fr)] bg-[var(--surface)] text-xs text-muted-foreground">
        <div className="p-3">Project · level</div>{ROLES.map(r => <div key={r.id} className="p-3">{r.label}</div>)}</div>
        {s.projects.map(p => <div key={p.name} className="grid grid-cols-[200px_repeat(4,1fr)] border-t">
          <div className="p-3"><div className="font-medium">{p.name}</div><div className="mt-1"><Level pr={p} editable={editable} set={t => s.setTier(p.name, t)} /></div></div>
          {ROLES.map(r => { const c = roleState(p, r.id, !!s.assist[p.name]); const on = sel.p === p.name && sel.r === r.id
            return <button key={r.id} onClick={() => setSel({ p: p.name, r: r.id })} className={`relative p-3 text-left text-xs ${c.on ? "" : "opacity-50"}`}>
              {on && <motion.span layoutId="cell" transition={BASE} className="absolute inset-1 rounded-lg ring-1 ring-[var(--selection)] bg-[var(--selection-soft)]" />}
              <div className="relative"><div className="font-medium text-[var(--text-primary)]">{c.title}</div><div className="mt-1"><Status v={c.verdict} /></div></div></button> })}
        </div>)}</div>
      <AnimatePresence mode="wait"><motion.div key={sel.p + sel.r} initial={{ opacity: 0, x: 12 }} animate={{ opacity: 1, x: 0 }} exit={{ opacity: 0, x: -12 }} transition={BASE} className="rounded-xl border bg-card p-4 text-sm">
        <div className="text-xs text-muted-foreground">{pr.name} · {LEVELS.find(l => l.tier === pr.tier)!.title}</div>
        <div className="text-lg font-semibold">{role.label}</div><p className="text-muted-foreground">{role.job}</p>
        <div className="mt-3 rounded-lg border p-3"><div className="flex justify-between"><b>{st.title}</b><Status v={st.verdict} /></div>
          <div className="mt-1 text-muted-foreground">{st.detail}</div>{st.extra && <div className="mt-2 text-xs text-[var(--hermes-fg)]">+ {st.extra}</div>}</div>
        <p className="mt-3 text-xs text-muted-foreground">Checked by: {role.measure}. {st.on ? (st.verdict === "off" ? "" : VERDICT_TEXT[st.verdict as keyof typeof VERDICT_TEXT].why) : `Off: ${st.why}.`}</p>
        {st.optional && <div className="mt-3 flex items-center gap-2 text-xs">Use an assistant <Toggle on={st.on} disabled={!editable} onClick={() => s.toggle(pr.name)} /></div>}
        {sel.r === "reviewer" && <p className="mt-3 text-xs text-muted-foreground">Read-only for now; editing the reviewer comes in a later phase.</p>}
      </motion.div></AnimatePresence></div></div>
}

export const nameG = "Roles: focus one role"
export function VariantG({ projects: init, editable }: { projects: Project[]; editable: boolean }) {
  const s = useProjects(init)
  const view = (rid: RoleId) => { const role = ROLES.find(r => r.id === rid)!; const profs = ROLE_PROFILES.filter(p => p.role === rid)
    return <div className="grid gap-4 p-4">
      <p className="text-sm text-muted-foreground">{role.job}. Checked by {role.measure}{rid === "orchestrator" ? ` (floor ${FLOOR.Full} for Hard)` : "; floors to decide"}.</p>
      {profs.length > 0 && <div className="grid grid-cols-3 items-start gap-3">{profs.map(p => <TextureCard key={p.id}><TextureCardHeader className="px-4 pt-3"><TextureCardTitle className="text-sm">{p.name}</TextureCardTitle></TextureCardHeader><TextureSeparator />
        <TextureCardContent className="px-4 pb-3 text-xs"><div className="text-[var(--text-primary)]">{p.model}</div><div className="mt-1">trial {p.trial}</div></TextureCardContent></TextureCard>)}</div>}
      <div className="grid gap-2">{s.projects.map(pr => { const st = roleState(pr, rid, !!s.assist[pr.name])
        return <motion.div layout key={pr.name} transition={BASE} className={`flex items-center gap-4 rounded-xl border bg-[var(--surface-2)] px-4 py-3 ${st.on ? "" : "opacity-60"}`}>
          <div className="w-32 font-medium">{pr.name}</div><Level pr={pr} editable={editable} set={t => s.setTier(pr.name, t)} />
          <AnimatePresence mode="wait" initial={false}><motion.div key={st.title + st.detail} initial={{ opacity: 0, y: 6 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, y: -6 }} transition={BASE} className="flex-1 text-sm">
            <span className="font-medium">{st.title}</span> <span className="text-muted-foreground">· {st.detail}</span>{st.extra && <div className="text-[11px] text-[var(--hermes-fg)]">+ {st.extra}</div>}</motion.div></AnimatePresence>
          {st.optional && <Toggle on={st.on} disabled={!editable} onClick={() => s.toggle(pr.name)} />}<Status v={st.verdict} /></motion.div> })}</div></div> }
  return <div className="mx-auto max-w-6xl p-6"><Head editable={editable} /><Alerts projects={s.projects} />
    <DirectionAwareTabs tabs={ROLES.map((r, i) => ({ id: i, label: r.label.split(" · ")[0], content: view(r.id) }))} /></div>
}
