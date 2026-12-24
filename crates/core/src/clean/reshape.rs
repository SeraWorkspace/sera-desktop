use super::{Change, Cleaner, Fit, Step, Way};
use crate::{
    code::literal,
    formula::Language,
    store::{Cell, ColumnBuilder, Table},
};

fn names(step: &Step) -> (String, String) {
    (step.text("name", "variable"), step.text("value", "value"))
}

fn unpivot(table: &Table, step: &Step) -> Result<Change, String> {
    if step.targets.is_empty() {
        return Err("pick the columns to turn into rows".into());
    }
    let melted: Vec<&crate::store::Column> = step
        .targets
        .iter()
        .map(|name| {
            table
                .column(name)
                .ok_or_else(|| format!("no column named {name}"))
        })
        .collect::<Result<_, _>>()?;
    let kept: Vec<(&str, &crate::store::Column)> = table
        .columns()
        .filter(|(name, _)| !step.targets.iter().any(|t| t == name))
        .collect();
    let (variable, value) = names(step);
    let rows = table.shape().0;
    let mut builders: Vec<ColumnBuilder> = (0..kept.len() + 2)
        .map(|_| ColumnBuilder::default())
        .collect();
    for (target, column) in step.targets.iter().zip(&melted) {
        for row in 0..rows {
            kept.iter()
                .zip(builders.iter_mut())
                .for_each(|((_, source), builder)| builder.push(source.cell(row)));
            builders[kept.len()].push(Cell::Text(target));
            builders[kept.len() + 1].push(column.cell(row));
        }
    }
    let names: Vec<String> = kept
        .iter()
        .map(|(name, _)| (*name).to_owned())
        .chain([variable, value])
        .collect();
    let columns = builders.into_iter().map(ColumnBuilder::finish).collect();
    Ok(Change::Table(Table::from_parts(names, columns)))
}

fn write(step: &Step, language: Language) -> Vec<String> {
    let list = |items: &[String]| {
        format!(
            "[{}]",
            items
                .iter()
                .map(|i| literal(i))
                .collect::<Vec<_>>()
                .join(", ")
        )
    };
    let (variable, value) = names(step);
    let on = list(step.targets);
    vec![match language {
        Language::Pandas => format!(
            "df = df.melt(id_vars=[c for c in df.columns if c not in {on}], value_vars={on}, var_name={}, value_name={})",
            literal(&variable),
            literal(&value)
        ),
        _ => format!(
            "df = df.unpivot(on={on}, index=[c for c in df.columns if c not in {on}], variable_name={}, value_name={})",
            literal(&variable),
            literal(&value)
        ),
    }]
}

inventory::submit! { Cleaner("unpivot", "Unpivot columns", Fit::Table, Way::Custom(unpivot, write)) }
