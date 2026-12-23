import { Registry } from "../core/registry.js";

const FREQUENCIES = { hour: "h", day: "D", week: "W", month: "M", quarter: "Q", year: "Y" };
const POINTS = 4000;
const CATEGORIES = 24;

const py = (value) => JSON.stringify(value);
const title = (insight) => py(insight.columns.join(" × ") || insight.detector);

export class CodeRecipe {
    constructor(id, lines) {
        this.id = id;
        this.lines = lines;
    }
}

export const recipes = new Registry();

recipes.register(
    new CodeRecipe("bar", (insight) => {
        const { labels, values } = insight.chart.bindings;
        const table =
            insight.chart.aggregate === "count" || !values
                ? `table = df[${py(labels)}].value_counts().head(${CATEGORIES})`
                : `table = df.groupby(${py(labels)})[${py(values)}].agg(${py(insight.chart.aggregate)}).sort_values(ascending=False).head(${CATEGORIES})`;
        return [
            table,
            `chart = sp.bar(${title(insight)}, labels=table.index.astype(str).tolist(), values=table.tolist())`,
            "chart",
        ];
    }),
);
recipes.register(
    new CodeRecipe("line", (insight) => {
        const { x_labels: x, values } = insight.chart.bindings;
        const frequency = FREQUENCIES[insight.chart.grain] ?? "D";
        return [
            "import pandas as pd",
            `periods = pd.to_datetime(df[${py(x)}]).dt.to_period(${py(frequency)})`,
            `table = df.groupby(periods)[${py(values)}].sum()`,
            `chart = sp.line(${title(insight)}, x_labels=table.index.astype(str).tolist(), values=table.tolist())`,
            "chart",
        ];
    }),
);
recipes.register(
    new CodeRecipe("scatter", (insight) => {
        const { x, y } = insight.chart.bindings;
        return [
            `pairs = df[[${py(x)}, ${py(y)}]].dropna()`,
            `pairs = pairs.iloc[:: max(1, len(pairs) // ${POINTS})]`,
            `print("r =", round(df[${py(x)}].corr(df[${py(y)}]), 3))`,
            `chart = sp.scatter(${title(insight)}, x=pairs[${py(x)}].tolist(), y=pairs[${py(y)}].tolist())`,
            "chart",
        ];
    }),
);
recipes.register(
    new CodeRecipe("concentration", (insight) =>
        insight.chart
            ? recipes.get("bar").lines(insight)
            : [
                  `table = df[${py(insight.columns[0])}].value_counts().head(${CATEGORIES})`,
                  `chart = sp.bar(${title(insight)}, labels=table.index.astype(str).tolist(), values=table.tolist())`,
                  "chart",
              ],
    ),
);
recipes.register(
    new CodeRecipe("outlier", (insight) => {
        const values = insight.columns[0];
        return [
            `column = df[${py(values)}].dropna()`,
            "low, high = column.quantile([0.25, 0.75])",
            "reach = 1.5 * (high - low)",
            "outliers = column[(column < low - reach) | (column > high + reach)]",
            'print(len(outliers), "outliers")',
            `chart = sp.boxplot(${title(insight)}, labels=[${py(values)}] * len(column), values=column.tolist())`,
            "chart",
        ];
    }),
);
recipes.register(
    new CodeRecipe("histogram", (insight) => {
        const { values } = insight.chart.bindings;
        return [
            `print("skewness", round(df[${py(values)}].skew(), 3))`,
            `chart = sp.histogram(${title(insight)}, values=df[${py(values)}].dropna().tolist())`,
            "chart",
        ];
    }),
);
recipes.register(
    new CodeRecipe("figure", (insight) => {
        const figure = insight.figure;
        if (!figure) return [];
        return [
            `chart = sp.${figure.family}(${title(insight)}, labels=${py(figure.labels)}, values=${py(figure.values)})`,
            "chart",
        ];
    }),
);
