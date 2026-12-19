//! Runs the public API against a local server with pages shaped like Yahoo's.

use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering::SeqCst},
    },
    time::Duration,
};

use jiff::{Timestamp, ToSpan, civil::date, tz::Offset};
use serde_json::json;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
    task::JoinHandle,
};
use yahoo_finance_quotes::{Error, Indicator, Language, YahooFinance};

/// Answers one request, then gives back its request line.
async fn serve(status: &str, headers: &str, body: &str) -> (YahooFinance, JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let response = format!(
        "HTTP/1.1 {status}\r\n{headers}content-length: {}\r\nconnection: close\r\n\r\n{body}",
        body.len()
    );
    let request = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut request = Vec::new();
        while !request.ends_with(b"\r\n\r\n") {
            request.push(socket.read_u8().await.unwrap());
        }
        socket.write_all(response.as_bytes()).await.unwrap();
        let request = String::from_utf8(request).unwrap();
        request.lines().next().unwrap().to_owned()
    });
    let yahoo = YahooFinance::new()
        .unwrap()
        .with_base_url(url.parse().unwrap());
    (yahoo, request)
}

fn quote_page(modules: serde_json::Value) -> String {
    let body = json!({"quoteSummary": {"result": [modules], "error": null}}).to_string();
    let envelope = json!({"status": 200, "body": body});
    format!(
        r#"<html><body>
        <script type="application/json" data-sveltekit-fetched data-url="/xhr/config">{{}}</script>
        <script>const notThis = "/quoteSummary/";</script>
        <script type="application/json" data-sveltekit-fetched data-url="https://query1.finance.yahoo.com/v10/finance/quoteSummary/X?formatted=true&amp;a=b">{envelope}</script>
        </body></html>"#
    )
}

/// Counts the requests a [`serve_many`] server got, and how many overlapped at most.
#[derive(Default)]
struct Load {
    total: AtomicUsize,
    current: AtomicUsize,
    peak: AtomicUsize,
}

