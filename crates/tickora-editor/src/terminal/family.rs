use alacritty_terminal::tty::Pty;

#[cfg(windows)]
pub struct Family(win32job::Job);

#[cfg(windows)]
impl Family {
    pub fn of(pty: &Pty) -> Option<Family> {
        let mut limits = win32job::ExtendedLimitInfo::new();
        limits.limit_kill_on_job_close();
        let job = win32job::Job::create_with_limit_info(&limits).ok()?;
        let shell = pty.child_watcher().raw_handle() as isize;
        job.assign_process(shell).ok()?;
        Some(Family(job))
    }

    pub fn all(&self) -> Vec<u32> {
        let all = self.0.query_process_id_list().unwrap_or_default();
        all.into_iter().map(|id| id as u32).collect()
    }

    pub fn end(self) -> bool {
        drop(self.0);
        true
    }
}

#[cfg(not(windows))]
pub struct Family(u32);

#[cfg(not(windows))]
impl Family {
    pub fn of(pty: &Pty) -> Option<Family> {
        Some(Family(pty.child().id()))
    }

    pub fn all(&self) -> Vec<u32> {
        let mut all = vec![self.0];
        let mut next = 0;
        while let Some(parent) = all.get(next) {
            let children = format!("/proc/{parent}/task/{parent}/children");
            let children = std::fs::read_to_string(children).unwrap_or_default();
            all.extend(
                children
                    .split_whitespace()
                    .filter_map(|id| id.parse::<u32>().ok()),
            );
            next += 1;
        }
        all
    }

    pub fn end(self) -> bool {
        false
    }
}
