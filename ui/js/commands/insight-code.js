import { Registry } from "../core/registry.js";

const FREQUENCIES = {
    hour: "h",
    day: "D",
    week: "W",
    month: "M",
    quarter: "Q",
    year: "Y",
};

const POINTS = 4000;
const CATEGORIES = 24;

const INDEX = "table.index.astype(str).tolist()";
const VALUES = "table.tolist()";

const py = (value) => JSON.stringify(value);

const title = (insight) => py(insight.columns.join(" × ") || insight.detector);

export class CodeRecipe {
    constructor(id, family) {
        this.id = id;
        this.family = family;
    }

    prepare() {
        return [];
    }

    arguments() {
        return { labels: INDEX, values: VALUES };
    }

    plot(insight) {
        const pairs = Object.entries(this.arguments(insight));
        const named = pairs.map(([key, value]) => `${key}=${value}`);
        const given = [title(insight), ...named].join(", ");

        return `chart = sp.${this.family(insight)}(${given})`;
    }

    lines(insight) {
        return [...this.prepare(insight), this.plot(insight), "chart"];
    }
}

class Bars extends CodeRecipe {
    constructor(id = "bar") {
        super(id, () => "bar");
    }

    counted(column) {
        return `table = df[${py(column)}].value_counts().head(${CATEGORIES})`;
    }

    grouped(labels, values, aggregate) {
        const steps = [
            `df.groupby(${py(labels)})[${py(values)}]`,
            `.agg(${py(aggregate)})`,
            ".sort_values(ascending=False)",
            `.head(${CATEGORIES})`,
        ];

        return `table = ${steps.join("")}`;
    }

    prepare(insight) {
        const { labels, values } = insight.chart.bindings;
        const aggregate = insight.chart.aggregate;

        if (aggregate === "count" || !values) return [this.counted(labels)];

        return [this.grouped(labels, values, aggregate)];
    }
}

class Concentration extends Bars {
    constructor() {
        super("concentration");
    }

    prepare(insight) {
        if (insight.chart) return super.prepare(insight);

        return [this.counted(insight.columns[0])];
    }
}

class Lines extends CodeRecipe {
    constructor() {
        super("line", () => "line");
    }

    prepare(insight) {
        const { x_labels: x, values } = insight.chart.bindings;
        const frequency = FREQUENCIES[insight.chart.grain] ?? "D";

        return [
            "import pandas as pd",
            `periods = pd.to_datetime(df[${py(x)}]).dt.to_period(${py(frequency)})`,
            `table = df.groupby(periods)[${py(values)}].sum()`,
        ];
    }

    arguments() {
        return { x_labels: INDEX, values: VALUES };
    }
}

class Scatter extends CodeRecipe {
    constructor() {
        super("scatter", () => "scatter");
    }

    prepare(insight) {
        const { x, y } = insight.chart.bindings;

        return [
            `pairs = df[[${py(x)}, ${py(y)}]].dropna()`,
            `pairs = pairs.iloc[:: max(1, len(pairs) // ${POINTS})]`,
            `print("r =", round(df[${py(x)}].corr(df[${py(y)}]), 3))`,
        ];
    }

    arguments(insight) {
        const { x, y } = insight.chart.bindings;

        return {
            x: `pairs[${py(x)}].tolist()`,
            y: `pairs[${py(y)}].tolist()`,
        };
    }
}

class Outliers extends CodeRecipe {
    constructor() {
        super("outlier", () => "boxplot");
    }

    prepare(insight) {
        return [
            `column = df[${py(insight.columns[0])}].dropna()`,
            "low, high = column.quantile([0.25, 0.75])",
            "reach = 1.5 * (high - low)",
            "outliers = column[(column < low - reach) | (column > high + reach)]",
            'print(len(outliers), "outliers")',
        ];
    }

    arguments(insight) {
        return {
            labels: `[${py(insight.columns[0])}] * len(column)`,
            values: "column.tolist()",
        };
    }
}

class Histogram extends CodeRecipe {
    constructor() {
        super("histogram", () => "histogram");
    }

    prepare(insight) {
        const { values } = insight.chart.bindings;

        return [`print("skewness", round(df[${py(values)}].skew(), 3))`];
    }

    arguments(insight) {
        const { values } = insight.chart.bindings;

        return { values: `df[${py(values)}].dropna().tolist()` };
    }
}

class Figure extends CodeRecipe {
    constructor() {
        super("figure", (insight) => insight.figure.family);
    }

    arguments(insight) {
        return {
            labels: py(insight.figure.labels),
            values: py(insight.figure.values),
        };
    }

    lines(insight) {
        return insight.figure ? super.lines(insight) : [];
    }
}

const KINDS = [Bars, Concentration, Lines, Scatter, Outliers, Histogram, Figure];

export const recipes = new Registry();

KINDS.forEach((Kind) => recipes.register(new Kind()));
