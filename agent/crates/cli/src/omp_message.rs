//! The transcript entry an OMP worker turn stores for each raw message. It
//! stays readable in builds without the worker, so older chats still load.

#[allow(
    dead_code,
    reason = "the CLI binary without the worker has no desktop transcript"
)]
pub(crate) const RAW_OMP_MESSAGE: &str = "omp_message";
