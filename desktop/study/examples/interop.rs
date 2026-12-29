// Runs only on CI with disposable data in the test working directory.
use phoenix_study::{token, Agenda, Entry};
fn main() {
    if std::env::args().nth(1).as_deref() == Some("send") {
        let key = token();
        let a = Agenda {
            reviews: [("c01".into(), phoenix_study::Review {
                day: "2028-02-29".into(), interval: 3, rev: 1, stamp: token(),
            })].into(),
            entries: vec![Entry::new("Sample Ω", "2028-02-29", "08:30").unwrap()],
        };
        std::fs::write("test.key", &key).unwrap();
        std::fs::write("pc.phx", a.seal(&key).unwrap()).unwrap();
    } else {
        let key = std::fs::read_to_string("test.key").unwrap();
        let load = |s| Agenda::open(&std::fs::read(s).unwrap(), &key).unwrap();
        let material = std::fs::read("material.bin").unwrap();
        let pdf = phoenix_study::open_material(&material, &key, "test/A205MAT01/example").unwrap();
        assert_eq!(pdf, b"%PDF-synthetic");
        let data = load("academic.phx");
        assert_eq!(data.entries[0].kind, "academic");
        std::fs::write("academic-return.phx", data.seal(&key).unwrap()).unwrap();
        let mut pc = load("pc.phx");
        pc.entries
            .push(Entry::new("Offline PC", "2028-03-03", "09:00").unwrap());
        assert_eq!(pc.merge(load("phone.phx")).unwrap(), 3);
        assert_eq!(pc.reviews["c01"].interval, 7);
        assert_eq!(pc.merge(load("phone.phx")).unwrap(), 0);
        assert_eq!(pc.entries.len(), 3);
        assert!(pc.entries[0].done);
        assert_eq!(pc.entries[1].title, "Offline phone");
        assert_eq!(pc.entries[1].subject, "Sample");
        assert_eq!(pc.entries[1].kind, "deadline");
        std::fs::write("return.phx", pc.seal(&key).unwrap()).unwrap();
    }
}
