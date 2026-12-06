# Kinspace

Kinspace is an agent-centric file-sharing prototype for Holochain. The repository includes the browser demo, Rust integrity/coordinator zomes, and a packaged web hApp at `happ/webapp/workdir/kinspace_webhapp.webhapp`. It builds against Holochain 0.7.2. The current package is suitable for local evaluation, but it is **not production-ready**: no independent security review, production network service, recovery plan, or deployment pipeline is in place.

## Current implementation

- Rust integrity/coordinator zomes define public space, invite, membership, encryption-key, key-envelope, file-manifest, and encrypted-chunk records. Validation requires owner-authored invitations, invite-matched member acceptance, valid member proofs on key envelopes and manifests, and manifest-referenced chunks.
- The connected UI can create spaces, exchange agent public keys, issue and accept invitations, share a Lair-held symmetric key with accepted members, encrypt and publish files, and download/decrypt files.
- Files are capped at 10 MiB and split into 24 KiB encrypted chunks. DHT peers can replicate those ciphertext records and manifests.
- The browser adapter exposes those zome calls through `@holochain/client` 0.21.0.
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

The earlier package build was unpacked and installed into two local Holochain 0.7.2 conductors with the same network seed. A space created by agent A was retrieved by agent B through `list_spaces`. The encrypted-file upload/download path has not been verified end to end. Do not treat successful compilation or packaging as a security audit or production launch approval.

## Conductor connection

The conductor app interface is local to the device running the hApp. The currently published Sites page is a hosted static page and cannot reach an arbitrary visitor's local conductor. Launch the web UI through a local Holochain runtime with the Kinspace hApp installed. Exchange each agent's displayed Base64 public key out of band to invite them, then have the owner refresh membership and share the space key after acceptance. To remove future access, rotate the epoch and re-invite only retained members; each retained member must accept and receive the new key.

## Browser-only demo

Without a conductor, upload, preview, download, rename, and folders remain browser-local in IndexedDB/local storage. Sample collaborators and spaces are illustrative. No peer transfer happens in browser-only mode.

Holochain references: [connect a front end](https://developer.holochain.org/build/connecting-a-front-end/), [DHT operations](https://developer.holochain.org/build/dht-operations/), [hApp packaging](https://developer.holochain.org/build/happs/), and [HDK encryption functions](https://docs.rs/hdk/latest/hdk/x_salsa20_poly1305/).

The production web hApp should be launched by a compatible Holochain runtime that provides the local app interface. A hosted static page cannot reach an arbitrary visitor's conductor. Configure and operate production bootstrap/relay endpoints before inviting real users.
