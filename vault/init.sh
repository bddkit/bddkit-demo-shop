#!/bin/sh
# Sets up the stand's Vault: transit, the shop's keys, the payment secrets, and
# a policy and an AppRole for the shop and for the payment provider.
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

# Written only when missing, so that a changed key survives another `up`. A
# failed read cannot overwrite it: `-cas=0` writes a new secret only.
vault kv get secret/shop/payment >/dev/null 2>&1 ||
    vault kv put -cas=0 secret/shop/payment \
        api_secret=payment-dev-api-secret webhook_secret=payment-dev-webhook-secret

vault policy write shop "$here/shop-policy.hcl"
# The `default` policy stays attached: it lets the token renew itself.
vault write auth/approle/role/shop token_policies=shop token_ttl=20m token_max_ttl=1h

# Fixed credentials of the local stand, not secrets.
vault write auth/approle/role/shop/role-id role_id=shop-dev-role-id
# A secret id cannot be registered twice; destroying an unknown one is fine.
vault write auth/approle/role/shop/secret-id/destroy secret_id=shop-dev-secret-id
vault write auth/approle/role/shop/custom-secret-id secret_id=shop-dev-secret-id

vault policy write payment "$here/payment-policy.hcl"
vault write auth/approle/role/payment token_policies=payment token_ttl=20m token_max_ttl=1h
vault write auth/approle/role/payment/role-id role_id=payment-dev-role-id
vault write auth/approle/role/payment/secret-id/destroy secret_id=payment-dev-secret-id
vault write auth/approle/role/payment/custom-secret-id secret_id=payment-dev-secret-id
