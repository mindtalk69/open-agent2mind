// PROTOTYPE — fake data only. Scores: Artificial Analysis v5.0.2 (research ticket 18, fetched 2026-12-18).
export type Tier = "Full" | "Standard" | "Solo"
export type Trial = "passed" | "pending" | "failed" | "none"
export type Pair = { model: string; effort: string | null; score: number | null; trial: Trial; tool: string }
export type Profile = { id: string; name: string; blurb: string; tier: Tier; primary: Pair; fallback: Pair[]; builtin?: boolean }
export type Project = { name: string; tier: Tier; profile: string; waiver?: { by: string; at: string; rev: number; text: string }; reported?: string }

// Floor per template. Only Full is decided (ticket 20); Standard and Solo are "to decide" (ticket 23).
export const FLOOR: Record<Tier, number | null> = { Full: 58, Standard: null, Solo: null }
export const FLOOR_REF = "Claude Opus 5.5 @ xhigh"

export const PROFILES: Profile[] = [
  { id: "best", name: "Best", blurb: "Hard, risky or cross-cutting work", tier: "Full",
    primary: { model: "Claude Fable 5.2", effort: "max", score: 65, trial: "passed", tool: "Claude Code" },
    fallback: [{ model: "GPT-6.3 Astra", effort: "max", score: 64, trial: "passed", tool: "Copilot agent" }] },
  { id: "balanced", name: "Balanced", blurb: "Normal feature work", tier: "Standard",
    primary: { model: "Gemini 4 Neon", effort: "high", score: 60, trial: "passed", tool: "Antigravity" },
    fallback: [{ model: "Claude Opus 5.5", effort: "xhigh", score: 58, trial: "pending", tool: "Claude Code" }] },
  { id: "light", name: "Light", blurb: "Small, low-risk projects", tier: "Solo",
    primary: { model: "Claude Sonnet 5.5", effort: "high", score: 55, trial: "passed", tool: "Claude Code" }, fallback: [] },
  { id: "default", name: "Built-in default", blurb: "What agent2mind ships with", tier: "Solo", builtin: true,
    primary: { model: "Claude Sonnet", effort: null, score: null, trial: "none", tool: "Claude Code" }, fallback: [] },
]

export type Scenario = "normal" | "failing" | "waiver" | "mismatch" | "first-run"
export const SCENARIOS: Scenario[] = ["normal", "failing", "waiver", "mismatch", "first-run"]

export function projectsFor(s: Scenario): Project[] {
  if (s === "first-run") return [{ name: "my-first-project", tier: "Standard", profile: "default" }]
  const p: Project[] = [
    { name: "hagfish", tier: "Full", profile: "best" },
    { name: "agent2mind", tier: "Full", profile: "best" },
    { name: "sim-koreksi", tier: "Standard", profile: "balanced" },
    { name: "docs-site", tier: "Solo", profile: "light" },
  ]
  if (s === "failing") p.push({ name: "billing-api", tier: "Full", profile: "light" })
  if (s === "waiver") p[2] = { ...p[2], profile: "light", waiver: { by: "operator", at: "2026-12-18 10:42", rev: 4,
    text: "Sonnet 5.5 is below the Standard floor. Plans and briefs may be weaker; I accept the results." } }
  if (s === "mismatch") p[0] = { ...p[0], reported: "Claude Fable 5.2 @ medium" }
  return p
}

export type Verdict = "allowed" | "not-allowed" | "unknown" | "floor-open" | "waived" | "mismatch"
export function pairVerdict(pair: Pair, tier: Tier): Verdict {
  if (pair.score == null || pair.effort == null) return "unknown"
  const floor = FLOOR[tier]
  if (floor == null) return "floor-open"
  if (pair.score < floor) return "not-allowed"
  return pair.trial === "passed" ? "allowed" : "not-allowed"
}
export function projectVerdict(pr: Project): Verdict {
  const prof = PROFILES.find(p => p.id === pr.profile)!
  if (pr.reported) return "mismatch"
  const v = pairVerdict(prof.primary, pr.tier)
  if (pr.waiver && v !== "allowed") return "waived"
  return v
}
export const VERDICT_TEXT: Record<Verdict, { label: string; tone: "ok" | "bad" | "warn" | "dim"; why: string }> = {
  "allowed":     { label: "Allowed", tone: "ok", why: "Score meets the floor and the trial passed." },
  "not-allowed": { label: "Not allowed", tone: "bad", why: "Below the floor, or the trial has not passed. Dispatch is blocked." },
  "unknown":     { label: "Unknown", tone: "bad", why: "No score or no effort level set, so it counts as not allowed." },
  "floor-open":  { label: "Floor to decide", tone: "warn", why: "This template has no floor yet (ticket 23)." },
  "waived":      { label: "Allowed by waiver", tone: "warn", why: "Below the floor; the operator confirmed the risk." },
  "mismatch":    { label: "Runs differently", tone: "bad", why: "The session reported a different model or effort. Dispatch is blocked." },
}
export const pairText = (p: Pair) => `${p.model} @ ${p.effort ?? "effort not set"}`
