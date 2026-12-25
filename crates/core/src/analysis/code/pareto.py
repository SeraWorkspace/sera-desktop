import numpy as np

totals = df.groupby({item})[{value}].sum().sort_values(ascending=False, kind="mergesort")
abc = totals.rename("value").reset_index()
abc["share"] = abc["value"] / abc["value"].sum() * 100
abc["cumulative"] = abc["share"].cumsum()

before = abc["cumulative"] - abc["share"]
abc["class"] = np.select([before < {a}, before < {b}], ["A", "B"], "C")
abc[["share", "cumulative"]] = abc[["share", "cumulative"]].round(2)
