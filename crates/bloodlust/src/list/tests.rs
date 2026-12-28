use std::time::Instant;

use super::*;

/// Numbers that look random and are the same every time.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % sides
    }

    fn below(&mut self, many: usize) -> usize {
        usize::try_from(self.roll(many as u64)).unwrap()
    }
}

const STATUSES: [Status; 9] = [
    Status::Resting,
    Status::Waiting,
    Status::Preparing,
    Status::Running,
    Status::Retrying,
    Status::Paused,
    Status::Finishing,
    Status::Finished,
    Status::Failed,
];

fn some(id: Id, dice: &mut Dice) -> Download {
    let name = format!("Volume {} part {}.tar", dice.roll(40), dice.roll(200));
    Download {
        id,
        url: format!("https://files.example.org/{id}/{name}"),
        name,
        status: STATUSES[dice.below(9)],
        size: (dice.roll(5) > 0).then(|| dice.roll(1 << 32)),
        category: (dice.roll(3) > 0).then(|| dice.roll(4)),
        queue: (dice.roll(2) > 0).then(|| dice.roll(3)),
        added: i64::try_from(dice.roll(50)).unwrap(),
        finished: i64::try_from(dice.roll(50)).unwrap(),
        ..Download::default()
    }
}

fn some_query(dice: &mut Dice) -> Query {
    Query {
        filter: Filter::ALL[dice.below(6)],
        category: (dice.roll(3) == 0).then(|| dice.roll(4)),
        queue: (dice.roll(4) == 0).then(|| dice.roll(3)),
        search: ["", "", "part 1", "VOLUME 3", "nothing like it"][dice.below(5)].to_owned(),
        sort: Sort::ALL[dice.below(6)],
        down: dice.roll(2) == 0,
    }
}

/// The quick way through single changes ends where a list ends that sees all of it at once.
#[test]
fn a_change_ends_where_a_new_list_would() {
    let mut dice = Dice(0x2545_F491_4F6C_DD1D);
    for _ in 0..40 {
        let mut list = List::default();
        // In the order of starting, as the core keeps it.
        let mut all: Vec<Download> = Vec::new();
        for step in 0..120 {
            match dice.roll(10) {
                0 => list.ask(&some_query(&mut dice)),
                1 if !all.is_empty() => {
                    let at = dice.below(all.len());
                    list.remove(&[all.remove(at).id]);
                }
                2 => {
                    all.sort_by_key(|download| download.id.wrapping_mul(7919) % 101);
                    let order: Vec<Id> = all.iter().map(|download| download.id).collect();
                    list.order(&order);
                }
                3..6 if !all.is_empty() => {
                    let at = dice.below(all.len());
                    all[at] = some(all[at].id, &mut dice);
                    list.put([&all[at]].into_iter());
                }
                _ => {
                    all.push(some(1000 + step, &mut dice));
                    list.put(all.last().into_iter());
                }
            }
            let mut fresh = List::default();
            fresh.put(all.iter());
            fresh.ask(&list.query);
            assert_eq!(list.shown(), fresh.shown(), "{:?}", list.query);
            assert_eq!(list.counts(), fresh.counts());
            assert_eq!(list.total().of(Filter::All), all.len());
            for part in Filter::ALL {
                fresh.ask(&Query {
                    filter: part,
                    ..Query::default()
                });
                assert_eq!(fresh.shown().len(), list.total().of(part));
            }
            for queue in 0..3 {
                fresh.ask(&Query {
                    queue: Some(queue),
                    ..Query::default()
                });
                assert_eq!(fresh.shown().len(), list.in_queue(queue).of(Filter::All));
            }
        }
    }
}

#[test]
fn numbers_in_names_sort_by_what_they_are_worth() {
    let sorted = [
        "a",
        "a1",
        "a1x",
        "a2",
        "a02b",
        "a10",
        "a100",
        "a99999999999999999999",
        "b",
        "ж",
    ];
    let mut names = sorted;
    names.reverse();
    names.sort_by_key(|name| natural(name));
    assert_eq!(names, sorted);
}

#[test]
fn a_search_finds_all_words_in_the_name_or_the_address() {
    let film = ("Nosferatu 1922.mkv", "https://films.example.org/a");
    let score = ("Score.pdf", "https://music.example.org/n");
    let all = [film, score].map(|(name, url)| Download {
        id: name.len() as u64,
        name: name.into(),
        url: url.into(),
        ..Download::default()
    });
    let mut list = List::default();
    list.put(all.iter());
    for (search, found) in [
        ("nosf", &all[..1]),
        ("1922 NOS", &all[..1]),
        ("music score", &all[1..]),
        ("example", &all[..]),
        ("  ", &all[..]),
        ("nosf score", &[]),
    ] {
        list.ask(&Query {
            search: search.into(),
            sort: Sort::Name,
            ..Query::default()
        });
        let found: Vec<Id> = found.iter().map(|download| download.id).collect();
        assert_eq!(list.shown(), found, "{search}");
    }
}

#[test]
fn a_day_begins_where_the_day_changes() {
    let all: Vec<Download> = [90, 80, 79, 55, 54, 53, 10]
        .into_iter()
        .zip(1..)
        .map(|(finished, id)| Download {
            id,
            finished,
            ..Download::default()
        })
        .collect();
    let mut list = List::default();
    list.put(all.iter());
    list.ask(&Query {
        sort: Sort::Finished,
        down: true,
        ..Query::default()
    });
    let days = [(0, 90), (1, 80), (2, 79), (3, 55), (6, 10)];
    assert_eq!(list.days(|at| at / 10), days);
    assert_eq!(List::default().days(|at| at), []);
}

/// `cargo test --release -p bloodlust -- --ignored --nocapture fifty` prints what it costs.
#[test]
#[ignore = "a measurement"]
fn cost_of_fifty_thousand() {
    let mut dice = Dice(5);
    let mut all: Vec<Download> = (0..50_000).map(|id| some(id, &mut dice)).collect();
    let mut list = List::default();
    let time = |what: &str, times: u32, run: &mut dyn FnMut()| {
        let start = Instant::now();
        (0..times).for_each(|_| run());
        println!("{what}: {:?}", start.elapsed() / times);
    };
    time("take in all", 1, &mut || list.put(all.iter()));
    let order: Vec<Id> = (0..50_000).rev().collect();
    time("another order", 1, &mut || list.order(&order));
    let search = |search: &str| Query {
        search: search.into(),
        ..Query::default()
    };
    for sort in Sort::ALL {
        list.ask(&search("no such thing"));
        let query = Query {
            sort,
            ..Query::default()
        };
        time(sort.name(), 1, &mut || list.ask(&query));
        time("  one change", 1000, &mut || {
            let at = dice.below(50_000);
            all[at] = some(all[at].id, &mut dice);
            list.put([&all[at]].into_iter());
        });
    }
    time("search", 1, &mut || list.ask(&search("part 19")));
    time("search for nothing", 1, &mut || {
        list.ask(&search("no such thing"));
    });
}
