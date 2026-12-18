// PROTOTYPE floating switcher. Dev builds only.
import { useEffect } from "react"
import { SCENARIOS, type Scenario } from "./data"
import { useTheme } from "@/components/theme-provider"
type P = { variants: { key: string; name: string }[]; variant: string; scenario: Scenario; editable: boolean; set: (k: "variant" | "state" | "mode", v: string) => void }
export function Switcher({ variants, variant, scenario, editable, set }: P) {
  const i = Math.max(0, variants.findIndex(v => v.key === variant))
  const go = (d: number) => set("variant", variants[(i + d + variants.length) % variants.length].key)
  useEffect(() => { const h = (e: KeyboardEvent) => { const t = e.target as HTMLElement
    if (t.closest("input,textarea,select,[contenteditable]")) return
    if (e.key === "ArrowLeft") go(-1); if (e.key === "ArrowRight") go(1) }
    window.addEventListener("keydown", h); return () => window.removeEventListener("keydown", h) })
  const { theme, setTheme } = useTheme()
  if (!import.meta.env.DEV) return null
  return <div className="fixed bottom-4 left-1/2 z-50 flex -translate-x-1/2 items-center gap-2 rounded-full bg-white px-3 py-1.5 text-xs text-black shadow-2xl">
    <button onClick={() => go(-1)}>◀</button><b className="min-w-48 text-center">{variants[i].key} ({variants[i].name})</b><button onClick={() => go(1)}>▶</button>
    <span className="mx-1 h-4 w-px bg-black/20" />
    {SCENARIOS.map(s => <button key={s} onClick={() => set("state", s)} className={`rounded-full px-2 py-0.5 ${s === scenario ? "bg-black text-white" : ""}`}>{s}</button>)}
    <span className="mx-1 h-4 w-px bg-black/20" />
    <button onClick={() => set("mode", editable ? "read" : "edit")} className="rounded-full border border-black/30 px-2 py-0.5">{editable ? "editing" : "read-only"}</button>
    <button onClick={() => setTheme(theme === "light" ? "dark" : theme === "dark" ? "system" : "light")} className="rounded-full border border-black/30 px-2 py-0.5">theme: {theme}</button>
  </div>
}
