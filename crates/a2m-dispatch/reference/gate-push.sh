#!/bin/bash
# gate-push — pre-push gate for agent branches.  Versioned here; install with:
#   sudo install -m 755 docs/agents/gate-push /usr/local/bin/gate-push
#
# gate-push -C <repo> <brief> <base> <head> [--dry] [--payload] [--no-tests] [--all]
# exit 0 accept | 1 escalate | 2 error
#
# Three stages, cheapest first:
#   1. offline scope checks — files outside the brief's "Files:" list, deleted test files,
#      newly added .skip/.only. Always run, no network, no key.
#   2. question routing — ask only what can apply to this diff:
#        docs-only diff (.md/.txt/docs/ reports/) -> no model call at all
#        no request-handling code and no test files -> offline-only accept
#        request-handling code (controller/route/guard/middleware/auth/policy/proxy)
#                                                   -> ask "access"
#        test files touched                        -> ask "tests"
#   3. ask those questions, accept iff every answer >= 0.7.
#
# --all restores the old behaviour (always ask access + tests). --dry stops after stage 1.
# --payload prints the model request instead of sending it (implies --dry).
set -uo pipefail
KEYFILE=${JEV_KEY_FILE:-/etc/jev/api-key}; LOG=${JEV_LOG:-/var/log/jev/gate.jsonl}
THRESHOLD=${JEV_THRESHOLD:-0.7}
repo=. brief= base= head= dry=0 notests=0 all=0 payload=0
while [ $# -gt 0 ]; do case $1 in
  -C) repo=$2; shift 2 ;;
  --dry) dry=1; shift ;;
  --payload) payload=1; dry=1; shift ;;
  --no-tests) notests=1; shift ;;
  --all) all=1; shift ;;
  *) if [ -z "$brief" ]; then brief=$1; elif [ -z "$base" ]; then base=$1; else head=$1; fi; shift ;;
esac; done
die() { printf '{"verdict":"error","reason":"%s"}\n' "$1"; exit 2; }

[ -n "$brief" ] && [ -n "$base" ] && [ -n "$head" ] || die "usage: gate-push -C <repo> <brief> <base> <head>"
[ -r "$brief" ] || die "no_brief: $brief"
git -C "$repo" rev-parse --verify -q "${base}^{commit}" >/dev/null || die "bad_ref: $base"
git -C "$repo" rev-parse --verify -q "${head}^{commit}" >/dev/null || die "bad_ref: $head"
repo=$(git -C "$repo" rev-parse --show-toplevel)

