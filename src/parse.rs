//! Turns Yahoo Finance HTML into the public types.

use std::sync::LazyLock;

use jiff::{Timestamp, civil::Date, tz::Offset};
use scraper::{ElementRef, Html, Selector};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::Value;

use crate::{
    Allocation, AnnualReturn, Dividend, Error, Financials, Fund, History, Holding, PriceBar,
    Profile, Returns, Split, Stock, TrailingReturns, Weight,
};

fn selector(css: &str) -> Selector {
    Selector::parse(css).expect("selector is valid")
}

static HISTORY: LazyLock<Selector> = LazyLock::new(|| selector(r#"[data-testid="history-table"]"#));
static TABLE: LazyLock<Selector> = LazyLock::new(|| selector("table"));
static HEADER: LazyLock<Selector> = LazyLock::new(|| selector("thead th"));
static ROW: LazyLock<Selector> = LazyLock::new(|| selector("tbody tr"));
static CELL: LazyLock<Selector> = LazyLock::new(|| selector("td"));
static SPAN: LazyLock<Selector> = LazyLock::new(|| selector("span"));

pub(crate) fn stock(html: &str) -> Result<Stock, Error> {
    let script =
        quote_summary(html).ok_or_else(|| Error::Parse("no embedded quote data".into()))?;
    let envelope: Envelope = json(script)?;
    let body: Value = json(&envelope.body)?;
    let summary = &body["quoteSummary"]["result"][0];

    let price = Module(&summary["price"]);
    let detail = Module(&summary["summaryDetail"]);
    let stats = Module(&summary["defaultKeyStatistics"]);

    let mut stock = Stock {
        symbol: price
            .string("symbol")
            .ok_or_else(|| Error::Parse("quote data has no symbol".into()))?,
        name: price
            .string("longName")
            .or_else(|| price.string("shortName")),
        quote_type: price.string("quoteType"),
        exchange: price.string("exchangeName"),
        currency: price.string("currency"),
        market_state: price.string("marketState"),

        price: price
            .float("regularMarketPrice")
            .ok_or_else(|| Error::Parse("quote data has no price".into()))?,
        price_time: price.time("regularMarketTime"),
        change: price.float("regularMarketChange"),
        change_percent: price.float("regularMarketChangePercent"),
        previous_close: price.float("regularMarketPreviousClose"),
        open: price.float("regularMarketOpen"),
        day_low: price.float("regularMarketDayLow"),
        day_high: price.float("regularMarketDayHigh"),
        pre_market_price: price.float("preMarketPrice"),
        post_market_price: price.float("postMarketPrice"),

        volume: price.integer("regularMarketVolume"),
        average_volume: price.integer("averageDailyVolume3Month"),
        market_cap: price.integer("marketCap"),
        shares_outstanding: stats.integer("sharesOutstanding"),

        fifty_two_week_low: detail.float("fiftyTwoWeekLow"),
        fifty_two_week_high: detail.float("fiftyTwoWeekHigh"),
        fifty_day_average: detail.float("fiftyDayAverage"),
        two_hundred_day_average: detail.float("twoHundredDayAverage"),
        beta: detail.float("beta"),

        trailing_pe: detail.float("trailingPE"),
        forward_pe: detail.float("forwardPE"),
        trailing_eps: stats.float("trailingEps"),
        forward_eps: stats.float("forwardEps"),
        peg_ratio: stats.float("pegRatio"),
        price_to_book: stats.float("priceToBook"),
        book_value: stats.float("bookValue"),
        enterprise_value: stats.float("enterpriseValue"),
        balance_sheet_date: stats.date("mostRecentQuarter"),

        // These three come from the history page.
        trailing_dividend_rate: None,
        trailing_dividend_yield: None,
        trailing_payout_ratio: None,
        dividend_rate: detail.float("dividendRate"),
        dividend_yield: detail.float("dividendYield"),
        payout_ratio: detail.float("payoutRatio"),
        ex_dividend_date: detail.date("exDividendDate"),
        earnings_date: Module(&summary["calendarEvents"]["earnings"])
            .list("earningsDate")
            .next()
            .and_then(timestamp)
            .map(utc_date),

        returns: returns(&summary["quoteUnadjustedPerformanceOverview"]["performanceOverview"]),
        // Funds only have the second one.
        profile: profile(&summary["summaryProfile"]).or_else(|| profile(&summary["assetProfile"])),
        financials: financials(&summary["financialData"]),
        fund: fund(summary),
    };
    stock.fix_mixed_currencies();
    Ok(stock)
}

/// The JSON around an embedded API response, which is itself JSON inside a string.
#[derive(Deserialize)]
struct Envelope {
    body: String,
}

/// The quote page embeds the API responses it was rendered from in script tags.
/// The one for `quoteSummary` has everything we need.
///
/// Searching the text is over 10 times faster than building the document tree.
fn quote_summary(html: &str) -> Option<&str> {
    html.split("<script").skip(1).find_map(|script| {
        let (attributes, rest) = script.split_once('>')?;
        let wanted =
            attributes.contains("data-sveltekit-fetched") && attributes.contains("/quoteSummary/");
        wanted
            .then(|| rest.split_once("</script>"))?
            .map(|(content, _)| content)
    })
}

/// `None` when nothing was filled in: Yahoo sends modules that are empty but for metadata.
fn non_empty<T: Default + PartialEq>(value: T) -> Option<T> {
    (value != T::default()).then_some(value)
}

fn returns(module: &Value) -> Option<Returns> {
    let module = Module(module);
    let max = module.float("maxReturn");
    // Yahoo repeats the maximum for every period longer than the price history.
    let period = |key| module.float(key).filter(|value| Some(*value) != max);
    non_empty(Returns {
        as_of: module.date("asOfDate"),
        five_days: period("fiveDaysReturn"),
        one_month: period("oneMonthReturn"),
        three_months: period("threeMonthReturn"),
        six_months: period("sixMonthReturn"),
        year_to_date: period("ytdReturnPct"),
        one_year: period("oneYearTotalReturn"),
        two_years: period("twoYearTotalReturn"),
        three_years: period("threeYearTotalReturn"),
        five_years: period("fiveYearTotalReturn"),
        ten_years: period("tenYearTotalReturn"),
        max,
    })
}

fn fund(summary: &Value) -> Option<Fund> {
    let profile = Module(&summary["fundProfile"]);
    let fees = Module(&summary["fundProfile"]["feesExpensesInvestment"]);
    let holdings = Module(&summary["topHoldings"]);
    let bonds = Module(&summary["topHoldings"]["bondHoldings"]);
    let performance = &summary["fundPerformance"];
    if !profile.0.is_object() && !holdings.0.is_object() {
        return None;
    }
    let detail = Module(&summary["summaryDetail"]);
    let stats = Module(&summary["defaultKeyStatistics"]);

    Some(Fund {
        family: profile.string("family"),
        category: profile.string("categoryName"),
        legal_type: profile.string("legalType"),
        inception_date: stats.date("fundInceptionDate"),
        expense_ratio: fees.float("annualReportExpenseRatio"),
        annual_turnover: fees
            .float("annualHoldingsTurnover")
            .or_else(|| stats.float("annualHoldingsTurnover")),
        total_assets: detail.integer("totalAssets"),
        nav: detail.float("navPrice"),
        distribution_yield: detail.float("yield"),

        allocation: Allocation {
            stocks: holdings.float("stockPosition"),
            bonds: holdings.float("bondPosition"),
            cash: holdings.float("cashPosition"),
            preferred: holdings.float("preferredPosition"),
            convertible: holdings.float("convertiblePosition"),
            other: holdings.float("otherPosition"),
        },
        top_holdings: holdings
            .list("holdings")
            .filter_map(|holding| {
                let holding = Module(holding);
                Some(Holding {
                    symbol: holding.string("symbol"),
                    name: holding.string("holdingName"),
                    weight: holding.float("holdingPercent")?,
                })
            })
            .collect(),
        sector_weights: weights(&holdings, "sectorWeightings"),
        bond_ratings: weights(&holdings, "bondRatings"),
        bond_duration: bonds.float("duration"),
        bond_maturity: bonds.float("maturity"),

        trailing_returns: trailing_returns(&performance["trailingReturns"]),
        annual_returns: Module(&performance["annualTotalReturns"])
            .list("returns")
            .filter_map(|entry| {
                let entry = Module(entry);
                Some(AnnualReturn {
                    year: entry.string("year")?.parse().ok()?,
                    value: entry.float("annualValue")?,
                })
            })
            .collect(),
    })
}

/// Reads `[{"technology": {"raw": 0.36}}, {"energy": {"raw": 0.04}}]`.
fn weights(module: &Module, key: &str) -> Vec<Weight> {
    let mut weights: Vec<_> = module
        .list(key)
        .filter_map(Value::as_object)
        .flatten()
        .filter_map(|(name, value)| {
            Some(Weight {
                name: name.clone(),
                weight: raw(value).as_f64()?,
            })
        })
        .collect();
    weights.sort_by(|a, b| b.weight.total_cmp(&a.weight));
    weights
}

fn trailing_returns(module: &Value) -> Option<TrailingReturns> {
    let module = Module(module);
    non_empty(TrailingReturns {
        as_of: module.date("asOfDate"),
        year_to_date: module.float("ytd"),
        one_month: module.float("oneMonth"),
        three_months: module.float("threeMonth"),
        one_year: module.float("oneYear"),
        three_years: module.float("threeYear"),
        five_years: module.float("fiveYear"),
        ten_years: module.float("tenYear"),
    })
}

fn profile(module: &Value) -> Option<Profile> {
    let module = Module(module);
    non_empty(Profile {
        sector: module.string("sector"),
        industry: module.string("industry"),
        country: module.string("country"),
        city: module.string("city"),
        website: module.string("website"),
        employees: module.integer("fullTimeEmployees"),
        summary: module
            .string("longBusinessSummary")
            .or_else(|| module.string("description")),
    })
}

fn financials(module: &Value) -> Option<Financials> {
    let module = Module(module);
    non_empty(Financials {
        currency: module.string("financialCurrency"),
        revenue: module.float("totalRevenue"),
        gross_profit: module.float("grossProfits"),
        ebitda: module.float("ebitda"),
        total_cash: module.float("totalCash"),
        total_debt: module.float("totalDebt"),
        free_cash_flow: module.float("freeCashflow"),
        operating_cash_flow: module.float("operatingCashflow"),
        gross_margin: module.float("grossMargins"),
        operating_margin: module.float("operatingMargins"),
        profit_margin: module.float("profitMargins"),
        return_on_assets: module.float("returnOnAssets"),
        return_on_equity: module.float("returnOnEquity"),
        revenue_growth: module.float("revenueGrowth"),
        earnings_growth: module.float("earningsGrowth"),
        current_ratio: module.float("currentRatio"),
        recommendation: module
            .string("recommendationKey")
            .filter(|key| key != "none"),
        analyst_count: module.integer("numberOfAnalystOpinions"),
        target_low_price: module.float("targetLowPrice"),
        target_mean_price: module.float("targetMeanPrice"),
        target_high_price: module.float("targetHighPrice"),
    })
}

pub(crate) fn history(html: &str) -> Result<History, Error> {
    let document = Html::parse_document(html);
    let Some(table) = document.select(&TABLE).find(|table| is_price_table(*table)) else {
        return if says_no_data(&document) {
            Ok(History::default())
        } else {
            Err(Error::Parse("no price history table".into()))
        };
    };

    let mut history = History::default();
    for row in table.select(&ROW) {
        let cells: Vec<_> = row.select(&CELL).collect();
        match cells[..] {
            [date, open, high, low, close, adj_close, volume] => history.prices.push(PriceBar {
                date: table_date(date)?,
                open: table_number(open)?,
                high: table_number(high)?,
                low: table_number(low)?,
                close: table_number(close)?,
                adj_close: table_number(adj_close)?,
                volume: table_number(volume)?,
            }),
            [date, event] => add_event(&mut history, table_date(date)?, event)?,
            // A lone cell is a message such as "no data".
            [] | [_] => {}
            _ => {
                return Err(Error::Parse(format!(
                    "price history row has {} cells",
                    cells.len()
                )));
            }
        }
    }

    // Yahoo lists the newest first.
    history.prices.sort_by_key(|p| p.date);
    history.dividends.sort_by_key(|d| d.date);
    history.splits.sort_by_key(|s| s.date);
    Ok(history)
}

/// Without trading days in the range, Yahoo replaces the table with
/// "There are no ... in the selected time period."
fn says_no_data(document: &Html) -> bool {
    document.select(&HISTORY).any(|section| {
        let text: String = section.text().collect();
        text.contains("in the selected time period")
    })
}

/// Checks the column order too, so a reordered table fails instead of mixing up prices.
fn is_price_table(table: ElementRef) -> bool {
    let expected = [
        "Date",
        "Open",
        "High",
        "Low",
        "Close",
        "Adj Close",
        "Volume",
    ];
    let headers: Vec<_> = table.select(&HEADER).map(own_text).collect();
    headers == expected
}

/// Event cells read `<span>0.27</span> Dividend` or `<span>4:1</span> Stock Splits`.
/// Other kinds, such as a fund's capital gains, are skipped.
fn add_event(history: &mut History, date: Date, cell: ElementRef) -> Result<(), Error> {
    let kind = own_text(cell);
    let value = cell.select(&SPAN).next().map(own_text).unwrap_or_default();
    let invalid = || Error::Parse(format!("unexpected {kind} value {value:?}"));

    if kind.contains("Dividend") {
        let amount = number(&value).ok_or_else(invalid)?;
        history.dividends.push(Dividend { date, amount });
    } else if kind.contains("Split") {
        let (numerator, denominator) = value.split_once(':').ok_or_else(invalid)?;
        history.splits.push(Split {
            date,
            numerator: number(numerator).ok_or_else(invalid)?,
            denominator: number(denominator).ok_or_else(invalid)?,
        });
    }
    Ok(())
}

/// Text directly inside the element, leaving out nested tooltips and icons.
fn own_text(element: ElementRef) -> String {
    let text: String = element
        .children()
        .filter_map(|node| node.value().as_text().map(|text| &**text))
        .collect();
    text.trim().to_owned()
}

fn table_date(cell: ElementRef) -> Result<Date, Error> {
    let text = own_text(cell);
    Date::strptime("%b %d, %Y", &text)
        .map_err(|_| Error::Parse(format!("unexpected date {text:?}")))
}

/// Yahoo shows a dash for a missing value.
fn table_number<T: std::str::FromStr>(cell: ElementRef) -> Result<Option<T>, Error> {
    let text = own_text(cell);
    if matches!(text.as_str(), "" | "-" | "--") {
        return Ok(None);
    }
    number(&text)
        .map(Some)
        .ok_or_else(|| Error::Parse(format!("unexpected number {text:?}")))
}

fn number<T: std::str::FromStr>(text: &str) -> Option<T> {
    text.trim().replace(',', "").parse().ok()
}

fn json<T: DeserializeOwned>(text: &str) -> Result<T, Error> {
    serde_json::from_str(text).map_err(|e| Error::Parse(format!("invalid embedded JSON: {e}")))
}

/// One `quoteSummary` module. Reading a missing field, or from a missing module, gives `None`.
struct Module<'a>(&'a Value);

impl<'a> Module<'a> {
    fn string(&self, key: &str) -> Option<String> {
        let text = self.0[key].as_str()?;
        (!text.is_empty()).then(|| text.to_owned())
    }

    fn float(&self, key: &str) -> Option<f64> {
        raw(&self.0[key]).as_f64()
    }

    fn integer(&self, key: &str) -> Option<u64> {
        let value = raw(&self.0[key]);
        // Large counts sometimes come as floats, like 4908607602688.0.
        value
            .as_u64()
            .or_else(|| value.as_f64().filter(|n| *n >= 0.0).map(|n| n as u64))
    }

    fn time(&self, key: &str) -> Option<Timestamp> {
        timestamp(&self.0[key])
    }

    fn date(&self, key: &str) -> Option<Date> {
        self.time(key).map(utc_date)
    }

    fn list(&self, key: &str) -> impl Iterator<Item = &'a Value> + use<'a> {
        self.0[key].as_array().into_iter().flatten()
    }
}

fn utc_date(time: Timestamp) -> Date {
    Offset::UTC.to_datetime(time).date()
}

fn timestamp(value: &Value) -> Option<Timestamp> {
    Timestamp::from_second(raw(value).as_i64()?).ok()
}

/// Numbers come either bare or as `{"raw": 1.5, "fmt": "1.50"}`, and `{}` when missing.
fn raw(value: &Value) -> &Value {
    value.get("raw").unwrap_or(value)
}
