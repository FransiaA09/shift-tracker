#!/usr/bin/env bash
# Manual rollback (T2.9). Owner: qa-devops. Runbook: infra/runbook.md "Rollback".
#   infra/rollback.sh production|staging [tag]
# Without a tag: the most recent deployed tag other than the current one
# (from ~/.local/state/shift-tracker/<project>.deploys). Images are never rebuilt here.
# Production takes a backup first. Rolling back past a database migration does not work by images
# alone: restore the backup taken before that deploy (runbook).
set -euo pipefail
ROOT=$(git -C "$(dirname "$0")" rev-parse --show-toplevel)
# shellcheck source=infra/deploy-lib.sh
source "$ROOT/infra/deploy-lib.sh"
init_env "${1:-}"

CUR=$(current_tag)
TAG=${2:-$(previous_tag)}
[[ -n $TAG ]] || die "no previous tag recorded in $STATE_FILE; pass one: $(basename "$0") $ENV_NAME <tag>"
images_exist "$TAG" || die "no images for tag $TAG (docker image ls shift-tracker/api)"
say "rollback $PROJECT: ${CUR:-unknown} -> $TAG"

pre_backup
if up_and_check "$TAG"; then
  record "$TAG" rollback
  say "DONE: $PROJECT now on $TAG"
  exit 0
fi
dc logs --tail 30 api >&2 || true
die "tag $TAG is not healthy. If a newer deploy added a migration, restore the backup taken
before that deploy (runbook 'Rollback'), or redeploy ${CUR:-the current tag}: $(basename "$0") $ENV_NAME ${CUR:-<tag>}"
