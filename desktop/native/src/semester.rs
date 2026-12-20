use phoenix_study::{DataResult, Entry};
pub struct Course(pub &'static str, pub &'static str, pub i32, pub i32);
pub const COURSES: [Course; 8] = [
    Course("A205MAT01", "Mathematics for Information Science-2", 3, 40),
    Course("A205PHT02", "Physics for Information Science", 4, 40),
    Course(
        "A205EST03",
        "Foundations of Computing: From Hardware Essentials to Web Design",
        3,
        40,
    ),
    Course("A205EST04", "Programming in C", 4, 40),
    Course("A205PCT05", "Discrete Mathematics", 4, 40),
    Course("A205EST06", "Engineering Entrepreneurship & IPR", 3, 60),
    Course("A205HWT07", "Health and Wellness", 0, 50),
    Course("A205ESL08", "IT Workshop", 1, 50),
];
pub fn record(rows: &[Entry], i: usize) -> Option<&Entry> {
    rows.iter()
        .find(|e| e.kind == "academic" && e.subject == COURSES[i].0)
}
pub fn fields(row: Option<&Entry>) -> [String; 6] {
    let mut parts = row.map(|e| e.title.as_str()).unwrap_or("").split('|');
    std::array::from_fn(|_| parts.next().unwrap_or("").to_owned())
}
pub fn estimate(i: usize, v: &[String; 6]) -> DataResult<(String, Option<f64>)> {
    let Course(_, _, weight, cia) = COURSES[i];
    let mut n = [0; 6];
    for j in 1..6 {
        if !v[j].is_empty() {
            n[j] = v[j].parse::<i32>().map_err(|_| "Use whole numbers.")?;
            if !(0..=[
                0,
                9999,
                9999,
                9999,
                cia,
                if weight == 0 { 0 } else { 100 - cia },
            ][j])
                .contains(&n[j])
            {
                return Err("Check marks and hours.");
            }
        }
    }
    let [_, p, h, d, m, x] = n;
    if v[1].is_empty() != v[2].is_empty() || d > p || p > h {
        return Err("Check attended, total and duty hours.");
    }
    let gap = 3 * h - 4 * p;
    let status = if h == 0 {
        "Attendance pending".into()
    } else {
        format!(
            "{:.1}%   ·   {}",
            100. * p as f64 / h as f64,
            if gap > 0 {
                format!("Attend next {gap}h for 75%")
            } else {
                format!("75% buffer {}h", -gap / 3)
            }
        )
    };
    let gp = if weight == 0 || v[4].is_empty() || v[5].is_empty() {
        None
    } else if x * 5 < 2 * (100 - cia) || m + x < 50 {
        Some(0.)
    } else if m + x >= 90 {
        Some(10.)
    } else {
        Some(5.5 + ((m + x - 50) / 5) as f64 * 0.5)
    };
    Ok((status, gp))
}
pub fn projection(rows: &[Entry], index: usize, v: &[String; 6]) -> String {
    let mut sum = 0.;
    let mut count = 0;
    for (i, c) in COURSES.iter().enumerate() {
        let saved = fields(record(rows, i));
        if let Ok((_, Some(gp))) = estimate(i, if i == index { v } else { &saved }) {
            sum += gp * c.2 as f64;
            count += 1;
        }
    }
    if count == 7 {
        format!("Projected SGPA {:.2}", sum / 22.)
    } else {
        format!("SGPA  {count}/7 entered")
    }
}
#[test]
fn rules() {
    let mut v = fields(None);
    v[4] = "40".into();
    v[5] = "23".into();
    assert_eq!(estimate(0, &v).unwrap().1, Some(0.));
    v[5] = "50".into();
    assert_eq!(estimate(0, &v).unwrap().1, Some(10.));
    v[1] = "6".into();
    v[2] = "8".into();
    v[3] = "1".into();
    assert!(estimate(0, &v).unwrap().0.contains("75.0%"));
    assert_eq!(COURSES.iter().map(|c| c.2).sum::<i32>(), 22);
}
