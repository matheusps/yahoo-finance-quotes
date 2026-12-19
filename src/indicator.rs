//! Indicators by the names investors use in each language.

use jiff::civil::Date;
use serde::{Deserialize, Serialize};

use crate::Stock;

/// A language for indicator names, descriptions and values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[non_exhaustive]
pub enum Language {
    /// Brazilian Portuguese, with the names used in the Brazilian market, such as P/L and P/VP.
    #[serde(rename = "pt-BR")]
    PtBr,
}

/// One indicator of a [`Stock`], named and formatted for a [`Language`].
///
/// Serialized to JSON, it can be handed to a language model as is:
///
/// ```
/// # use yahoo_finance_quotes::{Indicator, Language, Stock};
/// # let stock: Stock = serde_json::from_str(r#"{"symbol": "X", "price": 1, "trailing_pe": 3.6948}"#)?;
/// let pl = stock.indicator(Indicator::TrailingPe, Language::PtBr).unwrap();
/// assert_eq!(
///     serde_json::to_value(pl)?,
///     serde_json::json!({
///         "indicator": "trailing_pe",
///         "name": "P/L",
///         "text": "3,69",
///         "value": 3.6948,
///         "description": "Preço dividido pelo lucro por ação dos últimos 12 meses. Depende da data do último balanço."
///     })
/// );
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Serialize)]
#[non_exhaustive]
pub struct LocalizedIndicator {
    /// Which indicator it is.
    pub indicator: Indicator,
    /// Its usual name, e.g. `P/L`.
    pub name: &'static str,
    /// The value as text, with its unit, e.g. `9,89%`, `R$ 40,68` or `31/12/2023`.
    pub text: String,
    /// The value as found in [`Stock`]: percentages are fractions.
    pub value: IndicatorValue,
    /// What it means, with any difference from how the local market calculates it.
    pub description: &'static str,
}

/// The raw value of an indicator. In JSON it is just the number or the date.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(untagged)]
#[non_exhaustive]
pub enum IndicatorValue {
    /// A price, amount, multiple or fraction.
    Number(f64),
    /// A count, such as a number of shares.
    Integer(u64),
    /// A date.
    Date(Date),
}

/// What an indicator measures, which decides how its value is written.
enum Reading<'a> {
    /// An amount and its currency.
    Money(f64, Option<&'a str>),
    /// A fraction, written as a percentage.
    Percent(f64),
    Ratio(f64),
    Count(u64),
    Date(Date),
}

/// Declares [`Indicator`] from one table, so that each one has all its parts.
macro_rules! indicators {
    ($($variant:ident $path:literal |$stock:ident| $read:expr, {
        pt_br: $name:literal, $description:literal, [$($alias:literal),*]
    })*) => {
        /// An indicator that has a name of its own in each [`Language`].
        ///
        /// Each stands for the [`Stock`] field in its description, which is also how it is
        /// written in JSON.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[non_exhaustive]
        pub enum Indicator {
            $(#[doc = concat!("`", $path, "`: ", $name, " in Brazil.")]
            #[serde(rename = $path)]
            $variant,)*
        }

        impl Indicator {
            /// Every indicator, with the most used ones first.
            pub const ALL: &[Self] = &[$(Self::$variant),*];

            /// The field it reads, e.g. `trailing_pe` or `fund.expense_ratio`.
            pub fn field(self) -> &'static str {
                match self { $(Self::$variant => $path,)* }
            }

            /// Its usual name, e.g. `P/L`.
            pub fn name(self, language: Language) -> &'static str {
                match language {
                    Language::PtBr => match self { $(Self::$variant => $name,)* },
                }
            }

            /// What it means, with any difference from how the local market calculates it.
            pub fn description(self, language: Language) -> &'static str {
                match language {
                    Language::PtBr => match self { $(Self::$variant => $description,)* },
                }
            }

            /// Other names [`find`](Self::find) accepts.
            fn aliases(self) -> &'static [&'static str] {
                match self { $(Self::$variant => &[$($alias),*],)* }
            }

            fn read(self, stock: &Stock) -> Option<Reading<'_>> {
                match self {
                    $(Self::$variant => { let $stock = stock; $read })*
                }
            }
        }
    };
}

