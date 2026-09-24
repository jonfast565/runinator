mod app;
mod client;
mod commands;
mod discovery;
mod error;
mod pack_dev;
mod personal;
mod personal_environment;
mod personal_runtime;
mod service;
mod state;
mod types;

fn main() {
    service::CommandCenterService::new().run();
}
