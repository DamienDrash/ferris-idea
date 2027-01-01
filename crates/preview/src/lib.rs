//! What the preview beside the code shows (`SPEC-0394`), without any interface code: JSON as tree
//! and table, CSV, pictures, SVG and Markdown. Nothing in a file runs, nothing outside the project
//! is read and nothing is fetched.

pub mod csv;
pub mod json;
pub mod json_table;
pub mod kind;
pub mod markdown;
pub mod picture;
mod shown;
pub mod svg;
mod svg_cost;

pub use shown::shown;
