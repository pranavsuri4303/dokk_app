# Tailscale-only Dokk exposure

Dokk's public path (`dokk.pranav-suri.com` via Cloudflare Tunnel → Caddy) is
**deferred**. For now the owned server is reachable **only on the tailnet** via
`tailscale serve`. Apple stays local Xcode; the apps login with browser PKCE and
default to the tailnet URL (`https://rocket-server.falcon-lydian.ts.net:8443`).

The [v0.4.1 release](https://github.com/pranavsuri4303/dokk_app/releases/tag/v0.4.1)
records both the web UI and its version URL on `:8443`. See the
[ops runbook](../docs/ops-runbook.md) before changing an existing host.

## First-time setup only (operator, on rocket-server)

After Caddy is serving [`deploy/Caddyfile`](Caddyfile) on `127.0.0.1:8081`, point
`:8443` at Caddy so the same URL serves the web UI and still proxies the API:

```sh
sudo tailscale serve --bg --https=8443 http://127.0.0.1:8081
tailscale serve status
```

Directing `:8443` to the API at `127.0.0.1:18080` would bypass the UI.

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
curl -fsS https://<host>.<tailnet>.ts.net:8443/dokk-version.json
```

Owned-server health is `{"status":"ok"}` (not Open WebUI's `{"status":true}`);
probe `/health` only (`/ready` is not implemented). Full auth/PKCE assertions:
`scripts/server-smoke.sh` (operator runs against the tailnet URL).

## Notes

- The loopback proxy is separate from any public tunnel or DNS cutover.
- The app default URL is baked at build time; local Xcode builds use the tailnet
  URL above. Rebuild locally to change it.
- Rotating the tailnet cert/keys is handled by `tailscale`; no Dokk config.
