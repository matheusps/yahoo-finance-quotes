use jiff::{Timestamp, ToSpan, civil::Date};
use serde::{Deserialize, Serialize};

/// A snapshot of one ticker.
///
/// Fields are `None` when Yahoo does not publish them for that ticker: an index
/// has no market cap, a loss-making company has no trailing P/E.
///
/// Every percentage, yield, margin and growth rate is a fraction: `0.0275` is 2.75%.
///
/// New fields may be added, so code outside this crate cannot build one with a struct
/// literal. In tests, deserialize it from JSON; only `symbol` and `price` are required:
///
/// ```
/// let stock: yahoo_finance_quotes::Stock =
///     serde_json::from_str(r#"{"symbol": "AAPL", "price": 337.5, "change_percent": 0.0275}"#)?;
/// assert_eq!(stock.market_cap, None);
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Stock {
    /// Ticker as Yahoo spells it, which may differ in case from the one requested.
    pub symbol: String,
    /// Full name, e.g. `Apple Inc.`.
    pub name: Option<String>,
    /// `EQUITY`, `ETF`, `MUTUALFUND`, `INDEX`, `CRYPTOCURRENCY`, ...
    ///
    /// Yahoo labels some funds `EQUITY`, including ETFs listed in Brazil.
    pub quote_type: Option<String>,
    /// Display name of the exchange, e.g. `NasdaqGS` or `São Paulo`.
    pub exchange: Option<String>,
    /// Currency of the prices, e.g. `USD`.
    ///
    /// London prices are in pence, `GBp`, but these fields are in pounds: `market_cap`,
    /// `enterprise_value`, `trailing_eps`, `forward_eps`, `book_value` and `dividend_rate`.
    /// The same goes for `ZAc` and `ILA`.
    pub currency: Option<String>,
    /// `REGULAR` while the exchange is open, otherwise `PRE`, `POST`, `CLOSED`, ...
    pub market_state: Option<String>,

    /// Latest regular-session price. Yahoo may delay it, depending on the exchange.
    pub price: f64,
    /// When `price` was recorded.
    pub price_time: Option<Timestamp>,
    /// Price change since `previous_close`, in `currency`.
    pub change: Option<f64>,
    /// Price change since `previous_close`, as a fraction: `0.0275` is +2.75%.
    pub change_percent: Option<f64>,
    /// Closing price of the previous session.
    pub previous_close: Option<f64>,
    /// First price of the session.
    pub open: Option<f64>,
    /// Lowest price of the session.
    pub day_low: Option<f64>,
    /// Highest price of the session.
    pub day_high: Option<f64>,
    /// Price before the session opens; only for exchanges with a pre-market.
    pub pre_market_price: Option<f64>,
    /// Price after the session closes; only for exchanges with a post-market.
    pub post_market_price: Option<f64>,

    /// Shares traded in the session.
    pub volume: Option<u64>,
    /// Average daily volume over three months.
    pub average_volume: Option<u64>,
    /// Market value of the company, in `currency`.
    pub market_cap: Option<u64>,
    /// Number of shares. For companies with several share classes, such as `PETR4.SA`, it can
    /// cover only this one, while `market_cap` covers all.
    pub shares_outstanding: Option<u64>,

    /// Lowest price of the last 52 weeks.
    pub fifty_two_week_low: Option<f64>,
    /// Highest price of the last 52 weeks.
    pub fifty_two_week_high: Option<f64>,
    /// Average closing price of the last 50 sessions.
    pub fifty_day_average: Option<f64>,
    /// Average closing price of the last 200 sessions.
    pub two_hundred_day_average: Option<f64>,
    /// Volatility relative to the market, where 1 moves with it.
    pub beta: Option<f64>,

    /// Price divided by `trailing_eps`. Unreliable for funds labelled `EQUITY`.
    pub trailing_pe: Option<f64>,
    /// Price divided by `forward_eps`.
    pub forward_pe: Option<f64>,
    /// Earnings per share over the last twelve months.
    pub trailing_eps: Option<f64>,
    /// Earnings per share analysts expect.
    pub forward_eps: Option<f64>,
    /// P/E divided by expected earnings growth.
    pub peg_ratio: Option<f64>,
    /// Price divided by `book_value` (P/B, or P/VP in Brazil). Check `balance_sheet_date` first.
    ///
    /// `None` when the company reports in another currency than its price, as Yahoo mixes the
    /// two: it gives 1231 for `ASML`. So are `book_value` and `enterprise_value`.
    pub price_to_book: Option<f64>,
    /// Book value per share. Check `balance_sheet_date` first.
    pub book_value: Option<f64>,
    /// Market cap plus debt minus cash.
    pub enterprise_value: Option<f64>,
    /// End of the latest quarter Yahoo has statements for.
    ///
    /// Check it before relying on `book_value`, `price_to_book`, `trailing_eps`,
    /// `trailing_pe` or `financials`: for some tickers, Brazilian FIIs among them,
    /// it can be years old. `None` means Yahoo does not say, not that they are recent.
    pub balance_sheet_date: Option<Date>,

    /// Dividends per share paid over the last 12 months, in `currency`.
    ///
    /// Filled in only by [`stock_with_dividends`](crate::YahooFinance::stock_with_dividends)
    /// and [`stocks_with_dividends`](crate::YahooFinance::stocks_with_dividends), as it
    /// takes the price history. Zero when none were paid.
    pub trailing_dividend_rate: Option<f64>,
    /// `trailing_dividend_rate` over `price`, as a fraction: `0.1136` is 11.36%. This is the
    /// yield (DY) that Brazilian sites usually show.
    ///
    /// It can change a lot overnight, when a large payment turns a year old and stops counting.
    pub trailing_dividend_yield: Option<f64>,
    /// Dividend per share Yahoo projects for the next year, in `currency`. See the warning
    /// on `dividend_yield`.
    pub dividend_rate: Option<f64>,
    /// Dividend Yahoo projects for the next year over the previous close, as a fraction:
    /// `0.0989` is 9.89%.
    ///
    /// **Far too low for companies that pay irregular dividends**, as it can count only the
    /// regular ones: it was 1.61% for `BBDC4.SA` when 11.36% had been paid in 12 months.
    /// Use `trailing_dividend_yield` for Brazilian stocks.
    /// Funds report [`Fund::distribution_yield`] instead.
    pub dividend_yield: Option<f64>,
    /// Dividends over earnings in the year up to `balance_sheet_date`, as a fraction: `0.53` is
    /// 53%. Both cover the same 12 months, unlike `trailing_dividend_yield`. Above 1 when the
    /// company paid more than it earned.
    ///
    /// Filled in along with `trailing_dividend_rate`, unless there was no profit or the
    /// balance sheet is over a year old.
    pub trailing_payout_ratio: Option<f64>,
    /// Share of earnings paid as dividends according to Yahoo, as a fraction. It can be far off:
    /// 11% for `BBAS3.SA` when it was 34%. Prefer `trailing_payout_ratio`.
    pub payout_ratio: Option<f64>,
    /// Latest known ex-dividend date: buyers from this day on do not get that dividend.
    /// It can be in the past or the future.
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

impl Stock {
    /// The currency of the amounts Yahoo does not give in pence or cents, and how many units
    /// of `currency` make one of it.
    pub(crate) fn main_currency(&self) -> (Option<&str>, f64) {
        match self.currency.as_deref() {
            Some("GBp") => (Some("GBP"), 100.0),
            Some("ZAc") => (Some("ZAR"), 100.0),
            Some("ILA") => (Some("ILS"), 100.0),
            currency => (currency, 1.0),
        }
    }

    /// Corrects or drops the figures that Yahoo calculates from two currencies.
    pub(crate) fn fix_mixed_currencies(&mut self) {
        let (currency, units) = self.main_currency();
        let reported = self.financials.as_ref().and_then(|f| f.currency.as_deref());
        if reported.is_some() && reported != currency {
            self.price_to_book = None;
            self.book_value = None;
            self.enterprise_value = None;
        } else {
            self.price_to_book = self.price_to_book.map(|ratio| ratio / units);
        }
    }

    /// The end of the year of earnings to compare dividends with, if it is recent.
    fn earnings_year_end(&self, today: Date) -> Option<Date> {
        self.balance_sheet_date
            .filter(|end| *end <= today && *end >= today.saturating_sub(1.year()))
    }

    /// The first day whose dividends [`add_dividends`](Self::add_dividends) needs.
    pub(crate) fn dividends_needed_since(&self, today: Date) -> Date {
        let last_day = self.earnings_year_end(today).unwrap_or(today);
        last_day.saturating_sub(1.year())
    }

    /// Fills in the `trailing_` dividend fields.
    pub(crate) fn add_dividends(&mut self, dividends: &[Dividend], today: Date) {
        let paid_in_year_to = |end: Date| {
            let start = end.saturating_sub(1.year());
            dividends
                .iter()
                .filter(|dividend| dividend.date > start && dividend.date <= end)
                .fold(0.0, |total, dividend| total + dividend.amount)
        };
        let paid = paid_in_year_to(today);
        self.trailing_dividend_rate = Some(paid);
        self.trailing_dividend_yield = (self.price > 0.0).then(|| paid / self.price);

        // `trailing_eps` is in pounds when dividends are in pence. The P/E has no unit, so it
        // gives the earnings in the currency of the price, and is missing after a loss.
        let earnings = self
            .trailing_pe
            .filter(|pe| *pe > 0.0)
            .map(|pe| self.price / pe);
        self.trailing_payout_ratio = self
            .earnings_year_end(today)
            .zip(earnings)
            .map(|(end, earnings)| paid_in_year_to(end) / earnings);
    }
}

/// Price returns up to [`as_of`](Returns::as_of), not annualized and without dividends.
///
/// A period is `None` when it reaches back to the first price Yahoo has or further,
/// since the return would really be the one in [`max`](Returns::max).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct Returns {
    /// Last day the returns cover.
    pub as_of: Option<Date>,
    /// Over five days.
    pub five_days: Option<f64>,
    /// Over one month.
    pub one_month: Option<f64>,
    /// Over three months.
    pub three_months: Option<f64>,
    /// Over six months.
    pub six_months: Option<f64>,
    /// Since the start of the calendar year.
    pub year_to_date: Option<f64>,
    /// Over one year.
    pub one_year: Option<f64>,
    /// Over two years, in total.
    pub two_years: Option<f64>,
    /// Over three years, in total.
    pub three_years: Option<f64>,
    /// Over five years, in total.
    pub five_years: Option<f64>,
    /// Over ten years, in total.
    pub ten_years: Option<f64>,
    /// Since the first price Yahoo has.
    pub max: Option<f64>,
}

