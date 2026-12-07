//! SigmaOS-tools-snowflake — warehouse routing & cost CLI.
//!
//! Commands:
//!   route --wh name:SIZE:load [--wh ...] --queries N
//!        simulate N queries routed to least-loaded warehouse
//!   cost <SIZE> <seconds>   credit estimate via
//!                           estimate_query_cost_credits()
//!   sizes                   list warehouse sizes + credits/hour

use std::process::ExitCode;
use SigmaOS_tools_snowflake::{SnowflakeRouter, SnowflakeWarehouse, WarehouseSize};

fn parse_size(s: &str) -> Result<WarehouseSize, String> {
    match s.to_ascii_lowercase().as_str() {
        "xsmall" | "xs" => Ok(WarehouseSize::XSmall),
        "small" | "sm" => Ok(WarehouseSize::Small),
        "medium" | "md" => Ok(WarehouseSize::Medium),
        "large" | "lg" => Ok(WarehouseSize::Large),
        "xlarge" | "xl" => Ok(WarehouseSize::XLarge),
        _ => Err(format!("unknown size: {s}")),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!(
            "usage: snowflake route --wh n:SIZE:load ... --queries N | cost SIZE SECONDS | sizes"
        );
        return ExitCode::from(2);
    }
    match args[0].as_str() {
        "sizes" => {
            for (n, s) in [
                ("XSmall", WarehouseSize::XSmall),
                ("Small", WarehouseSize::Small),
                ("Medium", WarehouseSize::Medium),
                ("Large", WarehouseSize::Large),
                ("XLarge", WarehouseSize::XLarge),
            ] {
                println!("{n}: {} credits/hour", s.credits_per_hour());
            }
            ExitCode::SUCCESS
        }
        "cost" => {
            let (Some(sz), Some(sec)) = (args.get(1), args.get(2)) else {
                eprintln!("usage: snowflake cost <SIZE> <seconds>");
                return ExitCode::from(2);
            };
            let (Ok(size), Ok(seconds)) = (parse_size(sz), sec.parse::<f64>()) else {
                eprintln!("bad args");
                return ExitCode::from(2);
            };
            println!(
                "size={:?} seconds={seconds} credits={:.4}",
                size,
                SnowflakeRouter::estimate_query_cost_credits(size, seconds)
            );
            ExitCode::SUCCESS
        }
        "route" => {
            let mut router = SnowflakeRouter::new();
            let mut queries = 1usize;
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--wh" => {
                        let Some(spec) = args.get(i + 1) else {
                            eprintln!("--wh needs name:SIZE:load");
                            return ExitCode::from(2);
                        };
                        let parts: Vec<&str> = spec.split(':').collect();
                        if parts.len() != 3 {
                            eprintln!("bad --wh spec: {spec}");
                            return ExitCode::from(2);
                        }
                        match (parse_size(parts[1]), parts[2].parse::<usize>()) {
                            (Ok(size), Ok(load)) => router.add_warehouse(SnowflakeWarehouse {
                                name: parts[0].to_string(),
                                size,
                                active_queries: load,
                            }),
                            _ => {
                                eprintln!("bad --wh spec: {spec}");
                                return ExitCode::from(2);
                            }
                        }
                        i += 1;
                    }
                    "--queries" => {
                        if let Some(n) = args.get(i + 1).and_then(|s| s.parse().ok()) {
                            queries = n;
                        }
                        i += 1;
                    }
                    other => {
                        eprintln!("unexpected arg: {other}");
                        return ExitCode::from(2);
                    }
                }
                i += 1;
            }
            if router.warehouses.is_empty() {
                eprintln!("route needs at least one --wh");
                return ExitCode::from(2);
            }
            for _ in 0..queries {
                match router.route_query() {
                    Some(wh) => {
                        wh.active_queries += 1;
                        println!("routed -> {} (load={})", wh.name, wh.active_queries);
                    }
                    None => {
                        eprintln!("no warehouse available");
                        return ExitCode::FAILURE;
                    }
                }
            }
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("unknown command: {}", args[0]);
            ExitCode::from(2)
        }
    }
}
