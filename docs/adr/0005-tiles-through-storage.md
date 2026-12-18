# 0005: Tiles reach the client through a storage adapter

Status: accepted, 2026-12-18.

## Decision

- **A client is given a storage port for its tiles and nothing else.**
  `earth-composition` wraps it in open-world's `ow-tile-store`, which knows
  the tileset layout. The desktop client uses `FileStorage` over a folder
  (`--tiles`, default `data/tiles`); the browser client uses `FetchStorage`
  over the `tiles` folder beside the page (or `?tiles=` for another
  address).
- **`FileStorage` reads on worker threads** from the standard library, so a
  slow disk never stalls a frame. It refuses paths that leave its folder.
- **`FetchStorage` uses the browser's own request object**, so no extra
  library is needed. Cancelling a fetch only changes its answer; the bytes
  stay in the browser's cache.
- **Pictures in the Bevy adapter get smaller copies and angled sampling.**
  Every texture is given a full mip chain and sampled anisotropically, since
  ground is mostly seen at a shallow angle.
- **One set of options for both clients.** `EarthOptions` in
  `earth-composition` reads `view`, `time`, `time-rate`, `quality`,
  `fixed-detail` and `tour`, from `--name value` on the desktop and from
  `?name=value` in the page address.
- **Logs.** The desktop client writes log lines to standard error and the
  browser client to the console. Nothing is sent anywhere.

## Not yet

- Tiles are not hosted anywhere. The browser client needs them served
  beside the page; a public address waits for the storage account.
- There is no disk cache for tiles fetched over the network.
