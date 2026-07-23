use clap::{Parser, ValueEnum};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const LITRES_PER_US_GALLON: f64 = 3.785411784;
const CACHE_TTL: Duration = Duration::from_secs(24 * 60 * 60); // 24 hours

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
    about = "Converts fuel prices between USD/gal and CAD/L with cached FX rates"
)]
struct Cli {
    /// Fuel price to convert
    #[arg(short, long)]
    price: f64,

    /// Optional manual exchange rate override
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

/// JSON format stored in ~/.local/gas-data
#[derive(Serialize, Deserialize, Debug)]
struct RateCache {
    usd_to_cad_rate: f64,
    fetched_at_epoch_secs: u64,
}

/// Resolves ~/.local/gas-data/fx_cache.json
///
fn get_cache_path() -> Result<PathBuf, Box<dyn std::error::Error>> {
    let home_dir = dirs::home_dir().ok_or("Could not locate home directory")?;
    let cache_dir = home_dir.join(".local").join("gas-data");

    // Ensure ~/.local/gas-data directory exists
    if !cache_dir.exists() {
        fs::create_dir_all(&cache_dir)?;
    }

    Ok(cache_dir.join("fx_cache.json"))
}

/// Reads valid cache if present and under 24 hours old
fn load_valid_cache(cache_path: &PathBuf) -> Option<f64> {
    let content = fs::read_to_string(cache_path).ok()?;
    let cache: RateCache = serde_json::from_str(&content).ok()?;

    let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs();

    if now.saturating_sub(cache.fetched_at_epoch_secs) < CACHE_TTL.as_secs() {
        Some(cache.usd_to_cad_rate)
    } else {
        None // Stale cache
    }
}

/// Saves fresh FX rate to ~/.local/gas-data/fx_cache.json
fn save_cache(
    cache_path: &PathBuf,
    usd_to_cad_rate: f64,
) -> Result<(), Box<dyn std::error::Error>> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();

    let cache = RateCache {
        usd_to_cad_rate,
        fetched_at_epoch_secs: now,
    };

    let json = serde_json::to_string_pretty(&cache)?;
    fs::write(cache_path, json)?;
    Ok(())
}

/// Fetches fresh USD -> CAD rate from API
async fn fetch_live_usd_to_cad() -> Result<f64, Box<dyn std::error::Error>> {
    let url = "https://open.er-api.com/v6/latest/USD";
    let response: ExchangeApiResponse = reqwest::get(url).await?.json().await?;

    response
        .rates
        .get("CAD")
        .copied()
        .ok_or_else(|| "CAD rate missing from API response".into())
}

/// Retrieves exchange rate: Custom CLI override > Local Cache (<24h) > Live API Fetch
async fn get_exchange_rate(
    cli_rate: Option<f64>,
) -> Result<(f64, &'static str), Box<dyn std::error::Error>> {
    if let Some(rate) = cli_rate {
        return Ok((rate, "manual CLI flag"));
    }

    let cache_path = get_cache_path()?;

    if let Some(cached_rate) = load_valid_cache(&cache_path) {
        return Ok((cached_rate, "cached file (~/.local/gas-data)"));
    }

    println!("Cache missing or older than 24h. Fetching live rate...");
    let live_rate = fetch_live_usd_to_cad().await?;

    if let Err(e) = save_cache(&cache_path, live_rate) {
        eprintln!("Warning: Failed to write FX cache: {}", e);
    }

    Ok((live_rate, "live API"))
}

fn convert_gas_price(price: f64, usd_to_cad_rate: f64, direction: &Direction) -> f64 {
    match direction {
        Direction::UsdToCad => (price * usd_to_cad_rate) / LITRES_PER_US_GALLON,
        Direction::CadToUsd => (price / usd_to_cad_rate) * LITRES_PER_US_GALLON,
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();

    let (usd_to_cad_rate, source) = get_exchange_rate(cli.rate).await?;

    let converted = convert_gas_price(cli.price, usd_to_cad_rate, &cli.direction);

    match cli.direction {
        Direction::UsdToCad => {
            println!(
                "\n${:.2} USD/gal  -->  ${:.3} CAD/L  (1 USD = {:.4} CAD from {})",
                cli.price, converted, usd_to_cad_rate, source
            );
        }
        Direction::CadToUsd => {
            let cad_to_usd_rate = 1.0 / usd_to_cad_rate;
            println!(
                "\n${:.3} CAD/L    -->  ${:.2} USD/gal  (1 CAD = {:.4} USD from {})",
                cli.price, converted, cad_to_usd_rate, source
            );
        }
    }

    Ok(())
}
