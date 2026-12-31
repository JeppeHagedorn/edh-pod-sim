//! The engine as a library: the command line (main.rs) and the web page (web.rs, as WebAssembly) sit on top.
pub mod db;
pub mod game;
pub mod pilot;
pub mod second;
pub mod human;
pub mod web;
/// Cards against Forge (tools/forge_check).
#[cfg(not(target_arch = "wasm32"))]
pub mod trial;
/// Whether each card switches on what it needs.
#[cfg(not(target_arch = "wasm32"))]
pub mod alone;
/// The stack of a thread that plays games: a long chain of triggers (Hapatra, Sephiroth, Wort and Kastral, seed 6041003) needs more than the usual 2 MB.
pub const STACK: usize = 16 << 20;
#[cfg(test)]
mod tests;
