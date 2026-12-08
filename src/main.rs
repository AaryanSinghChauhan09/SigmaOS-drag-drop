#![forbid(unsafe_code)]
// SPDX-License-Identifier: GPL-3.0-or-later
//! sigmaos-dnd — drag-and-drop payload CLI.
//!
//! Usage:
//!   sigmaos-dnd parse <uri-list-file>   # parse uri-list
//!   sigmaos-dnd encode <path>...        # path → uri-list
//!   sigmaos-dnd targets <file>          # parse TARGETS
//!   sigmaos-dnd negotiate <src> <tgt>   # pick common MIME
//!   sigmaos-dnd missing <uri-list-file> # non-existent paths

use drag_drop as lib;
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("usage: sigmaos-dnd <parse|encode|targets|negotiate|missing> ...");
        return ExitCode::from(2);
    }
    match args[1].as_str() {
        "parse" => {
            if args.len() < 3 {
                return ExitCode::from(2);
            }
            let t = std::fs::read_to_string(&args[2]).unwrap_or_default();
            for p in lib::parse_uri_list(&t) {
                println!("{}", p.display());
            }
            ExitCode::SUCCESS
        }
        "encode" => {
            let paths: Vec<PathBuf> = args[2..].iter().map(PathBuf::from).collect();
            print!("{}", lib::to_uri_list(&paths));
            ExitCode::SUCCESS
        }
        "targets" => {
            if args.len() < 3 {
                return ExitCode::from(2);
            }
            let t = std::fs::read_to_string(&args[2]).unwrap_or_default();
            let tg = lib::parse_targets(&t);
            for ty in &tg.types {
                println!("{ty}");
            }
            ExitCode::SUCCESS
        }
        "negotiate" => {
            if args.len() < 4 {
                return ExitCode::from(2);
            }
            let src = args[2].split(',').map(str::to_string).collect::<Vec<_>>();
            let tgt = args[3].split(',').map(str::to_string).collect::<Vec<_>>();
            match lib::negotiate(&src, &tgt) {
                Some(t) => {
                    println!("{t}");
                    ExitCode::SUCCESS
                }
                None => {
                    eprintln!("no common type");
                    ExitCode::FAILURE
                }
            }
        }
        "missing" => {
            if args.len() < 3 {
                return ExitCode::from(2);
            }
            let t = std::fs::read_to_string(&args[2]).unwrap_or_default();
            let paths = lib::parse_uri_list(&t);
            let missing = lib::missing(&paths);
            for p in &missing {
                println!("{}", p.display());
            }
            println!("# {}/{} missing", missing.len(), paths.len());
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("usage: sigmaos-dnd <parse|encode|targets|negotiate|missing> ...");
            ExitCode::from(2)
        }
    }
}
