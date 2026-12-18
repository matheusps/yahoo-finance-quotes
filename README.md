# yahoo-finance-quotes

Async Rust library that gets stock data by ticker, scraped from the public Yahoo Finance pages. No API key.

## Install

```toml
[dependencies]
yahoo-finance-quotes = "0.1"
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

Needs Rust 1.88 or later.

## Use

```rust
use yahoo_finance_quotes::YahooFinance;

#[tokio::main]
async fn main() -> Result<(), yahoo_finance_quotes::Error> {
    let yahoo = YahooFinance::new()?;

    let stock = yahoo.stock("AAPL").await?;
    println!("{}: {} {:?}", stock.symbol, stock.price, stock.currency);
    println!("P/E {:?}, market cap {:?}", stock.trailing_pe, stock.market_cap);

    let history = yahoo.history("AAPL").await?; // last year, daily
    for day in &history.prices {
        println!("{} {:?}", day.date, day.close);
    }
    Ok(())
}
```

| Method | Returns |
| --- | --- |
| `stock(ticker)` | Price, day and 52-week ranges, volume, valuation, dividends, returns, company profile, financials, fund details |
| `stocks(&tickers)` | The same for many tickers, one result each, in order |
| `history(ticker)` | One year of daily prices, dividends and splits |
| `history_between(ticker, start, end)` | The same for a date range, both ends included |

Dates use [`jiff`](https://docs.rs/jiff), re-exported as `yahoo_finance_quotes::jiff`:

```rust
use yahoo_finance_quotes::jiff::civil::date;

let august = yahoo.history_between("AAPL", date(2020, 8, 1), date(2020, 8, 31)).await?;
```

Tickers use Yahoo's notation: `AAPL`, `BRK-B`, `PETR4.SA`, `^GSPC`, `BTC-USD`.

- Values Yahoo does not publish for a ticker are `None`.
- Percentages are fractions: `0.0275` means 2.75%.
- All types implement serde's `Serialize` and `Deserialize`.

Try it from a clone of this repository:

```bash
cargo run --example quote -- AAPL PETR4.SA
```

## Many tickers

```rust
let tickers = ["AAPL", "PETR4.SA", "HGLG11.SA"];
for (ticker, result) in tickers.iter().zip(yahoo.stocks(&tickers).await) {
    match result {
        Ok(stock) => println!("{ticker}: {}", stock.price),
        Err(error) => eprintln!("{ticker}: {error}"),
    }
}
```

It makes up to 4 requests at a time; change that with `with_max_concurrent`. Once Yahoo answers that you are rate limited, it stops sending requests and the remaining tickers get the same error.

Create one `YahooFinance` and share it: clones are cheap and reuse the same connections. It needs a Tokio runtime.

## Funds

ETFs and mutual funds fill in `stock.fund`: family, category, expense ratio, assets, NAV, allocation, top holdings, sectors, bond ratings and total returns.

```rust
let spy = yahoo.stock("SPY").await?;
if let Some(fund) = &spy.fund {
    println!("{:?} expense ratio {:?}", fund.category, fund.expense_ratio);
    for holding in &fund.top_holdings {
        println!("{:?} {:.2}%", holding.name, holding.weight * 100.0);
    }
}
```

Yahoo labels Brazilian ETFs such as `BOVA11.SA` as stocks and has no fund details for them, so `fund` is `None`. Their price, volume, averages, history and `stock.returns` work.

## Limits

- This depends on the structure of Yahoo's pages. If they change, calls return `Error::Parse`.
- Yahoo limits request rates. `Error::RateLimited` is returned as is; the library does not retry.
- In regions where Yahoo shows a cookie consent page first, calls return `Error::ConsentRequired`.
- Fundamentals can be years old for some tickers, such as Brazilian FIIs. Check `stock.balance_sheet_date` before relying on `price_to_book`, `trailing_pe` or `financials`.
- Prices can be delayed. Check Yahoo's terms of service before using the data, especially commercially.

## Releasing

1. Raise `version` in `Cargo.toml`, run `cargo check` to update `Cargo.lock`, and run the live tests.
2. Commit and push to `main`.
3. Tag that commit and push the tag, for example `git tag v0.1.1 && git push origin v0.1.1`.

`release.yml` then runs the CI checks and publishes to crates.io through [trusted publishing](https://crates.io/docs/trusted-publishing), so no token is stored here.

## Disclaimer

This project is not affiliated with, endorsed by or supported by Yahoo. "Yahoo" and "Yahoo Finance" are trademarks of their owner. The data can be late, old or wrong, and nothing here is investment advice.

## Development

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test                             # offline
cargo test --test live -- --ignored    # against the real site
```

CI runs all but the live tests, which depend on Yahoo being reachable. Run those by hand after changing the parser, or to find out whether Yahoo changed its pages.

The code is split into `client.rs` (requests and HTTP errors), `parse.rs` (HTML to types), `model.rs` (the types) and `error.rs`.

## License

Licensed under either the [Apache License 2.0](LICENSE-APACHE) or the [MIT license](LICENSE-MIT), at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in this work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
