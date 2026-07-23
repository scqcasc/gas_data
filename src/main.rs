use clap::{Parser, ValueEnum};
use serde::Deserialize;

const LITRES_PER_US_GALLON: f64 = 3.785411784;

#[derive(ValueEnum, Clone, Debug, PartialEq)]
enum Direction {
    #[value(alias = "u2c")]
    UsdToCad,
    #[value(alias = "c2u")]
    CadToUsd,
}

#[derive(Parser, Debug)]
#[command(
    name = "gas_converter",
    about = "Converts fuel prices between USD/gal and CAD/L using direction-specific FX rates"
)]
struct Cli {
    /// Fuel price to convert
    #[arg(short, long)]
    price: f64,

    /// Optional manual exchange rate for the active direction.
    /// (e.g., 1.41 for USD->CAD, or 0.71 for CAD->USD)
    #[arg(short, long)]
    rate: Option<f64>,

    /// Conversion direction
    #[arg(short, long, value_enum, default_value_t = Direction::UsdToCad)]
    direction: Direction,
}

#[derive(Deserialize, Debug)]
struct ExchangeApiResponse {
    rates: std::collections::HashMap<String, f64>,
}

/// Fetches live exchange rate based on the base currency.
/// For UsdToCad, returns USD -> CAD rate (~1.41)
/// For CadToUsd, returns CAD -> USD rate (~0.71)
async fn fetch_rate_for_direction(
    direction: &Direction,
) -> Result<f64, Box<dyn std::error::Error>> {
    let base_currency = match direction {
        Direction::UsdToCad => "USD",
        Direction::CadToUsd => "CAD",
    };

    let target_currency = match direction {
        Direction::UsdToCad => "CAD",
        Direction::CadToUsd => "USD",
    };

    let url = format!("https://open.er-api.com/v6/latest/{}", base_currency);
    let response: ExchangeApiResponse = reqwest::get(&url).await?.json().await?;

    response
        .rates
        .get(target_currency)
        .copied()
        .ok_or_else(|| format!("Rate for {} missing from API response", target_currency).into())
}

/// Performs conversion using the rate relative to the starting currency.
fn convert_gas_price(price: f64, rate: f64, direction: &Direction) -> f64 {
    match direction {
        // rate is USD -> CAD (~1.41)
        Direction::UsdToCad => (price * rate) / LITRES_PER_US_GALLON,
        // rate is CAD -> USD (~0.71)
        Direction::CadToUsd => (price * rate) * LITRES_PER_US_GALLON,
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();

    let rate = match cli.rate {
        Some(custom_rate) => custom_rate,
        None => {
            println!("Fetching live FX rate for {:?}...", cli.direction);
            fetch_rate_for_direction(&cli.direction).await?
        }
    };

    let converted = convert_gas_price(cli.price, rate, &cli.direction);

    match cli.direction {
        Direction::UsdToCad => {
            println!(
                "\n${:.2} USD/gal  -->  ${:.3} CAD/L  (FX Rate: 1 USD = {:.4} CAD)",
                cli.price, converted, rate
            );
        }
        Direction::CadToUsd => {
            println!(
                "\n${:.3} CAD/L    -->  ${:.2} USD/gal  (FX Rate: 1 CAD = {:.4} USD)",
                cli.price, converted, rate
            );
        }
    }

    Ok(())
}
