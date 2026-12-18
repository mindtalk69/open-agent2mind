// PROTOTYPE motion rules: timing comes from tokens.css (--dur-base 200ms, --dur-slow 320ms, --ease-out),
// every animation explains a change, and MotionConfig reducedMotion="user" turns movement off when the OS asks.
export const EASE_OUT = [0.2, 0.8, 0.2, 1] as const
export const BASE = { duration: 0.2, ease: EASE_OUT }
export const SLOW = { duration: 0.32, ease: EASE_OUT }
export const TONE_VAR = { ok: "--success", bad: "--error", warn: "--warning", dim: "--text-secondary" } as const
