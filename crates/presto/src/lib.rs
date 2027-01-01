//! Presto: a fast, Maestro-compatible end-to-end test runner for mobile apps.

pub mod adb_wire;
pub mod agent;
pub mod args;
pub mod chrome;
pub mod cleanup;
pub mod android;
pub mod android_device;
pub mod bidi;
pub mod bounded;
pub mod classic;
pub mod firefox;
pub mod flow;
pub mod glyph;
pub mod image_util;
pub mod ios;
pub mod js;
pub mod latency;
pub mod mcp;
pub mod phases;
pub mod ports;
pub mod recognize;
pub mod screen;
pub mod report;
pub mod runner;
pub mod secure;
pub mod safari;
pub mod select;
pub mod sort;
pub mod session;
pub mod testing;
pub mod update;
pub mod web;
pub mod websocket;
#[cfg(windows)]
pub mod winstd;
pub mod workspace;
pub mod yaml;
pub mod crash;
pub mod device;
pub mod embedded;
pub mod envfile;
#[cfg(test)]
mod scripted;
