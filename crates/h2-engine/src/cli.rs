use clap::{Args, Subcommand};

#[derive(Subcommand, Debug)]
pub enum H2Commands {
    /// Запуск регионального скрининга
    Scan(ScanArgs),
}

#[derive(Args, Debug)]
pub struct ScanArgs {
    #[arg(long, allow_negative_numbers = true)]
    pub lon: f64,
    #[arg(long, allow_negative_numbers = true)]
    pub lat: f64,
}

pub async fn handle(cmd: H2Commands) -> anyhow::Result<()> {
    match cmd {
        H2Commands::Scan(args) => {
            tracing::info!(
                "Запуск H2-сканера по координатам: {}, {}",
                args.lat,
                args.lon
            );
            Ok(())
        }
    }
}