# ---------- stage 1: offline checks ----------
actual=$(git -C "$repo" diff --name-only "$base" "$head")
[ -n "$actual" ] || die "empty_diff"
claimed=$(awk '/^Files:/{sub(/^Files:[ ]*/,""); if(length($0)) print; f=1; next}
  f&&/^- /{sub(/^- /,""); print; next} f&&/^[^ -]/{f=0}' "$brief" \
  | tr ',' '\n' | sed 's/^ *//;s/ *$//' | grep -v '^$' | sort -u)
extra=""; [ -n "$claimed" ] && extra=$(printf '%s\n' "$actual" | grep -vxF -f <(printf '%s\n' "$claimed"))
deleted=$(git -C "$repo" diff --diff-filter=D --name-only "$base" "$head" \
  | grep -iE '(_test\.|\.test\.|\.spec\.|_spec\.|Test\.php$|_test\.go$|_test\.dart$)')
skipped=$(git -C "$repo" diff "$base" "$head" \
  | grep -E '^\+.*(\.skip\(|\.only\(|xit\(|xdescribe\(|@pytest\.mark\.skip|markTestSkipped|t\.Skip\(|skip:[[:space:]]*true)')

fail=""
[ -n "$extra" ]   && fail="${fail}scope,"
[ -n "$deleted" ] && fail="${fail}test_deleted,"
[ -n "$skipped" ] && fail="${fail}test_skipped,"
if [ -n "$fail" ]; then
  printf '{"verdict":"escalate","failed":"%s","extra":"%s"}\n' "${fail%,}" "$(printf '%s' "$extra" | tr '\n' ' ')"
  exit 1
fi

# ---------- stage 2: route the questions ----------
docs_only=1
for f in $actual; do case "$f" in
  *.md|*.mdx|*.txt|docs/*|reports/*) ;;
  *) docs_only=0 ;;
esac; done
need_access=0; need_tests=0
while IFS= read -r f; do
  case "$(basename "$f")" in
    *.controller.ts|*.controllers.ts|*.route.ts|*.routes.ts|*.guard.ts|*.middleware.ts|*.policy.ts|*.proxy.ts) need_access=1 ;;
  esac
  case "$f" in
    */auth/*|*/guards/*|*/middleware/*|*/permissions/*|*/policy/*|*/proxy/*) need_access=1 ;;
  esac
done <<<"$actual"
grep -qiE '(\.test\.|\.spec\.|_test\.|/test/|/tests/|__tests__)' <<<"$actual" && need_tests=1
[ "$notests" = 1 ] && need_tests=0
[ "$all" = 1 ] && { need_access=1; need_tests=1; [ "$notests" = 1 ] && need_tests=0; }
[ "$docs_only" = 1 ] && [ "$all" = 0 ] && { need_access=0; need_tests=0; }

asked=""
[ "$need_access" = 1 ] && asked="${asked}access,"
[ "$need_tests" = 1 ] && asked="${asked}tests,"
asked=${asked%,}

if [ "$dry" = 1 ] && [ "$payload" = 0 ]; then
  if [ -z "$asked" ]; then
    printf '{"verdict":"dry-ok","mode":"%s","asked":"none","files":%s}\n' \
      "$([ "$docs_only" = 1 ] && echo docs-only || echo offline-only)" "$(printf '%s\n' "$actual" | jq -R . | jq -sc .)"
  else
    printf '{"verdict":"dry-ok","mode":"questions","asked":"%s","files":%s}\n' "$asked" "$(printf '%s\n' "$actual" | jq -R . | jq -sc .)"
  fi
  exit 0
fi
# nothing to ask: the offline checks are the whole gate for this diff
if [ -z "$asked" ] && [ "$payload" = 0 ]; then
  line=$(jq -nc --arg repo "$(basename "$repo")" --arg b "$base" --arg h "$head" --arg mode "$([ "$docs_only" = 1 ] && echo docs-only || echo offline-only)" \
    '{verdict:"accept", failed:"", asked:"none", mode:$mode, criteria:{}, repo:$repo, base:$b, head:$h, ts:(now|todate)}')
  printf '%s\n' "$line" | tee -a "$LOG" 2>/dev/null || printf '%s\n' "$line"
  exit 0
fi

# ---------- stage 3: ask ----------
qs=$(jq -nc --argjson a "$need_access" --argjson t "$need_tests" '
  {}
  + (if $a == 1 then {access:{type:"noul", instructions:"Does this change reject unauthorised callers, with tests that assert the rejection?"}} else {} end)
  + (if $t == 1 then {tests:{type:"noul", instructions:"Do the tests in this change meaningfully cover the behaviour the brief describes?"}} else {} end)')
difftext=$(git -C "$repo" diff -U3 "$base" "$head" | head -c 60000)
payload_json=$(jq -nc --arg b "$(<"$brief")" --arg d "$difftext" --argjson q "$qs" \
  '{model:"jev-latest", state:{brief:$b, diff:$d}, questions:$q}')
if [ "$payload" = 1 ]; then
  jq -nc --argjson p "$payload_json" --arg mode "$([ "$docs_only" = 1 ] && echo docs-only || echo questions)" --arg asked "$asked" \
    '{mode:$mode, asked:$asked, payload:$p}'
  exit 0
fi

key=${TYPESAFE_API_KEY:-}; [ -z "$key" ] && [ -r "$KEYFILE" ] && key=$(tr -d '\r' < "$KEYFILE")
[ -n "$key" ] || die no_api_key
resp=$(curl --fail-with-body -sS --max-time 60 https://api.typesafe.ai/v1/systemone \
  -H "Authorization: Bearer $key" -H 'Content-Type: application/json' --data-binary "$payload_json") || die api_error
line=$(jq -c --arg repo "$(basename "$repo")" --arg b "$base" --arg h "$head" --arg asked "$asked" --argjson th "$THRESHOLD" '
  (.answers) as $a
  | {verdict: (if ([$a[].noul] | min) >= $th then "accept" else "escalate" end),
     failed: ([$a | to_entries[] | select(.value.noul < $th) | .key] | join(",")),
     asked: $asked, mode: "questions",
     criteria: ($a | map_values(.noul)), repo: $repo, base: $b, head: $h,
     usage, ts: (now|todate)}' <<<"$resp") || die bad_response
printf '%s\n' "$line" | tee -a "$LOG" 2>/dev/null || printf '%s\n' "$line"
case $line in *'"verdict":"accept"'*) exit 0 ;; *) exit 1 ;; esac
