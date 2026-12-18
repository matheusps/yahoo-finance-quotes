use jiff::{Timestamp, civil::Date};
use serde::{Deserialize, Serialize};

/// A snapshot of one ticker.
///
/// Fields are `None` when Yahoo does not publish them for that ticker: an index
/// has no market cap, a loss-making company has no trailing P/E.
///
/// Every percentage, yield, margin and growth rate is a fraction: `0.0275` is 2.75%.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Stock {
    /// Ticker as Yahoo spells it, which may differ in case from the one requested.
    pub symbol: String,
    pub name: Option<String>,
    /// `EQUITY`, `ETF`, `MUTUALFUND`, `INDEX`, `CRYPTOCURRENCY`, ...
    ///
    /// Yahoo labels some funds `EQUITY`, including ETFs listed in Brazil.
    pub quote_type: Option<String>,
    pub exchange: Option<String>,
    /// Currency of the prices, e.g. `USD`. Yahoo uses `GBp` for pence.
    pub currency: Option<String>,
    /// `REGULAR`, `PRE`, `POST`, `CLOSED`, ...
    pub market_state: Option<String>,

    /// Latest regular-session price. Yahoo may delay it, depending on the exchange.
    pub price: f64,
    /// When `price` was recorded.
    pub price_time: Option<Timestamp>,
    pub change: Option<f64>,
    pub change_percent: Option<f64>,
    pub previous_close: Option<f64>,
    pub open: Option<f64>,
    pub day_low: Option<f64>,
    pub day_high: Option<f64>,
    pub pre_market_price: Option<f64>,
    pub post_market_price: Option<f64>,

    pub volume: Option<u64>,
    /// Average daily volume over three months.
    pub average_volume: Option<u64>,
    pub market_cap: Option<u64>,
    pub shares_outstanding: Option<u64>,

    pub fifty_two_week_low: Option<f64>,
    pub fifty_two_week_high: Option<f64>,
    pub fifty_day_average: Option<f64>,
    pub two_hundred_day_average: Option<f64>,
    pub beta: Option<f64>,

    pub trailing_pe: Option<f64>,
    pub forward_pe: Option<f64>,
    pub trailing_eps: Option<f64>,
    pub forward_eps: Option<f64>,
    pub peg_ratio: Option<f64>,
    pub price_to_book: Option<f64>,
    pub book_value: Option<f64>,
    pub enterprise_value: Option<f64>,
    /// End of the latest quarter Yahoo has statements for.
    ///
    /// Check it before relying on `book_value`, `price_to_book`, `trailing_eps`,
    /// `trailing_pe` or `financials`: for some tickers, Brazilian FIIs among them,
    /// it can be years old. `None` means Yahoo does not say, not that they are recent.
    pub balance_sheet_date: Option<Date>,

    /// Yearly dividend per share.
    pub dividend_rate: Option<f64>,
    pub dividend_yield: Option<f64>,
    pub payout_ratio: Option<f64>,
    pub ex_dividend_date: Option<Date>,
    /// Next earnings date; may be Yahoo's estimate.
    pub earnings_date: Option<Date>,

    /// Price returns over several periods.
    pub returns: Option<Returns>,
    /// Company or fund description; `None` when Yahoo has no profile for the ticker.
    pub profile: Option<Profile>,
    /// Financial figures; `None` for anything that is not a company.
    pub financials: Option<Financials>,
    /// Fund details; `None` for anything that is not a fund, and for the funds Yahoo
    /// labels `EQUITY`, as it has no such details for them.
    pub fund: Option<Fund>,
}

/// Price returns up to [`as_of`](Returns::as_of), not annualized and without dividends.
///
/// A period is `None` when it reaches back to the first price Yahoo has or further,
/// since the return would really be the one in [`max`](Returns::max).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Returns {
    pub as_of: Option<Date>,
    pub five_days: Option<f64>,
    pub one_month: Option<f64>,
    pub three_months: Option<f64>,
    pub six_months: Option<f64>,
    pub year_to_date: Option<f64>,
    pub one_year: Option<f64>,
    pub two_years: Option<f64>,
    pub three_years: Option<f64>,
    pub five_years: Option<f64>,
    pub ten_years: Option<f64>,
    /// Since the first price Yahoo has.
    pub max: Option<f64>,
}

