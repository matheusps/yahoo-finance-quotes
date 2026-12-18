//! Stock data by ticker, scraped from the public Yahoo Finance web pages.
//!
//! ```no_run
//! # async fn run() -> Result<(), yahoo_finance_quotes::Error> {
//! let yahoo = yahoo_finance_quotes::YahooFinance::new()?;
//!
//! let stock = yahoo.stock("AAPL").await?;
//! println!("{} {} {:?}", stock.symbol, stock.price, stock.currency);
//!
//! let history = yahoo.history("AAPL").await?;
//! println!("{} trading days", history.prices.len());
//! # Ok(())
//! # }
//! ```
//!
//! Not affiliated with Yahoo. The data can be late, old or wrong; nothing here is
//! investment advice.
//!
//! Tickers use Yahoo's notation: `AAPL`, `BRK-B`, `PETR4.SA`, `^GSPC`, `BTC-USD`.

mod client;
mod error;
mod model;
mod parse;

pub use client::YahooFinance;
/// The date library used in this crate's types, re-exported so versions always match.
pub use jiff;

pub use error::Error;
pub use model::{
    Allocation, AnnualReturn, Dividend, Financials, Fund, History, Holding, PriceBar, Profile,
    Returns, Split, Stock, TrailingReturns, Weight,
};