/// ETF and mutual fund details. Weights are fractions of the fund's assets.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct Fund {
    /// The company that runs the fund, e.g. `Vanguard`.
    pub family: Option<String>,
    /// e.g. `Large Blend`.
    pub category: Option<String>,
    /// e.g. `Exchange Traded Fund`.
    pub legal_type: Option<String>,
    /// When the fund started.
    pub inception_date: Option<Date>,
    /// Yearly cost: `0.0003` is 0.03%.
    pub expense_ratio: Option<f64>,
    /// Share of the holdings replaced in a year, as a fraction.
    pub annual_turnover: Option<f64>,
    /// Assets under management, in [`Stock::currency`].
    pub total_assets: Option<u64>,
    /// Net asset value per share.
    pub nav: Option<f64>,
    /// Yearly distributions over the price, as a fraction: `0.0103` is 1.03%.
    pub distribution_yield: Option<f64>,

    /// Split between stocks, bonds, cash and others.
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

    /// Total returns up to a recent date.
    pub trailing_returns: Option<TrailingReturns>,
    /// Total return of each calendar year, newest first.
    pub annual_returns: Vec<AnnualReturn>,
}

/// How a fund's assets are split.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct Allocation {
    /// Fraction in stocks.
    pub stocks: Option<f64>,
    /// Fraction in bonds.
    pub bonds: Option<f64>,
    /// Fraction in cash.
    pub cash: Option<f64>,
    /// Fraction in preferred shares.
    pub preferred: Option<f64>,
    /// Fraction in convertible bonds.
    pub convertible: Option<f64>,
    /// Fraction in anything else.
    pub other: Option<f64>,
}

