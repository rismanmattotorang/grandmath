use std::collections::BTreeSet;

use gm_learn::{Grade, LearnError, Record, paths, read, topic};

/// GM-LRN-1 and GM-LRN-2. A file that cannot be read would be missing here.
#[test]
fn three_paths_cover_every_lesson() {
    let names: Vec<_> = paths().iter().map(|path| path.id.as_str()).collect();
    assert_eq!(names, ["reciprocity", "colours", "riemann"]);
    let topics: Vec<_> = paths().iter().flat_map(|path| &path.topics).collect();
    let shown: BTreeSet<_> = topics.iter().map(|topic| topic.lesson.as_str()).collect();
    assert_eq!(shown, gm_explore::all().map(|lesson| lesson.id).collect());
    // Ids are unique across paths too, because one record keeps them all.
    let ids: BTreeSet<_> = topics.iter().map(|topic| &topic.id).collect();
    assert_eq!(ids.len(), topics.len());
    for topic in topics {
        for text in [
            &topic.idea,
            &topic.change,
            &topic.ask,
            &topic.answer,
            &topic.formal,
        ] {
            assert!(text.len() > 1, "{}", topic.id);
        }
        assert!(!topic.solved().contains("sorry"), "{}", topic.id);
        // Only the last hint may come close to the solution.
        for hint in &topic.hints[..2] {
            assert!(
                !hint.contains(topic.solution.trim()),
                "{}: {hint}",
                topic.id
            );
        }
    }
}

#[test]
fn prerequisites_come_first() {
    for path in paths() {
        let mut seen = BTreeSet::new();
        for topic in &path.topics {
            assert!(
                topic.needs.iter().all(|need| seen.contains(need)),
                "{}",
                topic.id
            );
            seen.insert(&topic.id);
        }
    }
}

fn file(topics: &[(&str, &str, &str)]) -> String {
    let topics = topics.iter().map(|(id, needs, lesson)| {
        format!(
            "[[topic]]\nid = {id:?}\nneeds = [{needs}]\nlesson = {lesson:?}\nidea = ''\nchange = ''\nask = ''\nanswer = ''\nformal = ''\nfile = 'sorry'\nsolution = 'rfl'\nhints = ['', '', '', '']\n"
        )
    });
    format!(
        "id = 'x'\ntitle = ''\nsummary = ''\n{}",
        topics.collect::<String>()
    )
}

#[test]
fn refuses_paths_that_cannot_be_followed() {
    let lesson = "theta";
    assert!(read(&file(&[("a", "", lesson), ("b", "'a'", lesson)])).is_ok());
    let circle = read(&file(&[("a", "'b'", lesson), ("b", "'a'", lesson)]));
    assert_eq!(circle, Err(LearnError::Circle("a".into())));
    assert!(matches!(
        read(&file(&[("a", "'c'", lesson)])),
        Err(LearnError::Missing { .. })
    ));
    assert!(matches!(
        read(&file(&[("a", "", lesson), ("a", "", lesson)])),
        Err(LearnError::Twice(_))
    ));
    assert!(matches!(
        read(&file(&[("a", "", "none")])),
        Err(LearnError::NoLesson { .. })
    ));
    assert!(matches!(read("id = 1"), Err(LearnError::Read(_))));
}

/// GM-LRN-3
#[test]
fn reviews_move_apart_and_come_back_after_a_mistake() {
    let mut record = Record::default();
    let mut day = 20_000;
    let mut gaps = Vec::new();
    for _ in 0..5 {
        record.add("gcd", day, Grade::Good);
        let card = record.cards()["gcd"].clone();
        gaps.push(card.interval);
        assert!(record.due(card.due - 1).is_empty());
        assert_eq!(record.due(card.due), ["gcd"]);
        day = card.due;
    }
    assert_eq!(gaps, [1, 6, 15, 37, 92]);
    record.add("gcd", day, Grade::Again);
    assert_eq!(record.cards()["gcd"].interval, 1);
    assert!(record.cards()["gcd"].learned);
}

#[test]
fn a_topic_opens_when_its_needs_are_learned() {
    let path = &paths()[0];
    let mut record = Record::default();
    assert_eq!(record.next(path), Some("gcd"));
    record.add("gcd", 1, Grade::Again);
    assert_eq!(record.next(path), Some("gcd"));
    record.add("gcd", 1, Grade::Good);
    assert_eq!(record.answers.len(), 1);
    assert_eq!(
        record.next(path),
        Some("gcd"),
        "the weakest answer of a day counts"
    );
    record.add("gcd", 2, Grade::Good);
    assert_eq!(record.next(path), Some("clock"));
    assert!(topic("clock").unwrap().needs.contains(&"gcd".to_owned()));
    let text = serde_json::to_string(&record).unwrap();
    assert_eq!(serde_json::from_str::<Record>(&text).unwrap(), record);
}
