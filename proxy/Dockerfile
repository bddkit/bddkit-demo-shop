FROM caddy:2.11.9-alpine
# openssl makes the certificates; curl is the compose healthcheck.
RUN apk add --no-cache openssl curl
COPY Caddyfile /etc/caddy/Caddyfile
COPY start.sh /usr/local/bin/start
CMD ["sh", "/usr/local/bin/start"]
