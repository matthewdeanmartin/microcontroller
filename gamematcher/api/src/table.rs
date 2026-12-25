//! The tables of `state`: `miniframework::table` over our stored records.
pub use miniframework::table::*;

miniframework::table_rows!(
    crate::messages::StoredAccount,
    crate::messages::StoredGame,
    crate::messages::StoredPlan,
    crate::messages::StoredProvider
);