impl Indicator {
    /// Finds an indicator by any of its names: the usual one, a common variation or the
    /// field. Case, accents, spaces and punctuation do not matter.
    ///
    /// "Dividend Yield" finds the one paid over the last 12 months, as Brazilians use it; only
    /// the exact field name `dividend_yield` finds Yahoo's projection.
    ///
    /// ```
    /// use yahoo_finance_quotes::Indicator;
    ///
    /// assert_eq!(Indicator::find("P/VP"), Some(Indicator::PriceToBook));
    /// assert_eq!(Indicator::find("preço sobre lucro"), Some(Indicator::TrailingPe));
    /// assert_eq!(Indicator::find("dy"), Some(Indicator::TrailingDividendYield));
    /// assert_eq!(Indicator::find("trailing_pe"), Some(Indicator::TrailingPe));
    /// assert_eq!(Indicator::find("vacância"), None);
    /// ```
    pub fn find(name: &str) -> Option<Self> {
        let find = |matches: &dyn Fn(Self) -> bool| {
            Self::ALL
                .iter()
                .copied()
                .find(|indicator| matches(*indicator))
        };
        let wanted = normalize(name);
        // The exact field goes first because `dividend_yield` is Yahoo's projection, while
        // "Dividend Yield" in Brazil is what was paid.
        find(&|indicator| indicator.field() == name)
            .or_else(|| find(&|indicator| indicator.has_name(&wanted)))
            .or_else(|| find(&|indicator| normalize(indicator.field()) == wanted))
    }

    /// Whether a name other than the field, once normalized, is `wanted`.
    fn has_name(self, wanted: &str) -> bool {
        normalize(self.name(Language::PtBr)) == wanted
            || self
                .aliases()
                .iter()
                .any(|alias| normalize(alias) == wanted)
    }
}

impl Stock {
    /// One indicator, named and formatted for `language`; `None` when there is no value.
    ///
    /// For the dividend yield (DY) and payout of a stock, get it with
    /// [`stock_with_dividends`](crate::YahooFinance::stock_with_dividends).
    pub fn indicator(
        &self,
        indicator: Indicator,
        language: Language,
    ) -> Option<LocalizedIndicator> {
        let reading = indicator.read(self)?;
        Some(LocalizedIndicator {
            indicator,
            name: indicator.name(language),
            text: match language {
                Language::PtBr => pt_br::text(&reading),
            },
            value: match reading {
                Reading::Money(number, _) | Reading::Percent(number) | Reading::Ratio(number) => {
                    IndicatorValue::Number(number)
                }
                Reading::Count(count) => IndicatorValue::Integer(count),
                Reading::Date(date) => IndicatorValue::Date(date),
            },
            description: indicator.description(language),
        })
    }

    /// Every indicator Yahoo has a value for, in the order of [`Indicator::ALL`].
    pub fn indicators(&self, language: Language) -> Vec<LocalizedIndicator> {
        Indicator::ALL
            .iter()
            .filter_map(|indicator| self.indicator(*indicator, language))
            .collect()
    }

    /// An amount in the currency of the price.
    fn money(&self, amount: Option<f64>) -> Option<Reading<'_>> {
        Some(Reading::Money(amount?, self.currency.as_deref()))
    }

    /// An amount in pounds when the price is in pence.
    fn main_money(&self, amount: Option<f64>) -> Option<Reading<'_>> {
        Some(Reading::Money(amount?, self.main_currency().0))
    }

    /// An amount from the company's statements, which have their own currency.
    fn reported(&self, amount: impl Fn(&crate::Financials) -> Option<f64>) -> Option<Reading<'_>> {
        let financials = self.financials.as_ref()?;
        Some(Reading::Money(
            amount(financials)?,
            financials.currency.as_deref(),
        ))
    }
}

/// Lowercase letters and digits only, without accents.
fn normalize(name: &str) -> String {
    name.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' => 'a',
            'é' | 'ê' => 'e',
            'í' => 'i',
            'ó' | 'ô' | 'õ' => 'o',
            'ú' | 'ü' => 'u',
            'ç' => 'c',
            _ => c,
        })
        .filter(|c| c.is_ascii_alphanumeric())
        .collect()
}

