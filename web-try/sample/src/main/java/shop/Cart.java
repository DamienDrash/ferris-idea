package shop;

import java.util.ArrayList;
import java.util.List;

/** What a customer wants to buy. */
public class Cart {
    private final List<Book> books = new ArrayList<>();

    public void add(Book book) {
        books.add(book);
    }

    public boolean remove(String isbn) {
        return books.removeIf(book -> book.isbn().equals(isbn));
    }

    public int size() {
        return books.size();
    }

    /** The sum in cents, with the discount taken off. */
    public int total() {
        int sum = 0;
        for (Book book : books) {
            sum += book.priceInCents();
        }
        return Discount.apply(sum, books.size());
    }
}
