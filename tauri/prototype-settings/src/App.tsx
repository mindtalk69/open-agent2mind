// PROTOTYPE — Settings page prototype (wayfinder ticket 24). Throwaway; lives on branch prototype/settings-page.
// Three variants of the orchestrator settings page, switchable via ?variant=A|B|C|D, ?state=<scenario>, ?mode=edit|read.
import { useState } from "react"
import { MotionConfig } from "motion/react"
import { projectsFor, SCENARIOS, type Scenario } from "./prototype/data"
import { VariantA, name as nA } from "./prototype/VariantA"
import { VariantB, name as nB } from "./prototype/VariantB"
import { VariantC, name as nC } from "./prototype/VariantC"
import { VariantD, name as nD } from "./prototype/VariantD"
import { VariantE, VariantF, VariantG, nameE, nameF, nameG } from "./prototype/RoleVariants"
import { Switcher } from "./prototype/Switcher"
const VARIANTS = [{ key: "A", name: nA }, { key: "B", name: nB }, { key: "C", name: nC }, { key: "D", name: nD }, { key: "E", name: nameE }, { key: "F", name: nameF }, { key: "G", name: nameG }]
export function App() {
  const read = () => new URLSearchParams(location.search)
  const [q, setQ] = useState(read())
  const set = (k: string, v: string) => { const n = read(); n.set(k, v); history.replaceState(null, "", `?${n}`); setQ(n) }
  const variant = q.get("variant") ?? "A"
  const scenario = (SCENARIOS.includes(q.get("state") as Scenario) ? q.get("state") : "normal") as Scenario
  const editable = q.get("mode") === "edit"
  const projects = projectsFor(scenario); const key = `${variant}-${scenario}-${editable}`
  return <MotionConfig reducedMotion="user">
    {variant === "A" && <VariantA key={key} projects={projects} editable={editable} />}
    {variant === "B" && <VariantB key={key} projects={projects} editable={editable} />}
    {variant === "C" && <VariantC key={key} projects={projects} editable={editable} />}
    {variant === "D" && <VariantD key={key} projects={projects} editable={editable} />}
    {variant === "E" && <VariantE key={key} projects={projects} editable={editable} />}
    {variant === "F" && <VariantF key={key} projects={projects} editable={editable} />}
    {variant === "G" && <VariantG key={key} projects={projects} editable={editable} />}
    <div className="h-16" />
    <Switcher variants={VARIANTS} variant={variant} scenario={scenario} editable={editable} set={set} />
  </MotionConfig>
}
export default App