mod pt_br {
    use super::Reading;

    pub(super) fn text(reading: &Reading) -> String {
        match *reading {
            Reading::Money(amount, currency) => money(amount, currency),
            Reading::Percent(fraction) => format!("{}%", number(fraction * 100.0, 2)),
            Reading::Ratio(ratio) => number(ratio, 2),
            Reading::Count(count) => group(&count.to_string()),
            Reading::Date(date) => {
                format!("{:02}/{:02}/{:04}", date.day(), date.month(), date.year())
            }
        }
    }

    fn money(amount: f64, currency: Option<&str>) -> String {
        let size = amount.abs();
        let (divisor, singular, plural) = match size {
            1e12.. => (1e12, " trilhão", " trilhões"),
            1e9.. => (1e9, " bilhão", " bilhões"),
            1e6.. => (1e6, " milhão", " milhões"),
            _ => (1.0, "", ""),
        };
        let scale = if size / divisor < 2.0 {
            singular
        } else {
            plural
        };
        // Small coins would otherwise show as 0,00.
        let decimals = if size > 0.0 && size < 0.1 { 6 } else { 2 };
        let digits = number(size / divisor, decimals);
        let sign = if amount < 0.0 { "-" } else { "" };
        match currency {
            Some("BRL") => format!("{sign}R$ {digits}{scale}"),
            Some("USD") => format!("{sign}US$ {digits}{scale}"),
            Some("EUR") => format!("{sign}€ {digits}{scale}"),
            Some(code) => format!("{sign}{digits}{scale} {code}"),
            None => format!("{sign}{digits}{scale}"),
        }
    }

    /// `1234.5` as `1.234,50`.
    fn number(value: f64, decimals: usize) -> String {
        let digits = format!("{:.decimals$}", value.abs());
        let is_zero = digits.chars().all(|c| matches!(c, '0' | '.'));
        let sign = if value < 0.0 && !is_zero { "-" } else { "" };
        match digits.split_once('.') {
            Some((whole, fraction)) => format!("{sign}{},{fraction}", group(whole)),
            None => format!("{sign}{}", group(&digits)),
        }
    }

    /// Puts a dot between each three digits.
    fn group(digits: &str) -> String {
        let mut grouped = String::new();
        for (index, digit) in digits.chars().enumerate() {
            if index > 0 && (digits.len() - index).is_multiple_of(3) {
                grouped.push('.');
            }
            grouped.push(digit);
        }
        grouped
    }
}

