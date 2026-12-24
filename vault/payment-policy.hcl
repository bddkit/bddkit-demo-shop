# The payment provider reads the two payment secrets and nothing else.
path "secret/data/shop/payment"         { capabilities = ["read"] }
