#!/bin/sh
# Records the purchase by clicks into acceptance/video/purchase.mp4. It needs what
# the storefront suite needs: Docker and `acceptance/install-bddkit.sh`.
set -eu
cd "$(dirname "$0")/../.."

# The recorder follows one session slot, and both take the size of the screen.
export BROWSER_SESSIONS=1 BROWSER_WIDTH=1280 BROWSER_HEIGHT=800
compose() { docker compose --profile browser --profile video "$@"; }

# The stand is left with one browser session, also after a failed recording.
folder=
trap 'if [ -n "$folder" ]; then rm -rf "$folder"; fi
    echo "The browser may have one session. For the storefront suite: docker compose --profile browser up --wait"' EXIT
compose up --wait
# The browser of the stand trusts the stand's CA, so no "Not secure" is filmed.
compose exec -T proxy cat /ca/ca.crt | compose exec -T browser sh -c '
    set -eu
    db=$HOME/.pki/nssdb
    mkdir -p "$db"
    [ -f "$db/cert9.db" ] || certutil -d "sql:$db" -N --empty-password
    cat >/tmp/ca.crt
    certutil -d "sql:$db" -A -t C,, -n bddkit-demo-shop -i /tmp/ca.crt'
# A recorder that has just started may miss the first seconds.
sleep 5
compose exec -T video sh -c 'rm -f /videos/*.mp4'
bddkit run --config acceptance/video/bddkit.yaml

# The recorder finishes the file a moment after the session closes. It writes
# the index before the last of the pictures, so the whole file is read.
compose exec -T video sh -c '
    for _ in $(seq 60); do
        ffmpeg -v error -xerror -i /videos/*.mp4 -f null - 2>/dev/null && exit 0
        sleep 1
    done
    echo "no finished video in /videos" >&2
    exit 1'
folder=$(mktemp -d)
compose cp video:/videos/. "$folder"
mv "$folder"/*.mp4 acceptance/video/purchase.mp4

echo "acceptance/video/purchase.mp4"