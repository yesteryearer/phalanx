//! The Phalanx authority for the browser (spec 6.5; design-m2-m3 section 3): a game session behind a
//! message API. Requests arrive as numbers and notation; replies and events leave as JSON text, so the
//! crate needs no serialisation library.
#![deny(missing_docs)]
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::todo,
    clippy::unimplemented,
    clippy::unreachable
)]

mod authority;
mod json;
mod protocol;

use wasm_bindgen::prelude::wasm_bindgen;

pub use authority::{Authority, Out, Refusal};

/// The authority as JavaScript sees it: each method answers one request with one JSON text, the
/// reply and then the events (see [`Out::json`]).
#[wasm_bindgen]
#[derive(Debug, Default)]
pub struct Phalanx(Authority);

#[wasm_bindgen]
impl Phalanx {
    /// An authority with no game yet.
    #[wasm_bindgen(constructor)]
    pub fn new() -> Phalanx {
        Phalanx::default()
    }

    /// See [`Authority::new_game`].
    #[wasm_bindgen(js_name = newGame)]
    pub fn new_game(&mut self, date: String, position: Option<String>) -> String {
        self.0.new_game(date, position).json()
    }

    /// See [`Authority::new_computer_game`].
    #[wasm_bindgen(js_name = newComputerGame)]
    pub fn new_computer_game(
        &mut self,
        date: String,
        human: &str,
        seed: f64,
        simulations: u32,
        position: Option<String>,
    ) -> String {
        self.0.new_computer_game(date, human, seed, simulations, position).json()
    }

    /// See [`Authority::next_wake`].
    #[wasm_bindgen(js_name = nextWake)]
    pub fn next_wake(&self) -> f64 {
        self.0.next_wake()
    }

    /// See [`Authority::wake`].
    pub fn wake(&mut self) -> String {
        self.0.wake().json()
    }

    /// See [`Authority::legal_actions`].
    #[wasm_bindgen(js_name = legalActions)]
    pub fn legal_actions(&self, node: Option<u32>) -> String {
        self.0.legal_actions(node).json()
    }

    /// See [`Authority::preview`].
    pub fn preview(&self, action: &str, node: Option<u32>) -> String {
        self.0.preview(action, node).json()
    }

    /// See [`Authority::position`].
    pub fn position(&self, node: u32) -> String {
        self.0.position(node).json()
    }

    /// See [`Authority::explore`].
    pub fn explore(&mut self, node: u32, action: &str, athens: &[u32], sparta: &[u32]) -> String {
        self.0.explore(node, action, athens, sparta).json()
    }

    /// See [`Authority::submit_action`].
    #[wasm_bindgen(js_name = submitAction)]
    pub fn submit_action(&mut self, action: &str) -> String {
        self.0.submit_action(action).json()
    }

    /// See [`Authority::submit_assignment`].
    #[wasm_bindgen(js_name = submitAssignment)]
    pub fn submit_assignment(&mut self, side: &str, pairs: &[u32]) -> String {
        self.0.submit_assignment(side, pairs).json()
    }

    /// See [`Authority::presentation_done`].
    #[wasm_bindgen(js_name = presentationDone)]
    pub fn presentation_done(&mut self) -> String {
        self.0.presentation_done().json()
    }

    /// See [`Authority::undo`].
    pub fn undo(&mut self) -> String {
        self.0.undo().json()
    }

    /// See [`Authority::export_record`].
    #[wasm_bindgen(js_name = exportRecord)]
    pub fn export_record(&self) -> String {
        self.0.export_record().json()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DATE: &str = "2026-09-26";
    const Q39: &str = "A M 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg5N4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3";

    #[test]
    fn each_export_answers_with_the_authoritys_json() {
        let (mut js, mut rust) = (Phalanx::new(), Authority::default());
        assert_eq!(js.legal_actions(None), rust.legal_actions(None).json(), "no game yet");
        assert_eq!(
            js.new_game(DATE.into(), Some(Q39.into())),
            rust.new_game(DATE.into(), Some(Q39.into())).json()
        );
        assert_eq!(js.legal_actions(None), rust.legal_actions(None).json());
        assert_eq!(js.preview("g5-g6:NW", None), rust.preview("g5-g6:NW", None).json());
        assert_eq!(js.submit_action("g5-g6:NW"), rust.submit_action("g5-g6:NW").json());
        assert_eq!(js.presentation_done(), rust.presentation_done().json());
        assert_eq!(js.submit_assignment("A", &[5, 9]), rust.submit_assignment("A", &[5, 9]).json());
        assert_eq!(js.submit_assignment("S", &[6, 4]), rust.submit_assignment("S", &[6, 4]).json());
        assert_eq!(js.export_record(), rust.export_record().json());
        assert_eq!(js.position(1), rust.position(1).json());
        assert_eq!(js.legal_actions(Some(0)), rust.legal_actions(Some(0)).json());
        assert_eq!(js.preview("g5-h6:N", Some(0)), rust.preview("g5-h6:N", Some(0)).json());
        assert_eq!(js.explore(0, "g5-h6:N", &[], &[]), rust.explore(0, "g5-h6:N", &[], &[]).json());
        assert_eq!(js.undo(), rust.undo().json());
        assert_eq!(js.new_game(DATE.into(), None), rust.new_game(DATE.into(), None).json());
        assert!(
            js.export_record().starts_with(r#"{"ok":"[Game \"Phalanx\"]\n"#),
            "{}",
            js.export_record()
        );
        assert_eq!(
            js.new_computer_game(DATE.into(), "S", 5.0, 30, None),
            rust.new_computer_game(DATE.into(), "S", 5.0, 30, None).json()
        );
        assert_eq!(js.next_wake().to_bits(), rust.next_wake().to_bits());
        assert_eq!(js.wake(), rust.wake().json());
        assert!(js.next_wake().is_nan(), "the computer has moved");
    }
}
