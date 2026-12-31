# Tailscale-only Dokk exposure

Dokk's public path (`dokk.pranav-suri.com` via Cloudflare Tunnel → Caddy) is
**deferred**. For now the owned server is reachable **only on the tailnet** via
`tailscale serve`. Apple stays local Xcode; the apps login with browser PKCE and
default to the tailnet URL (`https://rocket-server.falcon-lydian.ts.net:8443`).

## One-time enable (operator, on rocket-server)

```sh
sudo tailscale serve --bg --https=8443 http://127.0.0.1:18080
tailscale serve status
```

Expected today: `:8443` → `127.0.0.1:18080` (loopback backend; dokk-server stays
bound to `127.0.0.1:18080` and is never exposed on the public interface).

After Caddy is serving [`deploy/Caddyfile`](Caddyfile) on `127.0.0.1:8081`, point
`:8443` at Caddy so the same URL serves the web UI and still proxies the API:

```sh
sudo tailscale serve --bg --https=8443 http://127.0.0.1:8081
```

That cutover is an operator host step. Do it before the first approved web
release, or `deploy-web` cannot record a live UI URL.

`--bg` backgrounds the proxy so it survives logout; the rule persists across
reboots. To stage a check before touching `:8443`, use a spare port:

```sh
sudo tailscale serve --bg --https=9443 http://127.0.0.1:18080
curl -fsS https://<host>.<tailnet>.ts.net:9443/health   # {"status":"ok"}
sudo tailscale serve --https=9443 off                   # remove the staged port
```

## Verify

```sh
curl -fsS http://127.0.0.1:18080/health                 # local, from the host
curl -fsS https://<host>.<tailnet>.ts.net:8443/health   # from another tailnet node
```

Owned-server health is `{"status":"ok"}` (not Open WebUI's `{"status":true}`);
probe `/health` only (`/ready` is not implemented). Full auth/PKCE assertions:
`scripts/server-smoke.sh` (operator runs against the tailnet URL).

## Notes

- The live host still proxies `:8443` to `:18080`. Caddy, cloudflared, DNS, and
  inbound firewall ports are not configured yet. When the public path is
  enabled later (plan R4), that topology is added separately.
- The app default URL is baked at build time; local Xcode builds use the tailnet
  URL above. Rebuild locally to change it.
- Rotating the tailnet cert/keys is handled by `tailscale`; no Dokk config.
