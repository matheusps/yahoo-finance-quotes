use std::{panic, sync::OnceLock, time::Duration};

use futures_util::{StreamExt, stream};
use jiff::{
    Timestamp, ToSpan,
    civil::{Date, Time},
    tz::Offset,
};
use reqwest::{StatusCode, Url, header::RETRY_AFTER};

use crate::{Error, History, Stock, parse};

const BASE_URL: &str = "https://finance.yahoo.com";
const DEFAULT_MAX_CONCURRENT: usize = 4;
const USER_AGENT: &str = concat!(env!("CARGO_PKG_NAME"), "/", env!("CARGO_PKG_VERSION"));

/// The entry point: fetches tickers from Yahoo Finance.
///
/// Create one and share it by reference or clone; clones are cheap and reuse the same
/// connections. Its methods must run inside a Tokio runtime.
///
/// Each ticker costs one request, which takes around a second. Nothing is cached or
/// retried.
#[derive(Debug, Clone)]
pub struct YahooFinance {
    http: reqwest::Client,
    base_url: Url,
    max_concurrent: usize,
}

impl YahooFinance {
    /// A client with a 30 second timeout. Makes no request, so it rarely fails.
    pub fn new() -> Result<Self, Error> {
        let http = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(Duration::from_secs(30))
            .build()?;
        Ok(Self::with_client(http))
    }

    /// Uses your own HTTP client, for a proxy or another timeout.
    ///
    /// Give it a user agent: `reqwest` sends none by default.
    pub fn with_client(http: reqwest::Client) -> Self {
        let base_url = Url::parse(BASE_URL).expect("BASE_URL is valid");
        Self {
            http,
            base_url,
            max_concurrent: DEFAULT_MAX_CONCURRENT,
        }
    }

    /// Sends requests to another server, such as a mock one in tests. It has to answer with
    /// pages shaped like Yahoo's; to test code that only uses the results, build a [`Stock`]
    /// from JSON instead.
    pub fn with_base_url(mut self, base_url: Url) -> Self {
        self.base_url = base_url;
        self
    }

    /// How many requests [`stocks`](Self::stocks) and
    /// [`stocks_with_dividends`](Self::stocks_with_dividends) make at a time: 4 unless
    /// set here, and at least 1. A higher number makes Yahoo's rate limit more likely.
    pub fn with_max_concurrent(mut self, max_concurrent: usize) -> Self {
        self.max_concurrent = max_concurrent.max(1);
        self
    }

    /// Current price, statistics, returns, profile, financials and fund details of a ticker.
    ///
    /// `symbol` is an exact Yahoo ticker such as `PETR4.SA`, in any case. Company names
    /// are not searched. Use [`stocks`](Self::stocks) for more than one.
    pub async fn stock(&self, symbol: &str) -> Result<Stock, Error> {
        let symbol = validate(symbol)?;
        let url = self.url(&["quote", symbol, ""])?;
        parse::stock(&self.fetch(url, symbol).await?)
    }

    /// Like [`stock`](Self::stock), and also fills in
    /// [`trailing_dividend_rate`](Stock::trailing_dividend_rate) and
    /// [`trailing_dividend_yield`](Stock::trailing_dividend_yield) from the dividends paid
    /// over the last 12 months. Makes two requests.
    pub async fn stock_with_dividends(&self, symbol: &str) -> Result<Stock, Error> {
        let mut stock = self.stock(symbol).await?;
        let history = self.history(symbol).await?;
        let today = Offset::UTC.to_datetime(Timestamp::now()).date();
        let year_ago = today.saturating_sub(1.year());
        let paid = history
            .dividends
            .iter()
            .filter(|dividend| dividend.date > year_ago)
            .fold(0.0, |total, dividend| total + dividend.amount);
        stock.trailing_dividend_rate = Some(paid);
        stock.trailing_dividend_yield = (stock.price > 0.0).then(|| paid / stock.price);
        Ok(stock)
    }

    /// Like [`stock`](Self::stock) for many tickers, several at a time.
    ///
    /// Gives one result per ticker, in the same order. One ticker failing does not affect
    /// the others, except that after a [`RateLimited`](Error::RateLimited) the remaining
    /// tickers get that error too, without being requested.
    pub async fn stocks<S: AsRef<str>>(&self, symbols: &[S]) -> Vec<Result<Stock, Error>> {
        self.fetch_many(symbols, false).await
    }

    /// Like [`stocks`](Self::stocks), with the dividends of
    /// [`stock_with_dividends`](Self::stock_with_dividends). Makes two requests per ticker.
    pub async fn stocks_with_dividends<S: AsRef<str>>(
        &self,
        symbols: &[S],
    ) -> Vec<Result<Stock, Error>> {
        self.fetch_many(symbols, true).await
    }

