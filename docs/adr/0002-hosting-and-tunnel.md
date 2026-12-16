# ADR-0002: Hosting, tunnel and the Vercel rewrite

- **Status:** Accepted by the owner on 2026-12-16 (gate G0), with the proposed answers to the open questions below.
- **Date:** 2026-12-16
- **Task:** T0.4
- **Deciders:** owner (approval), architect (proposal)

Evidence labels (rule 4): **Established** (source cited), **Inference** (reasoning given), **To verify** (check and owner named).

## Context

Decision D2 (`docs/DECISIONS.md`): the Rust API and the SQLite file run in one Docker container on the owner's computer with restart policy `unless-stopped`; a tunnel gives the container a stable HTTPS address; Vercel serves the web app and forwards `/api/*` to that address; an outage of up to 7 days is accepted and covered by the phone's offline queue. The plan's "Access from the phone" row says "Tunnel provider chosen in an ADR; candidates were not verified here". The plan also requires: a secret header that Vercel adds and the container checks, rewrite caching off for the API, Vercel analytics and log drains off, separate staging and production hostnames and databases (plan, "Deployment and security").

## Decision drivers

1. **Who can read the traffic in transit.** Pay data crosses third parties (plan risk "Third parties see the traffic").
2. A **stable** hostname that survives restarts (plan risk "Tunnel address change").
3. No inbound port on the home router.
4. Cost for one user.
5. Maturity of the service, and its behaviour when the computer is off (D2: up to 7 days).
6. Fit with the Android phone (D8) and the PWA install requirement (an HTTPS origin).

## Options considered

All options keep the container as described in D2. Options 1–3 keep Vercel in the path; option 4 is D2's documented alternative.

### Option 1: Cloudflare Tunnel (named tunnel, published-application hostname) + Vercel

- `cloudflared` makes outbound-only connections to Cloudflare, so inbound traffic can be blocked at the firewall (Established, Cloudflare "Connect networks"). A tunnel is "a persistent object identified by a UUID" (Established, same page). A hostname is published through a route that creates a proxied CNAME to `<TUNNEL_ID>.cfargotunnel.com` (Established, Cloudflare Tunnel "Get started").
- **Needs a domain on Cloudflare**: "A domain on Cloudflare … (required to publish applications)" (Established, "Get started"). Quick tunnels on `trycloudflare.com` are temporary and have no uptime guarantee (search-result snippet of the TryCloudflare page, not opened — To verify if ever relevant; not proposed).
- Runs as a container: `docker run cloudflare/cloudflared:latest tunnel --no-autoupdate run --token <TUNNEL_TOKEN>` (Established, "Get started"; the image must be pinned by digest, not `latest`, per rule 6).
- **Who sees plaintext:** Cloudflare "automatically proxies traffic through its network, applying CDN caching, WAF, and DDoS protection" (Established, "Get started"), so Cloudflare terminates TLS and can read requests (Inference from proxying and caching). With Vercel in front, **two** third parties see plaintext: Vercel and Cloudflare.
- Cost: the tunnel is reported free on all plans (search-result summary, To verify on Cloudflare's pricing page); a domain must be bought (To verify: price at the owner's registrar).
- Extra: Cloudflare Access with a service token could reject anything without Vercel's credentials before it reaches the computer (Inference from Access's purpose; To verify at T1.5 if chosen).
- Pros: generally available service; stable custom hostname; staging and production are two hostnames on one domain. Cons: domain purchase and DNS move to Cloudflare; a second plaintext observer.

### Option 2: Tailscale Funnel + Vercel

- Funnel "lets you route traffic from the broader internet to a local service" (Established, Tailscale Funnel KB).
- **Who sees plaintext:** "Funnel relay servers do not decrypt the traffic"; TLS is terminated by Tailscale on the owner's own device (Established, Funnel KB). With Vercel in front, **one** third party sees plaintext: Vercel only. The origin-secret header is also never visible to Tailscale (Inference from the above).
- Hostname: "Funnel can only use DNS names in your tailnet's domain" — form `device-name.tailnet-name.ts.net`; no custom domain (Established, Funnel KB). It stays stable as long as the device and tailnet are not renamed (Inference: the name is derived from them; To verify at T1.5 by restarting the container).
- Ports: 443, 8443 and 10000 only (Established, Funnel KB).
- **Maturity:** "Tailscale Funnel is currently in beta", "disabled by default"; traffic "is subject to non-configurable bandwidth limits" whose values are not stated (Established, Funnel KB). For one user's JSON calls and a monthly PDF the limit is unlikely to matter (Inference: traffic is kilobytes per request; To verify at T1.5).
- Requirements: Tailscale ≥ 1.38.3, MagicDNS, HTTPS certificates, a `funnel` node attribute in the policy file (Established, Funnel KB).
- Cost: Personal plan "$0", "Free forever", up to 6 users, "only suitable for non-commercial use" (Established, Tailscale pricing). Funnel is "available for all plans" (Established, Funnel KB).
- Pros: no domain purchase; one fewer plaintext observer than option 1; the same Tailscale setup also enables option 4 later, by switching Funnel off and Serve on. Cons: beta status; unspecified bandwidth limit; `ts.net` hostname only.

