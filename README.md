# Kinspace

Kinspace is an agent-centric file-sharing Holochain hApp. The repository includes the browser demo, Rust integrity/coordinator zomes, and a packaged web hApp at `outputs/kinspace_webhapp.webhapp`. It builds against Holochain 0.7.2. This repository is an evaluation build; the release gates below must pass before production use.

## Current implementation

- Rust integrity/coordinator zomes define space, invite, membership, encryption-key, key-envelope, file-manifest, and encrypted-chunk records. Validation requires owner-authored invitations, invite-matched member acceptance, valid member proofs on key envelopes and manifests, and manifest-referenced chunks.
- The connected UI can create spaces, exchange agent public keys, issue and accept invitations, share a Lair-held symmetric key with accepted members, encrypt and publish files, and download/decrypt files.
- Files are capped at 10 MiB and split into 256 KiB encrypted chunks (at most 40 chunks per file), reducing the DHT dependencies required to validate each manifest.
- The browser adapter exposes those zome calls through `@holochain/client` 0.21.1.
- The Holochain client is bundled locally into the web UI from exact locked npm dependencies; the shipped UI does not fetch executable client code from a CDN at runtime.
- Browser-only uploads remain local. The connected UI keeps sample spaces separate from Holochain spaces.

## Security and availability status

Space owners can rotate to a new key epoch and re-invite selected members; unselected members cannot receive the new epoch key. Old ciphertext, keys, and downloaded content cannot be recalled. There is no user-controlled recovery or missing-chunk repair. Shared file bytes and descriptive file metadata (name, MIME type, exact size, and content hash) are encrypted before DHT publication. A plaintext copy remains in the uploader's browser IndexedDB. A local profile reset or device loss can make Lair-held space keys unrecoverable.

Holochain DHT entries are public to network participants. Space names and IDs, authors, timestamps, membership, and approximate file size (from chunk count) remain visible. DHT replication does not guarantee permanent availability. Revoking a member cannot erase data or keys they already downloaded. This build changes the DNA manifest schema and is not compatible with cells created by the earlier plaintext-metadata schema; install it as a new DNA/network or provide a separately validated migration.

## Build prerequisites

The build was verified with Rust 1.100.1, the `wasm32-unknown-unknown` target, Holochain/`hc` 0.7.2, Node/npm, and `zip`:

```sh
bash scripts/package-holochain.sh
```

The script installs exact dependencies from `package-lock.json` with lifecycle scripts disabled, bundles the local Holochain client, compiles both zomes using the locked Cargo graph, packages the DNA and app, bundles `dist/`, then creates the installable `.webhapp`. On Rust 1.96 and newer, it passes the Wasm host-import linker flag required by Holochain zomes.

Run the release checks with `bash scripts/check-release.sh`. This rebuilds the `.webhapp`, runs the coordinator unit tests, checks the JavaScript bundles, verifies the Git diff formatting, and prints the package SHA-256.

The current package was installed into two disposable Holochain 0.7.2 conductors with separate agent keys and the same network seed, using Holochain's public development bootstrap/relay. The smoke run verified space discovery, invitation acceptance, membership validation, key envelope publication and ingest, owner-to-member encrypted file transfer, and member-to-owner encrypted file transfer. Both recipients decrypted the expected bytes; the DHT manifest exposed only encrypted descriptive metadata, IDs, authors, timestamps, and chunk counts. This was a same-host smoke test with small files, not a separate-device or production-network test, and it is not a security audit or production launch approval.

## Conductor connection

The conductor app interface is local to the device running the hApp. The currently published Sites page is a hosted static page and cannot reach an arbitrary visitor's local conductor. Launch the web UI through a local Holochain runtime with the Kinspace hApp installed. Exchange each agent's displayed Base64 public key out of band to invite them, then have the owner refresh membership and share the space key after acceptance. To remove future access, rotate the epoch and re-invite only retained members; each retained member must accept and receive the new key.

## Browser-only demo

Without a conductor, upload, preview, download, rename, and folders remain browser-local in IndexedDB/local storage. Sample collaborators and spaces are illustrative. No peer transfer happens in browser-only mode.

