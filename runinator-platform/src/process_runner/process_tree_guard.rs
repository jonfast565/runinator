use std::{
    io,
    process::{Child, Command},
};

/// Owns a package process and terminates its process group/job on every exit path.
pub struct ProcessTreeGuard {
    child: Child,
    #[cfg(windows)]
    job: super::windows_job::WindowsJob,
    terminated: bool,
    #[cfg(unix)]
    descendants: super::process_descendants::ProcessDescendants,
}

impl ProcessTreeGuard {
    pub fn spawn(command: &mut Command) -> io::Result<Self> {
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            command.process_group(0);
        }
        let child = command.spawn()?;
        #[cfg(windows)]
        let job = match super::windows_job::WindowsJob::assign(&child) {
            Ok(job) => job,
            Err(error) => {
                let mut child = child;
                let _ = child.kill();
                let _ = child.wait();
                return Err(error);
            }
        };
        #[cfg(unix)]
        let descendants = super::process_descendants::ProcessDescendants::start(child.id());
        Ok(Self {
            #[cfg(unix)]
            descendants,
            child,
            #[cfg(windows)]
            job,
            terminated: false,
        })
    }

    pub fn terminate(&mut self) {
        if self.terminated {
            return;
        }
        self.terminated = true;
        #[cfg(unix)]
        self.descendants.terminate();
        #[cfg(windows)]
        self.job.terminate();
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl std::ops::Deref for ProcessTreeGuard {
    type Target = Child;
    fn deref(&self) -> &Child {
        &self.child
    }
}
impl std::ops::DerefMut for ProcessTreeGuard {
    fn deref_mut(&mut self) -> &mut Child {
        &mut self.child
    }
}
impl Drop for ProcessTreeGuard {
    fn drop(&mut self) {
        self.terminate();
    }
}

#[cfg(test)]
#[path = "process_tree_guard_tests.rs"]
mod tests;
