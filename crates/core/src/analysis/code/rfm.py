data = df.dropna(subset=[{customer}, {date}])
dates = pd.to_datetime(data[{date}])
today = dates.max() + pd.Timedelta(days=1)

rfm = (
    data.assign(_date=dates)
    .groupby({customer})
    .agg(
        last=("_date", "max"),
        frequency=("_date", "size"),
        monetary=({amount}, "sum"),
    )
)

rfm["recency"] = (today - rfm.pop("last")).dt.days


def score(values, labels):
    return pd.qcut(values.rank(method="first"), 5, labels=labels).astype(int)


SEGMENTS = {
    r"[1-2][1-2]": "Hibernating",
    r"[1-2][3-4]": "At risk",
    r"[1-2]5": "Cannot lose them",
    r"3[1-2]": "About to sleep",
    r"33": "Need attention",
    r"[3-4][4-5]": "Loyal",
    r"41": "Promising",
    r"51": "New",
    r"[4-5][2-3]": "Potential loyalists",
    r"5[4-5]": "Champions",
}

rfm["r"] = score(rfm["recency"], [5, 4, 3, 2, 1])
rfm["f"] = score(rfm["frequency"], [1, 2, 3, 4, 5])
rfm["m"] = score(rfm["monetary"], [1, 2, 3, 4, 5])
rfm["segment"] = (rfm["r"].astype(str) + rfm["f"].astype(str)).replace(SEGMENTS, regex=True)
rfm = rfm.reset_index()[[{customer}, "recency", "frequency", "monetary", "r", "f", "m", "segment"]]
