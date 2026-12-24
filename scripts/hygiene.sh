#!/usr/bin/env bash
# Repository hygiene: no operating-system user paths, no secrets, no forbidden
# files. Runs in CI and locally: bash scripts/hygiene.sh
#
# Every pattern below uses a bracket expression such as [U]sers so that this
# file never matches itself.
set -u
cd "$(dirname "$0")/.."

fail=0
scan() {
  local label="$1" pattern="$2" hits
  hits=$(grep -rInE --exclude-dir=.git --exclude-dir=target --exclude-dir=node_modules -e "$pattern" . || true)
  if [ -n "$hits" ]; then
    echo "FAIL  $label"
    echo "$hits" | cut -c1-200
    fail=1
  else
    echo "ok    $label"
  fi
}

scan "no Windows user profile paths"   '[A-Za-z]:[\\/]+[U]sers[\\/]'
scan "no macOS user profile paths"     '/[U]sers/[A-Za-z0-9._-]+'
scan "no Linux home paths"             '/[h]ome/[A-Za-z0-9._-]+/'
scan "no OpenAI or Anthropic keys"     '[s]k-(ant-|proj-)?[A-Za-z0-9_-]{20,}'
scan "no AWS access key ids"           '(A[K]IA|A[S]IA)[0-9A-Z]{16}'
scan "no GitHub tokens"                '(g[h]p|g[h]o|g[h]s|g[h]u|github_[p]at)_[A-Za-z0-9_]{20,}'
scan "no Google API keys"              'A[I]za[0-9A-Za-z_-]{35}'
scan "no Slack tokens"                 'x[o]x[abprs]-[A-Za-z0-9-]{10,}'
scan "no private key blocks"           'BEGIN [A-Z ]*PRIVATE [K]EY'
scan "no inline credentials"           '(api[_-]?key|secret|passwd|password|token)["'"'"']?[[:space:]]*[:=][[:space:]]*["'"'"'][A-Za-z0-9+/_-]{16,}["'"'"']'

tracked=$(git ls-files 2>/dev/null || true)
if [ -n "$tracked" ]; then
  bad=$(echo "$tracked" | grep -iE '(^|/)(\.env($|\.)|\.dev\.vars|.*\.(db|sqlite[0-9]*|pem|key|p12|pfx)$|.*secret.*|.*api_key.*)' | grep -v '\.env\.example$' || true)
  if [ -n "$bad" ]; then
    echo "FAIL  no secret-like files are tracked"
    echo "$bad"
    fail=1
  else
    echo "ok    no secret-like files are tracked"
  fi
fi

for entry in 'target/' '.env' '*.db' '*.sqlite*' '.wrangler/' '.dev.vars' '*secret*' '*api_key*' 'openai*key*' 'site.local.env' '_Old/'; do
  if ! grep -qxF -- "$entry" .gitignore; then
    echo "FAIL  .gitignore is missing $entry"
    fail=1
  fi
done
[ "$fail" -eq 0 ] && echo "ok    .gitignore covers the required entries"

exit "$fail"
