# yahoo-finance-quotes

Async Rust library that reads stock, ETF, mutual fund, FII/REIT, index and crypto data by ticker from the public Yahoo Finance pages. No API key.

## Quick start

```toml
[dependencies]
yahoo-finance-quotes = "0.1"
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

```rust,no_run
use yahoo_finance_quotes::{Error, YahooFinance};

#[tokio::main]
async fn main() -> Result<(), Error> {
    let yahoo = YahooFinance::new()?; // create once, then share or clone

    let stock = yahoo.stock("AAPL").await?;
    println!("{} {:.2} {}", stock.symbol, stock.price, stock.currency.as_deref().unwrap_or("?"));
    if let Some(change) = stock.change_percent {
        println!("{:+.2}%", change * 100.0);
    }
    Ok(())
}
```

It needs a Tokio runtime and Rust 1.88 or later.

| To get | Call | Returns |
| --- | --- | --- |
| One ticker now | `yahoo.stock("AAPL").await` | `Result<Stock, Error>` |
| Many tickers now | `yahoo.stocks(&["AAPL", "MSFT"]).await` | `Vec<Result<Stock, Error>>`, in the same order |
| The same with the yield actually paid | `yahoo.stock_with_dividends("BBDC4.SA").await`, `yahoo.stocks_with_dividends(&[...]).await` | The same, with `trailing_dividend_yield` and `trailing_payout_ratio` filled in; two requests per ticker |
| The last year, daily | `yahoo.history("AAPL").await` | `Result<History, Error>` |
| A date range, daily | `yahoo.history_between("AAPL", start, end).await` | `Result<History, Error>`, both dates included |

Every field is described on [`Stock`](https://docs.rs/yahoo-finance-quotes/latest/yahoo_finance_quotes/struct.Stock.html) and [`History`](https://docs.rs/yahoo-finance-quotes/latest/yahoo_finance_quotes/struct.History.html), or in `src/model.rs`.

## Tickers

Pass the exact Yahoo ticker. Outside the US it ends in a suffix for the exchange.

| Kind | Examples |
| --- | --- |
| US stocks, share classes with a dash | `AAPL`, `BRK-B` |
| Brazil (B3): stocks, FIIs and ETFs | `PETR4.SA`, `HGLG11.SA`, `BOVA11.SA` |
| Funds | `SPY`, `VFIAX` |
| Indexes, crypto | `^GSPC`, `BTC-USD` |

## Reading the values correctly

- **Percentages are fractions.** Yields, returns, margins, weights and `change_percent` use `0.0275` for 2.75%. Multiply by 100 to show them.
- **`None` means Yahoo has no value.** Show it as missing rather than as zero. Only `symbol` and `price` are always there.
- **Money is in `stock.currency`**, except `stock.financials`, which has its own `currency`. London prices are in pence (`GBp`), while per-share earnings, book value and market cap are in pounds.
- **`price_to_book`, `book_value` and `enterprise_value` are `None` for companies that report in another currency**, such as `ASML` or `PBR`, because Yahoo mixes the two.
- **Fundamentals can be years old**, above all for Brazilian FIIs. Trust `price_to_book`, `book_value`, `trailing_pe`, `trailing_eps` and `financials` only when `balance_sheet_date` is recent. `None` there means the age is unknown.
- **`stock.dividend_yield` can be far too low.** It is Yahoo's projection, which can leave out irregular dividends: 1.61% for `BBDC4.SA`, when 11.36% had been paid in 12 months. For Brazilian stocks, and whenever it matters, call `stock_with_dividends` and read `trailing_dividend_yield`. US funds have `fund.distribution_yield`.
- **`trailing_dividend_yield` can jump overnight.** A large payment stops counting when it turns a year old: `ITUB4.SA` went from about 8% to 2.4% that way in December 2026. To explain a yield, look at the dates in `history.dividends`.
- **For payout, use `trailing_payout_ratio`**, also from `stock_with_dividends`. It compares dividends and earnings of the same 12 months; Yahoo's `payout_ratio` can be far off.
- **Prefer the home listing for dividends.** Yahoo's dividend history can have gaps for shares listed abroad: `PBR` lacks a payment that `PETR4.SA` has, which lowers its yield and payout.
- **Brazilian ETFs look like stocks.** For `BOVA11.SA`, `quote_type` is `EQUITY`, `fund` is `None`, and `trailing_pe` is wrong. Price, `returns` and history are fine. The ones checked also had no `profile`, unlike companies and FIIs, but your own list of tickers is the safer way to tell them apart.
- **`stock.returns` leaves dividends out.** For returns with dividends, compare `adj_close` values from the history, or use `fund.trailing_returns`.

## Recipes

### Many tickers, with error handling

```rust,no_run
use yahoo_finance_quotes::{Error, YahooFinance};

