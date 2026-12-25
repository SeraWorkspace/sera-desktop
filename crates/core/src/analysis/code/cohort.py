dates = pd.to_datetime(df[{date}])
kept = dates.notna() & df[{user}].notna()
period = dates[kept].dt.to_period({freq})
first = period.groupby(df.loc[kept, {user}]).transform("min")

cohorts = (
    pd.DataFrame(
        {
            "start": first,
            "period": (period - first).map(lambda gap: gap.n),
            "user": df.loc[kept, {user}],
        }
    )
    .groupby(["start", "period"])["user"]
    .nunique()
    .rename("users")
    .reset_index()
)

sizes = cohorts[cohorts["period"] == 0].set_index("start")["users"]
cohorts["size"] = cohorts["start"].map(sizes)
cohorts["retention"] = (cohorts["users"] / cohorts["size"] * 100).round(2)
cohorts["cohort"] = cohorts["start"].astype(str)
cohorts = cohorts[["cohort", "period", "users", "size", "retention"]]
