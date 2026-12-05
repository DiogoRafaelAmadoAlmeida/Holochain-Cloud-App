# Kinspace

Kinspace is an interactive, Holochain-inspired file-space prototype. The static app is in dist/ and can be previewed with any local static HTTP server.

## What works in this prototype

- Upload, preview, download, rename, star, and remove files in the current browser.
- Organize browser-local files into folders and sample spaces.
- Search the demo collection and view illustrative shared files.
- Keep uploaded bytes in IndexedDB and file, folder, and space metadata in localStorage.

The sample files, agents, spaces, and activity are illustrative. This Site has no Holochain conductor, agent keys, DNA, zomes, DHT replication, invitations, or remote file transport connected. Uploaded content stays in the browser storage for this Site origin.

## Holochain integration boundary

A production implementation needs a Holochain DNA and coordinator zomes. A useful starting design is to author ownership and version events on each agent's source chain, and publish only app-defined shared records through the validating DHT. Space membership and validation rules need explicit design; a space label does not make public DHT data private. File payloads need a separate design for encryption, key distribution, availability, and peer or blob transfer. The browser demo currently implements none of those network behaviors.

Holochain's developer documentation describes [working with data](https://developer.holochain.org/build/working-with-data/) and [the shared DHT](https://developer.holochain.org/concepts/4_dht/).
