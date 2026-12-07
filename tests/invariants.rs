use std::io::Cursor;

use batchdiff::{
    BatchComparator, DiffReport, DiffStatus, JsonlBatchLoader, MarkdownFormatter, RecordComparator,
    ReportFormatter, TerminalFormatter,
};
use serde_json::{Map, Value};

const IDS: [&str; 5] = ["T-01", "T-02", "T-10", "T-2", "t-01"];
const KEYS: [&str; 6] = ["a", "b", "a/b", "m~n", "k\ney", "meta"];
const LEAVES: &str = r#"["", "<missing>", "1", "true", "null", " x ", "a\nb", "\u001b[31m",
    "\u007f", "\u009b", "a|b", "`", "☕", 1, 1.0, -3, 18446744073709551615, null, true, [], {}]"#;

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len() as u64) as usize]
    }
}

fn random_value(rng: &mut Rng, leaves: &[Value], depth: u32) -> Value {
    if depth >= 2 || rng.below(4) != 0 {
        return rng.pick(leaves).clone();
    }
    let len = rng.below(3);
    if rng.below(2) == 0 {
        Value::Array(
            (0..len)
                .map(|_| random_value(rng, leaves, depth + 1))
                .collect(),
        )
    } else {
        Value::Object(
            (0..len)
                .map(|_| {
                    let key = (*rng.pick(&KEYS)).to_owned();
                    (key, random_value(rng, leaves, depth + 1))
                })
                .collect(),
        )
    }
}

fn random_batch(rng: &mut Rng, leaves: &[Value]) -> String {
    let mut lines = String::new();
    for id in IDS {
        if rng.below(2) == 0 {
            continue;
        }
        let mut record = Map::new();
        record.insert("id".to_owned(), Value::from(id));
        for _ in 0..rng.below(4) {
            let key = (*rng.pick(&KEYS)).to_owned();
            record.insert(key, random_value(rng, leaves, 0));
        }
        lines.push_str(&serde_json::to_string(&record).unwrap());
        lines.push('\n');
    }
    lines
}

fn ids_where(report: &DiffReport, keep: fn(&DiffStatus) -> bool) -> Vec<&str> {
    report
        .entries()
        .iter()
        .filter(|entry| keep(entry.status()))
        .map(|entry| entry.id())
        .collect()
}

#[test]
fn random_batches_keep_diff_invariants() {
    let leaves: Vec<Value> = serde_json::from_str(LEAVES).unwrap();
    let loader = JsonlBatchLoader::new();
    let comparator = RecordComparator::default();

    for seed in 1..=256 {
        let mut rng = Rng(seed);
        let (a_text, b_text) = (
            random_batch(&mut rng, &leaves),
            random_batch(&mut rng, &leaves),
        );
        let context = format!("seed {seed}\n--- a\n{a_text}--- b\n{b_text}");
        let a = loader
            .parse_reader(Cursor::new(&a_text), "a.jsonl")
            .unwrap_or_else(|err| panic!("{context}\n{err}"));
        let b = loader
            .parse_reader(Cursor::new(&b_text), "b.jsonl")
            .unwrap_or_else(|err| panic!("{context}\n{err}"));

        let same = comparator.compare(&a, &a);
        assert!(
            same.entries()
                .iter()
                .all(|e| *e.status() == DiffStatus::Unchanged),
            "{context}"
        );
        assert_eq!(same.summary().unchanged(), a.len(), "{context}");

        let (ab, ba) = (comparator.compare(&a, &b), comparator.compare(&b, &a));
        let added = |s: &DiffStatus| matches!(s, DiffStatus::Added(_));
        let removed = |s: &DiffStatus| matches!(s, DiffStatus::Removed(_));
        let changed = |s: &DiffStatus| matches!(s, DiffStatus::Changed(_));
        assert_eq!(ids_where(&ab, added), ids_where(&ba, removed), "{context}");
        assert_eq!(ids_where(&ab, removed), ids_where(&ba, added), "{context}");
        assert_eq!(
            ids_where(&ab, changed),
            ids_where(&ba, changed),
            "{context}"
        );

        let rows: usize = ab
            .entries()
            .iter()
            .map(|e| match e.status() {
                DiffStatus::Changed(changes) => changes.len(),
                DiffStatus::Unchanged => 1,
                DiffStatus::Added(fields) | DiffStatus::Removed(fields) => fields.len().max(1),
            })
            .sum();
        let text = TerminalFormatter::new().format(&ab);
        let markdown = MarkdownFormatter::new().format(&ab);
        assert_eq!(text.lines().count(), rows + 1, "{context}\n{text}");
        assert_eq!(markdown.lines().count(), rows + 4, "{context}\n{markdown}");
        for output in [&text, &markdown] {
            assert!(
                !output.chars().any(|c| c.is_control() && c != '\n'),
                "{context}\n{output}"
            );
        }
    }
}
