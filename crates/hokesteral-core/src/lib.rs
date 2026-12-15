//! HoKesteral Kern: Domäne, Persistenz (SQLite) und PDF-Dokumente. Keine UI-Abhängigkeiten.

pub mod billing;
mod comm;
mod db;
mod events;
mod exports;
mod owners;
mod finance;
mod groups;
mod masterdata;
mod model;
pub mod people;
pub mod reportlib;
pub mod texts;
mod users;
pub mod zip;
pub mod pdf;

pub use billing::{address_block, net_of, PostingInput};
pub use db::{Db, Error, Result, SCHEMA_VERSION};
pub use finance::random_code;
pub use reportlib::{Period, Table, REPORTS};
pub use people::{guests_csv, parse_birth, GuestFilter};
pub use model::*;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests2;
