#[derive(Clone, Copy, clap::ValueEnum)]
pub(super) enum LocalTopology {
    Standalone,
    Supervisor,
}