async fn print_prices(yahoo: &YahooFinance, tickers: &[&str]) {
    for (ticker, result) in tickers.iter().zip(yahoo.stocks(tickers).await) {
        match result {
            Ok(stock) => println!("{ticker}: {:.2}", stock.price),
            Err(Error::NotFound(_)) => eprintln!("{ticker}: no such ticker"),
            Err(Error::RateLimited { retry_after }) => {
                eprintln!("{ticker}: rate limited, try again in {retry_after:?}")
            }
            Err(error) => eprintln!("{ticker}: {error}"),
        }
    }
}
```

`stocks` makes 4 requests at a time, which `with_max_concurrent` changes. Once Yahoo rate limits it, it stops asking and gives the remaining tickers that same error. The library never retries or caches, so keep results you need again.

### Dividends paid in a period

Dates are [`jiff`](https://docs.rs/jiff) types, re-exported so you don't need the dependency.

```rust,no_run
use yahoo_finance_quotes::{Error, YahooFinance, jiff::civil::date};

async fn dividends_in_2025(yahoo: &YahooFinance, ticker: &str) -> Result<f64, Error> {
    let history = yahoo
        .history_between(ticker, date(2025, 1, 1), date(2025, 12, 31))
        .await?;
    // `sum()` would give -0.0 when there are none.
    Ok(history.dividends.iter().fold(0.0, |total, dividend| total + dividend.amount))
}
```

`history.prices` has one `PriceBar` per trading day, oldest first. Dividends are listed by ex-date, not payment date.

### Price-to-book, only when it is recent

```rust
use yahoo_finance_quotes::{
    Stock,
    jiff::{Timestamp, ToSpan, civil::Date, tz::Offset},
};

fn recent_price_to_book(stock: &Stock, today: Date) -> Option<f64> {
    let oldest = today.saturating_sub(1.year());
    let is_recent = stock.balance_sheet_date.is_some_and(|date| date >= oldest);
    stock.price_to_book.filter(|_| is_recent)
}

let today = Offset::UTC.to_datetime(Timestamp::now()).date();
let stock: Stock = serde_json::from_str(
    r#"{"symbol": "HGLG11.SA", "price": 144.58, "price_to_book": 0.91, "balance_sheet_date": "2023-12-31"}"#,
)
.unwrap();
assert_eq!(recent_price_to_book(&stock, today), None);
```

`jiff` is at version 1.1, where the zoned type is `ZonedDateTime` rather than the older `Zoned`.

### Yield and cost of a fund

```rust
use yahoo_finance_quotes::Stock;

fn yearly_yield(stock: &Stock) -> Option<f64> {
    // Filled in by `stock_with_dividends`, for stocks and funds alike.
    stock.trailing_dividend_yield
}

fn expense_ratio(stock: &Stock) -> Option<f64> {
    stock.fund.as_ref()?.expense_ratio
}
```

`fund` also has the category, assets, NAV, allocation, top 10 holdings, sectors, bond ratings and total returns.

### Indicators in Brazilian Portuguese

For questions asked in Portuguese, `Indicator::find` turns the name a Brazilian investor uses into the right field, and `stock.indicator` gives its value ready to show.

```rust
use yahoo_finance_quotes::{Indicator, Language, Stock};

