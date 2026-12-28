//! The hours of a queue, in words and out of them.

use bloodlust_link::protocol::Schedule;

use crate::figures::clock;

/// The short and the whole name of each day, Monday first as in a [`Schedule`].
pub(super) const DAYS: [(&str, &str); 7] = [
    ("Mo", "Monday"),
    ("Tu", "Tuesday"),
    ("We", "Wednesday"),
    ("Th", "Thursday"),
    ("Fr", "Friday"),
    ("Sa", "Saturday"),
    ("Su", "Sunday"),
];
const DAY: u32 = 24 * 60;

/// When a queue starts and stops, in one line.
pub(super) fn said(schedule: &Schedule) -> String {
    if !schedule.on {
        return "Starts when you start it".to_owned();
    }
    let days = match schedule.days {
        [false, false, false, false, false, false, false] => return "On no day".to_owned(),
        [true, true, true, true, true, true, true] => "Every day".to_owned(),
        [true, true, true, true, true, false, false] => "Monday to Friday".to_owned(),
        [false, false, false, false, false, true, true] => "Saturday and Sunday".to_owned(),
        days => {
            let on = DAYS.iter().zip(days).filter(|(_, on)| *on);
            let on: Vec<(&str, &str)> = on.map(|(names, _)| *names).collect();
            match *on {
                [(_, whole)] => whole.to_owned(),
                _ => on
                    .iter()
                    .map(|(short, _)| *short)
                    .collect::<Vec<_>>()
                    .join(", "),
            }
        }
    };
    let from = clock(schedule.from);
    match schedule.until {
        Some(until) => format!("{days}, {from} to {}", clock(until)),
        None => format!("{days} from {from}"),
    }
}

/// The minutes after midnight that a person means who writes `21:30`, `9`, `7.15` or `9:30 pm`.
pub(super) fn read(text: &str) -> Option<u32> {
    let text = text.trim().to_lowercase();
    let (time, afternoon) = if let Some(time) = text.strip_suffix("pm") {
        (time, Some(true))
    } else if let Some(time) = text.strip_suffix("am") {
        (time, Some(false))
    } else {
        (&*text, None)
    };
    let figure = |text: &str| -> Option<u32> {
        let digits = (1..=2).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit());
        digits.then(|| text.parse().ok()).flatten()
    };
    let (hours, minutes) = match time.trim().split_once([':', '.']) {
        Some((hours, minutes)) if minutes.len() == 2 => (figure(hours)?, figure(minutes)?),
        Some(_) => return None,
        None => (figure(time.trim())?, 0),
    };
    let hours = match afternoon {
        // Twelve is the first hour of a half of the day, not its last.
        Some(afternoon) if (1..=12).contains(&hours) => hours % 12 + u32::from(afternoon) * 12,
        Some(_) => return None,
        None => hours,
    };
    match (hours, minutes) {
        (0..=23, 0..=59) => Some(hours * 60 + minutes),
        // The end of a day is the start of the next.
        (24, 0) => Some(0),
        _ => None,
    }
}

/// What the dial shows: without an end, it goes once around.
pub(super) fn hands(schedule: &Schedule) -> [u16; 2] {
    let hand = |minutes: u32| u16::try_from(minutes % DAY).unwrap_or(0);
    let from = hand(schedule.from);
    [from, schedule.until.map_or(from, hand)]
}

/// The dial was turned from what [`hands`] says to `now`.
pub(super) fn turn(schedule: &mut Schedule, now: [u16; 2]) {
    let before = hands(schedule);
    if now[0] != before[0] {
        schedule.from = now[0].into();
    }
    if now[1] != before[1] {
        schedule.until = Some(now[1].into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn night() -> Schedule {
        Schedule {
            on: true,
            days: [true; 7],
            from: 21 * 60,
            until: Some(6 * 60),
        }
    }

    #[test]
    fn a_schedule_is_said_in_one_line() {
        assert_eq!(said(&night()), "Every day, 21:00 to 06:00");
        let with = |change: fn(&mut Schedule)| {
            let mut own = night();
            change(&mut own);
            said(&own)
        };
        assert_eq!(with(|own| own.on = false), "Starts when you start it");
        assert_eq!(with(|own| own.days = [false; 7]), "On no day");
        assert_eq!(with(|own| own.until = None), "Every day from 21:00");
        let days = |days| {
            said(&Schedule {
                days,
                until: None,
                ..night()
            })
        };
        let [t, f] = [true, false];
        assert_eq!(days([t, t, t, t, t, f, f]), "Monday to Friday from 21:00");
        assert_eq!(
            days([f, f, f, f, f, t, t]),
            "Saturday and Sunday from 21:00"
        );
        assert_eq!(days([f, t, f, f, f, f, f]), "Tuesday from 21:00");
        assert_eq!(days([t, f, t, f, f, f, t]), "Mo, We, Su from 21:00");
    }

    #[test]
    fn a_time_can_be_written_in_many_ways() {
        for (text, minutes) in [
            ("21:30", 1290),
            (" 9 ", 540),
            ("7.15", 435),
            ("0:05", 5),
            ("24:00", 0),
            ("9:30 PM", 1290),
            ("12am", 0),
            ("12 pm", 720),
        ] {
            assert_eq!(read(text), Some(minutes), "{text}");
        }
        for wrong in [
            "", "late", "25", "24:01", "9:60", "9:5", "-1", "13 pm", "0am", "1:2:3", "+9",
        ] {
            assert_eq!(read(wrong), None, "{wrong}");
        }
        for minutes in 0..DAY {
            assert_eq!(read(&clock(minutes)), Some(minutes));
        }
    }

    #[test]
    fn a_hand_moves_only_what_it_stands_for() {
        let mut own = night();
        turn(&mut own, [22 * 60, 6 * 60]);
        assert_eq!((own.from, own.until), (1320, Some(360)));
        turn(&mut own, [22 * 60, 7 * 60]);
        assert_eq!((own.from, own.until), (1320, Some(420)));
        // Without an end both hands are at the start, and either can be taken.
        own.until = None;
        assert_eq!(hands(&own), [1320, 1320]);
        turn(&mut own, [1200, 1320]);
        assert_eq!((own.from, own.until), (1200, None));
        turn(&mut own, [1200, 300]);
        assert_eq!((own.from, own.until), (1200, Some(300)));
    }
}