### Option 3: ngrok (static dev domain) + Vercel

Included because the conductor's brief asked for it; **not proposed**.

- Every account, free included, gets one static dev domain `<assigned-name>.ngrok-free.dev` that "doesn't change when you restart the agent" and cannot be renamed; custom domains need Pay-as-you-go (Established, ngrok Domains docs).
- ngrok terminates TLS ("Domains manage the TLS Certificate used to terminate TLS connections") (Established, ngrok Domains docs), so two plaintext observers (Vercel and ngrok), as with option 1.
- Free plan: 1 GB data out, 20k HTTP requests, $0; Hobbyist $8–10 a month (Established, ngrok pricing).
- Free endpoints show a browser-warning interstitial to browser user agents, skipped with a `ngrok-skip-browser-warning` request header (search-result summary of ngrok's FAQ, not opened — To verify; Vercel could set the header with a transform).
- Cons: request and transfer quotas, the interstitial, a commercial quota model.

### Option 4: No Vercel — Tailscale only (D2's documented alternative)

- The container serves the built web app and the API from one origin. Tailscale Serve shares it "with the rest of your tailnet" only, with HTTPS certificates for the tailnet name (Established, Tailscale Serve KB).
- **Who sees plaintext: nobody outside the owner's devices** (Inference: WireGuard encryption between the owner's own nodes; Tailscale's coordination service handles keys, not traffic — To verify against Tailscale's security documentation if chosen).
- **No public endpoint at all**, so the origin-secret header, the Vercel configuration and the "tunnel address becomes public" threat all disappear (Inference).
- Cost: $0 (Personal plan, Established above).
- Cons: the Tailscale app must be connected on the phone to sync; Android runs one VPN at a time (Inference from Android's VPN model; To verify on the owner's phone). The offline queue still covers the time the VPN is off. **This differs from the owner's D2 choice of Vercel**, so it is listed, not proposed.

### Summary

| | 1 Cloudflare + Vercel | 2 Funnel + Vercel | 3 ngrok + Vercel | 4 Tailscale only |
| --- | --- | --- | --- | --- |
| Third parties reading API plaintext | Vercel, Cloudflare | Vercel | Vercel, ngrok | none (Inference) |
| Stable hostname | yes, own domain | yes, `*.ts.net` | yes, `*.ngrok-free.dev` | yes, `*.ts.net` (tailnet only) |
| Domain purchase | required | no | no | no |
| Status | generally available | beta | GA, free-plan quotas | Serve not labelled beta |
| Direct cost | domain only (To verify) | $0 | $0 with quotas | $0 |
| App on phone | none | none | none | Tailscale |
| Matches D2 | yes | yes | yes | no (D2 alternative) |

## Proposed decision

**Option 2: Tailscale Funnel as the tunnel, behind Vercel, as D2 requires**, with option 1 (Cloudflare Tunnel) as the named fallback if Funnel's beta status or bandwidth limits cause a problem during T1.5 or the first month of Release 1. Option 4 is put to the owner as an open question, because it removes every third party from the data path.

Configuration the proposal implies (built at T1.5 by qa-devops; the details are to verify then):