/// Answers any number of slow requests: a quote for most tickers, 404 for `NOPE` and
/// 429 for `LIMIT`.
async fn serve_many() -> (YahooFinance, Arc<Load>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let load = Arc::new(Load::default());
    let server_load = load.clone();
    tokio::spawn(async move {
        loop {
            let (mut socket, _) = listener.accept().await.unwrap();
            let load = server_load.clone();
            tokio::spawn(async move {
                let mut request = Vec::new();
                while !request.ends_with(b"\r\n\r\n") {
                    request.push(socket.read_u8().await.unwrap());
                }
                load.total.fetch_add(1, SeqCst);
                load.peak
                    .fetch_max(load.current.fetch_add(1, SeqCst) + 1, SeqCst);
                tokio::time::sleep(Duration::from_millis(50)).await;
                load.current.fetch_sub(1, SeqCst);

                let request = String::from_utf8(request).unwrap();
                let symbol = request.split('/').nth(2).unwrap();
                let is_history = request.split('/').nth(3) == Some("history");
                let (status, body) = match symbol {
                    _ if is_history => ("200 OK", dividends_page()),
                    "NOPE" => ("404 Not Found", String::new()),
                    "LIMIT" => ("429 Too Many Requests\r\nretry-after: 7", String::new()),
                    _ => (
                        "200 OK",
                        quote_page(json!({
                            "price": {"symbol": symbol, "regularMarketPrice": {"raw": 1.5}},
                            "summaryDetail": {"trailingPE": {"raw": 5.0}},
                            "defaultKeyStatistics": {"mostRecentQuarter": {"raw": two_months_ago()}}
                        })),
                    ),
                };
                let response = format!(
                    "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                );
                socket.write_all(response.as_bytes()).await.unwrap();
            });
        }
    });
    let yahoo = YahooFinance::new()
        .unwrap()
        .with_base_url(url.parse().unwrap());
    (yahoo, load)
}

fn history_page(rows: &str) -> String {
    let tip = r#"<span><div><svg></svg></div><div>Dividends and Splits tooltip 9</div></span>"#;
    format!(
        "<table><tr><td>other</td></tr></table>
        <table><thead><tr><th>Date  </th><th>Open  </th><th>High  </th><th>Low  </th>
        <th>Close {tip}</th><th>Adj Close {tip}</th><th>Volume  </th></tr></thead>
        <tbody>{}</tbody></table>",
        rows.replace("TIP", tip)
    )
}

#[tokio::test]
async fn reads_a_company() {
    let page = quote_page(json!({
        "price": {
            "symbol": "AAPL", "longName": "Apple Inc.", "currency": "USD", "quoteType": "EQUITY",
            "regularMarketPrice": {"raw": 337.775, "fmt": "337.77"},
            "regularMarketChangePercent": {"raw": 0.0275, "fmt": "2.75%"},
            "regularMarketTime": 1797623960, "postMarketPrice": {},
            "marketCap": {"raw": 4908607602688.0, "fmt": "4.91T"}
        },
        "summaryDetail": {"trailingPE": {"raw": 37.6}, "exDividendDate": {"raw": 1794441600}},
        "defaultKeyStatistics": {"trailingEps": {"raw": 8.98}, "mostRecentQuarter": {"raw": 1703980800}},
        "calendarEvents": {"earnings": {"earningsDate": [{"raw": 1801170000}]}},
        "summaryProfile": {"sector": "Technology", "fullTimeEmployees": 167000},
        "financialData": {"totalRevenue": {"raw": 478833999872_u64}, "recommendationKey": "buy"}
    }));
    let (yahoo, request) = serve("200 OK", "", &page).await;
    let stock = yahoo.stock(" AAPL ").await.unwrap();

    assert_eq!(request.await.unwrap(), "GET /quote/AAPL/ HTTP/1.1");
    assert_eq!(stock.symbol, "AAPL");
    assert_eq!(stock.name.as_deref(), Some("Apple Inc."));
    assert_eq!(stock.price, 337.775);
    assert_eq!(stock.price_time.unwrap().as_second(), 1797623960);
    assert_eq!(stock.change_percent, Some(0.0275));
    assert_eq!(stock.post_market_price, None);
    assert_eq!(stock.market_cap, Some(4908607602688));
    assert_eq!(stock.trailing_pe, Some(37.6));
    assert_eq!(stock.trailing_eps, Some(8.98));
    assert_eq!(stock.balance_sheet_date, Some(date(2023, 12, 31)));
    assert_eq!(stock.ex_dividend_date, Some(date(2026, 11, 12)));
    assert_eq!(stock.earnings_date, Some(date(2027, 1, 28)));
    let profile = stock.profile.unwrap();
    assert_eq!(profile.sector.as_deref(), Some("Technology"));
    assert_eq!(profile.employees, Some(167000));
    let financials = stock.financials.unwrap();
    assert_eq!(financials.revenue, Some(478833999872.0));
    assert_eq!(financials.recommendation.as_deref(), Some("buy"));
}

#[tokio::test]
async fn reads_an_index_without_company_modules() {
    let page = quote_page(json!({
        "price": {"symbol": "^GSPC", "regularMarketPrice": {"raw": 7304.33}, "marketCap": {}}
    }));
    let (yahoo, _request) = serve("200 OK", "", &page).await;
    let stock = yahoo.stock("^GSPC").await.unwrap();
    assert_eq!(stock.price, 7304.33);
    assert_eq!(stock.market_cap, None);
    assert!(stock.profile.is_none() && stock.financials.is_none());
}

#[tokio::test]
async fn reads_a_fund() {
    let page = quote_page(json!({
        "price": {"symbol": "SPY", "quoteType": "ETF", "regularMarketPrice": {"raw": 727.2}},
        "assetProfile": {"longBusinessSummary": "Tracks an index.", "companyOfficers": []},
        "summaryDetail": {
            "totalAssets": {"raw": 783604776960_u64}, "navPrice": {"raw": 718.7}, "yield": {"raw": 0.0103}
        },
        "defaultKeyStatistics": {"fundInceptionDate": {"raw": 727660800}},
        "fundProfile": {
            "family": "State Street", "categoryName": "Large Blend", "legalType": null,
            "feesExpensesInvestment": {"annualReportExpenseRatio": {"raw": 0.000945}}
        },
        "topHoldings": {
            "stockPosition": {"raw": 0.9987}, "cashPosition": {"raw": 0.0013},
            "holdings": [
                {"symbol": "AAPL", "holdingName": "Apple Inc", "holdingPercent": {"raw": 0.08}},
                {"symbol": "", "holdingName": "Unlisted", "holdingPercent": {"raw": 0.01}}
            ],
            "bondHoldings": {"duration": {"raw": 3.96}, "maturity": {}},
            "bondRatings": [{"us_government": {"raw": 0.0}}],
            "sectorWeightings": [{"energy": {"raw": 0.04}}, {"technology": {"raw": 0.36}}]
        },
        "fundPerformance": {
            "trailingReturns": {"asOfDate": {"raw": 1797379200}, "oneYear": {"raw": 0.08}, "tenYear": {}},
            "annualTotalReturns": {"returns": [
                {"year": "2025", "annualValue": {"raw": 0.177}}, {"year": "1992", "annualValue": {}}
            ]}
        }
    }));
    let (yahoo, _request) = serve("200 OK", "", &page).await;
    let stock = yahoo.stock("SPY").await.unwrap();
    assert_eq!(
        stock.profile.unwrap().summary.as_deref(),
        Some("Tracks an index.")
    );
    assert!(stock.financials.is_none());

    let fund = stock.fund.unwrap();
    assert_eq!(fund.family.as_deref(), Some("State Street"));
    assert_eq!(fund.category.as_deref(), Some("Large Blend"));
    assert_eq!(fund.legal_type, None);
    assert_eq!(fund.inception_date, Some(date(1993, 1, 22)));
    assert_eq!(fund.expense_ratio, Some(0.000945));
    assert_eq!(fund.total_assets, Some(783604776960));
    assert_eq!(fund.nav, Some(718.7));
    assert_eq!(fund.distribution_yield, Some(0.0103));
    assert_eq!(fund.allocation.stocks, Some(0.9987));
    assert_eq!(fund.top_holdings.len(), 2);
    assert_eq!(fund.top_holdings[0].symbol.as_deref(), Some("AAPL"));
    assert_eq!(fund.top_holdings[0].weight, 0.08);
    assert_eq!(fund.top_holdings[1].symbol, None);
    assert_eq!(fund.sector_weights[0].name, "technology");
    assert_eq!(fund.sector_weights[1].weight, 0.04);
    assert_eq!(fund.bond_duration, Some(3.96));
    assert_eq!(fund.bond_maturity, None);
    let trailing = fund.trailing_returns.unwrap();
    assert_eq!(trailing.as_of, Some(date(2026, 12, 16)));
    assert_eq!(trailing.one_year, Some(0.08));
    assert_eq!(trailing.ten_years, None);
    assert_eq!(fund.annual_returns.len(), 1);
    assert_eq!(fund.annual_returns[0].year, 2025);
}

/// Yahoo labels Brazilian ETFs as stocks, with empty company modules and returns
/// that repeat the maximum for periods longer than the fund's life.
#[tokio::test]
async fn reads_a_young_fund_labelled_as_a_stock() {
    let page = quote_page(json!({
        "price": {"symbol": "AUPO11.SA", "quoteType": "EQUITY", "regularMarketPrice": {"raw": 113.93}},
        "financialData": {"maxAge": 86400, "currentPrice": {"raw": 113.93}, "recommendationKey": "none"},
        "quoteUnadjustedPerformanceOverview": {"performanceOverview": {
            "asOfDate": {"raw": 1797552000}, "sixMonthReturn": {"raw": 0.067},
            "oneYearTotalReturn": {"raw": 0.078}, "tenYearTotalReturn": {"raw": 0.078},
            "maxReturn": {"raw": 0.078}
        }}
    }));
    let (yahoo, _request) = serve("200 OK", "", &page).await;
    let stock = yahoo.stock("AUPO11.SA").await.unwrap();
    assert!(stock.fund.is_none() && stock.financials.is_none() && stock.profile.is_none());
    let returns = stock.returns.unwrap();
    assert_eq!(returns.as_of, Some(date(2026, 12, 18)));
    assert_eq!(returns.six_months, Some(0.067));
    assert_eq!(returns.one_year, None);
    assert_eq!(returns.ten_years, None);
    assert_eq!(returns.max, Some(0.078));
}

#[tokio::test]
async fn reads_history_with_events_oldest_first() {
    let page = history_page(
        r#"<tr><td>Aug 31, 2020</td><td>127.58</td><td>131.00</td><td>126.00</td><td>1,129.04</td><td>125.17</td><td>225,702,700</td></tr>
        <tr><td>Aug 31, 2020</td><td colspan="6"><span>4:1</span> Stock Splits TIP</td></tr>
        <tr><td>Aug 10, 2020</td><td>-</td><td>-</td><td>-</td><td>-</td><td>-</td><td>-</td></tr>
        <tr><td>Aug 7, 2020</td><td colspan="6"><span>0.205</span> Dividend TIP</td></tr>
        <tr><td>Jul 31, 2020</td><td>1</td><td>1</td><td>1</td><td>1</td><td>1</td><td>1</td></tr>"#,
    );
    let (yahoo, request) = serve("200 OK", "", &page).await;
    let history = yahoo
        .history_between("AAPL", date(2020, 8, 1), date(2020, 8, 31))
        .await
        .unwrap();

    // 2020-08-01 to 2020-09-01, both at midnight UTC.
    assert_eq!(
        request.await.unwrap(),
        "GET /quote/AAPL/history/?period1=1596240000&period2=1598918400 HTTP/1.1"
    );
    // July 31 is outside the range.
    assert_eq!(history.prices.len(), 2);
    assert_eq!(history.prices[0].date, date(2020, 8, 10));
    assert_eq!(history.prices[0].close, None);
    assert_eq!(history.prices[1].close, Some(1129.04));
    assert_eq!(history.prices[1].adj_close, Some(125.17));
    assert_eq!(history.prices[1].volume, Some(225702700));
    assert_eq!(history.dividends.len(), 1);
    assert_eq!(history.dividends[0].amount, 0.205);
    assert_eq!(history.splits.len(), 1);
    assert_eq!(history.splits[0].numerator, 4.0);
    assert_eq!(history.splits[0].denominator, 1.0);
}

#[tokio::test]
async fn history_without_trading_days_is_empty() {
    let page = r#"<div data-testid="history-table"><table><thead><tr><th>Date</th></tr></thead></table>
        <p>There are no  in the selected time period.</p></div>"#;
    let (yahoo, _request) = serve("200 OK", "", page).await;
    let weekend = yahoo.history_between("AAPL", date(2020, 8, 1), date(2020, 8, 2));
    assert_eq!(weekend.await.unwrap(), Default::default());
}

#[tokio::test]
async fn maps_http_errors() {
    let (yahoo, _r) = serve("404 Not Found", "", "").await;
    assert!(matches!(yahoo.stock("NOPE").await, Err(Error::NotFound(s)) if s == "NOPE"));

    let (yahoo, _r) = serve("429 Too Many Requests", "retry-after: 7\r\n", "").await;
    assert!(matches!(
        yahoo.stock("AAPL").await,
        Err(Error::RateLimited { retry_after: Some(wait) }) if wait == Duration::from_secs(7)
    ));

    let (yahoo, _r) = serve("503 Service Unavailable", "", "").await;
    assert!(matches!(yahoo.stock("AAPL").await, Err(Error::Status(503))));
}

#[tokio::test]
async fn fetches_many_in_order_within_the_limit() {
    let (yahoo, load) = serve_many().await;
    let yahoo = yahoo.with_max_concurrent(2);
    let symbols = ["A", "B", "NOPE", "C", "bad ticker", "D"];
    // Spawning checks that the future is `Send`.
    let results = tokio::spawn(async move { yahoo.stocks(&symbols).await })
        .await
        .unwrap();

    let summary: Vec<_> = results
        .iter()
        .map(|result| match result {
            Ok(stock) => stock.symbol.as_str(),
            Err(Error::NotFound(_)) => "not found",
            Err(Error::InvalidSymbol(_)) => "invalid",
            Err(_) => "other error",
        })
        .collect();
    assert_eq!(summary, ["A", "B", "not found", "C", "invalid", "D"]);
    assert_eq!(load.total.load(SeqCst), 5);
    assert_eq!(load.peak.load(SeqCst), 2);
}

fn two_months_ago() -> i64 {
    let today = Offset::UTC.to_datetime(Timestamp::now()).date();
    let date = today.saturating_sub(2.months());
    let midnight = date.to_datetime(jiff::civil::Time::midnight());
    Offset::UTC.to_timestamp(midnight).unwrap().as_second()
}

/// A dividend 13 months ago and two within the last 12.
fn dividends_page() -> String {
    let today = Offset::UTC.to_datetime(Timestamp::now()).date();
    let rows: String = [(1, 0.25), (11, 0.05), (13, 9.0)]
        .iter()
        .map(|(months, amount)| {
            let date = today.saturating_sub(months.months()).strftime("%b %d, %Y");
            format!("<tr><td>{date}</td><td><span>{amount}</span> Dividend TIP</td></tr>")
        })
        .collect();
    history_page(&rows)
}

#[tokio::test]
async fn adds_up_dividends_of_the_last_12_months() {
    let (yahoo, load) = serve_many().await;
    let plain = yahoo.stock("A").await.unwrap();
    assert_eq!(plain.trailing_dividend_yield, None);
    let dy = Indicator::find("DY").unwrap();
    assert!(plain.indicator(dy, Language::PtBr).is_none());

    let results = yahoo.stocks_with_dividends(&["A", "NOPE"]).await;
    assert!(matches!(results[1], Err(Error::NotFound(_))));
    let stock = results[0].as_ref().unwrap();
    // The price is 1.5.
    assert!((stock.trailing_dividend_rate.unwrap() - 0.3).abs() < 1e-9);
    assert!((stock.trailing_dividend_yield.unwrap() - 0.2).abs() < 1e-9);
    assert_eq!(stock.indicator(dy, Language::PtBr).unwrap().text, "20,00%");
    // 0.05 and 9.0 fall in the year of the earnings, which are 1.5 / 5.0.
    assert!((stock.trailing_payout_ratio.unwrap() - 9.05 / 0.3).abs() < 1e-9);
    assert_eq!(load.total.load(SeqCst), 4);
}

#[tokio::test]
async fn stops_asking_once_rate_limited() {
    let (yahoo, load) = serve_many().await;
    let results = yahoo
        .with_max_concurrent(1)
        .stocks(&["A", "LIMIT", "B", "C"])
        .await;
    assert!(results[0].is_ok());
    for result in &results[1..] {
        assert!(matches!(
            result,
            Err(Error::RateLimited { retry_after: Some(wait) }) if *wait == Duration::from_secs(7)
        ));
    }
    assert_eq!(load.total.load(SeqCst), 2);
}

#[tokio::test]
async fn reports_changed_pages() {
    for page in [
        "<html></html>".to_owned(),
        quote_page(json!({})),
        quote_page(json!({"price": {"symbol": "AAPL"}})),
    ] {
        let (yahoo, _r) = serve("200 OK", "", &page).await;
        assert!(matches!(yahoo.stock("AAPL").await, Err(Error::Parse(_))));
    }

    // Swapped columns must not be read as if nothing happened.
    let swapped = history_page("").replace("<th>Open", "<th>Volume");
    let (yahoo, _r) = serve("200 OK", "", &swapped).await;
    assert!(matches!(yahoo.history("AAPL").await, Err(Error::Parse(_))));
}

#[tokio::test]
async fn rejects_bad_input_without_a_request() {
    // Nothing listens here, so a request would fail with `Error::Http`.
    let yahoo = YahooFinance::new()
        .unwrap()
        .with_base_url("http://127.0.0.1:1".parse().unwrap());
    for symbol in ["", "  ", "..", "../news", "A B", "AAPL?x=1", "AAPL#"] {
        assert!(
            matches!(yahoo.stock(symbol).await, Err(Error::InvalidSymbol(_))),
            "{symbol:?}"
        );
    }
    let backwards = yahoo.history_between("AAPL", date(2020, 2, 1), date(2020, 1, 1));
    assert!(matches!(backwards.await, Err(Error::InvalidDateRange)));
}
