-- Which books sell best?
SELECT b.title, SUM(l.amount) AS sold
FROM order_lines l
JOIN books b ON b.isbn = l.isbn
GROUP BY b.title
ORDER BY sold DESC
LIMIT 10;

-- Who ordered in November?
SELECT DISTINCT customer
FROM orders
WHERE day BETWEEN '2026-11-01' AND '2026-11-30'
ORDER BY customer;
