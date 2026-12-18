#![doc = include_str!("../README.md")]

mod client;
mod error;
mod indicator;
mod model;
mod parse;

pub use client::YahooFinance;
/// The date library used in this crate's types, re-exported so versions always match.
pub use jiff;

pub use error::Error;
pub use indicator::{Indicator, IndicatorValue, Language, LocalizedIndicator};
pub use model::{
    Allocation, AnnualReturn, Dividend, Financials, Fund, History, Holding, PriceBar, Profile,
    Returns, Split, Stock, TrailingReturns, Weight,
};
