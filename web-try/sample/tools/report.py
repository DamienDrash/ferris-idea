"""Writes the monthly report of the bookshop as text."""

from collections import Counter
from dataclasses import dataclass


@dataclass
class Sale:
    title: str
    amount: int


def best_sellers(sales: list[Sale], count: int = 3) -> list[tuple[str, int]]:
    """The titles sold most often, best first."""
    totals = Counter()
    for sale in sales:
        totals[sale.title] += sale.amount
    return totals.most_common(count)


def report(month: str, sales: list[Sale]) -> str:
    lines = [f"Report for {month}", "=" * 24]
    for place, (title, amount) in enumerate(best_sellers(sales), start=1):
        lines.append(f"{place}. {title}: {amount}")
    return "\n".join(lines)


if __name__ == "__main__":
    print(report("November", [Sale("The Tin Lighthouse", 4), Sale("Maps of Rain", 7)]))
