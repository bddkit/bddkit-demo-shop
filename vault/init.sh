#!/bin/sh
# Sets up the stand's Vault: transit, the shop's keys, its policy and AppRole.
# VAULT_ADDR and VAULT_TOKEN come from the caller. Safe to run again: compose
# restarts one-shot containers on the next `up`.
set -eu
here=$(dirname "$0")

vault secrets list | grep -q '^transit/' || vault secrets enable transit
vault auth list | grep -q '^approle/' || vault auth enable approle

# Writing an existing key changes nothing.
vault write -f transit/keys/shop-pii type=aes256-gcm96 derived=true
# Never rotated: a rotation changes the HMAC key and every stored index.
vault write -f transit/keys/shop-email-index

vault policy write shop "$here/shop-policy.hcl"
# The `default` policy stays attached: it lets the token renew itself.
vault write auth/approle/role/shop token_policies=shop token_ttl=20m token_max_ttl=1h

# Fixed credentials of the local stand, not secrets.
vault write auth/approle/role/shop/role-id role_id=shop-dev-role-id
# A secret id cannot be registered twice; destroying an unknown one is fine.
vault write auth/approle/role/shop/secret-id/destroy secret_id=shop-dev-secret-id
vault write auth/approle/role/shop/custom-secret-id secret_id=shop-dev-secret-id
