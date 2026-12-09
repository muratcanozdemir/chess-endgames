use clap::Parser;
use endgames_pipeline::{pgn, Builder, Options, Syzygy};
use std::io::{BufRead, BufReader};
use std::path::PathBuf;

/// Build endgame class shards from PGN games and Syzygy WDL tables.
#[derive(Parser)]
#[command(version, about)]
struct Cli {
    /// PGN file, or `-` for stdin (e.g. `zstdcat broadcasts.pgn.zst | endgames-pipeline ... --pgn -`).
    #[arg(long, default_value = "-")]
    pgn: String,
    /// Directory with Syzygy `.rtbw` tables; repeat for several (e.g. 3-4-5-wdl and 6-wdl).
    #[arg(long, required = true)]
    tb: Vec<PathBuf>,
    /// Output directory (writes `manifest.json` and `shards/`).
    #[arg(long, default_value = "data")]
    out: PathBuf,
    /// Take the first position with at most this many pieces.
    #[arg(long, default_value_t = 6)]
    max_pieces: u32,
    /// Both players must be rated at least this high.
    #[arg(long, default_value_t = 0)]
    min_elo: u32,
    /// Attribution label recorded in the manifest (defaults to the PGN path).
    #[arg(long)]
    source: Option<String>,
    /// PGN file of hand-picked historic games (repeatable). They go into `library.json`, are
    /// never counted in the class statistics, and any game that cannot be used is reported.
    #[arg(long)]
    library: Vec<PathBuf>,
    /// Keep only games that carry `[%clk]` annotations.
    #[arg(long)]
    require_clock: bool,
}

fn main() -> std::io::Result<()> {
    let cli = Cli::parse();
    let oracle = Syzygy::open(&cli.tb)?;
    let input: Box<dyn BufRead> = if cli.pgn == "-" {
        Box::new(BufReader::new(std::io::stdin().lock()))
    } else {
        Box::new(BufReader::new(std::fs::File::open(&cli.pgn)?))
    };
    let opt = Options {
        max_pieces: cli.max_pieces,
        min_elo: cli.min_elo,
        require_clock: cli.require_clock,
    };
    let mut b = Builder::default();
    for (i, g) in pgn::read_games(input).enumerate() {
        b.add(&g, &oracle, &opt);
        if (i + 1) % 50_000 == 0 {
            eprintln!("{} games, {} kept", i + 1, b.stats.kept);
        }
    }
    for path in &cli.library {
        let mut kept = 0;
        for g in pgn::read_games(BufReader::new(std::fs::File::open(path)?)) {
            match b.add_library(&g, &oracle, cli.max_pieces) {
                Ok(()) => kept += 1,
                Err(why) => eprintln!(
                    "library: skipped {} - {} ({}, {}): {why}",
                    g.white, g.black, g.date, g.event
                ),
            }
        }
        eprintln!("library: {kept} games from {}", path.display());
    }
    let source = cli.source.clone().unwrap_or_else(|| cli.pgn.clone());
    let mut sources = vec![source];
    if !b.library().is_empty() {
        sources.push(
            "historic games: World Championship files from PGN Mentor (see historic/README.md)"
                .to_string(),
        );
    }
    b.write(&cli.out, &sources, cli.max_pieces)?;
    eprintln!("{:#?}", b.stats);
    Ok(())
}
