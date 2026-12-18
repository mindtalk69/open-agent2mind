// PROTOTYPE — four roles (ticket 25). Fake data. Non-orchestrator floors are "to decide" (ticket 23).
import { PROFILES, type Project, type Tier, type Verdict, projectVerdict, pairText } from "./data"
export type RoleId = "orchestrator" | "assistant" | "decisions" | "reviewer"
export const ROLES: { id: RoleId; label: string; job: string; measure: string }[] = [
  { id: "orchestrator", label: "Orchestrator", job: "Plans the work and routes tasks", measure: "intelligence score" },
  { id: "assistant", label: "Assistant · Hermes", job: "Runs tools and task execution", measure: "tool-use trial" },
  { id: "decisions", label: "Decisions · JEV", job: "Scores routing and recovery choices", measure: "judgement trial" },
  { id: "reviewer", label: "Reviewer", job: "Checks finished work; never the implementer", measure: "code-review trial" },
]
export type RoleProfile = { id: string; role: RoleId; name: string; model: string; trial: "passed" | "pending" | "failed"; note?: string }
export const ROLE_PROFILES: RoleProfile[] = [
  { id: "a-fast", role: "assistant", name: "Fast", model: "deepseek-chat · tool calling ✓", trial: "passed" },
  { id: "a-strong", role: "assistant", name: "Strong tools", model: "GPT-6.1 Sol @ medium · tool calling ✓", trial: "passed" },
  { id: "a-cheap", role: "assistant", name: "Cheap", model: "qwen3.8-flash · tool calling ✓", trial: "pending" },
  { id: "d-std", role: "decisions", name: "JEV", model: "DeepSeek V4 @ high (DeepSeek)", trial: "passed" },
  { id: "d-ms", role: "decisions", name: "MS Decision", model: "GPT-6.2 Sol @ high (Azure OpenAI)", trial: "passed" },
  { id: "r-kimi", role: "reviewer", name: "Kimi review", model: "Kimi K3.1 Pro", trial: "passed" },
]
export type RoleState = { on: boolean; why: string; verdict: Verdict | "off"; title: string; detail: string; extra?: string; editable: boolean; optional?: boolean }

export function roleState(pr: Project, role: RoleId, assistantOn: boolean): RoleState {
  const t: Tier = pr.tier
  if (role === "orchestrator") { const p = PROFILES.find(x => x.id === pr.profile)!
    return { on: true, why: "always on", verdict: projectVerdict(pr), title: p.name, detail: pairText(p.primary), editable: true } }
  if (role === "assistant") {
    if (t === "Solo") return { on: false, why: "off for Small projects", verdict: "off", title: "Off", detail: "the orchestrator works alone", editable: false }
    if (t === "Standard" && !assistantOn) return { on: false, why: "optional for Normal projects", verdict: "off", title: "Off", detail: "switch on to choose a model", editable: true, optional: true }
    const a = ROLE_PROFILES[t === "Full" ? 0 : 1]
    return { on: true, why: t === "Full" ? "always on for Hard projects" : "switched on", verdict: a.trial === "passed" ? "floor-open" : "not-allowed", title: a.name, detail: a.model, editable: true, optional: t === "Standard" }
  }
  if (role === "decisions") {
    if (t === "Solo") return { on: false, why: "off for Small projects", verdict: "off", title: "Off", detail: "tests are the gate", editable: false }
    const j = ROLE_PROFILES[3], m = ROLE_PROFILES[4]
    return { on: true, why: t === "Full" ? "JEV + MS Decision" : "JEV only", verdict: "floor-open", title: j.name, detail: j.model,
      extra: t === "Full" ? `${m.name} (${m.model}): backup for routine · challenger for high impact` : undefined, editable: true }
  }
  const r = ROLE_PROFILES[5]; const policy = t === "Solo" ? "second pass or you" : t === "Standard" ? "automatic" : "mandatory"
  return { on: true, why: `policy: ${policy}`, verdict: "floor-open", title: r.name, detail: `${r.model} · policy ${policy}`, editable: false }
}