1. **Two environments, two hostnames, two databases.** Two Tailscale sidecar containers with different node names, for example `st-prod` and `st-staging`, giving `st-prod.<tailnet>.ts.net` and `st-staging.<tailnet>.ts.net`, each in front of its own API container and its own SQLite volume (Inference; running Tailscale as a Docker sidecar is To verify at T1.5). The Tailscale auth key arrives as a runtime secret (rule 8).
2. **Vercel rewrite with secret header.** A `routes` entry with `src` `/api/(.*)` and `dest` `https://st-prod.<tailnet>.ts.net/api/$1`, plus a `request.headers` transform with `op: "set"` that sets `x-origin-secret` from an environment variable. Because `set` replaces any value the client sends, a visitor cannot supply their own (Established, Vercel rewrites, "Restricting your origin to Vercel traffic"). `routes` may be combined with `rewrites` and `headers` in the same `vercel.json` (Established, vercel.json reference). The container rejects any `/api` request whose header does not match, using a timing-safe comparison, and accepts an old and a new value during rotation (Established, same Vercel section).
3. **Caching off, twice.** External-rewrite caching that honours upstream `cache-control` is **on by default for projects created on or after 6 April 2026** (Established, Vercel rewrites). So (a) `vercel.json` sets `x-vercel-enable-rewrite-caching: 0` on `/api/:path*` (Established, same page), and (b) the API sends `Cache-Control: no-store` on every response (Inference: defence in depth if (a) is ever lost).
4. **Vercel observability off.** No Web Analytics, no Speed Insights, no log drain. Vercel documents that external-rewrite events appear in runtime logs and can be drained (Established, Vercel rewrites, "Draining rewrites"), so logs exist on Vercel even without a drain; no pay data goes in URLs (plan) to limit what those logs show. Whether runtime-log retention can be shortened is To verify at T1.5.
5. **Staging and production destinations.** A rewrite `dest` is static text in `vercel.json`, and environment variables expand only in transform `args` (Established, vercel.json reference, `env` field). To verify at T1.5: two Vercel projects (staging and production) or a build step that writes `vercel.json` per environment. Each environment has its own `ORIGIN_SECRET`.
6. **Visitor IP.** Vercel forwards `x-real-ip` and `x-forwarded-for` (Established, Vercel rewrites). The login rate limiter (ADR-0003) trusts them only on requests that carry a valid origin secret.
7. **Outage behaviour.** When the computer is off, Vercel still serves the static PWA, and `/api/*` fails at the proxy (an HTTP error, possibly not JSON). The web client treats any network error, 5xx or non-JSON reply from `/api` as "offline": it keeps the item in the IndexedDB queue and shows the unsynced banner (Inference; the exact status Vercel returns is To verify at T1.5). The 7-day queue test (plan "Test strategy") runs against this behaviour on Chrome for Android (D8).
8. Images (`cloudflared` or `tailscale`) are pinned by digest and logged in `docs/DEPS.md` (rule 6).

## Consequences

- Vercel is the only third party that sees API plaintext under the proposal (Established for Tailscale's relays; Vercel terminates TLS because it rewrites at HTTP level — Inference).
- The secret header defends against direct calls to the `ts.net` address. Public TLS certificates make hostnames discoverable, for example through certificate-transparency logs (Inference: general property of publicly trusted certificates), so the header is needed and not optional.
- Beta risk: if Tailscale changes or withdraws Funnel, the fallback (option 1) needs a domain and DNS changes; only the Vercel `dest` and the sidecar change, not the app (Inference).
- Choosing Tailscale now makes option 4 a configuration change later (Serve instead of Funnel, the container serves the web app).
- The 7-day outage tolerance (D2) holds for all four options; none adds availability, because the computer remains the single server.

## Open questions for the owner

1. **Keep Vercel (D2), or switch to option 4 (Tailscale only)?** Option 4 removes every third party from the data path and the whole public-endpoint threat, at the cost of running the Tailscale app on the phone. This is the owner's decision (rule 10); the proposal keeps D2 as decided.
2. Accept Funnel's **beta** status for Release 1, with Cloudflare Tunnel as the fallback? If not, option 1 needs a domain: do you own one, or accept buying one?
3. Is a Tailscale account acceptable? (It needs an identity provider sign-in; the plan already assumes a Vercel account.)
4. Is a `*.ts.net` hostname acceptable for the API? Users never see it, because the browser only sees the Vercel origin (Inference from how rewrites work).

## Sources

Opened 2026-12-16:

- Vercel, Rewrites: https://vercel.com/docs/routing/rewrites
- Vercel, vercel.json reference (routes, transforms, `env`): https://vercel.com/docs/project-configuration/vercel-json
- Cloudflare, Connect networks: https://developers.cloudflare.com/cloudflare-one/connections/connect-networks/
- Cloudflare, Tunnel connectors page: https://developers.cloudflare.com/cloudflare-one/networks/connectors/cloudflare-tunnel/
- Cloudflare Tunnel, Get started: https://developers.cloudflare.com/tunnel/get-started/
- Tailscale, Funnel: https://tailscale.com/kb/1223/funnel
- Tailscale, Serve: https://tailscale.com/kb/1312/serve
- Tailscale, Pricing: https://tailscale.com/pricing
- ngrok, Domains: https://ngrok.com/docs/universal-gateway/domains/
- ngrok, Pricing: https://ngrok.com/pricing

Seen in search results only (not opened; claims labelled To verify):

- Cloudflare TryCloudflare: https://developers.cloudflare.com/cloudflare-one/networks/connectors/cloudflare-tunnel/do-more-with-tunnels/trycloudflare/
- ngrok browser warning FAQ: https://ngrok.com/docs/faq/browser-warning