/// One of a fund's holdings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Holding {
    /// Ticker, usable with [`YahooFinance::stock`](crate::YahooFinance::stock); `None` if unlisted.
    pub symbol: Option<String>,
    /// Name of the holding.
    pub name: Option<String>,
    /// Fraction of the fund's assets.
    pub weight: f64,
}

/// The share of a fund in one sector or bond rating.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Weight {
    /// Sector or rating in Yahoo's spelling, e.g. `financial_services` or `aaa`.
    pub name: String,
    /// Fraction of the fund.
    pub weight: f64,
}

/// A fund's total returns, dividends included. Those over several years are yearly averages.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct TrailingReturns {
    /// Last day the returns cover.
    pub as_of: Option<Date>,
    /// Since the start of the calendar year.
    pub year_to_date: Option<f64>,
    /// Over one month.
    pub one_month: Option<f64>,
    /// Over three months.
    pub three_months: Option<f64>,
    /// Over one year.
    pub one_year: Option<f64>,
    /// Yearly average over three years.
    pub three_years: Option<f64>,
    /// Yearly average over five years.
    pub five_years: Option<f64>,
    /// Yearly average over ten years.
    pub ten_years: Option<f64>,
}

/// A fund's total return in one calendar year.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnnualReturn {
    /// Calendar year.
    pub year: i32,
    /// Total return, as a fraction.
    pub value: f64,
}

