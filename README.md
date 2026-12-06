# Kinspace

Kinspace is an agent-centric file-sharing Holochain hApp. The repository includes the browser demo, Rust integrity/coordinator zomes, and a packaged web hApp at `happ/webapp/workdir/kinspace_webhapp.webhapp`. It builds against Holochain 0.7.2. The current package is suitable for local evaluation, but it is **not production-ready**: no independent security review, production network service, recovery plan, or deployment pipeline is in place.

## Current implementation

- Rust integrity/coordinator zomes define public space, invite, membership, encryption-key, key-envelope, file-manifest, and encrypted-chunk records. Validation requires owner-authored invitations, invite-matched member acceptance, valid member proofs on key envelopes and manifests, and manifest-referenced chunks.
- The connected UI can create spaces, exchange agent public keys, issue and accept invitations, share a Lair-held symmetric key with accepted members, encrypt and publish files, and download/decrypt files.
- Files are capped at 10 MiB and split into 256 KiB encrypted chunks (at most 40 chunks per file), reducing the DHT dependencies required to validate each manifest.
- The browser adapter exposes those zome calls through `@holochain/client` 0.21.1.
- The Holochain client is bundled locally into the web UI from exact locked npm dependencies; the shipped UI does not fetch executable client code from a CDN at runtime.
- Browser-only uploads remain local. The connected UI keeps sample spaces separate from Holochain spaces.

## Security and availability status

This is an early implementation, not a security-reviewed protocol. Space owners can rotate to a new key epoch and re-invite selected members; unselected members cannot receive the new epoch key. Old ciphertext, keys, and downloaded content cannot be recalled. Encrypted filenames, recovery, capability-based access, and missing-chunk repair are not implemented. Shared file bytes are encrypted before DHT publication, but a plaintext copy remains in the uploader's browser IndexedDB. A local profile reset or device loss can make Lair-held space keys unrecoverable.

Holochain DHT entries are public to network participants. File bytes are intended to be encrypted before they enter the DHT, but file names and other manifest metadata are currently public. DHT replication also does not guarantee permanent availability. Revoking a member cannot erase data or keys they already downloaded. Production use requires an independent threat model and cryptographic review, an explicit key backup/recovery design, and hosted bootstrap/relay services with production URLs and operational monitoring.

## Build prerequisites

The build was verified with Rust 1.100.1, the `wasm32-unknown-unknown` target, Holochain/`hc` 0.7.2, Node/npm, and `zip`:

```sh
bash scripts/package-holochain.sh
```

The script installs exact dependencies from `package-lock.json`, bundles the local Holochain client, compiles both zomes, packages the DNA and app, bundles `dist/`, then creates the installable `.webhapp`. On Rust 1.96 and newer, it passes the Wasm host-import linker flag required by Holochain zomes.

An earlier package was installed into two local Holochain 0.7.2 conductors with separate agent keys and the same network seed. Live checks verified discovery, invitation acceptance, key sharing, and an owner-to-member encrypted file transfer with matching plaintext bytes. The latest 256 KiB chunking and coordinator SHA-256/bounds checks compile and package, but their DHT transfer path has not yet been re-run. Reciprocal member-authored upload and production network behavior remain unverified. Do not treat compilation, packaging, or the earlier smoke test as a security audit or production launch approval.

## Conductor connection

The conductor app interface is local to the device running the hApp. The currently published Sites page is a hosted static page and cannot reach an arbitrary visitor's local conductor. Launch the web UI through a local Holochain runtime with the Kinspace hApp installed. Exchange each agent's displayed Base64 public key out of band to invite them, then have the owner refresh membership and share the space key after acceptance. To remove future access, rotate the epoch and re-invite only retained members; each retained member must accept and receive the new key.

## Browser-only demo

Without a conductor, upload, preview, download, rename, and folders remain browser-local in IndexedDB/local storage. Sample collaborators and spaces are illustrative. No peer transfer happens in browser-only mode.

Holochain references: [connect a front end](https://developer.holochain.org/build/connecting-a-front-end/), [DHT operations](https://developer.holochain.org/build/dht-operations/), [hApp packaging](https://developer.holochain.org/build/happs/), and [HDK encryption functions](https://docs.rs/hdk/latest/hdk/x_salsa20_poly1305/).

The production web hApp should be launched by a compatible Holochain runtime that provides the local app interface. A hosted static page cannot reach an arbitrary visitor's conductor. Configure and operate production bootstrap/relay endpoints before inviting real users.

## Two-agent local sync walkthrough

Use the installable `outputs/kinspace_webhapp.webhapp` (or the identical bundle under `happ/webapp/workdir/`) with a Holochain 0.7.2 compatible Launcher/runtime. Install it separately for two agents. Each participant needs their own conductor and agent key; both installations must use the same Kinspace DNA/network seed (`kinspace-public-v1`) and be able to reach the configured Holochain bootstrap and transport services. Do not copy one agent's keystore to the other device.

1. Launch Kinspace from the Holochain runtime on both devices, then use **Connect conductor**. A regular hosted/static browser page cannot connect to another device's local conductor.
2. Agent A creates a Holochain space and copies their displayed agent public key to Agent B through a trusted out-of-band channel.
3. Agent A invites that key. Agent B refreshes, accepts the invite, and shares their displayed public key with A if needed.
4. Agent A refreshes membership and shares the space key with B. Each connected client refreshes DHT records every five seconds while visible; bringing a background tab forward triggers a refresh immediately.
5. Upload a small test file, add it to the shared Holochain space, and wait for Agent B's list to show the manifest. B can download and decrypt it after the key envelope is ingested. Repeat in the reverse direction to confirm both agents can author.

The app's five-second refresh is polling, not a conductor signal subscription or a guarantee of immediate delivery. Network connectivity, DHT validation and replication, and data availability still depend on the conductors and network services. File transfer and key-sharing have not been independently reviewed; test only with disposable data until the security and recovery design has been reviewed. A local two-conductor sync smoke test does not demonstrate hosted-network reliability or production availability.

## Production release gates

This repository is not ready for production deployment. Before accepting real user data, the release owner must complete all of the following:

- Commission an independent threat model and cryptographic review of the DNA validation, Lair key handling, key envelopes, epoch rotation, and file transfer protocol.
- Define user-controlled backup and recovery for agent identity and space keys; test device loss and restore.
- Deploy and monitor production bootstrap and relay infrastructure with documented capacity, uptime, backup, incident-response, and upgrade plans. The public development bootstrap is for testing only.
- Run a production-like multi-agent test across separate devices and networks, including owner and member uploads, key rotation/revocation, missing chunks, conductor restarts, and a clean install/upgrade. The current local smoke test does not cover these cases.
- Establish a DNA migration/versioning policy before changing validation rules or record schemas. The 256 KiB chunk format in this build is not compatible with records created by the earlier 24 KiB validation rules; do not treat a new DNA as an in-place migration of existing data.
- Decide whether public file names and metadata are acceptable. They are currently readable by network participants, and revocation cannot recall data or keys already downloaded.
