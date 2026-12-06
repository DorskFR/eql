use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant, SystemTime},
};

pub trait Clock: Send + Sync {
    fn now(&self) -> SystemTime;
    fn instant(&self) -> Instant;
}

pub type SharedClock = Arc<dyn Clock>;

pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> SystemTime {
        SystemTime::now()
    }

    fn instant(&self) -> Instant {
        Instant::now()
    }
}

pub fn system() -> SharedClock {
    Arc::new(SystemClock)
}

#[derive(Clone)]
pub struct FakeClock {
    at: Arc<Mutex<(SystemTime, Instant)>>,
}

impl FakeClock {
    pub fn at(now: SystemTime) -> Self {
        Self {
            at: Arc::new(Mutex::new((now, Instant::now()))),
        }
    }

    pub fn advance(&self, by: Duration) {
        let mut at = self.at.lock().unwrap();
        at.0 += by;
        at.1 += by;
    }
}

impl Clock for FakeClock {
    fn now(&self) -> SystemTime {
        self.at.lock().unwrap().0
    }

    fn instant(&self) -> Instant {
        self.at.lock().unwrap().1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fake_clock_moves_only_when_advanced() {
        let start = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        let clock = FakeClock::at(start);
        let first = clock.instant();
        assert_eq!(clock.now(), start);
        assert_eq!(clock.instant(), first);

        clock.advance(Duration::from_secs(90));
        assert_eq!(clock.now(), start + Duration::from_secs(90));
        assert_eq!(clock.instant() - first, Duration::from_secs(90));
    }
}
