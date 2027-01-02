//! When to see a topic again. The plan is a function of the answers that were recorded, by
//! the SM-2 rule in whole numbers (`GM-LRN-3`, `GM-AGT-35`). No model takes part.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::Path;

/// How it went.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Grade {
    /// Not known, or solved only after seeing the answer or the next step (`GM-AGT-33`).
    Again,
    Hard,
    Good,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answer {
    pub topic: String,
    /// Days since 1 January 1970, in the learner's time zone.
    pub day: i32,
    pub grade: Grade,
}

/// What the learner has answered, in order. It stays on their computer.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    #[serde(default)]
    pub answers: Vec<Answer>,
}

/// What is known about one topic.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Card {
    pub due: i32,
    /// Days between the last answer and `due`.
    pub interval: i32,
    /// Thousandths by which the interval grows.
    pub ease: i32,
    /// Good answers in a row.
    pub streak: u32,
    /// It was known at least once.
    pub learned: bool,
}

const FIRST: [i32; 2] = [1, 6];
const LONGEST: i32 = 365;

impl Card {
    fn new(day: i32) -> Self {
        Self {
            due: day,
            interval: 0,
            ease: 2500,
            streak: 0,
            learned: false,
        }
    }

    fn answer(&mut self, day: i32, grade: Grade) {
        match grade {
            Grade::Again => {
                self.ease = (self.ease - 200).max(1300);
                self.streak = 0;
                self.interval = 1;
            }
            Grade::Hard | Grade::Good => {
                if grade == Grade::Hard {
                    self.ease = (self.ease - 140).max(1300);
                }
                let grown = self.interval.saturating_mul(self.ease) / 1000;
                let next = FIRST.get(self.streak as usize).copied().unwrap_or(grown);
                self.interval = if grade == Grade::Hard {
                    next.div_euclid(2).max(1)
                } else {
                    next
                }
                .min(LONGEST);
                self.streak += 1;
                self.learned = true;
            }
        }
        self.due = day + self.interval;
    }
}

impl Record {
    /// Notes an answer. On one day the weakest answer to a topic counts, so that asking
    /// twice does not push the review away.
    pub fn add(&mut self, topic: &str, day: i32, grade: Grade) {
        let earlier = self.answers.iter_mut();
        if let Some(answer) = earlier
            .rev()
            .take_while(|answer| answer.day == day)
            .find(|answer| answer.topic == topic)
        {
            answer.grade = answer.grade.min(grade);
            return;
        }
        self.answers.push(Answer {
            topic: topic.into(),
            day,
            grade,
        });
    }

    /// The state of each topic that was answered.
    pub fn cards(&self) -> BTreeMap<&str, Card> {
        let mut cards = BTreeMap::new();
        for answer in &self.answers {
            cards
                .entry(answer.topic.as_str())
                .or_insert_with(|| Card::new(answer.day))
                .answer(answer.day, answer.grade);
        }
        cards
    }

    /// Topics to review on `day`, the longest overdue first.
    pub fn due(&self, day: i32) -> Vec<&str> {
        let mut due: Vec<(i32, &str)> = self
            .cards()
            .into_iter()
            .filter(|(_, card)| card.due <= day)
            .map(|(topic, card)| (card.due, topic))
            .collect();
        due.sort_unstable();
        due.into_iter().map(|(_, topic)| topic).collect()
    }

    /// The first topic of `path` that is not learned and whose needs are.
    pub fn next<'a>(&self, path: &'a Path) -> Option<&'a str> {
        let cards = self.cards();
        let learned = |id: &str| cards.get(id).is_some_and(|card| card.learned);
        path.topics
            .iter()
            .find(|topic| !learned(&topic.id) && topic.needs.iter().all(|need| learned(need)))
            .map(|topic| topic.id.as_str())
    }
}
