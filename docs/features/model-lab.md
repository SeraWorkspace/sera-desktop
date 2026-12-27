# Model lab

[Feature guide](../FEATURES.md) › Model lab

The **Model lab** goes from a clean table to a first model you understand. Pick the column to predict and the app trains five baseline models in the background, scores them with cross-validation, ranks them, and explains the best one with feature importance, residuals and partial dependence, all drawn by SeraPlot. Any model on the leaderboard exports as a scikit-learn pipeline in Python.

![Picking a target in the Model lab, training five models, reading the leaderboard and sending the best pipeline to a notebook](../gifs/model-lab.gif)

![The Model lab on house prices: the leaderboard, feature importance, out-of-fold residuals and partial dependence curves, each a SeraPlot chart](../screenshots/features/84-model-lab.png)

## What you can do

- Train baseline models on any table without writing code, on your computer, with no network access.
- Compare them on a leaderboard with the mean and spread of each metric across the folds.
- See which columns the best model relies on, where it misses, and how its prediction moves with the strongest columns.
- Get the same results again with the same seed, and check how they change with another one.
- Export any model as a scikit-learn pipeline, to the clipboard or into the current notebook.

## How to

Switch to *View › Model lab* (<kbd>Ctrl</kbd> <kbd>7</kbd>), or click **Models** next to Data, Chart, Dashboard and Insights in the toolbar.

1. Choose the **Target**, the column to predict.
2. Leave **Task** on *Guess from the target* or force *Regression* or *Classification*. A text column, or a numeric one with two values, is a classification; any other numeric column a regression.
3. Set the **Seed** and the number of **Folds** if you want other values than 42 and 5.
4. Turn models on or off, then click **Train**. Training runs in the background; the button turns into **Cancel** with the number of steps done.

The summary lists the task, the rows used, the split and the input columns. Columns that would leak the target are left out and listed with the reason, for example *an identifier, almost one value per row*.

The leaderboard shows each model with its scores as mean ± spread over the folds and its training time. The best model is highlighted. The code button sends that model as Python to the current [notebook](notebooks.md), with the cell that loads the data through the same [processes](processes.md); the copy button puts it on the clipboard.

![A classification of churn: the leaderboard by accuracy, macro F1 and log loss, and the confusion matrix of the best model](../screenshots/features/85-model-lab-classes.png)

### Models

| Model | Regression | Classification | Exported as |
| --- | --- | --- | --- |
| Baseline | Mean of the target | Most frequent class | `DummyRegressor`, `DummyClassifier` |
| Linear | Ridge regression | Softmax logistic regression | `Ridge`, `LogisticRegression` |
| Decision tree | CART on binned columns | CART on binned columns | `DecisionTreeRegressor`, `DecisionTreeClassifier` |
| Random forest | 25 bagged trees | 25 bagged trees | `RandomForestRegressor`, `RandomForestClassifier` |
| Nearest neighbours | 7 nearest rows | 7 nearest rows | `KNeighborsRegressor`, `KNeighborsClassifier` |

### Charts

| Chart | Shows |
| --- | --- |
| Leaderboard | The main metric of each model, R² or accuracy |
| Feature importance | How much the main metric drops when one column is shuffled, on the best model |
| Residuals | Actual value by height and out-of-fold prediction across, for a regression |
| Confusion | Actual class against predicted class, for a classification |
| Partial dependence | The average prediction as one of the three most important numeric columns changes |

Every chart is a SeraPlot chart and follows the app look.

## Good to know

- **No hidden leakage.** Numeric columns are imputed and scaled inside each fold, from its training rows only, and text columns are one-hot encoded on their eight most frequent values. Row numbers, identifiers, near copies of the target and categories that decide the target on their own are left out.
- **Time-aware splits.** When the table has a date column, rows are ordered by it and the folds are expanding windows: each fold trains on the past and is scored on the period after it, like `TimeSeriesSplit`. Without a date, the folds are shuffled with the seed.
- **Reproducible.** The same table, target, seed and folds give the same leaderboard, importance and curves, on any computer.
- Metrics are R², RMSE and MAE for a regression, accuracy, macro F1 and log loss for a classification.
- Up to 10,000 rows are used, evenly spaced through the table; the summary says when the table was sampled.
- The exported Python uses pandas and scikit-learn with the same columns, encoding, split and seed, prints the cross-validated scores and fits the model on every row.

## Shortcuts

| Action | Shortcut |
| --- | --- |
| Model lab | <kbd>Ctrl</kbd> <kbd>7</kbd> |
| Insights view | <kbd>Ctrl</kbd> <kbd>4</kbd> |
| Data view | <kbd>Ctrl</kbd> <kbd>1</kbd> |

## See also

- [Insights](insights.md) to see what stands out in a table before modelling it.
- [Notebooks](notebooks.md) for the exported pipeline.
- [Processes](processes.md) to filter the rows a model learns from.
