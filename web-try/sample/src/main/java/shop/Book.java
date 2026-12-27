package shop;

import java.time.LocalDate;

/** One title on the shelf. Prices are in cents, so that nothing is lost by rounding. */
public record Book(String isbn, String title, String author, int priceInCents, LocalDate published) {

    public Book {
        if (priceInCents < 0) {
            throw new IllegalArgumentException("A price is never below zero: " + title);
        }
    }

    /** Books of the last twelve months stand in the window. */
    public boolean isNew(LocalDate today) {
        return published.isAfter(today.minusMonths(12));
    }
}
