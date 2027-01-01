// Runs only on CI with disposable data in the test working directory.
use phoenix_study::{aisat_s2_profile, token, Agenda, Entry};
fn main() {
    if std::env::args().nth(1).as_deref() == Some("send") {
        let key = token();
        let mut class_entry = Entry::new("Class Ω", "2028-02-29", "08:30").unwrap();
        class_entry.kind = "class".into();
        class_entry.subject = "A205MAT01".into();
        class_entry.series_id = token();
        let mut a = Agenda {
            reviews: [(
                "c01".into(),
                phoenix_study::Review {
                    day: "2028-02-29".into(),
                    interval: 3,
                    rev: 1,
                    stamp: token(),
                },
            )]
            .into(),
            entries: vec![Entry::new("Sample Ω", "2028-02-29", "08:30").unwrap(), class_entry],
            profiles: vec![aisat_s2_profile()],
            ..Default::default()
        };
        a.record_focus_session("2028-02-29", 25, "A205MAT01", "", "academic")
            .unwrap();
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
        let phone = load("phone.phx");
        assert!(pc.merge(phone.clone()).unwrap() >= 3);
        assert_eq!(pc.reviews["c01"].interval, 7);
        assert_eq!(pc.merge(phone).unwrap(), 0);
        // Phone added 1 deadline, toggled Sample Ω, tombstoned Class Ω, and logged 1 focus session.
        assert_eq!(pc.entries.len(), 4);
        assert_eq!(pc.active_entries().count(), 3);
        assert!(pc.entries.iter().find(|e| e.title == "Sample Ω").unwrap().done);
        assert!(pc.entries.iter().find(|e| e.title == "Class Ω").unwrap().deleted);
        assert_eq!(pc.focus_sessions.len(), 2);
        assert_eq!(pc.profiles.len(), 1);
        let offline = pc.entries.iter().find(|e| e.title == "Offline phone").unwrap();
        assert_eq!(offline.subject, "Sample");
        assert_eq!(offline.kind, "deadline");
        std::fs::write("return.phx", pc.seal(&key).unwrap()).unwrap();
    }
}
