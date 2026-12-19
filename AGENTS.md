# Working on yahoo-finance-quotes

For using the crate in another project, read [README.md](README.md) instead.

## How it works

Yahoo's JSON API answers 429, so the crate reads the public pages. Each has its own source of truth:

- **Quote page** (`/quote/AAPL/`): embeds the API's `quoteSummary` response as JSON inside JSON, in a `<script data-sveltekit-fetched>` tag. `parse.rs` finds it by text search, because building the document tree was 16 times slower.
- **History page** (`/quote/AAPL/history/`): has only the HTML table, so it does go through `scraper`, on a blocking thread.

The requests carry an honest user agent, and a 429 is reported to the caller. Keep both: the crate identifies itself and backs off.

## Rules for the data

- A missing value is `None`. An unexpected page structure is `Error::Parse`. A wrong number must never pass for a right one, which is why the history parser checks the column headers.
- Yahoo sends modules that hold only metadata. `non_empty` turns them into `None`.
- Yahoo repeats the all-time return for periods longer than a ticker's history. `returns` drops those.
- Yahoo's `dividend_yield` can count only the regular dividends, so "DY" in Portuguese reads `trailing_dividend_yield` and has no value without it, never the projection.
- A payout needs dividends and earnings of the same 12 months. Dividing the last 12 months of dividends by `trailing_eps` gave 22% for `ITUB4.SA` instead of 73%.
- Yahoo mixes currencies for companies that report in another one and for prices in pence. Try `ULVR.L`, `LLOY.L` and `ASML` with any figure that combines a price with statements.
- Public structs that may gain fields are `#[non_exhaustive]`, and those with a `Default` are `#[serde(default)]`, so callers can build partial ones from JSON in tests.

## Adding a field

1. Find it in real pages of several kinds: `AAPL`, `PETR4.SA`, `HGLG11.SA`, `BOVA11.SA`, `SPY`, `BND`, `VFIAX`, `^GSPC`, `BTC-USD`. Note which lack it and whether the value is right.
2. Add it to `model.rs` with a doc comment giving its unit and any pitfall seen in step 1.
3. Read it in `parse.rs`, and assert it in `tests/offline.rs` and `tests/live.rs`.
4. If investors ask for it by name, add it to the table in `indicator.rs` with its usual Brazilian name, and say in the description where Yahoo's number differs from what Brazilian sites show.
5. If callers can misread it, add it to "Reading the values correctly" in the README.

Done when all the checks below pass.

## Checks

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps
cargo test
cargo test --test live -- --ignored
```

The last one calls Yahoo and is not in CI: run it after touching `client.rs` or `parse.rs`, and before a release. The README is the crate's front page (`lib.rs` includes it), and `cargo test` compiles its Rust examples.

## Releasing

A published version is permanent, so release only when the maintainer asks for it.

1. Raise `version` in `Cargo.toml`: the last number for fixes and additions, the middle one for breaking changes. Run `cargo check` to update `Cargo.lock`.
2. Run all the checks, commit, push to `main` and wait for CI to pass.
3. Tag that commit and push the tag: `git tag v0.1.2 && git push origin v0.1.2`.

Done when the Release workflow is green and crates.io shows the version. `release.yml` publishes through [trusted publishing](https://crates.io/docs/trusted-publishing), so there is no token to manage.
