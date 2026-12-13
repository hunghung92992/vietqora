use clap::{Parser, Subcommand};

mod ascii;
mod astm;
mod hl7;

#[derive(Debug, Parser)]
#[command(name = "vietqora-lis-sim", about = "VIETQORA LIS frame simulator")]
struct Cli {
    #[command(subcommand)]
    format: Format,
    #[arg(long, global = true)]
    with_pii: bool,
    #[arg(long, global = true)]
    malformed: bool,
}

#[derive(Debug, Subcommand)]
enum Format {
    Hl7,
    Astm,
    Ascii,
}

fn main() {
    let cli = Cli::parse();
    let frame = match cli.format {
        Format::Hl7 => hl7::message(cli.with_pii, cli.malformed),
        Format::Astm => astm::message(cli.with_pii, cli.malformed),
        Format::Ascii => ascii::message(cli.malformed),
    };
    print!("{frame}");
}
