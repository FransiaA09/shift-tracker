# Backup helper image (T2.7). Owner: qa-devops. Build context: infra/backup only.
# sqlite3 takes a consistent snapshot of the live WAL database (VACUUM INTO); age encrypts it to
# a public recipient, so this machine never holds the decryption key (it stays offline).
# Base pinned by index digest (rule 6). Packages from Alpine's signed main/community repos.
FROM docker.io/library/alpine:3.23@sha256:469c9ea410b9215eaee7976ba6c0639039b444be8e5d638f7abbada189971eb2
RUN apk add --no-cache sqlite age \
 && sqlite3 --version && age --version
COPY --chmod=0555 shift-backup.sh /usr/local/bin/shift-backup
# Same uid as the api container, so it can open the WAL database in the shared volume.
USER 10001:10001
ENTRYPOINT ["/usr/local/bin/shift-backup"]
