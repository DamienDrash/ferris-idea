package shop;

import static org.junit.jupiter.api.Assertions.assertEquals;

import org.junit.jupiter.api.Test;

class DiscountTest {
    @Test
    void twoBooksCostTheFullPrice() {
        assertEquals(2000, Discount.apply(2000, 2));
    }

    @Test
    void threeBooksAreTenPercentCheaper() {
        assertEquals(2700, Discount.apply(3000, 3));
    }
}
