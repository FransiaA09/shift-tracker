# Shared by infra/deploy.sh and infra/rollback.sh (sourced, not run). Owner: qa-devops.
# Overrides (used by the rehearsal; normal deploys need none):
#   SHIFT_DEPLOY_PROJECT   compose project name   (default shift-<env>)
#   SHIFT_DEPLOY_PORT      local port              (default 8280 production, 8180 staging)
#   SHIFT_DEPLOY_ENV_FILE  runtime env file        (production only; default infra/production.env)
#   SHIFT_DEPLOY_TIMEOUT   seconds to wait for health (default 180)

die() { echo "deploy: $*" >&2; exit 1; }
say() { echo "deploy: $*"; }

init_env() {
  ENV_NAME=${1:-}
  case $ENV_NAME in
    production) COMPOSE_FILE_PATH=$ROOT/infra/compose.production.yml; DEFAULT_PORT=8280 ;;
    staging) COMPOSE_FILE_PATH=$ROOT/infra/compose.staging.yml; DEFAULT_PORT=8180 ;;
    *) die "usage: $(basename "$0") production|staging ..." ;;
  esac
  PROJECT=${SHIFT_DEPLOY_PROJECT:-shift-$ENV_NAME}
  PORT=${SHIFT_DEPLOY_PORT:-$DEFAULT_PORT}
  TIMEOUT=${SHIFT_DEPLOY_TIMEOUT:-180}
  STATE_DIR=${XDG_STATE_HOME:-$HOME/.local/state}/shift-tracker
  STATE_FILE=$STATE_DIR/$PROJECT.deploys
  export PRODUCTION_PORT=$PORT STAGING_PORT=$PORT
  [[ -n ${SHIFT_DEPLOY_ENV_FILE:-} ]] && export SHIFT_ENV_FILE=$SHIFT_DEPLOY_ENV_FILE
  return 0
}

dc() { IMAGE_TAG=${IMAGE_TAG:-none} docker compose -p "$PROJECT" -f "$COMPOSE_FILE_PATH" "$@"; }

# Tag currently running according to the state file (last successful line), or empty.
current_tag() { [[ -f $STATE_FILE ]] && tail -n 1 "$STATE_FILE" | awk '{print $2}' || true; }

# Most recent successfully deployed tag that differs from the current one, or empty.
previous_tag() {
  local cur; cur=$(current_tag)
  [[ -f $STATE_FILE ]] || return 0
  tac "$STATE_FILE" | awk -v cur="$cur" '$2 != cur {print $2; exit}'
}

record() { # record <tag> <action>
  mkdir -p "$STATE_DIR"
  echo "$(date -u +%Y-%m-%dT%H:%M:%SZ) $1 $2" >> "$STATE_FILE"
}

images_exist() {
  docker image inspect "shift-tracker/api:$1" "shift-tracker/web-staging:$1" >/dev/null 2>&1
}

# Start the stack on <tag> and wait until the API answers {"status":"ok"} through the web front.
up_and_check() {
  local tag=$1
  say "starting $PROJECT on tag $tag"
  IMAGE_TAG=$tag dc up -d --no-build --wait --wait-timeout "$TIMEOUT" api web || return 1
  local body
  body=$(curl -fsS --max-time 5 "http://127.0.0.1:$PORT/api/health") || return 1
  [[ $body == *'"status":"ok"'* ]] || return 1
  say "health OK on http://127.0.0.1:$PORT/api/health ($body), tag $tag"
}

# Backup before a production change. Skipped (with a message) when the age recipient is not set
# up yet or when the data volume does not exist yet (first deploy). A failing backup stops.
pre_backup() {
  [[ $ENV_NAME == production ]] || return 0
  local recipient=${SHIFT_BACKUP_RECIPIENT:-$HOME/.config/shift-tracker/backup-recipient.txt}
  if ! grep -qs 'age1' "$recipient"; then
    say "WARNING: backup SKIPPED: no backup public key at $recipient (owner step, runbook 'Backup')"
    return 0
  fi
  if ! docker volume inspect "${PROJECT}_data" >/dev/null 2>&1; then
    say "backup skipped: volume ${PROJECT}_data does not exist yet (first deploy)"
    return 0
  fi
  SHIFT_BACKUP_VOLUME="${PROJECT}_data" "$ROOT/infra/backup/backup.sh" "$ENV_NAME" \
    || die "backup failed; nothing deployed"
}
