# Server firewall

The stack needs only three inbound ports. Close everything else.

| Port | Protocol | From                    | Why                                                                                 |
| ---- | -------- | ----------------------- | ----------------------------------------------------------------------------------- |
| 443  | TCP      | Anyone                  | Traefik: the app, every organization's subdomain, `ws.` (Reverb) and `s3.` (RustFS) |
| 80   | TCP      | Anyone                  | Traefik only redirects it to HTTPS. Optional, but without it `http://` links fail   |
| 22   | TCP      | Your own addresses only | SSH, for deploys and the RustFS console tunnel                                      |

Nothing else needs to be reachable from outside:

- **Let's Encrypt** proves the domain through Cloudflare's DNS API, not through an inbound connection, so port 80 isn't needed for certificates.
- **PostgreSQL, the app, the queue worker, the scheduler, Reverb and RustFS** talk to each other on the Compose network and publish no ports.
- **The RustFS console** (9001) listens only on the server's loopback. Reach it through SSH: `ssh -L 9001:127.0.0.1:9001 server`, then open `http://localhost:9001`.
- **HTTP/3 isn't enabled**, so UDP 443 can stay closed.

## Outbound

Leave outbound traffic open, or allow at least:

- HTTPS (443) to Resend (email), Cloudflare's API and Let's Encrypt (certificates), and Docker Hub and your Git host (deploys).
- DNS (53, UDP and TCP) to `1.1.1.1` and `1.0.0.1`, which Traefik queries to confirm the certificate challenge.

## With ufw

```bash
sudo ufw default deny incoming
sudo ufw default allow outgoing
sudo ufw allow from <your-ip> to any port 22 proto tcp
sudo ufw allow 80/tcp
sudo ufw allow 443/tcp
sudo ufw enable
```

Add the SSH rule before `ufw enable`, or you'll lock yourself out.

**Docker bypasses ufw.** Ports a container publishes go into iptables ahead of ufw's rules, so ufw can't close them. This stack publishes only 80 and 443 on all interfaces, plus 9001 on loopback, so the result is the same here. But never count on ufw to hide a port added to `docker-compose.yml`. Bind it to `127.0.0.1` instead, as the RustFS console is. A cloud provider's firewall, such as a Hetzner or DigitalOcean firewall or an AWS security group, sits outside the server and does cover Docker's ports, so it's the safer place for these rules.
