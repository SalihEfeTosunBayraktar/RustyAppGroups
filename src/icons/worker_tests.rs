use std::time::{Duration, Instant};

use super::{IconError, IconWorker};

const HANG: Duration = Duration::from_millis(1500);
const TIMEOUT: Duration = Duration::from_millis(100);

#[test]
fn hung_job_times_out_and_the_next_job_runs_on_a_respawned_worker() {
    let worker = IconWorker::spawn().unwrap();
    assert_eq!(worker.run(TIMEOUT, "warm", |_| 1).unwrap(), 1);
    let hung = worker.run(TIMEOUT, "hang", |_| std::thread::sleep(HANG));
    assert!(matches!(hung, Err(IconError::Timeout(_))));
    assert_eq!(worker.respawns(), 1);
    let begin = Instant::now();
    assert_eq!(worker.run(TIMEOUT, "after", |_| 7).unwrap(), 7);
    assert!(begin.elapsed() < HANG / 2, "second job waited for the hung thread");
}

#[test]
fn successful_jobs_never_respawn() {
    let worker = IconWorker::spawn().unwrap();
    for n in 0..5 {
        assert_eq!(worker.run(TIMEOUT * 10, "ok", move |_| n).unwrap(), n);
    }
    assert_eq!(worker.respawns(), 0);
}