/// Company or fund description.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct Profile {
    /// e.g. `Technology`. `Real Estate` for REITs and Brazilian FIIs.
    pub sector: Option<String>,
    /// e.g. `Consumer Electronics` or `REIT - Diversified`.
    pub industry: Option<String>,
    /// Country of the headquarters, in English.
    pub country: Option<String>,
    /// City of the headquarters.
    pub city: Option<String>,
    /// Website address.
    pub website: Option<String>,
    /// Full-time employees.
    pub employees: Option<u64>,
    /// Description of the business or of the fund's strategy, in English.
    pub summary: Option<String>,
}

/// Trailing-twelve-month and latest balance sheet figures, plus analyst targets.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct Financials {
    /// Currency of the company's statements, which can differ from [`Stock::currency`].
    pub currency: Option<String>,
    /// Revenue over the last twelve months.
    pub revenue: Option<f64>,
    /// Gross profit over the last twelve months.
    pub gross_profit: Option<f64>,
    /// EBITDA over the last twelve months.
    pub ebitda: Option<f64>,
    /// Cash and short-term investments.
    pub total_cash: Option<f64>,
    /// Total debt.
    pub total_debt: Option<f64>,
    /// Free cash flow over the last twelve months.
    pub free_cash_flow: Option<f64>,
    /// Operating cash flow over the last twelve months.
    pub operating_cash_flow: Option<f64>,
    /// Gross profit over revenue, as a fraction.
    pub gross_margin: Option<f64>,
    /// Operating income over revenue, as a fraction.
    pub operating_margin: Option<f64>,
    /// Net income over revenue, as a fraction.
    pub profit_margin: Option<f64>,
    /// ROA, as a fraction.
    pub return_on_assets: Option<f64>,
    /// ROE, as a fraction: `1.42` is 142%.
    pub return_on_equity: Option<f64>,
    /// Growth of quarterly revenue over a year, as a fraction.
    pub revenue_growth: Option<f64>,
    /// Growth of quarterly earnings over a year, as a fraction.
    pub earnings_growth: Option<f64>,
    /// Current assets over current liabilities.
    pub current_ratio: Option<f64>,
    /// `strong_buy`, `buy`, `hold`, ...
    pub recommendation: Option<String>,
    /// Number of analysts behind the targets.
    pub analyst_count: Option<u64>,
    /// Lowest analyst price target.
    pub target_low_price: Option<f64>,
    /// Average analyst price target.
    pub target_mean_price: Option<f64>,
    /// Highest analyst price target.
    pub target_high_price: Option<f64>,
}

