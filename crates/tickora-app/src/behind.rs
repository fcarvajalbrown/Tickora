use std::iter;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};

#[derive(Debug)]
pub struct Behind<Job, Said> {
    jobs: Option<Sender<Job>>,
    done: Receiver<(usize, Vec<Said>)>,
    waiting: usize,
    thread: Option<JoinHandle<()>>,
}

impl<Job: Send + 'static, Said: Send + 'static> Behind<Job, Said> {
    pub fn new(mut work: impl FnMut(Vec<Job>) -> Vec<Said> + Send + 'static) -> Self {
        let (jobs, given) = mpsc::channel();
        let (say, done) = mpsc::channel();
        let thread = thread::spawn(move || {
            while let Ok(first) = given.recv() {
                let batch: Vec<Job> = iter::once(first).chain(given.try_iter()).collect();
                let taken = batch.len();
                if say.send((taken, work(batch))).is_err() {
                    break;
                }
            }
        });
        Behind {
            jobs: Some(jobs),
            done,
            waiting: 0,
            thread: Some(thread),
        }
    }

    pub fn give(&mut self, job: Job) {
        if self
            .jobs
            .as_ref()
            .is_some_and(|jobs| jobs.send(job).is_ok())
        {
            self.waiting += 1;
        }
    }

    pub fn said(&mut self) -> Vec<Said> {
        let mut all = Vec::new();
        while let Ok((taken, said)) = self.done.try_recv() {
            self.waiting -= taken;
            all.extend(said);
        }
        all
    }

    pub fn wait(&mut self) -> Vec<Said> {
        let mut all = Vec::new();
        while self.waiting > 0 {
            let Ok((taken, said)) = self.done.recv() else {
                break;
            };
            self.waiting -= taken;
            all.extend(said);
        }
        all
    }
}

impl<Job, Said> Drop for Behind<Job, Said> {
    fn drop(&mut self) {
        self.jobs = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_job_is_done_in_order_and_waiting_hears_of_all_of_them() {
        let mut behind = Behind::new(|batch: Vec<u32>| batch);
        (0..100).for_each(|job| behind.give(job));
        let mut said = behind.said();
        said.extend(behind.wait());
        assert_eq!(said, (0..100).collect::<Vec<u32>>());
        assert!(behind.wait().is_empty());
    }

    #[test]
    fn dropping_it_finishes_what_was_given() {
        let (sent, seen) = mpsc::channel();
        let mut behind = Behind::new(move |batch: Vec<u32>| -> Vec<()> {
            batch.into_iter().for_each(|job| sent.send(job).unwrap());
            Vec::new()
        });
        (0..100).for_each(|job| behind.give(job));
        drop(behind);
        assert_eq!(seen.iter().count(), 100);
    }
}
