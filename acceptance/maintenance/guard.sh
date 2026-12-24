#!/bin/sh
# Unpauses a compose service when stopped, so that a scenario never leaves it paused.
# Usage: guard.sh <service>, from the root of the repository.
service=$1
trap 'docker compose unpause "$service"; exit 0' TERM
echo ready
while :; do sleep 1; done
