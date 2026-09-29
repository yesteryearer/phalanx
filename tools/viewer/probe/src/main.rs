//! Scratch: times Diogenes' decisions at a budget, from the start and a few moves in, to size a match.
//!
//! Usage: probe <simulations> <decisions>
use std::time::Instant;

use phalanx_ai::{Diogenes, Player};
use phalanx_core::Ruleset;
use phalanx_search::Settings;

fn main() {
    let mut args = std::env::args().skip(1);
    let simulations: u32 = args.next().and_then(|a| a.parse().ok()).unwrap_or(1_000_000);
    let decisions: usize = args.next().and_then(|a| a.parse().ok()).unwrap_or(3);
    let rules = Ruleset::default();
    let mut dio = Diogenes::new(rules.clone(), 7, Settings { simulations, ..Settings::default() });
    let mut s = rules.initial();
    for d in 0..decisions {
        let began = Instant::now();
        let action = dio.choose_action(&s).expect("an action");
        let took = began.elapsed().as_secs_f64();
        println!("decision {d}: {} in {took:.2} s, {:.0} simulations a second", rules.show(&action), f64::from(simulations) / took);
        let combat = rules.apply_action(&s, action).expect("legal");
        let none = phalanx_core::Assignment::new();
        let a = dio.choose_assignment(&combat, phalanx_core::Side::Athens);
        let b = dio.choose_assignment(&combat, phalanx_core::Side::Sparta);
        let _ = none;
        s = rules.resolve_combat(&combat, &a, &b).expect("legal picks").0;
    }
}
