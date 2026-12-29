data = df.dropna(subset=[{customer}, {date}])
dates = pd.to_datetime(data[{date}])
today = dates.max()

life = (
    data.assign(_date=dates)
    .groupby({customer})
    .agg(
        first=("_date", "min"),
        last=("_date", "max"),
        orders=("_date", "size"),{revenue}
    )
)

life["lifetime_days"] = (life["last"] - life["first"]).dt.days
life["days_since"] = (today - life["last"]).dt.days
life["churned"] = life["days_since"] > {days}
life = life.reset_index()
