package shop;

/** The rule for customers who buy several books at once. */
public final class Discount {
    static final int ENOUGH_BOOKS = 3;
    static final int PERCENT = 5;

    private Discount() {
    }

    /** Takes the discount off {@code sum} when there are enough books. */
    public static int apply(int sum, int books) {
        if (books < ENOUGH_BOOKS) {
            return sum;
        }
        return sum - sum * PERCENT / 100;
    }
}