    async fn fetch_many<S: AsRef<str>>(
        &self,
        symbols: &[S],
        with_dividends: bool,
    ) -> Vec<Result<Stock, Error>> {
        let rate_limit = OnceLock::new();
        // Collected because a lazy iterator held across the await would keep callers from
        // spawning this future. The requests only start when polled.
        let requests = symbols.iter().map(|symbol| {
            let symbol = symbol.as_ref();
            let rate_limit = &rate_limit;
            async move {
                if let Some(&retry_after) = rate_limit.get() {
                    return Err(Error::RateLimited { retry_after });
                }
                let result = if with_dividends {
                    self.stock_with_dividends(symbol).await
                } else {
                    self.stock(symbol).await
                };
                if let Err(Error::RateLimited { retry_after }) = result {
                    // Already set if another request got there first.
                    let _ = rate_limit.set(retry_after);
                }
                result
            }
        });
        stream::iter(requests.collect::<Vec<_>>())
            .buffered(self.max_concurrent)
            .collect()
            .await
    }

    /// Daily prices, dividends and splits over the last year, up to today.
    pub async fn history(&self, symbol: &str) -> Result<History, Error> {
        let symbol = validate(symbol)?;
        let url = self.url(&["quote", symbol, "history", ""])?;
        self.fetch_history(url, symbol).await
    }

    /// Daily prices, dividends and splits from `start` to `end`, both included.
    ///
    /// A range without trading days gives an empty [`History`], not an error. Decades fit
    /// in one call.
    pub async fn history_between(
        &self,
        symbol: &str,
        start: Date,
        end: Date,
    ) -> Result<History, Error> {
        let symbol = validate(symbol)?;
        if start > end {
            return Err(Error::InvalidDateRange);
        }
        // Yahoo excludes the end of the period, so ask up to the next midnight.
        let after_end = end.tomorrow().map_err(|_| Error::InvalidDateRange)?;
        let timestamp = |date: Date| {
            Offset::UTC
                .to_timestamp(date.to_datetime(Time::midnight()))
                .map(|midnight| midnight.as_second().to_string())
                .map_err(|_| Error::InvalidDateRange)
        };

        let mut url = self.url(&["quote", symbol, "history", ""])?;
        url.query_pairs_mut()
            .append_pair("period1", &timestamp(start)?)
            .append_pair("period2", &timestamp(after_end)?);

        let mut history = self.fetch_history(url, symbol).await?;
        let in_range = |date: Date| (start..=end).contains(&date);
        history.prices.retain(|p| in_range(p.date));
        history.dividends.retain(|d| in_range(d.date));
        history.splits.retain(|s| in_range(s.date));
        Ok(history)
    }

    fn url(&self, segments: &[&str]) -> Result<Url, Error> {
        let mut url = self.base_url.clone();
        url.path_segments_mut()
            .map_err(|()| Error::Parse("the base URL cannot have a path".into()))?
            .pop_if_empty()
            .extend(segments);
        Ok(url)
    }

    /// Parsing a long history takes milliseconds, enough to hold up other tasks, so it
    /// runs on a blocking thread.
    async fn fetch_history(&self, url: Url, symbol: &str) -> Result<History, Error> {
        let html = self.fetch(url, symbol).await?;
        match tokio::task::spawn_blocking(move || parse::history(&html)).await {
            Ok(history) => history,
            Err(error) => match error.try_into_panic() {
                Ok(panic) => panic::resume_unwind(panic),
                Err(_) => Err(Error::Parse("the async runtime is shutting down".into())),
            },
        }
    }

    async fn fetch(&self, url: Url, symbol: &str) -> Result<String, Error> {
        let response = self.http.get(url).send().await?;

        let host = response.url().host_str().unwrap_or_default();
        if host.starts_with("consent.") || host.starts_with("guce.") {
            return Err(Error::ConsentRequired);
        }
        match response.status() {
            status if status.is_success() => Ok(response.text().await?),
            StatusCode::NOT_FOUND => Err(Error::NotFound(symbol.to_owned())),
            StatusCode::TOO_MANY_REQUESTS => Err(Error::RateLimited {
                retry_after: response
                    .headers()
                    .get(RETRY_AFTER)
                    .and_then(|value| value.to_str().ok()?.parse().ok())
                    .map(Duration::from_secs),
            }),
            status => Err(Error::Status(status.as_u16())),
        }
    }
}

/// Trims the ticker and rejects what could not be one, including path tricks like `..`.
fn validate(symbol: &str) -> Result<&str, Error> {
    let trimmed = symbol.trim();
    let allowed = |c: char| c.is_ascii_alphanumeric() || ".-^=&_".contains(c);
    if trimmed.chars().all(allowed) && trimmed.contains(|c: char| c.is_ascii_alphanumeric()) {
        Ok(trimmed)
    } else {
        Err(Error::InvalidSymbol(symbol.to_owned()))
    }
}
