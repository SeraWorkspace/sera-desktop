import pandas as pd


def zscore(frame: pd.DataFrame, name: str) -> pd.DataFrame:
    column = frame[name]
    frame[name] = (column - column.mean()) / column.std(ddof=0)
    return frame
