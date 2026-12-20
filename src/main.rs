//! Stub entry point: loads the embedded configuration and exits.

use appgroup_rs::config::ConfigBundle;

fn main() {
    if let Err(err) = ConfigBundle::load_embedded() {
        eprintln!("{err}");
        std::process::exit(1);
    }
}
