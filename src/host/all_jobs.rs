use super::{Host, HostError, Job, Jobs, LIST_PAGES, Next, PAGE, listed};

impl Host {
    /// The jobs of a run with each page of them, because a matrix can have more than one page.
    pub(crate) fn all_jobs(
        &self,
        repo: &str,
        run: u64,
        attempt: u32,
    ) -> Result<Vec<Job>, HostError> {
        let path =
            format!("/repos/{repo}/actions/runs/{run}/attempts/{attempt}/jobs?per_page={PAGE}");
        let (first, mut next): (Jobs, Next) = self.page(&path)?;
        let (total, mut all) = (first.total_count, first.jobs);
        for page in 2..=LIST_PAGES {
            if next != Next::Yes {
                break;
            }
            let (more, after): (Jobs, Next) = self.page(&format!("{path}&page={page}"))?;
            all.extend(more.jobs);
            next = after;
        }
        listed(&path, Some(total), all, next)
    }
}
