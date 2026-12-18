//! Indicators in Brazilian Portuguese, all of them or only the ones asked for:
//!
//! `cargo run --example indicadores -- HGLG11.SA`
//! `cargo run --example indicadores -- PETR4.SA P/L P/VP DY`

use yahoo_finance_quotes::{Indicator, Language, YahooFinance};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let ticker = args.next().ok_or("informe um ticker")?;
    let names: Vec<String> = args.collect();

    let stock = YahooFinance::new()?.stock_with_dividends(&ticker).await?;
    if names.is_empty() {
        for item in stock.indicators(Language::PtBr) {
            println!("{:<34}{}", item.name, item.text);
        }
    }
    for name in names {
        match Indicator::find(&name) {
            None => println!("{name}: indicador desconhecido"),
            Some(indicator) => match stock.indicator(indicator, Language::PtBr) {
                Some(item) => println!("{}: {}\n  {}", item.name, item.text, item.description),
                None => println!("{name}: sem dados no Yahoo"),
            },
        }
    }
    Ok(())
}
