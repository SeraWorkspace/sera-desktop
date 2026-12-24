use super::{Change, Cleaner, Fit, Step, Way};
use crate::{
    code::literal,
    formula::Language,
    store::{Cell, Column, ColumnBuilder, Table},
};

struct Shape<'t> {
    kept: Vec<(&'t str, &'t Column)>,
    melted: Vec<(&'t str, &'t Column)>,
    variable: String,
    value: String,
}

impl<'t> Shape<'t> {
    fn of(table: &'t Table, step: &'t Step) -> Result<Self, String> {
        if step.targets.is_empty() {
            return Err("pick the columns to turn into rows".into());
        }

        let melted = step
            .targets
            .iter()
            .map(|name| match table.column(name) {
                Some(column) => Ok((name.as_str(), column)),
                None => Err(format!("no column named {name}")),
            })
            .collect::<Result<Vec<_>, String>>()?;

        let kept = table
            .columns()
            .filter(|(name, _)| !step.targets.iter().any(|t| t == name))
            .collect();

        Ok(Self {
            kept,
            melted,
            variable: step.text("name", "variable"),
            value: step.text("value", "value"),
        })
    }

    fn table(self, rows: usize) -> Table {
        let width = self.kept.len();
        let mut builders: Vec<ColumnBuilder> =
            (0..width + 2).map(|_| ColumnBuilder::default()).collect();

        for (target, column) in &self.melted {
            for row in 0..rows {
                self.kept
                    .iter()
                    .zip(builders.iter_mut())
                    .for_each(|((_, source), builder)| builder.push(source.cell(row)));

                builders[width].push(Cell::Text(target));
                builders[width + 1].push(column.cell(row));
            }
        }

        let names: Vec<String> = self
            .kept
            .iter()
            .map(|(name, _)| (*name).to_owned())
            .chain([self.variable, self.value])
            .collect();

        let columns = builders.into_iter().map(ColumnBuilder::finish).collect();

        Table::from_parts(names, columns)
    }
}

fn unpivot(table: &Table, step: &Step) -> Result<Change, String> {
    let shape = Shape::of(table, step)?;

    Ok(Change::Table(shape.table(table.shape().0)))
}

fn write(step: &Step, language: Language) -> Vec<String> {
    let on = format!(
        "[{}]",
        step.targets
            .iter()
            .map(|name| literal(name))
            .collect::<Vec<_>>()
            .join(", ")
    );

    let index = format!("[c for c in df.columns if c not in {on}]");
    let variable = literal(&step.text("name", "variable"));
    let value = literal(&step.text("value", "value"));

    let text = match language {
        Language::Pandas => format!(
            "df = df.melt(id_vars={index}, value_vars={on}, var_name={variable}, \
             value_name={value})"
        ),
        _ => format!(
            "df = df.unpivot(on={on}, index={index}, variable_name={variable}, \
             value_name={value})"
        ),
    };

    vec![text]
}

inventory::submit! {
    Cleaner("unpivot", "Unpivot columns", Fit::Table, Way::Custom(unpivot, write))
}
