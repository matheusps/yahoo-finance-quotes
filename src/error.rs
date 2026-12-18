use std::time::Duration;

/// Everything that can go wrong when fetching a ticker.
///
/// Waiting and trying again can help with [`RateLimited`](Error::RateLimited),
/// [`Status`](Error::Status) from 500 up and [`Http`](Error::Http). The others fail the
/// same way every time.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The ticker is empty or has characters no Yahoo ticker uses. Nothing was sent.
    #[error("invalid ticker symbol {0:?}")]
    InvalidSymbol(String),

    /// The start of the date range is after its end, or a date is out of range.
    /// Nothing was sent.
    #[error("invalid date range")]
    InvalidDateRange,

    /// Yahoo has no page for this ticker. The exchange suffix may be missing, like the
    /// `.SA` in `PETR4.SA`.
    #[error("ticker {0:?} not found on Yahoo Finance")]
    NotFound(String),

    /// Yahoo answered 429. Stop sending requests and wait before asking again.
    #[error("rate limited by Yahoo Finance")]
    RateLimited {
        /// The wait Yahoo asked for; `None` when it gave none, so have a default of your own.
        retry_after: Option<Duration>,
    },

    /// Yahoo redirected to its cookie consent page, as it does in some regions.
    #[error("Yahoo Finance redirected to its consent page")]
    ConsentRequired,

    /// Any other unsuccessful HTTP status.
    #[error("Yahoo Finance answered with HTTP status {0}")]
    Status(u16),

    /// The request itself failed (DNS, TLS, timeout, ...).
    #[error("request failed: {0}")]
    Http(#[from] reqwest::Error),

    /// The page did not have the expected structure. Yahoo probably changed it: look for a
    /// newer version of this crate.
    #[error("could not parse the Yahoo Finance page: {0}")]
    Parse(String),
}
