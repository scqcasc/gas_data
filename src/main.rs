use clap::{Parser, ValueEnum};

const LITRES_PER_US_GALLON: f64 = 3.785411784;

#[derive(ValueEnum, Clone, Debug, PartialEq)]
enum Direction {
    /// USD per gallon to CAD per litre
    UsdToCad,
    /// CAD per litre to USD per gallon
    CadToUsd,
}

#[derive(Parser, Debug)]
#[command(
    name = "gas_converter",
    author = "Sean Quaint",
    version,
    about = "Converts fuel prices between USD/gal and CAD/L"
)]
struct Cli {
    /// Fuel price to convert
    #[arg(short, long)]
    price: f64,

    /// Exchange rate (1 USD in CAD, e.g., 1.38)
    #[arg(short, long, default_value_t = 1.38)]
    rate: f64,

    /// Conversion direction
    #[arg(short, long, value_enum, default_value_t = Direction::UsdToCad)]
    direction: Direction,
}

fn convert_gas_price(price: f64, usd_to_cad_rate: f64, direction: &Direction) -> f64 {
    match direction {
        Direction::UsdToCad => (price * usd_to_cad_rate) / LITRES_PER_US_GALLON,
        Direction::CadToUsd => (price * LITRES_PER_US_GALLON) / usd_to_cad_rate,
    }
}

fn main() {
    let cli = Cli::parse();

    let converted = convert_gas_price(cli.price, cli.rate, &cli.direction);

    match cli.direction {
        Direction::UsdToCad => {
            println!(
                "${:.2} USD/gal @ {:.4} FX = ${:.3} CAD/L",
                cli.price, cli.rate, converted
            );
        }
        Direction::CadToUsd => {
            println!(
                "${:.3} CAD/L @ {:.4} FX = ${:.2} USD/gal",
                cli.price, cli.rate, converted
            );
        }
    }
}
