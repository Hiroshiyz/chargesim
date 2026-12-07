//! 重連等待時間：1、2、4… 秒，上限 60 秒，再依固定 seed 隨機縮短最多 20%。
use std::time::Duration;

use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

const MAX_SECONDS: u64 = 60;

/// 單支樁的重連退避狀態。
#[derive(Debug)]
pub struct Backoff {
    failures: u32,
    rng: ChaCha8Rng,
}

impl Backoff {
    pub fn new(seed: u64) -> Self {
        Self {
            failures: 0,
            rng: ChaCha8Rng::seed_from_u64(seed),
        }
    }

    /// 收到 CSMS 訊息後呼叫，下次斷線重新從 1 秒開始。
    pub fn reset(&mut self) {
        self.failures = 0;
    }

    /// 回傳下一次撥號前的等待時間。
    pub fn next_delay(&mut self) -> Duration {
        let seconds = (1_u64 << self.failures.min(6)).min(MAX_SECONDS);
        self.failures = self.failures.saturating_add(1);
        // jitter 讓同時斷線的多支樁錯開重連，只縮短不延長，因此不會超過上限。
        Duration::from_secs(seconds).mul_f64(self.rng.random_range(0.8..=1.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// CL-02
    #[test]
    fn doubles_up_to_sixty_seconds_and_resets() {
        let mut backoff = Backoff::new(42);
        for seconds in [1, 2, 4, 8, 16, 32, 60, 60] {
            let delay = backoff.next_delay().as_secs_f64();
            let expected = f64::from(seconds);
            assert!((expected * 0.8..=expected).contains(&delay), "{delay}");
        }
        backoff.reset();
        assert!(backoff.next_delay() <= Duration::from_secs(1));
    }

    #[test]
    fn same_seed_gives_same_delays() {
        let (mut a, mut b) = (Backoff::new(7), Backoff::new(7));
        for _ in 0..10 {
            assert_eq!(a.next_delay(), b.next_delay());
        }
    }
}
