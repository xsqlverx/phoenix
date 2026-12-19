// Runs only on CI with disposable data in the test working directory.
use phoenix_study::{token, Agenda, Entry};
fn main() {
    if std::env::args().nth(1).as_deref() == Some("send") {
        let key = token();
        let a = Agenda {
            entries: vec![Entry::new("Sample Ω", "2028-02-29", "08:30").unwrap()],
        };
        std::fs::write("test.key", &key).unwrap();
        std::fs::write("pc.phx", a.seal(&key).unwrap()).unwrap();
    } else {
        let key = std::fs::read_to_string("test.key").unwrap();
        let load = |s| Agenda::open(&std::fs::read(s).unwrap(), &key).unwrap();
        let mut pc = load("pc.phx");
        pc.entries
            .push(Entry::new("Offline PC", "2028-03-03", "09:00").unwrap());
        assert_eq!(pc.merge(load("phone.phx")).unwrap(), 2);
        assert_eq!(pc.merge(load("phone.phx")).unwrap(), 0);
        assert_eq!(pc.entries.len(), 3);
        assert!(pc.entries[0].done);
        assert_eq!(pc.entries[1].title, "Offline phone");
        assert_eq!(pc.entries[1].subject, "Sample");
        assert_eq!(pc.entries[1].kind, "deadline");
        std::fs::write("return.phx", pc.seal(&key).unwrap()).unwrap();
    }
}
