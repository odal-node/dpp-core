# The European Commission's battery passport model, release 2.0.0

Nothing under `2.0.0/` is ours. It is a verbatim copy of the European Commission's *DPP Registry –
Semantic Data Artifacts*, vendored so that a battery passport can be judged without network access.
Upstream remains authoritative. `crates/dpp-tests/tests/commission_battery_files.rs` reads it.

## What is pinned

- Source: the *DPP Registry – Semantic Data Artifacts* ZIP on the Commission's
  [Digital Product Passport page](https://single-market-economy.ec.europa.eu/single-market/digital-product-passport/resources-documentation_en),
  124 114 bytes, SHA-256 `b909056e9f54c06929662963573666a456eccca0421be63a367cc7ce24dd7648`,
  retrieved 2026-12-21. The Commission serves the same files under
  `https://repository.product-passport.ec.europa.eu/semantics/`, except
  `products/batteries/2.0.0/manifest-legacy.json` (compared 2026-12-30).
- Release: 2.0.0 of 17 December 2026, as its own `README.md` states.
- Files: all 85, with the paths they have in the ZIP under `semantics/`. `2.0.0.sha256` lists each
  with its SHA-256, in the form `sha256sum --check` reads.
- Changes made: none.

They are pinned `-text` in `.gitattributes`, so that no checkout translates a line ending and
changes a hash.

## Licence

© European Union, 2026. CC BY 4.0, under Commission Decision 2011/833/EU: `2.0.0/LICENSE` and
`2.0.0/NOTICE`. The terms it takes from SPDX 2.3 are the Linux Foundation's, CC BY 3.0, as that
notice says.

Release 1.0.0 is not here. It carries the EUPL-1.2, and this repository is Apache-2.0.

## What it is not

A published model, and no adopted act. A passport that passes these files matches the model. That
says nothing about whether it complies with Regulation (EU) 2023/1542.
