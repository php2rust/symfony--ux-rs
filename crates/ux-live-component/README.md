# Symfony UX LiveComponent

Private workspace crate: a port of `symfony/ux-live-component` v3.6.0 (`088a2b95`), as installed by
symfony/demo. MIT; Symfony source and tests copyright Fabien Potencier.
Unofficial, not affiliated with or endorsed by Symfony or PHP.

Each PHP file ported adds a row here; nothing outside this table is
claimed.

| Contract | Source | Evidence |
|---|---|---|
| `LiveResponse`: `remove()`, `downloadUrl()` (the empty URL check), `downloadFile()` (string, `\SplFileInfo`, resource or closure content as a `Content`, the deduced filename and size, the `InvalidArgumentException` texts, the default content type), `isDownloadUrl()`, `isRemove()`. `\SplFileInfo`, `\SplFileObject` and `\SplTempFileObject` are a path (`SplFileInfo`) | `src/LiveResponse.php` | LiveResponseTest (19) |