indicators! {
    Price "price" |s| s.money(Some(s.price)), {
        pt_br: "Cotação", "Último preço do pregão regular. Pode ter atraso.",
        ["preço", "preço atual", "cotação atual", "valor da ação", "valor da cota"]
    }
    ChangePercent "change_percent" |s| Some(Reading::Percent(s.change_percent?)), {
        pt_br: "Variação do dia", "Variação do preço em relação ao fechamento anterior.",
        ["variação", "variação diária", "oscilação", "oscilação do dia"]
    }
    TrailingPe "trailing_pe" |s| Some(Reading::Ratio(s.trailing_pe?)), {
        pt_br: "P/L", "Preço dividido pelo lucro por ação dos últimos 12 meses. Depende da data do último balanço.",
        ["preço/lucro", "preço sobre lucro", "índice preço/lucro", "múltiplo de lucro"]
    }
    PriceToBook "price_to_book" |s| Some(Reading::Ratio(s.price_to_book?)), {
        pt_br: "P/VP", "Preço dividido pelo valor patrimonial por ação ou cota. Depende da data do último balanço, que em FIIs pode ser de anos atrás.",
        ["P/VPA", "preço/valor patrimonial", "preço sobre valor patrimonial"]
    }
    TrailingDividendYield "trailing_dividend_yield" |s| {
        let fund = s.fund.as_ref().and_then(|fund| fund.distribution_yield);
        Some(Reading::Percent(s.trailing_dividend_yield.or(fund)?))
    }, {
        pt_br: "Dividend Yield", "Dividendos pagos nos últimos 12 meses sobre o preço atual. Pode mudar muito de um dia para o outro, quando um pagamento grande completa um ano e sai da conta.",
        ["DY", "yield", "DY 12 meses", "rendimento de dividendos", "retorno em dividendos"]
    }
    TrailingDividendRate "trailing_dividend_rate" |s| s.money(s.trailing_dividend_rate), {
        pt_br: "Dividendos em 12 meses", "Dividendos por ação ou cota pagos nos últimos 12 meses.",
        ["dividendo por ação", "dividendo por cota", "dividendos por ação", "dividendos por cota", "dividendos pagos", "DPA"]
    }
    DividendYield "dividend_yield" |s| Some(Reading::Percent(s.dividend_yield?)), {
        pt_br: "Dividend Yield projetado", "Projeção do Yahoo para o próximo ano. Costuma ignorar dividendos e JCP extraordinários e ficar muito abaixo do real em ações brasileiras; prefira o Dividend Yield de 12 meses.",
        ["DY projetado", "yield projetado"]
    }
    DividendRate "dividend_rate" |s| s.main_money(s.dividend_rate), {
        pt_br: "Dividendo anual projetado", "Projeção do Yahoo por ação ou cota para o próximo ano. Costuma ignorar dividendos e JCP extraordinários.",
        ["dividendo projetado"]
    }
    TrailingPayoutRatio "trailing_payout_ratio" |s| Some(Reading::Percent(s.trailing_payout_ratio?)), {
        pt_br: "Payout", "Parte do lucro paga em dividendos e JCP nos 12 meses até o último balanço. Acima de 100%, a empresa pagou mais do que lucrou.",
        ["payout ratio", "índice de payout", "percentual do lucro distribuído"]
    }
    PayoutRatio "payout_ratio" |s| Some(Reading::Percent(s.payout_ratio?)), {
        pt_br: "Payout do Yahoo", "Payout calculado pelo Yahoo, que pode estar bem errado; prefira o Payout.",
        ["payout segundo o Yahoo"]
    }
    ExDividendDate "ex_dividend_date" |s| Some(Reading::Date(s.ex_dividend_date?)), {
        pt_br: "Data ex-dividendos", "Quem compra a partir desta data não recebe o dividendo. A data com é o pregão anterior.",
        ["data ex", "data ex-dividendo"]
    }
    TrailingEps "trailing_eps" |s| s.main_money(s.trailing_eps), {
        pt_br: "LPA", "Lucro por ação dos últimos 12 meses. Depende da data do último balanço.",
        ["lucro por ação", "lucro por cota"]
    }
    BookValue "book_value" |s| s.main_money(s.book_value), {
        pt_br: "VPA", "Valor patrimonial por ação ou cota. Depende da data do último balanço, que em FIIs pode ser de anos atrás.",
        ["valor patrimonial por ação", "valor patrimonial por cota", "VP por cota"]
    }
    BalanceSheetDate "balance_sheet_date" |s| Some(Reading::Date(s.balance_sheet_date?)), {
        pt_br: "Data do último balanço", "Fim do último trimestre com balanço no Yahoo. Se for antiga, desconfie de P/L, P/VP, LPA, VPA, ROE e margens.",
        ["último balanço", "data do balanço", "data-base do balanço"]
    }
    MarketCap "market_cap" |s| s.main_money(s.market_cap.map(|cap| cap as f64)), {
        pt_br: "Valor de mercado", "Valor total da empresa ou do fundo na bolsa, somando todas as classes de ações.",
        ["capitalização de mercado", "market cap", "capitalização"]
    }
    EnterpriseValue "enterprise_value" |s| s.main_money(s.enterprise_value), {
        pt_br: "Valor da firma", "Valor de mercado mais dívida, menos caixa.",
        ["EV", "valor da empresa"]
    }
    SharesOutstanding "shares_outstanding" |s| Some(Reading::Count(s.shares_outstanding?)), {
        pt_br: "Número de ações", "Ações ou cotas emitidas. Em empresas com ON e PN, pode contar só a classe consultada.",
        ["ações emitidas", "total de ações", "número de cotas", "cotas emitidas", "quantidade de ações"]
    }
    ReturnOnEquity "financials.return_on_equity" |s| Some(Reading::Percent(s.financials.as_ref()?.return_on_equity?)), {
        pt_br: "ROE", "Retorno sobre o patrimônio líquido. Depende da data do último balanço.",
        ["retorno sobre patrimônio", "retorno sobre o patrimônio", "retorno sobre o patrimônio líquido"]
    }
    ReturnOnAssets "financials.return_on_assets" |s| Some(Reading::Percent(s.financials.as_ref()?.return_on_assets?)), {
        pt_br: "ROA", "Retorno sobre os ativos. Depende da data do último balanço.",
        ["retorno sobre ativos", "retorno sobre os ativos"]
    }
    GrossMargin "financials.gross_margin" |s| Some(Reading::Percent(s.financials.as_ref()?.gross_margin?)), {
        pt_br: "Margem bruta", "Lucro bruto sobre a receita.", []
    }
    OperatingMargin "financials.operating_margin" |s| Some(Reading::Percent(s.financials.as_ref()?.operating_margin?)), {
        pt_br: "Margem operacional", "Lucro operacional sobre a receita. Parecida com a margem EBIT.", ["margem EBIT"]
    }
    ProfitMargin "financials.profit_margin" |s| Some(Reading::Percent(s.financials.as_ref()?.profit_margin?)), {
        pt_br: "Margem líquida", "Lucro líquido sobre a receita.", ["margem de lucro"]
    }
    CurrentRatio "financials.current_ratio" |s| Some(Reading::Ratio(s.financials.as_ref()?.current_ratio?)), {
        pt_br: "Liquidez corrente", "Ativo circulante dividido pelo passivo circulante. Não é a liquidez de negociação.",
        ["índice de liquidez corrente"]
    }
    Revenue "financials.revenue" |s| s.reported(|f| f.revenue), {
        pt_br: "Receita", "Receita dos últimos 12 meses.",
        ["receita líquida", "faturamento", "vendas"]
    }
    GrossProfit "financials.gross_profit" |s| s.reported(|f| f.gross_profit), {
        pt_br: "Lucro bruto", "Lucro bruto dos últimos 12 meses.", []
    }
    Ebitda "financials.ebitda" |s| s.reported(|f| f.ebitda), {
        pt_br: "EBITDA", "Lucro antes de juros, impostos, depreciação e amortização dos últimos 12 meses.", ["LAJIDA"]
    }
    TotalCash "financials.total_cash" |s| s.reported(|f| f.total_cash), {
        pt_br: "Caixa", "Caixa e aplicações de curto prazo.",
        ["disponibilidades", "caixa total", "caixa e equivalentes"]
    }
    TotalDebt "financials.total_debt" |s| s.reported(|f| f.total_debt), {
        pt_br: "Dívida bruta", "Dívida total, sem descontar o caixa.",
        ["dívida total", "endividamento bruto"]
    }
    FreeCashFlow "financials.free_cash_flow" |s| s.reported(|f| f.free_cash_flow), {
        pt_br: "Fluxo de caixa livre", "Fluxo de caixa livre dos últimos 12 meses.", ["FCL"]
    }
    OperatingCashFlow "financials.operating_cash_flow" |s| s.reported(|f| f.operating_cash_flow), {
        pt_br: "Fluxo de caixa operacional", "Fluxo de caixa das operações dos últimos 12 meses.", ["FCO", "caixa operacional"]
    }
    RevenueGrowth "financials.revenue_growth" |s| Some(Reading::Percent(s.financials.as_ref()?.revenue_growth?)), {
        pt_br: "Crescimento da receita", "Receita do último trimestre contra a do mesmo trimestre do ano anterior.",
        ["crescimento de receita"]
    }
    EarningsGrowth "financials.earnings_growth" |s| Some(Reading::Percent(s.financials.as_ref()?.earnings_growth?)), {
        pt_br: "Crescimento do lucro", "Lucro do último trimestre contra o do mesmo trimestre do ano anterior.",
        ["crescimento dos lucros", "crescimento de lucro"]
    }
    ForwardPe "forward_pe" |s| Some(Reading::Ratio(s.forward_pe?)), {
        pt_br: "P/L projetado", "Preço dividido pelo lucro por ação que os analistas esperam.",
        ["P/L futuro", "P/L estimado"]
    }
    ForwardEps "forward_eps" |s| s.main_money(s.forward_eps), {
        pt_br: "LPA projetado", "Lucro por ação que os analistas esperam.", ["LPA futuro", "LPA estimado"]
    }
    PegRatio "peg_ratio" |s| Some(Reading::Ratio(s.peg_ratio?)), {
        pt_br: "PEG Ratio", "P/L dividido pelo crescimento esperado do lucro.", ["PEG"]
    }
    Beta "beta" |s| Some(Reading::Ratio(s.beta?)), {
        pt_br: "Beta", "Volatilidade em relação ao mercado; 1 acompanha o mercado.", ["índice beta"]
    }
    PreviousClose "previous_close" |s| s.money(s.previous_close), {
        pt_br: "Fechamento anterior", "Preço de fechamento do pregão anterior.", ["último fechamento"]
    }
    Open "open" |s| s.money(s.open), {
        pt_br: "Abertura", "Primeiro preço do pregão.", ["preço de abertura"]
    }
    DayLow "day_low" |s| s.money(s.day_low), {
        pt_br: "Mínima do dia", "Menor preço do pregão.", ["mínima", "mínimo do dia"]
    }
    DayHigh "day_high" |s| s.money(s.day_high), {
        pt_br: "Máxima do dia", "Maior preço do pregão.", ["máxima", "máximo do dia"]
    }
    FiftyTwoWeekLow "fifty_two_week_low" |s| s.money(s.fifty_two_week_low), {
        pt_br: "Mínima em 52 semanas", "Menor preço das últimas 52 semanas.",
        ["mínima 52 semanas", "mínima de 52 semanas", "mínima em 12 meses"]
    }
    FiftyTwoWeekHigh "fifty_two_week_high" |s| s.money(s.fifty_two_week_high), {
        pt_br: "Máxima em 52 semanas", "Maior preço das últimas 52 semanas.",
        ["máxima 52 semanas", "máxima de 52 semanas", "máxima em 12 meses"]
    }
    FiftyDayAverage "fifty_day_average" |s| s.money(s.fifty_day_average), {
        pt_br: "Média móvel de 50 dias", "Preço médio de fechamento dos últimos 50 pregões.", ["média de 50 dias", "MM50"]
    }
    TwoHundredDayAverage "two_hundred_day_average" |s| s.money(s.two_hundred_day_average), {
        pt_br: "Média móvel de 200 dias", "Preço médio de fechamento dos últimos 200 pregões.", ["média de 200 dias", "MM200"]
    }
    Volume "volume" |s| Some(Reading::Count(s.volume?)), {
        pt_br: "Volume", "Quantidade de ações ou cotas negociadas no dia, não o valor em dinheiro.",
        ["volume do dia", "volume negociado"]
    }
    AverageVolume "average_volume" |s| Some(Reading::Count(s.average_volume?)), {
        pt_br: "Volume médio", "Quantidade média negociada por dia em três meses, não o valor em dinheiro.",
        ["volume médio diário"]
    }
    MonthReturn "returns.one_month" |s| Some(Reading::Percent(s.returns.as_ref()?.one_month?)), {
        pt_br: "Valorização em 1 mês", "Variação do preço em um mês, sem dividendos.",
        ["valorização no mês", "rentabilidade em 1 mês"]
    }
    YearToDateReturn "returns.year_to_date" |s| Some(Reading::Percent(s.returns.as_ref()?.year_to_date?)), {
        pt_br: "Valorização no ano", "Variação do preço desde o começo do ano, sem dividendos.",
        ["rentabilidade no ano"]
    }
    YearReturn "returns.one_year" |s| Some(Reading::Percent(s.returns.as_ref()?.one_year?)), {
        pt_br: "Valorização em 12 meses", "Variação do preço em 12 meses, sem dividendos.",
        ["rentabilidade em 12 meses", "valorização em 1 ano", "rentabilidade em 1 ano"]
    }
    EarningsDate "earnings_date" |s| Some(Reading::Date(s.earnings_date?)), {
        pt_br: "Próxima divulgação de resultados", "Data do próximo resultado, que pode ser estimada.",
        ["data do resultado", "próximo resultado", "próximo balanço"]
    }
    TargetMeanPrice "financials.target_mean_price" |s| s.money(s.financials.as_ref()?.target_mean_price), {
        pt_br: "Preço-alvo médio", "Média dos preços-alvo dos analistas.", ["preço-alvo", "preço alvo dos analistas"]
    }
    ExpenseRatio "fund.expense_ratio" |s| Some(Reading::Percent(s.fund.as_ref()?.expense_ratio?)), {
        pt_br: "Taxa de despesas", "Custo anual total do fundo. Inclui a taxa de administração e outras despesas.",
        ["taxa de administração", "taxa do fundo", "taxa total"]
    }
    TotalAssets "fund.total_assets" |s| s.money(s.fund.as_ref()?.total_assets.map(|assets| assets as f64)), {
        pt_br: "Patrimônio do fundo", "Total de recursos do fundo.",
        ["patrimônio líquido do fundo"]
    }
    Nav "fund.nav" |s| s.money(s.fund.as_ref()?.nav), {
        pt_br: "Cota patrimonial", "Patrimônio do fundo dividido pelo número de cotas. Em FIIs, use o VPA.",
        ["NAV", "valor da cota patrimonial"]
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    #[test]
    fn no_name_means_two_indicators() {
        let mut seen: HashMap<String, Indicator> = HashMap::new();
        for &indicator in Indicator::ALL {
            assert_eq!(Indicator::find(indicator.field()), Some(indicator));
            let name = indicator.name(Language::PtBr);
            for name in [name].iter().chain(indicator.aliases()) {
                let first = *seen.entry(normalize(name)).or_insert(indicator);
                assert_eq!(first, indicator, "{name:?} is ambiguous");
                assert_eq!(Indicator::find(name), Some(indicator));
            }
        }
    }

    #[test]
    fn dividend_yield_in_portuguese_is_what_was_paid() {
        for name in ["Dividend Yield", "dividend yield", "DY", "dy"] {
            assert_eq!(
                Indicator::find(name),
                Some(Indicator::TrailingDividendYield),
                "{name}"
            );
        }
        assert_eq!(
            Indicator::find("dividend_yield"),
            Some(Indicator::DividendYield)
        );
    }

    #[test]
    fn writes_values_the_brazilian_way() {
        let text = |reading| pt_br::text(&reading);
        assert_eq!(text(Reading::Percent(0.098900005)), "9,89%");
        assert_eq!(text(Reading::Percent(-0.00001)), "0,00%");
        assert_eq!(text(Reading::Percent(-0.0733)), "-7,33%");
        assert_eq!(text(Reading::Ratio(1234.5)), "1.234,50");
        assert_eq!(text(Reading::Count(0)), "0");
        assert_eq!(text(Reading::Count(95186)), "95.186");
        assert_eq!(text(Reading::Count(14532182000)), "14.532.182.000");
        assert_eq!(text(Reading::Money(40.68, Some("BRL"))), "R$ 40,68");
        assert_eq!(text(Reading::Money(45736.87, Some("USD"))), "US$ 45.736,87");
        assert_eq!(
            text(Reading::Money(555830607872.0, Some("BRL"))),
            "R$ 555,83 bilhões"
        );
        assert_eq!(text(Reading::Money(1.5e6, Some("EUR"))), "€ 1,50 milhão");
        assert_eq!(
            text(Reading::Money(-25428000.0, Some("BRL"))),
            "-R$ 25,43 milhões"
        );
        assert_eq!(text(Reading::Money(812.5, Some("GBp"))), "812,50 GBp");
        assert_eq!(text(Reading::Money(0.0000123, Some("USD"))), "US$ 0,000012");
        assert_eq!(text(Reading::Money(2.0, None)), "2,00");
        let date = jiff::civil::date(2023, 12, 31);
        assert_eq!(text(Reading::Date(date)), "31/12/2023");
    }
}
