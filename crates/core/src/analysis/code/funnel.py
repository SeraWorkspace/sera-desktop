steps = {steps}
seen = df.dropna(subset=[{user}]).groupby({keys})[{step}].agg(set)


def reached(group):
    users = pd.Series(
        [int(group.map(lambda s: set(steps[: k + 1]) <= s).sum()) for k in range(len(steps))],
        dtype=float,
    )

    before = users.shift(1).fillna(users.iloc[0])

    return pd.DataFrame(
        {
            "step": steps,
            "users": users,
            "conversion": (users / (users.iloc[0] or 1) * 100).round(2),
            "step_conversion": (users / before.clip(lower=1) * 100).round(2),
            "dropped": before - users,
        }
    )


funnel = {assemble}
