package shop;

import java.util.Locale;

/** Writes the slip that goes into the bag. */
public class Receipt {
    private static final String LINE = "-".repeat(32);

    public String print(Cart cart) {
        StringBuilder slip = new StringBuilder();
        slip.append("Thank you for your visit!\n");
        slip.append(LINE).append('\n');
        slip.append("Books: ").append(cart.size()).append('\n');
        slip.append("Total: ").append(euros(cart.total())).append('\n');
        return slip.toString();
    }

    static String euros(int cents) {
        return String.format(Locale.ROOT, "%d.%02d EUR", cents / 100, cents % 100);
    }
}
