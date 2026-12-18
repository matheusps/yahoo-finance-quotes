//! `cargo run --example quote -- AAPL PETR4.SA`

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let yahoo = yahoo_finance_quotes::YahooFinance::new()?;
    let symbols: Vec<String> = std::env::args().skip(1).collect();
    for (symbol, result) in symbols.iter().zip(yahoo.stocks(&symbols).await) {
        let stock = match result {
            Ok(stock) => stock,
            Err(error) => {
                eprintln!("{symbol}: {error}");
                continue;
            }
        };
        println!(
            "{} ({})",
            stock.name.as_deref().unwrap_or("?"),
            stock.symbol
        );
        println!(
            "  price      {:.2} {}",
            stock.price,
            stock.currency.as_deref().unwrap_or("")
        );
        if let Some(change) = stock.change_percent {
            println!("  change     {:+.2}%", change * 100.0);
        }
        if let Some(cap) = stock.market_cap {
            println!("  market cap {cap}");
        }
        if let Some(pe) = stock.trailing_pe {
            println!("  P/E        {pe:.2}");
        }
        if let Some(date) = stock.balance_sheet_date {
            println!("  statements {date}");
        }
        if let Some(returns) = &stock.returns {
            for (label, value) in [
                ("1 month", returns.one_month),
                ("YTD", returns.year_to_date),
                ("1 year", returns.one_year),
                ("all time", returns.max),
            ] {
                if let Some(value) = value {
                    println!("  {label:<11}{:+.2}%", value * 100.0);
                }
            }
        }
        if let Some(fund) = &stock.fund {
            if let Some(category) = &fund.category {
                println!("  category   {category}");
            }
            if let Some(ratio) = fund.expense_ratio {
                println!("  expenses   {:.2}%", ratio * 100.0);
            }
            if let Some(assets) = fund.total_assets {
                println!("  assets     {assets}");
            }
            for holding in fund.top_holdings.iter().take(5) {
                println!(
                    "  {:>6.2}%    {}",
                    holding.weight * 100.0,
                    holding.name.as_deref().unwrap_or("?")
                );
            }
        }
        if let Some(sector) = stock.profile.and_then(|p| p.sector) {
            println!("  sector     {sector}");
        }
    }
    Ok(())
}
