use crate::config::Topic;
use crate::message::Message;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Notify { sound: bool },
    HistoryOnly,
}

/// What to do with a message that just arrived.
pub fn decide(message: &Message, topic: &Topic, snoozed: bool, now: i64) -> Decision {
    if snoozed || topic.is_muted(now) || message.priority() < topic.min_priority {
        return Decision::HistoryOnly;
    }
    // ntfy: min and low priority messages arrive without sound.
    Decision::Notify {
        sound: message.priority() > 2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Config, FOREVER};

    #[test]
    fn rules() {
        let mut c = Config::default();
        let id = c.subscribe("ntfy.sh", "t", 0).unwrap();
        let mut topic = c.topic(id).unwrap().clone();
        let with = |p| Message {
            priority: Some(p),
            ..Message::default()
        };
        assert_eq!(decide(&with(3), &topic, false, 10), Decision::Notify { sound: true });
        assert_eq!(decide(&with(2), &topic, false, 10), Decision::Notify { sound: false });
        assert_eq!(decide(&with(5), &topic, true, 10), Decision::HistoryOnly);
        topic.min_priority = 4;
        assert_eq!(decide(&with(3), &topic, false, 10), Decision::HistoryOnly);
        assert_eq!(decide(&with(4), &topic, false, 10), Decision::Notify { sound: true });
        topic.muted_until = Some(FOREVER);
        assert_eq!(decide(&with(5), &topic, false, 10), Decision::HistoryOnly);
        topic.muted_until = Some(10);
        assert_eq!(decide(&with(5), &topic, false, 10), Decision::Notify { sound: true });
    }
}