/// ETF and mutual fund details. Weights are fractions of the fund's assets.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Fund {
    /// The company that runs the fund, e.g. `Vanguard`.
    pub family: Option<String>,
    /// e.g. `Large Blend`.
    pub category: Option<String>,
    pub legal_type: Option<String>,
    pub inception_date: Option<Date>,
    /// Yearly cost: `0.0003` is 0.03%.
    pub expense_ratio: Option<f64>,
    pub annual_turnover: Option<f64>,
    pub total_assets: Option<u64>,
    /// Net asset value per share.
    pub nav: Option<f64>,
    pub distribution_yield: Option<f64>,

    pub allocation: Allocation,
    /// Largest holdings first. Yahoo lists at most ten, and none for some bond funds.
    pub top_holdings: Vec<Holding>,
    /// Stock sectors such as `technology`, largest first.
    pub sector_weights: Vec<Weight>,
    /// Bond ratings such as `aaa`, largest first. `us_government` overlaps with the
    /// others, so these can add up to more than 1.
    pub bond_ratings: Vec<Weight>,
    /// Average duration of the bonds, in years.
    pub bond_duration: Option<f64>,
    /// Average maturity of the bonds, in years.
    pub bond_maturity: Option<f64>,

    pub trailing_returns: Option<TrailingReturns>,
    /// Total return of each calendar year, newest first.
    pub annual_returns: Vec<AnnualReturn>,
}

/// How a fund's assets are split.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Allocation {
    pub stocks: Option<f64>,
    pub bonds: Option<f64>,
    pub cash: Option<f64>,
    pub preferred: Option<f64>,
    pub convertible: Option<f64>,
    pub other: Option<f64>,
}

/// One of a fund's holdings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Holding {
    pub symbol: Option<String>,
    pub name: Option<String>,
    pub weight: f64,
}

/// The share of a fund in one sector or bond rating.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Weight {
    pub name: String,
    pub weight: f64,
}

/// A fund's total returns, dividends included. Those over several years are yearly averages.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct TrailingReturns {
    pub as_of: Option<Date>,
    pub year_to_date: Option<f64>,
    pub one_month: Option<f64>,
    pub three_months: Option<f64>,
    pub one_year: Option<f64>,
    pub three_years: Option<f64>,
    pub five_years: Option<f64>,
    pub ten_years: Option<f64>,
}

/// A fund's total return in one calendar year.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnnualReturn {
    pub year: i32,
    pub value: f64,
}

/// Company or fund description.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Profile {
    pub sector: Option<String>,
    pub industry: Option<String>,
    pub country: Option<String>,
    pub city: Option<String>,
    pub website: Option<String>,
    pub employees: Option<u64>,
    pub summary: Option<String>,
}

/// Trailing-twelve-month and latest balance sheet figures, plus analyst targets.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Financials {
    /// Currency of the company's statements, which can differ from [`Stock::currency`].
    pub currency: Option<String>,
    pub revenue: Option<f64>,
    pub gross_profit: Option<f64>,
    pub ebitda: Option<f64>,
    pub total_cash: Option<f64>,
    pub total_debt: Option<f64>,
    pub free_cash_flow: Option<f64>,
    pub operating_cash_flow: Option<f64>,
    pub gross_margin: Option<f64>,
    pub operating_margin: Option<f64>,
    pub profit_margin: Option<f64>,
    pub return_on_assets: Option<f64>,
    pub return_on_equity: Option<f64>,
    pub revenue_growth: Option<f64>,
    pub earnings_growth: Option<f64>,
    pub current_ratio: Option<f64>,
    /// `strong_buy`, `buy`, `hold`, ...
    pub recommendation: Option<String>,
    pub analyst_count: Option<u64>,
    pub target_low_price: Option<f64>,
    pub target_mean_price: Option<f64>,
    pub target_high_price: Option<f64>,
}

/// Daily prices and corporate events, each list ordered from oldest to newest.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct History {
    pub prices: Vec<PriceBar>,
    pub dividends: Vec<Dividend>,
    pub splits: Vec<Split>,
}

/// One trading day. Prices are adjusted for splits.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PriceBar {
    pub date: Date,
    pub open: Option<f64>,
    pub high: Option<f64>,
    pub low: Option<f64>,
    pub close: Option<f64>,
    /// Close adjusted for dividends as well as splits.
    pub adj_close: Option<f64>,
    pub volume: Option<u64>,
}

/// A dividend, on its ex-date.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Dividend {
    pub date: Date,
    pub amount: f64,
}

/// A stock split: a 4-for-1 split has `numerator` 4 and `denominator` 1.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Split {
    pub date: Date,
    pub numerator: f64,
    pub denominator: f64,
}
