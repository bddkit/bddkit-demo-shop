#!/bin/sh
# Unpauses a compose service when stopped, or when the process that started the
# guard is gone, so that a scenario never leaves the service paused.
# Usage: exec sh guard.sh <service>, from the folder of `compose.yaml` or one
# below it, where `docker compose` finds it.
# `exec` makes that process `bddkit` itself and not an intermediate shell.
service=${1:?usage: guard.sh <service>}

# A service that is already running is not an error. No output: nobody reads
# the pipes of a killed bddkit, and a write into them would end `docker
# compose` before it unpauses.
unpause() {
    docker compose unpause "$service" >/dev/null 2>&1
    exit 0
}
trap unpause TERM

parent_alive() { [ "$(ps -o ppid= -p $$ | tr -d ' ')" = "$PPID" ]; }
# Without a working `ps` the guard would end at once: fail before anything is paused.
parent_alive || exit 1

echo ready
# The current parent, not `kill -0`: a killed bddkit stays a zombie while its
# own parent does not reap it, and a zombie still takes signals.
while parent_alive; do sleep 1; done
unpause