/// Daily prices and corporate events, each list ordered from oldest to newest.
///
/// To build one in a test, start from [`History::default`] and push to its lists.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct History {
    /// One entry per trading day; empty when the range has none.
    pub prices: Vec<PriceBar>,
    /// Dividends by ex-date, also already adjusted for later splits.
    pub dividends: Vec<Dividend>,
    /// Stock splits by effective date.
    pub splits: Vec<Split>,
}

/// One trading day. Prices are adjusted for splits.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PriceBar {
    /// Trading day, in the time zone of the exchange.
    pub date: Date,
    /// First price of the day.
    pub open: Option<f64>,
    /// Highest price of the day.
    pub high: Option<f64>,
    /// Lowest price of the day.
    pub low: Option<f64>,
    /// Last price of the day, or the latest one while the market is open.
    pub close: Option<f64>,
    /// Close adjusted for dividends as well as splits.
    pub adj_close: Option<f64>,
    /// Shares traded.
    pub volume: Option<u64>,
}

/// A dividend, on its ex-date.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Dividend {
    /// Ex-dividend date, which comes before the payment date.
    pub date: Date,
    /// Amount per share, in [`Stock::currency`].
    pub amount: f64,
}

/// A stock split: a 4-for-1 split has `numerator` 4 and `denominator` 1.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Split {
    /// First day at the new share count.
    pub date: Date,
    /// Shares after the split.
    pub numerator: f64,
    /// Shares before the split.
    pub denominator: f64,
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;
    use serde_json::{Value, json};

    use super::*;

    fn stock(fields: Value) -> Stock {
        let mut stock = json!({"symbol": "X", "price": 100.0});
        stock
            .as_object_mut()
            .unwrap()
            .extend(fields.as_object().unwrap().clone());
        serde_json::from_value(stock).unwrap()
    }

    #[test]
    fn payout_covers_the_year_of_the_earnings() {
        let today = date(2026, 12, 18);
        let dividends = [
            (date(2025, 9, 30), 50.0), // before both years
            (date(2025, 12, 10), 2.0), // only in the year of the earnings
            (date(2026, 6, 19), 1.0),  // in both
            (date(2026, 12, 1), 4.0),  // only in the last 12 months
        ]
        .map(|(date, amount)| Dividend { date, amount });

        // Earnings of 10 in the currency of the price, whatever `trailing_eps` says.
        let mut pence = stock(json!({
            "currency": "GBp", "trailing_eps": 0.1, "trailing_pe": 10.0,
            "balance_sheet_date": "2026-09-30"
        }));
        assert_eq!(pence.dividends_needed_since(today), date(2025, 9, 30));
        pence.add_dividends(&dividends, today);
        assert_eq!(pence.trailing_dividend_rate, Some(5.0));
        assert_eq!(pence.trailing_dividend_yield, Some(0.05));
        assert_eq!(pence.trailing_payout_ratio, Some(0.3));

        for unknown in [
            json!({"trailing_eps": -1.0, "balance_sheet_date": "2026-09-30"}),
            json!({"trailing_pe": 10.0, "balance_sheet_date": "2023-12-31"}),
            json!({"trailing_pe": 10.0}),
        ] {
            let mut stock = stock(unknown);
            stock.add_dividends(&dividends, today);
            assert_eq!(stock.trailing_dividend_yield, Some(0.05));
            assert_eq!(stock.trailing_payout_ratio, None);
        }
    }

    #[test]
    fn mixed_currencies_do_not_give_a_wrong_price_to_book() {
        let price_to_book = |price: &str, statements: &str| {
            let mut stock = stock(json!({
                "currency": price, "price_to_book": 114.63, "book_value": 0.801,
                "enterprise_value": 1.0, "financials": {"currency": statements}
            }));
            stock.fix_mixed_currencies();
            assert_eq!(stock.book_value.is_some(), stock.price_to_book.is_some());
            assert_eq!(
                stock.enterprise_value.is_some(),
                stock.price_to_book.is_some()
            );
            stock.price_to_book
        };
        assert_eq!(price_to_book("BRL", "BRL"), Some(114.63));
        assert_eq!(price_to_book("GBp", "GBP"), Some(114.63 / 100.0));
        assert_eq!(price_to_book("GBp", "EUR"), None);
        assert_eq!(price_to_book("USD", "EUR"), None);
    }
}
