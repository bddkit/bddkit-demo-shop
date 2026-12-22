use std::process::ExitCode;

use migration::{Migrator, MigratorTrait};
use sea_orm::Database;
use shop::config::{self, RewrapConfig, ServeConfig};

type Result = std::result::Result<(), Box<dyn std::error::Error>>;

const USAGE: &str = "usage: shop serve | shop migrate [--seed] | shop pii rewrap";

#[tokio::main]
async fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = match args[..] {
        ["serve"] => serve().await,
        ["migrate"] => migrate(false).await,
        ["migrate", "--seed"] => migrate(true).await,
        ["pii", "rewrap"] => rewrap().await,
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("shop: {error}");
            ExitCode::FAILURE
        }
    }
}

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

async fn serve() -> Result {
    let config = ServeConfig::read(&env)?;
    let app = shop::app(&config).await?;
    let listener = tokio::net::TcpListener::bind(config.listen).await?;
    println!("listening on {}", listener.local_addr()?);
    axum::serve(listener, app).await?;
    Ok(())
}

async fn migrate(seed: bool) -> Result {
    let db = Database::connect(config::database_url(&env)?).await?;
    Migrator::up(&db, None).await?;
    println!("migrations applied");
    if seed {
        let products = shop::seed::load(&db).await?;
        println!("{products} products seeded");
    }
    Ok(())
}

async fn rewrap() -> Result {
    let updated = shop::pii::rewrap(&RewrapConfig::read(&env)?).await?;
    println!("rewrapped rows: {updated}");
    Ok(())
}
