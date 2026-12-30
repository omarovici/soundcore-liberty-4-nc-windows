//! Follows the headphones in use: connects when a supported device appears on this computer, and
//! moves over when another one does.

use crate::bluetooth::{choose, PairedDevice};
use std::collections::HashMap;
use std::time::Duration;

pub const INTERVAL: Duration = Duration::from_secs(3);
/// A device that has only just connected often refuses the first attempt.
const ATTEMPTS: u8 = 3;

#[derive(Default)]
pub struct Follower {
    /// Attempts for every device that is connected to this computer.
    attempts: HashMap<String, u8>,
    started: bool,
}

impl Follower {
    /// The device to connect to now, if any. `current` is the one the app already controls.
    pub fn next(
        &mut self,
        devices: Vec<PairedDevice>,
        current: Option<&str>,
        last_used: &str,
    ) -> Option<String> {
        let present: Vec<_> = devices.into_iter().filter(|d| d.connected).collect();
        self.attempts.retain(|address, _| present.iter().any(|d| d.address == *address));
        let arrived: Vec<_> = present
            .iter()
            .filter(|d| !self.attempts.contains_key(&d.address))
            .cloned()
            .collect();
        for device in &arrived {
            self.attempts.insert(device.address.clone(), 0);
        }
        // What is there at launch did not just arrive, so it is no reason to leave a device.
        let launched = std::mem::replace(&mut self.started, true);

        let arrived = choose(arrived, last_used).filter(|d| Some(d.address.as_str()) != current);
        let target = match current {
            Some(_) => arrived.filter(|_| launched),
            None => arrived.or_else(|| {
                let waiting = present.into_iter().filter(|d| self.attempts[&d.address] < ATTEMPTS);
                choose(waiting.collect(), last_used)
            }),
        }?;
        *self.attempts.get_mut(&target.address)? += 1;
        Some(target.address)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::Model;

    fn devices(q30: bool, r60i: bool) -> Vec<PairedDevice> {
        [("Q30", Model::LifeQ30, q30), ("R60I", Model::R60iNc, r60i)]
            .map(|(name, model, connected)| PairedDevice {
                address: name.into(),
                name: name.into(),
                model,
                connected,
            })
            .to_vec()
    }

    #[test]
    fn moves_to_the_other_device_after_the_first_one_leaves() {
        let mut follower = Follower::default();
        assert_eq!(follower.next(devices(true, false), Some("Q30"), "Q30"), None);
        assert_eq!(follower.next(devices(false, false), None, "Q30"), None);
        assert_eq!(follower.next(devices(false, true), None, "Q30").as_deref(), Some("R60I"));
        assert_eq!(follower.next(devices(false, true), Some("R60I"), "R60I"), None);
    }

    #[test]
    fn moves_to_a_device_that_arrives_while_another_is_in_use() {
        let mut follower = Follower::default();
        assert_eq!(follower.next(devices(true, false), Some("Q30"), "Q30"), None);
        assert_eq!(follower.next(devices(true, true), Some("Q30"), "Q30").as_deref(), Some("R60I"));
        // Choosing the first one by hand afterwards stays that way.
        assert_eq!(follower.next(devices(true, true), Some("Q30"), "Q30"), None);
    }

    #[test]
    fn stays_with_the_current_device_at_launch() {
        let mut follower = Follower::default();
        assert_eq!(follower.next(devices(true, true), Some("Q30"), "Q30"), None);
        assert_eq!(follower.next(devices(true, true), Some("Q30"), "Q30"), None);
    }

    #[test]
    fn gives_up_after_a_few_attempts_until_the_device_returns() {
        let mut follower = Follower::default();
        for _ in 0..ATTEMPTS {
            assert_eq!(follower.next(devices(false, true), None, "").as_deref(), Some("R60I"));
        }
        assert_eq!(follower.next(devices(false, true), None, ""), None);
        assert_eq!(follower.next(devices(false, false), None, ""), None);
        assert_eq!(follower.next(devices(false, true), None, "").as_deref(), Some("R60I"));
    }
}
