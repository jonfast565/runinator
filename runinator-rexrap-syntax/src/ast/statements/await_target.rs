/// A durable join target. A workflow target selects runs by workflow/correlation; a task target
/// joins the exact detached subflow run carried by a prior `task[T]` binding.
#[derive(Debug, Clone, PartialEq)]
pub enum AwaitTarget {
    Workflow(String),
    Task(String),
}
