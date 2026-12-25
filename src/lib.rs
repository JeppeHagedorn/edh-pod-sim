//! The engine as a library: the command line (main.rs) and the web page (web.rs, as WebAssembly) sit on top.
pub mod db;
pub mod game;
pub mod pilot;
pub mod second;
pub mod human;
pub mod web;
#[cfg(test)]
mod tests;
