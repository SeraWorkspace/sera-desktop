use sera_desktop_core::{insight, Session};

use crate::cli::{open, render, verb::Verb};

fn run(session: &mut Session, args: &[String]) -> Result<String, String> {
    let dataset = open(session, args)?;
    let found = insight::insights(&dataset.table);

    let rows = found.iter().map(|i| {
        [
            format!("{:.2}", i.score),
            i.detector.clone(),
            i.statement.clone(),
            i.test.clone(),
        ]
    });

    Ok(format!(
        "{} insights in {}\n{}",
        found.len(),
        dataset.name(),
        render::grid(rows)
    ))
}

inventory::submit! {
    Verb(
        "insights",
        "<dataset>",
        "Rank the notable facts of a dataset, with the test behind each",
        run,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_the_ranked_findings_of_a_file() {
        let path = std::env::temp_dir().join(format!("sera-insights-{}.csv", std::process::id()));

        let rows: String = (0..60)
            .map(|i| format!("{i},{},{}\n", i * 2, if i == 30 { 9000 } else { i % 5 }))
            .collect();

        std::fs::write(&path, format!("x,y,z\n{rows}")).unwrap();
        let report = run(&mut Session::default(), &[path.display().to_string()]).unwrap();
        assert!(report.contains("correlation"), "{report}");
        assert!(report.contains("outlier"), "{report}");
        assert!(run(&mut Session::default(), &[]).is_err());
    }
}
