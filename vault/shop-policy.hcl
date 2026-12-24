path "transit/encrypt/shop-pii"         { capabilities = ["update"] }
path "transit/decrypt/shop-pii"         { capabilities = ["update"] }
path "transit/rewrap/shop-pii"          { capabilities = ["update"] }
path "transit/keys/shop-pii"            { capabilities = ["read"] }
path "transit/hmac/shop-email-index"    { capabilities = ["update"] }
# The secrets shared with the payment provider, read-only.
path "secret/data/shop/payment"         { capabilities = ["read"] }