fn answer(stock: &Stock, name: &str) -> String {
    let Some(indicator) = Indicator::find(name) else {
        return format!("{name}: indicador desconhecido");
    };
    match stock.indicator(indicator, Language::PtBr) {
        Some(item) => format!("{}: {}", item.name, item.text),
        None => format!("{name}: sem dados"),
    }
}

let stock: Stock = serde_json::from_str(
    r#"{"symbol": "PETR4.SA", "price": 40.68, "currency": "BRL", "price_to_book": 1.04, "trailing_dividend_yield": 0.1198}"#,
)
.unwrap();
assert_eq!(answer(&stock, "P/VP"), "P/VP: 1,04");
assert_eq!(answer(&stock, "cotação"), "Cotação: R$ 40,68");
assert_eq!(answer(&stock, "dy"), "Dividend Yield: 11,98%");
```

`stock.indicators(Language::PtBr)` lists every indicator that has a value. Each serializes to JSON with its name, text, raw value and a description in Portuguese, ready to hand to a language model.

| Field | Brazilian name |
| --- | --- |
| `trailing_pe`, `price_to_book` | P/L, P/VP |
| `trailing_eps`, `book_value` | LPA, VPA |
| `trailing_dividend_yield` | Dividend Yield, DY |
| `trailing_payout_ratio` | Payout |
| `dividend_yield`, `payout_ratio` | Dividend Yield projetado, Payout do Yahoo |
| `financials.profit_margin`, `financials.return_on_equity` | Margem líquida, ROE |
| `market_cap`, `enterprise_value` | Valor de mercado, Valor da firma |

`Indicator::ALL` has the rest. DY means the dividends paid in the last 12 months, as on Brazilian sites, so get the stock with `stock_with_dividends`; after a plain `stock` call, DY has no value except for US funds, and Payout has none.

### Testing your code without the network

Put your logic in functions that take a `&Stock`, and build one from JSON with `serde_json`. Only `symbol` and `price` are required; whatever you leave out is `None` or empty.

```rust
use yahoo_finance_quotes::Stock;

let spy: Stock = serde_json::from_value(serde_json::json!({
    "symbol": "SPY",
    "price": 727.2,
    "currency": "USD",
    "balance_sheet_date": "2026-09-30",
    "fund": { "expense_ratio": 0.000945 }
}))
.unwrap();

assert_eq!(spy.fund.unwrap().expense_ratio, Some(0.000945));
assert_eq!(spy.market_cap, None);
```

For a `History`, start from `History::default()` and push to its lists.

## What it does not do

It has no search by company name, intraday or streaming prices, options, full financial statements, or FII details such as vacancy. Prices can be delayed, by 15 minutes on some exchanges.

It reads web pages, so it stops working when Yahoo changes them: calls then return `Error::Parse` until a new version is out. Where Yahoo asks for cookie consent first, as in some regions, calls return `Error::ConsentRequired`.

## Using it with a coding agent

This README and the field descriptions ship with the crate, so an agent can read the ones for the exact version you use. Add this to your project's `AGENTS.md` or `CLAUDE.md`:

```markdown
Market data comes from the `yahoo-finance-quotes` crate. Before writing or changing code that uses it, read `README.md` (recipes and data pitfalls) and `src/model.rs` (every field) in the folder printed by:
`dirname "$(cargo metadata --format-version 1 | jq -r '.packages[] | select(.name == "yahoo-finance-quotes") | .manifest_path')"`
```

## Contributing

[AGENTS.md](https://github.com/matheusps/yahoo-finance-quotes/blob/main/AGENTS.md) explains how to change, test and release this crate, for people and agents alike.

## Disclaimer

This project is not affiliated with, endorsed by or supported by Yahoo. "Yahoo" and "Yahoo Finance" are trademarks of their owner. The data can be late, old or wrong, and nothing here is investment advice. Check Yahoo's terms of service before using the data, especially commercially.

## License

Licensed under either the [Apache License 2.0](https://github.com/matheusps/yahoo-finance-quotes/blob/main/LICENSE-APACHE) or the [MIT license](https://github.com/matheusps/yahoo-finance-quotes/blob/main/LICENSE-MIT), at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in this work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
