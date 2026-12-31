//! The ShapePilot drawing model: page settings ([`page`]), drawing frames and drawing properties
//! ([`frames`]) and shapes with their geometry and undo history ([`shapes`]). No user interface:
//! the egui interface, file formats, Visio/draw.io import and the MCP server build on this.

pub mod cad;
pub mod card;
pub mod label;
pub mod rack;
pub mod vecpic;
pub mod dim;
pub mod doc;
pub mod drawio;
pub mod emf;
pub mod form;
pub mod formula;
pub mod link;
pub mod localtime;
pub mod frames;
pub mod glue;
pub mod head;
pub mod media;
pub mod ops;
pub mod page;
pub mod iface;
pub mod plan;
pub mod solid;
pub mod pattern;
#[cfg(any(test, feature = "builtin-stencils"))]
pub mod norm;
#[cfg(any(test, feature = "builtin-stencils"))]
pub mod pictos;
pub mod wired;
pub mod rich;
pub mod sheet;
pub mod route;
pub mod certs;
pub mod secure;
pub mod shapes;
pub mod stencil;
#[cfg(any(test, feature = "builtin-stencils"))]
pub mod builtin;
pub mod style;
pub mod table;
pub mod versions;
pub mod visio;
pub mod visio_out;
