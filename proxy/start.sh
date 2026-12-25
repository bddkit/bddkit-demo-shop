#!/bin/sh
# Makes the local CA once and a new certificate for the two names on every
# start, then runs Caddy.
set -eu

dir=/ca
shop=local-demo-shop.bddkit.dev
pay=local-demo-pay.bddkit.dev
# The keys are readable by their owner only.
umask 077

if [ ! -s "$dir/ca.crt" ]; then
    # The name constraints limit the CA to the two names: its key cannot sign
    # for another site. A constraint covers one kind of name, so the IP
    # addresses are excluded as well.
    cat >"$dir/ca.cnf" <<CNF
[req]
distinguished_name = name
x509_extensions = ca
prompt = no
[name]
CN = bddkit demo shop local CA
[ca]
basicConstraints = critical, CA:TRUE, pathlen:0
keyUsage = critical, keyCertSign, cRLSign
extendedKeyUsage = serverAuth
subjectKeyIdentifier = hash
nameConstraints = critical, permitted;DNS:$shop, permitted;DNS:$pay, excluded;IP:0.0.0.0/0.0.0.0, excluded;IP:0:0:0:0:0:0:0:0/0:0:0:0:0:0:0:0
CNF
    openssl req -x509 -newkey rsa:3072 -nodes -days 3650 -config "$dir/ca.cnf" \
        -keyout "$dir/ca.key" -out "$dir/ca.tmp"
    # The certificate appears last and whole: a start cut short makes both again.
    chmod 644 "$dir/ca.tmp"
    mv "$dir/ca.tmp" "$dir/ca.crt"
fi

cat >"$dir/leaf.cnf" <<CNF
basicConstraints = critical, CA:FALSE
keyUsage = critical, digitalSignature, keyEncipherment
extendedKeyUsage = serverAuth
authorityKeyIdentifier = keyid
subjectAltName = DNS:$shop, DNS:$pay
CNF
openssl req -newkey rsa:2048 -nodes -subj "/CN=$shop" \
    -keyout "$dir/leaf.key" -out "$dir/leaf.csr"
# macOS refuses a certificate that lives longer than 825 days.
openssl x509 -req -in "$dir/leaf.csr" -CA "$dir/ca.crt" -CAkey "$dir/ca.key" \
    -CAcreateserial -days 397 -extfile "$dir/leaf.cnf" -out "$dir/leaf.crt"

exec caddy run --config /etc/caddy/Caddyfile --adapter caddyfile