Holochain references: [connect a front end](https://developer.holochain.org/build/connecting-a-front-end/), [DHT operations](https://developer.holochain.org/build/dht-operations/), [hApp packaging](https://developer.holochain.org/build/happs/), and [HDK encryption functions](https://docs.rs/hdk/latest/hdk/x_salsa20_poly1305/).

The production web hApp should be launched by a compatible Holochain runtime that provides the local app interface. A hosted static page cannot reach an arbitrary visitor's conductor. Configure and operate production bootstrap/relay endpoints before inviting real users.

## Bootstrap and relay deployment template

`deploy/bootstrap/docker-compose.yaml` follows the Holochain 0.7 infrastructure guide. Before use, replace `bootstrap.example.org` with a domain you control, install a trusted TLS certificate at the referenced host path, and allow inbound TCP 443 and UDP 7842. Then start it with `podman compose -f deploy/bootstrap/docker-compose.yaml up -d` (or `docker compose`). Point Holochain 0.7 conductors' `bootstrap_url` and `relay_url` at the resulting HTTPS endpoint. Confirm the service logs report that it is listening before connecting test agents.

This template does not provision a server, DNS, certificates, firewall rules, monitoring, alerting, or incident response. The bootstrap process is not horizontally scalable by sharing state, and the Holochain guide notes that it has not been extensively tested under high load or failure. Those operational decisions and production-like network testing remain deployment work. See the [official Holochain network infrastructure guide](https://developer.holochain.org/resources/howtos/running-network-infrastructure/) for current requirements and limitations.

## Two-agent local sync walkthrough

Use the installable `outputs/kinspace_webhapp.webhapp` (or the identical bundle under `happ/webapp/workdir/`) with a Holochain 0.7.2 compatible Launcher/runtime. Install it separately for two agents. Each participant needs their own conductor and agent key; both installations must use the same Kinspace DNA/network seed (`kinspace-public-v1`) and be able to reach the configured Holochain bootstrap and transport services. Do not copy one agent's keystore to the other device.

1. Launch Kinspace from the Holochain runtime on both devices, then use **Connect conductor**. A regular hosted/static browser page cannot connect to another device's local conductor.
2. Agent A creates a Holochain space and copies their displayed agent public key to Agent B through a trusted out-of-band channel.
3. Agent A invites that key. Agent B refreshes, accepts the invite, and shares their displayed public key with A if needed.
4. Agent A refreshes membership and shares the space key with B. Each connected client refreshes DHT records every five seconds while visible; bringing a background tab forward triggers a refresh immediately.
5. Upload a small test file, add it to the shared Holochain space, and wait for Agent B's list to show the manifest. B can download and decrypt it after the key envelope is ingested. Repeat in the reverse direction to confirm both agents can author.

The app's five-second refresh is polling, not a conductor signal subscription or a guarantee of immediate delivery. Network connectivity, DHT validation and replication, and data availability still depend on the conductors and network services. File transfer and key-sharing have not been independently reviewed; test only with disposable data until the security and recovery design has been reviewed. A local two-conductor sync smoke test does not demonstrate hosted-network reliability or production availability.

## Production release gates

Before a production launch, the release owner must complete and record evidence for all of the following:

- Commission and close findings from an independent threat model and cryptographic review of the DNA validation, Lair key handling, key envelopes, epoch rotation, encrypted metadata, and file transfer protocol.
- Define user-controlled backup and recovery for agent identity and space keys; test device loss and restore.
- Deploy and monitor production bootstrap and relay infrastructure with documented capacity, uptime, backup, incident-response, and upgrade plans. The public development bootstrap is for testing only.
- Run a production-like multi-agent test across separate devices and networks, including owner and member uploads, metadata privacy, key rotation/revocation, missing chunks, conductor restarts, and clean installation. The current local smoke test does not cover these cases.
- Establish a DNA migration/versioning policy before changing validation rules or record schemas. This encrypted-metadata schema is not compatible with cells created by the earlier plaintext-metadata schema; do not treat it as an in-place migration.
- Review the remaining public metadata (space names and IDs, authors, timestamps, membership, and approximate size) and document acceptance. Revocation cannot recall data or keys already downloaded.
- Configure production bootstrap/relay URLs, monitoring, alerting, backups, incident response, and an upgrade process. Publish a deployment guide and signed release artifact with its checksum.
