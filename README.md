# Kinspace

Kinspace is an agent-centric file-space prototype with a Holochain conductor client and an initial DHT-backed file metadata zome.

## Holochain integration

- `dist/holochain-adapter.js` connects to the app WebSocket exposed by the paired local Holochain runtime using `@holochain/client` 0.21.0.
- `happ/zomes/integrity/files` defines and validates file metadata records.
- `happ/zomes/coordinator/files` writes each metadata record to its author’s source chain, links it into a shared DHT index, and reads that index back.
- `happ/dna/workdir/dna.yaml` and `happ/workdir/happ.yaml` define the DNA and app role. The app role and coordinator zome names match the front-end calls.
- “Add to a space” publishes the filename, MIME type, size, SHA-256 digest, and space label to the public DHT. File bytes remain in browser IndexedDB. A space label is descriptive only: this first integration does not implement invitations, membership authorization, encryption, or payload transfer.

The conductor app interface is local to the device running the hApp. The currently published Sites page is a hosted static page and cannot reach an arbitrary user’s local conductor. Launch the packaged web hApp through a local Holochain runtime to use the connector. The front end does not accept a remote conductor URL or store authentication tokens.

At runtime, the adapter loads the pinned client module from esm.sh; the UI therefore needs internet access to initialize the client library.

## Build and package the web hApp

Use the Holochain 0.7 development environment (the zomes pin HDK 0.7.1 and HDI 0.8.1; the browser client is pinned to 0.21.0).

```sh
bash scripts/package-holochain.sh
```

The script compiles the WASM zomes, packs the DNA and hApp, then packages `dist/` into a `.webhapp`. The `happ/webapp/workdir/` output bundles are generated artifacts and are not committed.

## Browser-only prototype

The existing static interface still runs without a Holochain runtime. Upload, preview, download, rename, and folders are browser-local; sample collaborators and spaces are illustrative. With a matching Kinspace cell active in a local runtime, use **Connect conductor** to load DHT records, then use **Add to a space** on an uploaded file to publish its metadata.

Holochain docs: [connect a front end](https://developer.holochain.org/build/connecting-a-front-end/), [call zome functions](https://developer.holochain.org/build/calling-zome-functions/), [DHT operations](https://developer.holochain.org/build/dht-operations/), and [package a hApp](https://developer.holochain.org/build/happs/).
