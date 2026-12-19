//! Checks against the real site: `cargo test --test live -- --ignored`

use jiff::civil::date;
use yahoo_finance_quotes::{Error, YahooFinance};

#[tokio::test]
#[ignore = "needs network"]
async fn companies() {
    let yahoo = YahooFinance::new().unwrap();
    for (symbol, currency) in [("AAPL", "USD"), ("BRK-B", "USD"), ("PETR4.SA", "BRL")] {
        let stock = yahoo.stock(symbol).await.unwrap();
        assert_eq!(stock.symbol, symbol);
        assert_eq!(stock.currency.as_deref(), Some(currency));
        assert!(stock.price > 0.0);
        assert!(stock.market_cap.is_some(), "{symbol} market cap");
        assert!(stock.trailing_pe.is_some(), "{symbol} P/E");
        assert!(stock.balance_sheet_date.is_some(), "{symbol} balance sheet");
        assert!(stock.profile.unwrap().sector.is_some(), "{symbol} sector");
        assert!(
            stock.financials.unwrap().revenue.is_some(),
            "{symbol} revenue"
        );
    }
}

#[tokio::test]
#[ignore = "needs network"]
async fn dividends_paid() {
    let yahoo = YahooFinance::new().unwrap();
    // Both pay every month, so a year without dividends means something broke.
    for result in yahoo
        .stocks_with_dividends(&["ITUB4.SA", "HGLG11.SA"])
        .await
    {
        let stock = result.unwrap();
        let paid = stock.trailing_dividend_yield.unwrap();
        assert!((0.005..0.5).contains(&paid), "{} {paid}", stock.symbol);
        if stock.symbol == "ITUB4.SA" {
            let payout = stock.trailing_payout_ratio.unwrap();
            assert!((0.05..3.0).contains(&payout), "payout {payout}");
        }
    }
}

#[tokio::test]
#[ignore = "needs network"]
async fn mixed_currencies() {
    let yahoo = YahooFinance::new().unwrap();
    // Priced in dollars, reports in euros.
    assert_eq!(yahoo.stock("ASML").await.unwrap().price_to_book, None);
    // Priced in pence, reports in pounds.
    let lloyds = yahoo.stock("LLOY.L").await.unwrap().price_to_book.unwrap();
    assert!((0.1..10.0).contains(&lloyds), "{lloyds}");
}

#[tokio::test]
#[ignore = "needs network"]
async fn other_instruments() {
    let yahoo = YahooFinance::new().unwrap();
    for (symbol, kind) in [
        ("SPY", "ETF"),
        ("^GSPC", "INDEX"),
        ("BTC-USD", "CRYPTOCURRENCY"),
    ] {
        let stock = yahoo.stock(symbol).await.unwrap();
        assert_eq!(stock.quote_type.as_deref(), Some(kind));
        assert!(stock.price > 0.0);
    }
}

#[tokio::test]
#[ignore = "needs network"]
async fn funds() {
    let yahoo = YahooFinance::new().unwrap();
    for symbol in ["SPY", "BND", "VFIAX"] {
        let fund = yahoo.stock(symbol).await.unwrap().fund.unwrap();
        assert!(fund.family.is_some(), "{symbol} family");
        assert!(fund.expense_ratio.is_some(), "{symbol} expense ratio");
        assert!(fund.total_assets.is_some(), "{symbol} assets");
        assert!(fund.inception_date.is_some(), "{symbol} inception");
        assert!(!fund.annual_returns.is_empty(), "{symbol} annual returns");
        assert!(fund.trailing_returns.unwrap().one_year.is_some());
        if symbol == "BND" {
            assert!(fund.bond_duration.is_some() && !fund.bond_ratings.is_empty());
        } else {
            assert_eq!(fund.top_holdings.len(), 10, "{symbol} holdings");
            assert_eq!(fund.sector_weights.len(), 11, "{symbol} sectors");
        }
    }

    // Yahoo has no fund details for Brazilian ETFs, but it does have returns.
    let bova = yahoo.stock("BOVA11.SA").await.unwrap();
    assert!(bova.returns.unwrap().one_year.is_some());
    assert!(bova.financials.is_none());
}

#[tokio::test]
#[ignore = "needs network"]
async fn history() {
    let yahoo = YahooFinance::new().unwrap();
    assert!(yahoo.history("AAPL").await.unwrap().prices.len() > 200);

    let range = yahoo
        .history_between("AAPL", date(2020, 8, 3), date(2020, 8, 31))
        .await
        .unwrap();
    assert_eq!(range.prices.len(), 21);
    assert_eq!(range.prices.first().unwrap().date, date(2020, 8, 3));
    assert_eq!(range.prices.last().unwrap().date, date(2020, 8, 31));
    assert_eq!(range.splits[0].numerator, 4.0);
    assert_eq!(range.dividends.len(), 1);

    // Long ranges must not be cut short.
    let decade = yahoo
        .history_between("AAPL", date(2010, 1, 1), date(2019, 12, 31))
        .await
        .unwrap();
    assert_eq!(decade.prices.len(), 2516);

    let weekend = yahoo
        .history_between("AAPL", date(2020, 8, 1), date(2020, 8, 2))
        .await
        .unwrap();
    assert!(weekend.prices.is_empty());
}

#[tokio::test]
#[ignore = "needs network"]
async fn unknown_ticker() {
    let result = YahooFinance::new().unwrap().stock("ZZZZNOPE").await;
    assert!(matches!(result, Err(Error::NotFound(_))), "{result:?}");
}
