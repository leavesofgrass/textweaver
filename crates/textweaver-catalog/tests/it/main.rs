//! The integration tests of `textweaver-catalog`, as one test program.
//!
//! Add a new integration test as a module in this folder, never as a new
//! file directly in `tests/`. The pages they read are in `tests/data`,
//! written for these tests (see its README).

mod hostile;
mod rows;
mod secret;
mod servers;

use textweaver_catalog::{CatalogError, Context, Page, SecretPrefix, parse_page};

/// Reads a test page fetched from `address`, with no secret prefix.
pub(crate) fn read(bytes: &[u8], address: &str) -> Result<Page, CatalogError> {
    let context = Context::new(address, None).expect("a test address");
    parse_page(bytes, &context, None)
}

/// Reads a test page of a server with a secret prefix.
pub(crate) fn read_secret(
    bytes: &[u8],
    address: &str,
    secret: &SecretPrefix,
) -> Result<Page, CatalogError> {
    let context = Context::new(address, Some(secret)).expect("a test address");
    parse_page(bytes, &context, None)
}
