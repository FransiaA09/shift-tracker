#!/usr/bin/env bash
# Deploy (T2.9). Owner: qa-devops. Runbook: infra/runbook.md "Production deploy".
#   infra/deploy.sh production|staging
# 1. refuses a dirty git tree; production lists parameters that are not verified (warning only, D14);
# 2. production: encrypted backup first (infra/backup/backup.sh);
# 3. builds api + web images from the committed tree (git archive, never local edits),
#    tagged with the short commit SHA (reused if already built);
# 4. up -d, waits for health; on failure rolls back to the previous tag automatically;
# 5. records the deployed tag in ~/.local/state/shift-tracker/<project>.deploys.
# Extra overrides: SHIFT_DEPLOY_REF (git ref, default HEAD), SHIFT_DEPLOY_TAG (use an existing
# image tag instead of building), SHIFT_DEPLOY_ALLOW_DIRTY=1 (rehearsal only),
# SHIFT_DEPLOY_REHEARSAL=1 (skips the parameter check; never for project shift-production).
set -euo pipefail
ROOT=$(git -C "$(dirname "$0")" rev-parse --show-toplevel)
# shellcheck source=infra/deploy-lib.sh
source "$ROOT/infra/deploy-lib.sh"
init_env "${1:-}"

if [[ -n $(git -C "$ROOT" status --porcelain) ]]; then
  [[ ${SHIFT_DEPLOY_ALLOW_DIRTY:-} == 1 ]] || die "git tree is dirty; commit or stash first"
  say "WARNING: dirty tree allowed (images still come from the commit, not local edits)"
fi

if [[ $ENV_NAME == production && ${SHIFT_DEPLOY_REHEARSAL:-} == 1 && $PROJECT != shift-production ]]; then
  say "rehearsal on throwaway project $PROJECT: parameter check skipped"
elif [[ $ENV_NAME == production ]]; then
  # Light process (D14): unverified parameters are listed, not blocking. The app itself shows
  # an "unverified" banner next to any total that uses one.
  python3 -I - "$ROOT/crates/rules/params" <<'PY' || say "WARNING: unverified parameters (list above); the app flags them in totals"
import json, pathlib, sys
bad = []
def walk(o, path):
    if isinstance(o, dict):
        if "status" in o and ("value" in o or "verified_at" in o):
            if o.get("status") != "verified" or not o.get("verified_at"):
                bad.append(f"{path} (status={o.get('status')}, verified_at={o.get('verified_at')})")
            return
        for k, v in o.items():
            walk(v, f"{path}.{k}")
    elif isinstance(o, list):
        for i, v in enumerate(o):
            walk(v, f"{path}[{i}]")
for f in sorted(pathlib.Path(sys.argv[1]).glob("*.json")):
    walk(json.loads(f.read_text()).get("parameters", {}), f.name)
for b in bad:
    print("  not verified:", b, file=sys.stderr)
sys.exit(1 if bad else 0)
PY
fi

if [[ $ENV_NAME == production ]]; then
  # The tunnel exposes the API directly; without an origin secret the API accepts any caller
  # (T5.3 review). Refuse to deploy unless the env file sets one of >= 32 bytes. Never printed.
  envf=${SHIFT_ENV_FILE:-./production.env}
  [[ $envf == /* ]] || envf=$ROOT/infra/${envf#./}
  secret_len=$(sed -n 's/^SHIFT_API_ORIGIN_SECRET=//p' "$envf" 2>/dev/null | tail -n 1 | tr -d '\r' | wc -c)
  (( secret_len > 32 )) || die "SHIFT_API_ORIGIN_SECRET missing or shorter than 32 bytes in $envf (runbook 'Origin secret')"
  unset envf secret_len
fi

REF=${SHIFT_DEPLOY_REF:-HEAD}
SHA=$(git -C "$ROOT" rev-parse --verify "$REF^{commit}")
TAG=${SHIFT_DEPLOY_TAG:-$(git -C "$ROOT" rev-parse --short "$SHA")}
PREV=$(current_tag)

pre_backup

if images_exist "$TAG"; then
  say "images for tag $TAG already built; reusing"
elif [[ -n ${SHIFT_DEPLOY_TAG:-} ]]; then
  die "SHIFT_DEPLOY_TAG=$TAG has no images"
else
  say "building tag $TAG from commit $SHA"
  git -C "$ROOT" archive --format=tar "$SHA" \
    | docker build -q --target api --build-arg GIT_SHA="$SHA" -t "shift-tracker/api:$TAG" -f Dockerfile - >/dev/null
  git -C "$ROOT" archive --format=tar "$SHA" \
    | docker build -q --target web-staging -t "shift-tracker/web-staging:$TAG" -f Dockerfile - >/dev/null
fi

if up_and_check "$TAG"; then
  record "$TAG" deploy
  say "DONE: $PROJECT now on $TAG (previous: ${PREV:-none})"
  exit 0
fi

say "FAILED: tag $TAG is not healthy"
dc logs --tail 30 api >&2 || true
if [[ -n $PREV && $PREV != "$TAG" ]]; then
  say "automatic rollback to $PREV"
  if up_and_check "$PREV"; then
    record "$PREV" auto-rollback
    die "deploy of $TAG failed; rolled back to $PREV (healthy)"
  fi
  die "rollback to $PREV is not healthy either. If $TAG added a database migration, the older
image refuses the newer schema: restore the pre-deploy backup (runbook 'Rollback')."
fi
die "deploy of $TAG failed and there is no previous tag to roll back to"
